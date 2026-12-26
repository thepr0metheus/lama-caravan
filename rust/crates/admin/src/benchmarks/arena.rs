//! The WebDev Arena overall rating published on Hugging Face. The model card on /hf has its own source.

use super::quality::BenchMemory;
use super::sources::{PageFetch, Reading, SourceRow, Values};
use crate::app::App;
use rules::Coerce;
use serde_json::{Map, Value};
use std::cmp::Ordering;
use std::time::Duration;
use wire::Percent;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// The reader.
pub struct Arena<'app> {
    app: &'app App,
    /// How long one try of a question waits.
    patience: Duration,
}

impl<'app> Arena<'app> {
    /// The source's id.
    pub const ID: &'static str = "lmarena";
    const PAGE: i64 = 100;
    const MAX_ROWS: i64 = 600;
    /// The dataset's server leaves a question unanswered now and then, and answers the same one within a second or two when it is asked
    /// again: short tries bring what one long wait does not.
    const TRIES: usize = 3;
    const PATIENCE: Duration = Duration::from_secs(10);
    pub(super) const KEY: &'static str = "arena_webdev";

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app, patience: Self::PATIENCE }
    }

    pub(super) fn read(&self) -> Result<Reading, String> {
        Self::parse(&self.board_rows()?, &self.app.bench)
    }

    /// One board's overall rows, page by page: all of them or none, since a board cut short would rank its models wrongly.
    fn board_rows(&self) -> Result<Vec<Value>, String> {
        let fetch = PageFetch::of(self.app);
        let mut rows: Vec<Value> = Vec::new();
        let mut offset = 0i64;
        loop {
            let url = format!(
                "https://datasets-server.huggingface.co/filter?dataset=lmarena-ai%2Fleaderboard-dataset&config=webdev&split=latest&where={}&offset={offset}&limit={}",
                Percent::encode_path("\"category\"='overall'"),
                Self::PAGE
            );
            let data = fetch.json_in_tries(&url, Self::TRIES, self.patience)?;
            let page: &[Value] = data.get("rows").and_then(Value::as_array).map_or(&[], Vec::as_slice);
            rows.extend(page.iter().filter_map(|found| found.get("row").cloned()));
            offset += i64::try_from(page.len()).unwrap_or(i64::MAX);
            // absent-ok: a page that does not say how many ends with the first empty page.
            let all = Coerce::whole(data.get("num_rows_total"));
            if page.is_empty() || offset >= Self::MAX_ROWS || (all != 0 && offset >= all) {
                break;
            }
        }
        Ok(rows)
    }

    /// Use the best variant of each model and keep its unscaled Elo.
    pub(super) fn parse(rows: &[Value], memory: &BenchMemory) -> Result<Reading, String> {
        let mut out: Vec<SourceRow> = Vec::new();
        for row in rows.iter().filter(|row| row.is_object()) {
            let name = Coerce::stripped(row.get("model_name"));
            let Some(rating) = Values::number(row.get("rating")).filter(|_| !name.is_empty()) else {
                continue;
            };
            let slug = memory.page_slug(&name);
            let date = Coerce::stripped(row.get("leaderboard_publish_date"));
            let values = Map::from_iter([(Self::KEY.to_string(), Values::of(rating, "webdev", &date, None, ""))]);
            match out.iter_mut().find(|said| said.slug == slug) {
                Some(said) if Self::elo(said).is_none_or(|kept| rating > kept) => said.values = values,
                Some(_) => {}
                None => out.push(SourceRow { name, slug, values }),
            }
        }
        if out.is_empty() {
            return Err("no arena rows".to_string());
        }
        let mut rows = out;
        rows.sort_by(|left, right| Self::elo(right).partial_cmp(&Self::elo(left)).unwrap_or(Ordering::Equal));
        let dates = rows.iter().flat_map(|row| row.values.values()).map(|value| Coerce::text(value.get("snapshot")));
        // absent-ok: values with no date leave the reading with none, and the page says so.
        let snapshot = dates.max().unwrap_or_default();
        Ok(Reading { rows, snapshot })
    }

    fn elo(row: &SourceRow) -> Option<f64> {
        row.values.get(Self::KEY).and_then(|said| said.get("value")).and_then(Coerce::float)
    }
}
