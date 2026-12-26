//! The public balanced leaderboard. Carry only the model and the Recall column.
use super::quality::BenchMemory;
use super::sources::{PageFetch, Reading, SourceRow, Values};
use crate::app::App;
use regex::Regex;
use serde_json::Map;

pub(super) struct Kodus;

impl Kodus {
    pub const ID: &'static str = "kodus";
    pub fn read(app: &App) -> Result<Reading, String> {
        let html = PageFetch::of(app).html("https://www.codereviewbench.com/leaderboard")?;
        Self::parse(&html, &app.bench)
    }

    pub fn parse(html: &str, memory: &BenchMemory) -> Result<Reading, String> {
        let refused = || "Kodus: missing balanced Recall table".to_owned();
        let pattern = |s: &str| Regex::new(s).map_err(|e| e.to_string());
        let head = pattern(r"(?s)<th(?: [^>]*)?>\s*(?:<div[^>]*>)?([^<]+)")?;
        let labels: Vec<_> = head.captures_iter(html).filter_map(|c| c.get(1).map(|m| m.as_str().trim())).take(6).collect();
        if labels != ["#", "Model", "F2", "F1", "Precision", "Recall"] {
            return Err(refused());
        }
        let body = html.split_once("<tbody>").and_then(|(_, s)| s.split_once("</tbody>")).ok_or_else(refused)?.0;
        let model = pattern(r#"(?s)href="/model/[^"]+">.*?<span[^>]*>([^<>]{1,120})</span>"#)?;
        let number = pattern(r"<span[^>]*>([0-9]+(?:\.[0-9]+)?)%</span>")?;
        let mut rows = Vec::new();
        for row in body.split("</tr>") {
            let mut cells = row.split("</td>");
            let Some(name) = cells.nth(1).and_then(|s| model.captures(s)).and_then(|c| c.get(1)) else { continue };
            let Some(recall) = cells
                .nth(3)
                .and_then(|s| number.captures(s))
                .and_then(|c| c.get(1))
                .and_then(|n| n.as_str().parse::<f64>().ok())
                .filter(|n| (0.0..=100.0).contains(n))
            else {
                continue;
            };
            let name = name.as_str().trim();
            let mut values = Map::new();
            values.insert(Self::ID.into(), Values::of(recall, "Recall", "", None, ""));
            rows.push(SourceRow { name: name.to_owned(), slug: memory.page_slug(name), values });
        }
        if rows.is_empty() {
            return Err(refused());
        }
        Ok(Reading { rows, snapshot: String::new() })
    }
}
