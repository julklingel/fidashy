use std::path::Path;
use std::sync::Arc;

use polars::prelude::*;

use super::detect;
use super::model::Analysis;
use super::sniff;
use crate::core::AppState;
use crate::core::duplicates::{DuplicateCheck, RowIdentity};
use crate::core::error::{AppError, AppResult};
use crate::core::frame::{self, column};

/// Text that stands for a missing value.
const EMPTY: [&str; 3] = ["", "NULL", "null"];

pub fn analyze_file(state: &AppState, path: &str, has_header: Option<bool>) -> AppResult<Analysis> {
    let source = Path::new(path);
    let metadata = std::fs::metadata(source)?;
    if !metadata.is_file() {
        return Err(AppError::invalid("This is not a file."));
    }

    let encoding = sniff::encoding(source)?;
    let converted = if encoding == encoding_rs::UTF_8 {
        None
    } else {
        let file = state.staging.temp_file("csv");
        sniff::convert_to_utf8(source, encoding, &file)?;
        Some(file)
    };
    let readable = converted.as_deref().unwrap_or(source);

    let layout = sniff::layout(readable, has_header)?;
    let text = scan_as_text(readable, &layout)?;
    let readings = detect::readings(&text, &layout.names, layout.delimiter != b',')
        .map_err(explain_malformed)?;
    let typed = text.with_columns(
        layout
            .names
            .iter()
            .zip(&readings)
            .filter_map(|(name, reading)| Some(reading.as_ref()?.apply(column(name)).alias(name)))
            .collect::<Vec<_>>(),
    );

    let name = source.file_stem().map_or_else(|| path.into(), |stem| stem.to_string_lossy());
    let dataset = state.staging.add(&name, typed).map_err(explain_malformed)?;
    Ok(Analysis {
        dataset,
        path: path.to_string(),
        size_bytes: metadata.len(),
        delimiter: layout.delimiter as char,
        has_header: layout.has_header,
        encoding: encoding.name(),
    })
}

/// Scans the file without interpreting values. Surrounding spaces are removed and markers for
/// missing values become null.
fn scan_as_text(path: &Path, layout: &sniff::Layout) -> AppResult<LazyFrame> {
    let schema: Schema =
        layout.names.iter().map(|name| Field::new(name.into(), DataType::String)).collect();
    let data = LazyCsvReader::new(PlRefPath::try_from_path(path)?)
        .with_glob(false)
        .with_separator(layout.delimiter)
        .with_has_header(layout.has_header)
        .with_schema(Some(Arc::new(schema)))
        .finish()?;
    let cleaned = layout.names.iter().map(|name| {
        let trimmed = column(name).str().strip_chars(lit(NULL));
        let is_empty = EMPTY
            .iter()
            .map(|&marker| trimmed.clone().eq(lit(marker)))
            .reduce(Expr::or)
            .expect("there is at least one marker");
        when(is_empty).then(lit(NULL)).otherwise(trimmed).alias(name)
    });
    Ok(data.select(cleaned.collect::<Vec<_>>()))
}

fn explain_malformed(error: AppError) -> AppError {
    match error {
        AppError::Polars(PolarsError::ComputeError(details)) => AppError::invalid(format!(
            "Some rows do not match the header, for example because they have extra fields. \
             Nothing was imported. Details: {details}"
        )),
        other => other,
    }
}

