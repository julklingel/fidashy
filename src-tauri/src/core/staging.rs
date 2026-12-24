//! Datasets that were read but not saved yet. Each is a Parquet file in a cache folder that is
//! emptied on every start.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};

use polars::prelude::*;
use serde::Serialize;
use uuid::Uuid;

use super::columns::ColumnType;
use super::error::{AppError, AppResult};
use super::frame::{self, column};

const PREVIEW_ROWS: IdxSize = 50;
/// The distinct count is an estimate with an error of around 1 %.
const KEY_THRESHOLD: f64 = 0.97;
/// Up to this estimate, different values are counted exactly.
const EXACT_DISTINCT: u64 = 2_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dataset {
    pub id: String,
    pub name: String,
    pub row_count: u64,
    pub columns: Vec<DatasetColumn>,
    pub preview: Vec<Vec<Option<String>>>,
    #[serde(skip)]
    pub path: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatasetColumn {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: ColumnType,
    pub empty_count: u64,
    /// Estimated for columns with many different values.
    pub distinct_count: u64,
    /// No gaps and (almost) no repeated values, so it probably identifies a row.
    pub likely_key: bool,
}

impl Dataset {
    pub fn column(&self, name: &str) -> AppResult<&DatasetColumn> {
        self.columns
            .iter()
            .find(|column| column.name == name)
            .ok_or_else(|| AppError::NotFound(format!("“{}” has no column “{name}”.", self.name)))
    }
}

pub struct Staging {
    dir: PathBuf,
    datasets: RwLock<HashMap<String, Dataset>>,
}

/// A file in the staging folder that is deleted when it goes out of scope.
pub struct TempFile(PathBuf);

impl std::ops::Deref for TempFile {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl Staging {
    /// Opens the folder and deletes whatever an earlier run left behind.
    pub fn open(dir: &Path) -> AppResult<Self> {
        if dir.exists() {
            std::fs::remove_dir_all(dir)?;
        }
        std::fs::create_dir_all(dir)?;
        Ok(Self { dir: dir.to_path_buf(), datasets: RwLock::default() })
    }

    pub fn temp_file(&self, extension: &str) -> TempFile {
        TempFile(self.dir.join(format!("{}.{extension}", Uuid::new_v4())))
    }

    /// Writes the frame to a new staged file, profiles it, and keeps it under a new id.
    pub fn add(&self, name: &str, data: LazyFrame) -> AppResult<Dataset> {
        let id = Uuid::new_v4().to_string();
        let path = self.dir.join(format!("{id}.parquet"));
        let staged = frame::sink(data, &path)
            .and_then(|()| describe(&path))
            .inspect_err(|_| drop(std::fs::remove_file(&path)))?;
        let dataset = Dataset {
            id: id.clone(),
            name: name.to_string(),
            row_count: staged.row_count,
            columns: staged.columns,
            preview: staged.preview,
            path,
        };
        self.datasets.write().unwrap_or_else(PoisonError::into_inner).insert(id, dataset.clone());
        Ok(dataset)
    }

    pub fn get(&self, id: &str) -> AppResult<Dataset> {
        self.datasets.read().unwrap_or_else(PoisonError::into_inner).get(id).cloned().ok_or_else(
            || AppError::NotFound("This file is no longer loaded. Add it again.".into()),
        )
    }

    pub fn remove(&self, id: &str) {
        let removed = self.datasets.write().unwrap_or_else(PoisonError::into_inner).remove(id);
        if let Some(dataset) = removed {
            let _ = std::fs::remove_file(dataset.path);
        }
    }
}

struct Description {
    row_count: u64,
    columns: Vec<DatasetColumn>,
    preview: Vec<Vec<Option<String>>>,
}

fn describe(path: &Path) -> AppResult<Description> {
    let mut data = frame::scan(path)?;
    let schema = data.collect_schema()?;

    let mut stats = vec![len().alias("rows")];
    for (index, name) in schema.iter_names().enumerate() {
        stats.push(column(name).null_count().alias(format!("empty_{index}")));
        stats.push(column(name).approx_n_unique().alias(format!("distinct_{index}")));
    }
    let stats = frame::collect(data.clone().select(stats))?;
    let row_count = frame::number(&stats, "rows")?;
    let mut distinct = (0..schema.len())
        .map(|index| Ok(frame::number(&stats, &format!("distinct_{index}"))?.min(row_count)))
        .collect::<AppResult<Vec<_>>>()?;

    // Estimates are off by one or two for small counts, where an exact count is cheap.
    let few: Vec<_> = schema
        .iter_names()
        .enumerate()
        .filter(|&(index, _)| distinct[index] <= EXACT_DISTINCT)
        .map(|(index, name)| (index, column(name).drop_nulls().n_unique().alias(index.to_string())))
        .collect();
    if !few.is_empty() {
        let (indexes, counts): (Vec<_>, Vec<_>) = few.into_iter().unzip();
        let exact = frame::collect(data.clone().select(counts))?;
        for index in indexes {
            distinct[index] = frame::number(&exact, &index.to_string())?;
        }
    }

    let columns = schema
        .iter()
        .enumerate()
        .map(|(index, (name, dtype))| {
            let kind = ColumnType::from_polars(dtype);
            let empty_count = frame::number(&stats, &format!("empty_{index}"))?;
            let distinct_count = distinct[index];
            Ok(DatasetColumn {
                name: name.to_string(),
                kind,
                empty_count,
                distinct_count,
                likely_key: row_count > 0
                    && empty_count == 0
                    && matches!(kind, ColumnType::Text | ColumnType::Integer)
                    && distinct_count as f64 >= row_count as f64 * KEY_THRESHOLD,
            })
        })
        .collect::<AppResult<Vec<_>>>()?;

    let preview = frame::to_text_rows(&frame::collect(data.limit(PREVIEW_ROWS))?)?;
    Ok(Description { row_count, columns, preview })
}
