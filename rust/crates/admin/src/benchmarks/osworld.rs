//! OSWorld-Verified: the results table the project publishes as an xlsx. An xlsx is a zip of XML;
//! this reader takes the two files it needs out of the zip (the shared strings and the first
//! sheet), inflates them with the workspace's own miniz_oxide, and reads the rows. No new package:
//! the zip's marks are ASCII and the sheet's cells are simple, so a small reader is honest here.
//! The table holds several rows per model (one per input modality); the page carries the best
//! success rate, the approach type noted, and the row's date as the snapshot.

use super::quality::BenchMemory;
use super::sources::{PageFetch, Reading, SourceRow, Values};
use crate::app::App;
use regex::Regex;
use serde_json::Map;
use std::collections::BTreeMap;

/// The reader.
pub struct OsWorld<'app> {
    app: &'app App,
}

impl<'app> OsWorld<'app> {
    const URL: &'static str = "https://os-world.github.io/static/data/osworld_verified_results.xlsx";

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Read the published table.
    pub fn read(&self) -> Result<Reading, String> {
        let bytes = PageFetch::of(self.app).bytes(Self::URL)?;
        Self::parse(&bytes, &self.app.bench)
    }

    /// The table's rows as the page carries them.
    pub fn parse(bytes: &[u8], memory: &BenchMemory) -> Result<Reading, String> {
        let shared = Xlsx::entry(bytes, "xl/sharedStrings.xml").ok_or("no shared strings")?;
        let sheet = Xlsx::entry(bytes, "xl/worksheets/sheet1.xml").ok_or("no sheet")?;
        let shared = String::from_utf8_lossy(&shared).into_owned();
        let sheet = String::from_utf8_lossy(&sheet).into_owned();
        let strings = Self::shared_strings(&shared);
        let rows = Self::sheet_rows(&sheet, &strings);
        Self::rows_of(&rows, memory)
    }

    /// The shared strings: every `<si>`'s text, rich-text runs joined.
    fn shared_strings(xml: &str) -> Vec<String> {
        let Ok(si) = Regex::new(r"<si>(.*?)</si>") else {
            return Vec::new();
        };
        let Ok(t) = Regex::new(r"<t[^>]*>([^<]*)</t>") else {
            return Vec::new();
        };
        si.captures_iter(xml)
            .map(|caps| {
                let inner = caps.get(1).map_or("", |said| said.as_str());
                t.captures_iter(inner)
                    .filter_map(|said| said.get(1))
                    .map(|said| said.as_str().to_string())
                    .collect::<Vec<_>>()
                    .join("")
            })
            .collect()
    }