pub fn check_duplicates(
    state: &AppState,
    dataset_id: &str,
    compare: Option<&[String]>,
) -> AppResult<DuplicateCheck> {
    let dataset = state.staging.get(dataset_id)?;
    let identity = RowIdentity::of(&dataset, compare)?;
    let (rows, new_rows) = identity.count(identity.mark(frame::scan(&dataset.path)?))?;
    Ok(DuplicateCheck { rows, new_rows, already_in_table: 0, repeated_in_dataset: rows - new_rows })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::columns::ColumnType::{self, *};
    use crate::core::testing;

    fn analyze(content: &str) -> Analysis {
        analyze_bytes(content.as_bytes())
    }

    fn analyze_bytes(content: &[u8]) -> Analysis {
        let (state, dir) = testing::state();
        let path = dir.path().join("my file.csv");
        std::fs::write(&path, content).unwrap();
        analyze_file(&state, &path.to_string_lossy(), None).unwrap()
    }

    fn types(analysis: &Analysis) -> Vec<ColumnType> {
        analysis.dataset.columns.iter().map(|c| c.kind).collect()
    }

    fn preview(analysis: &Analysis, row: usize) -> Vec<&str> {
        analysis.dataset.preview[row].iter().map(|c| c.as_deref().unwrap_or("∅")).collect()
    }

    #[test]
    fn detects_types() {
        let analysis = analyze(
            "id,price,active,day,seen,note\n\
             1,1.5,true,2024-01-31,2024-01-31 10:00:00,hello\n\
             2,2,FALSE,2024-02-01,2024-02-01 11:30:15,\n",
        );
        assert_eq!(types(&analysis), [Integer, Decimal, Boolean, Date, Timestamp, Text]);
        assert_eq!(analysis.dataset.row_count, 2);
        assert_eq!(analysis.dataset.columns[5].empty_count, 1);
        assert_eq!(analysis.dataset.columns[5].distinct_count, 1);
        assert!(analysis.dataset.columns[0].likely_key);
        assert_eq!(preview(&analysis, 1)[..4], ["2", "2.0", "false", "2024-02-01"]);
    }

    #[test]
    fn keeps_labels_as_text() {
        let analysis = analyze(
            "zip,phone,account,day,word\n\
             01234,+49123,12345678901234567890,03/04/2024,nan\n\
             99999,+49124,12345678901234567891,05/06/2024,inf\n",
        );
        assert_eq!(types(&analysis), [Text; 5]);
        assert_eq!(preview(&analysis, 0)[0], "01234");
    }

    #[test]
    fn one_odd_value_far_down_keeps_the_column_text() {
        let mut content = String::from("n,m\n");
        for i in 0..50_000 {
            content.push_str(&format!("{i},{i}\n"));
        }
        content.push_str("unknown,1\n");
        let analysis = analyze(&content);
        assert_eq!(types(&analysis), [Text, Integer]);
        assert_eq!(analysis.dataset.row_count, 50_001);
        assert_eq!(analysis.dataset.columns[0].empty_count, 0);
    }

    #[test]
    fn reads_german_spreadsheet_exports() {
        // "Größe" in Windows-1252
        let mut content = b"Name;Gr\xF6\xDFe;Datum\r\n".to_vec();
        content.extend_from_slice(b"M\xFCller;1.234,50;31.12.2024\r\nMaier;7;01.01.2025\r\n");
        let analysis = analyze_bytes(&content);
        assert_eq!(analysis.delimiter, ';');
        assert_eq!(analysis.encoding, "windows-1252");
        assert_eq!(analysis.dataset.columns[1].name, "Größe");
        assert_eq!(types(&analysis), [Text, Decimal, Date]);
        assert_eq!(preview(&analysis, 0), ["Müller", "1234.5", "2024-12-31"]);
    }

    #[test]
    fn handles_quotes_and_messy_headers() {
        let analysis = analyze("id,,ID,*\n1,\"a, \"\"b\"\"\nc\",3,x\n");
        let names: Vec<_> = analysis.dataset.columns.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["id", "column_2", "ID_2", "*"]);
        assert_eq!(preview(&analysis, 0), ["1", "a, \"b\"\nc", "3", "x"]);
    }

    #[test]
    fn recognises_missing_headers() {
        let analysis = analyze("1,anna\n2,ben\n");
        assert!(!analysis.has_header);
        assert_eq!(analysis.dataset.row_count, 2);
        assert!(analyze("country,2023,2024\nDE,1,2\n").has_header);
        assert!(analyze("a,b\nx,y\n").has_header);
    }

    #[test]
    fn explains_unreadable_files() {
        let (state, dir) = testing::state();
        let empty = testing::write(&dir, "empty.csv", "");
        assert!(matches!(analyze_file(&state, &empty, None), Err(AppError::Invalid(_))));
        let ragged = testing::write(&dir, "ragged.csv", "a,b\n1,2\n1,2,3\n");
        assert!(matches!(analyze_file(&state, &ragged, None), Err(AppError::Invalid(_))));
    }

    #[test]
    fn header_without_rows() {
        let analysis = analyze("a,b\n");
        assert_eq!(analysis.dataset.row_count, 0);
        assert_eq!(types(&analysis), [Text, Text]);
    }
}
