//! Thin helpers around Polars. All of them use the streaming engine, so data does not have to fit
//! in memory.

use std::path::Path;
use std::sync::Arc;

use polars::prelude::*;

use super::error::AppResult;

/// Refers to a column by its literal name. `polars::col` would expand names such as `*` or `^a$`.
pub fn column(name: &str) -> Expr {
    Expr::Column(name.into())
}

pub fn scan(path: &Path) -> AppResult<LazyFrame> {
    let args = ScanArgsParquet { glob: false, ..Default::default() };
    Ok(LazyFrame::scan_parquet(PlRefPath::try_from_path(path)?, args)?)
}

/// Streams the frame into a Parquet file, keeping the row order.
pub fn sink(frame: LazyFrame, path: &Path) -> AppResult<()> {
    let options = ParquetWriteOptions {
        // These files live for minutes, so writing fast beats compressing well.
        compression: ParquetCompression::Snappy,
        ..Default::default()
    };
    frame
        .sink(
            SinkDestination::File { target: SinkTarget::Path(PlRefPath::try_from_path(path)?) },
            FileWriteFormat::Parquet(Arc::new(options)),
            UnifiedSinkArgs::default(),
        )?
        .collect_with_engine(Engine::Streaming)?;
    Ok(())
}

pub fn collect(frame: LazyFrame) -> AppResult<DataFrame> {
    Ok(frame.collect_with_engine(Engine::Streaming)?.unwrap_single())
}

/// Reads a number from the first row of an aggregation. Missing values count as zero.
pub fn number(frame: &DataFrame, name: &str) -> AppResult<u64> {
    let value = frame.column(name)?.get(0)?;
    Ok(value.extract::<u64>().unwrap_or(0))
}

/// Turns a small frame into rows of display text.
pub fn to_text_rows(frame: &DataFrame) -> AppResult<Vec<Vec<Option<String>>>> {
    let columns = frame
        .columns()
        .iter()
        .map(|column| column.cast(&DataType::String))
        .collect::<PolarsResult<Vec<_>>>()?;
    let columns = columns.iter().map(|column| column.str()).collect::<PolarsResult<Vec<_>>>()?;
    Ok((0..frame.height())
        .map(|row| columns.iter().map(|c| c.get(row).map(str::to_string)).collect())
        .collect())
}