    /// The sheet's rows, each a line of cells by column index; a gap keeps its place empty.
    fn sheet_rows(xml: &str, strings: &[String]) -> Vec<Vec<String>> {
        let (Ok(row), Ok(cell), Ok(col), Ok(kind), Ok(v)) = (
            Regex::new(r"<row[^>]*>(.*?)</row>"),
            Regex::new(r"<c\s+([^>]*?)(?:/>|>(.*?)</c>)"),
            Regex::new(r#"r="([A-Z]+)\d+""#),
            Regex::new(r#"t="([^"]*)""#),
            Regex::new(r"<v>([^<]*)</v>"),
        ) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for found in row.captures_iter(xml) {
            let inner = found.get(1).map_or("", |said| said.as_str());
            let mut line: Vec<String> = Vec::new();
            for one in cell.captures_iter(inner) {
                let attrs = one.get(1).map_or("", |said| said.as_str());
                let body = one.get(2).map_or("", |said| said.as_str());
                let Some(at) = col.captures(attrs).and_then(|said| said.get(1)).map(|said| Self::column(said.as_str())) else {
                    continue;
                };
                let Some(said) = v.captures(body).and_then(|said| said.get(1)).map(|said| said.as_str()) else {
                    continue;
                };
                let text = match kind.captures(attrs).and_then(|said| said.get(1)).map(|said| said.as_str()) {
                    // absent-ok: a shared-string index the table does not hold is an empty cell, no reading.
                    Some("s") => said.parse::<usize>().ok().and_then(|at| strings.get(at)).cloned().unwrap_or_default(),
                    _ => said.to_string(),
                };
                if line.len() <= at {
                    line.resize(at + 1, String::new());
                }
                if let Some(held) = line.get_mut(at) {
                    *held = text;
                }
            }
            out.push(line);
        }
        out
    }

    /// A column's letters as its index: A → 0, K → 10, AA → 26.
    fn column(letters: &str) -> usize {
        letters.bytes().fold(0usize, |at, letter| at * 26 + usize::from(letter.saturating_sub(b'A' - 1)))
    }

    /// The best success rate per model, with the table's own dates.
    fn rows_of(rows: &[Vec<String>], memory: &BenchMemory) -> Result<Reading, String> {
        let header =
            rows.iter().find(|row| row.iter().any(|said| said == "Model") && row.iter().any(|said| said == "Success rate"));
        let Some(header) = header else {
            return Err("no Model/Success rate header".to_string());
        };
        let column = |name: &str| header.iter().position(|said| said == name);
        let (Some(model_at), Some(rate_at)) = (column("Model"), column("Success rate")) else {
            return Err("no Model/Success rate columns".to_string());
        };
        let date_at = column("Date");
        let approach_at = column("Approach type");
        let mut best: BTreeMap<String, (f64, String, String)> = BTreeMap::new();
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        let mut snapshot = String::new();
        for row in rows.iter().filter(|row| row.len() > rate_at) {
            let Some(name) = row.get(model_at).filter(|said| !said.is_empty()) else {
                continue;
            };
            let Some(rate) = row.get(rate_at).and_then(|said| said.parse::<f64>().ok()) else {
                continue;
            };
            let date = date_at
                .and_then(|at| row.get(at))
                .and_then(|said| said.parse::<f64>().ok())
                .map(Self::excel_date)
                // absent-ok: a row with no date has none; the value then carries no snapshot.
                .unwrap_or_default();
            if date > snapshot {
                snapshot.clone_from(&date);
            }
            let slug = memory.page_slug(name);
            let better = best.get(&slug).is_none_or(|(held, _, _)| rate > *held);
            if !better {
                continue;
            }
            // absent-ok: a row that names no approach type has none to note.
            let approach = approach_at.and_then(|at| row.get(at)).cloned().unwrap_or_default();
            best.insert(slug.clone(), (rate, date, approach));
            names.entry(slug).or_insert_with(|| name.clone());
        }
        if best.is_empty() {
            return Err("no result rows".to_string());
        }
        let rows = best
            .into_iter()
            .map(|(slug, (rate, date, approach))| {
                let mut values = Map::new();
                values.insert("osworld".to_string(), Values::of(rate, "Verified", &date, None, &approach));
                // absent-ok: a slug in `best` was put there with its name; the empty is no reading.
                SourceRow { name: names.get(&slug).cloned().unwrap_or_default(), slug, values }
            })
            .collect();
        Ok(Reading { rows, snapshot })
    }

    /// An Excel date serial as YYYY-MM-DD: days since 1899-12-30, the epoch Excel keeps. Serials
    /// below 61 sit before Excel's inherited leap-year bug (it counts a 1900-02-29 that never
    /// was); they are read a day later, as every other reader of Excel reads them.
    pub fn excel_date(serial: f64) -> String {
        let days = serial as i64;
        let days = if days < 61 { days + 1 } else { days };
        let z = days - 25569 + 719468;
        let era = if z >= 0 { z } else { z - 146096 } / 146097;
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let year = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = year + i64::from(month <= 2);
        format!("{year:04}-{month:02}-{day:02}")
    }
}

/// The two files of an xlsx this reader needs, out of the zip's central directory.
pub struct Xlsx;

impl Xlsx {
    /// One entry's bytes, inflated when deflated; `None` when the zip holds no such entry or is broken.
    pub fn entry(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
        let eocd = Self::find(bytes, &[0x50, 0x4b, 0x05, 0x06])?;
        let count = Self::u16(bytes, eocd + 10)? as usize;
        let mut at = Self::u32(bytes, eocd + 16)? as usize;
        for _ in 0..count {
            if bytes.get(at..at + 4)? != [0x50, 0x4b, 0x01, 0x02] {
                return None;
            }
            let method = Self::u16(bytes, at + 10)?;
            let size = Self::u32(bytes, at + 20)? as usize;
            let name_len = Self::u16(bytes, at + 28)? as usize;
            let extra_len = Self::u16(bytes, at + 30)? as usize;
            let comment_len = Self::u16(bytes, at + 32)? as usize;
            let local = Self::u32(bytes, at + 42)? as usize;
            let said = bytes.get(at + 46..at + 46 + name_len)?;
            if said == name.as_bytes() {
                return Self::local(bytes, local, method, size);
            }
            at += 46 + name_len + extra_len + comment_len;
        }
        None
    }

    /// The entry's data at its local header: stored as it stands, deflated inflated.
    fn local(bytes: &[u8], local: usize, method: u16, size: usize) -> Option<Vec<u8>> {
        if bytes.get(local..local + 4)? != [0x50, 0x4b, 0x03, 0x04] {
            return None;
        }
        let name_len = Self::u16(bytes, local + 26)? as usize;
        let extra_len = Self::u16(bytes, local + 28)? as usize;
        let start = local + 30 + name_len + extra_len;
        let data = bytes.get(start..start + size)?;
        match method {
            0 => Some(data.to_vec()),
            // A zip's deflated entry is raw deflate, with no zlib header around it.
            8 => miniz_oxide::inflate::decompress_to_vec(data).ok(),
            _ => None,
        }
    }

    /// The last place the mark stands (the zip's end record is near the file's end).
    fn find(bytes: &[u8], mark: &[u8]) -> Option<usize> {
        bytes.windows(mark.len()).rposition(|said| said == mark)
    }

    fn u16(bytes: &[u8], at: usize) -> Option<u16> {
        Some(u16::from_le_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]))
    }

    fn u32(bytes: &[u8], at: usize) -> Option<u32> {
        Some(u32::from_le_bytes([*bytes.get(at)?, *bytes.get(at + 1)?, *bytes.get(at + 2)?, *bytes.get(at + 3)?]))
    }
}
