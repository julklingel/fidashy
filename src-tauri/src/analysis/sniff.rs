//! Works out how a CSV file is written: encoding, delimiter and header.

use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::Path;

use encoding_rs::{Encoding, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1252};

use crate::core::columns::UniqueNames;
use crate::core::error::{AppError, AppResult};

const SAMPLE_BYTES: usize = 256 * 1024;
const SAMPLE_RECORDS: usize = 200;
const CHUNK: usize = 1024 * 1024;
const DELIMITERS: [u8; 4] = *b",;\t|";

pub struct Layout {
    pub delimiter: u8,
    pub has_header: bool,
    /// Cleaned and unique column names.
    pub names: Vec<String>,
}

/// Finds the encoding by reading the whole file, because a single umlaut at the very end is enough
/// to make it something other than UTF-8.
pub fn encoding(path: &Path) -> AppResult<&'static Encoding> {
    let mut file = File::open(path)?;
    let mut buffer = vec![0; CHUNK];
    let mut filled = 0;
    let mut first = true;
    loop {
        let read = file.read(&mut buffer[filled..])?;
        filled += read;
        if first && filled >= 2 {
            match &buffer[..2] {
                [0xFF, 0xFE] => return Ok(UTF_16LE),
                [0xFE, 0xFF] => return Ok(UTF_16BE),
                _ => first = false,
            }
        }
        match std::str::from_utf8(&buffer[..filled]) {
            Ok(_) => filled = 0,
            // A character that is cut off by the end of the chunk continues in the next one.
            Err(error) if error.error_len().is_none() && read > 0 => {
                buffer.copy_within(error.valid_up_to()..filled, 0);
                filled -= error.valid_up_to();
            }
            // Spreadsheets on Windows export this encoding, and it can decode any byte.
            Err(_) => return Ok(WINDOWS_1252),
        }
        if read == 0 {
            return Ok(UTF_8);
        }
    }
}

pub fn convert_to_utf8(from: &Path, encoding: &'static Encoding, to: &Path) -> AppResult<()> {
    let mut input = File::open(from)?;
    let mut output = BufWriter::with_capacity(CHUNK, File::create(to)?);
    let mut decoder = encoding.new_decoder();
    let mut bytes = vec![0; CHUNK];
    let mut text = String::with_capacity(CHUNK * 4);
    loop {
        let read = input.read(&mut bytes)?;
        text.clear();
        // The capacity covers the worst case, so one call always consumes the whole chunk.
        let _ = decoder.decode_to_string(&bytes[..read], &mut text, read == 0);
        output.write_all(text.as_bytes())?;
        if read == 0 {
            break;
        }
    }
    output.flush()?;
    Ok(())
}

pub fn layout(path: &Path, has_header: Option<bool>) -> AppResult<Layout> {
    let mut sample = Vec::new();
    File::open(path)?.take(SAMPLE_BYTES as u64).read_to_end(&mut sample)?;
    let truncated = sample.len() == SAMPLE_BYTES;
    let content = sample.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&sample);

    let (delimiter, records) = DELIMITERS
        .iter()
        .map(|&delimiter| (delimiter, records(content, delimiter, truncated)))
        // On a tie the earlier, more common delimiter wins.
        .rev()
        .max_by(|a, b| consistency(&a.1).total_cmp(&consistency(&b.1)))
        .expect("there is at least one delimiter");
    let Some(first) = records.first().filter(|first| first.iter().any(|f| !f.trim().is_empty()))
    else {
        return Err(AppError::invalid("The file is empty."));
    };

    let has_header = has_header.unwrap_or_else(|| looks_like_header(&records));
    let mut unique = UniqueNames::default();
    let names = first
        .iter()
        .enumerate()
        .map(|(index, field)| {
            let name = if has_header { field.trim() } else { "" };
            if name.is_empty() {
                unique.claim(&format!("column_{}", index + 1))
            } else {
                unique.claim(name)
            }
        })
        .collect();
    Ok(Layout { delimiter, has_header, names })
}

fn records(sample: &[u8], delimiter: u8, truncated: bool) -> Vec<Vec<String>> {
    let mut records: Vec<Vec<String>> = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(false)
        .flexible(true)
        .from_reader(sample)
        .byte_records()
        .map_while(Result::ok)
        .take(SAMPLE_RECORDS)
        .map(|r| r.iter().map(|f| String::from_utf8_lossy(f).into_owned()).collect())
        .collect();
    if truncated && records.len() > 1 && records.len() < SAMPLE_RECORDS {
        records.pop();
    }
    records
}

/// Rewards a delimiter that splits every record into the same number of fields, and more of them.
fn consistency(records: &[Vec<String>]) -> f64 {
    let Some(width) = records.first().map(Vec::len).filter(|&width| width > 1) else {
        return 0.0;
    };
    let same = records.iter().filter(|r| r.len() == width).count() as f64 / records.len() as f64;
    same * 1000.0 + (width.min(500)) as f64
}

/// The first record is data when it has numbers wherever the second one does. Years are the
/// exception, because `2023, 2024` is a common header.
fn looks_like_header(records: &[Vec<String>]) -> bool {
    let [first, second, ..] = records else { return true };
    let is_number = |field: &String| field.trim().replace(',', ".").parse::<f64>().is_ok();
    let is_year = |field: &String| matches!(field.trim().parse(), Ok(1900..=2100));
    let mut numeric = first.iter().zip(second).filter(|(_, below)| is_number(below)).peekable();
    if numeric.peek().is_none() {
        return true;
    }
    numeric.any(|(above, _)| !is_number(above) || is_year(above))
}
