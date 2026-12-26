//! LMArena: the human-preference Elo, read from the leaderboard dataset the arena publishes on
//! Hugging Face (`lmarena-ai/leaderboard-dataset`, split `latest`). Two of its boards are carried,
//! each a benchmark of its own: the text arena (config `text`) and the web-development arena
//! (config `webdev`, issue #336 — the one board on the page that measures the front end). Only a
//! board's `overall` category is carried: a category's Elo is a different measurement. So is
//! another board's Elo: the two are never compared and never merged into one number — a model on
//! both boards carries both values. The dataset's publish date is each value's snapshot.
//!
//! The boards are read apart (#776). One that did not come is named in the source's error, and the
//! numbers of the other are shown all the same, beside the last good ones of the board that is missing.

use super::quality::BenchMemory;
use super::sources::{PageFetch, Reading, Shortfall, SourceRow, Values};
use crate::app::App;
use rules::Coerce;
use serde_json::{Map, Value};
use std::cmp::Ordering;
use std::time::Duration;
use wire::Percent;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// One board of the dataset: the config that holds it, and the benchmark key its rating stands under.
pub struct Board {
    /// The dataset's config; also the version word its values carry.
    pub config: &'static str,
    /// The catalogue's key for its rating.
    pub key: &'static str,
}

/// What came of one board: its rows as the dataset writes them, or why they did not come.
pub type BoardRead<'board> = (&'board Board, Result<Vec<Value>, String>);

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
    /// The boards carried, in the order the rows rank by: the text arena first, as before #336.
    pub const BOARDS: [Board; 2] = [Board { config: "text", key: "arena_elo" }, Board { config: "webdev", key: "arena_webdev" }];

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app, patience: Self::PATIENCE }
    }

    /// Read every board's overall leaderboard, each by itself.
    pub fn read(&self) -> Result<Reading, Shortfall> {
        let came = Self::BOARDS.iter().map(|board| (board, self.board_rows(board))).collect();
        let kept = self.app.bench_page.held().states.get(Self::ID).and_then(|state| state.reading.clone());
        Self::parse(came, kept.as_ref(), &self.app.bench)
    }

    /// One board's overall rows, page by page: all of them or none, since a board cut short would rank its models wrongly.
    fn board_rows(&self, board: &Board) -> Result<Vec<Value>, String> {
        let fetch = PageFetch::of(self.app);
        let mut rows: Vec<Value> = Vec::new();
        let mut offset = 0i64;
        loop {
            let url = format!(
                "https://datasets-server.huggingface.co/filter?dataset=lmarena-ai%2Fleaderboard-dataset&config={}&split=latest&where={}&offset={offset}&limit={}",
                board.config,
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

    /// The reading the boards make: one row a model (the page's slug, which drops the effort tail), and on it one value for each board the
    /// model stands on. A board that did not come leaves the place to its values in `kept`, the last good reading, and the shortfall
    /// names it: no reading loses a board without a word. With no board at all there is no reading.
    pub fn parse(came: Vec<BoardRead<'_>>, kept: Option<&Reading>, memory: &BenchMemory) -> Result<Reading, Shortfall> {
        let mut rows: Vec<SourceRow> = Vec::new();
        let mut missing: Vec<String> = Vec::new();
        let boards = came.len();
        for (board, said) in came {
            let standing = match said.and_then(|rows| Self::standing(board, &rows, memory)) {
                Ok(standing) => standing,
                Err(why) => {
                    missing.push(format!("{} board: {why}", board.config));
                    Self::kept(board, kept)
                }
            };
            for row in standing {
                match rows.iter_mut().find(|said| said.slug == row.slug) {
                    Some(said) => said.values.extend(row.values),
                    None => rows.push(row),
                }
            }
        }
        if missing.is_empty() {
            return Ok(Self::ranked(rows));
        }
        let words = missing.join("; ");
        Err(Shortfall { words, rest: (missing.len() < boards).then(|| Self::ranked(rows)) })
    }

    /// One board's models, each with its best variant's rating, an Elo and NOT scaled. A board with no usable row is no leaderboard.
    fn standing(board: &Board, rows: &[Value], memory: &BenchMemory) -> Result<Vec<SourceRow>, String> {
        let mut out: Vec<SourceRow> = Vec::new();
        for row in rows.iter().filter(|row| row.is_object()) {
            let name = Coerce::stripped(row.get("model_name"));
            let Some(rating) = Values::number(row.get("rating")).filter(|_| !name.is_empty()) else {
                continue;
            };
            let slug = memory.page_slug(&name);
            let date = Coerce::stripped(row.get("leaderboard_publish_date"));
            let values = Map::from_iter([(board.key.to_string(), Values::of(rating, board.config, &date, None, ""))]);
            match out.iter_mut().find(|said| said.slug == slug) {
                Some(said) if Self::elo(&said.values, board.key).is_none_or(|kept| rating > kept) => said.values = values,
                Some(_) => {}
                None => out.push(SourceRow { name, slug, values }),
            }
        }
        if out.is_empty() { Err("no arena rows".to_string()) } else { Ok(out) }
    }

    /// What the last good reading says of one board.
    fn kept(board: &Board, reading: Option<&Reading>) -> Vec<SourceRow> {
        let rows = reading.map_or(&[][..], |reading| reading.rows.as_slice()).iter();
        let of_board = rows.filter_map(|row| Some((row, row.values.get(board.key)?.clone())));
        let alone = |(row, value): (&SourceRow, Value)| SourceRow {
            name: row.name.clone(),
            slug: row.slug.clone(),
            values: Map::from_iter([(board.key.to_string(), value)]),
        };
        of_board.map(alone).collect()
    }

    /// The rows best first, dated by the newest of their values.
    fn ranked(mut rows: Vec<SourceRow>) -> Reading {
        rows.sort_by(|left, right| Self::rank(right).partial_cmp(&Self::rank(left)).unwrap_or(Ordering::Equal));
        let dates = rows.iter().flat_map(|row| row.values.values()).map(|value| Coerce::text(value.get("snapshot")));
        // absent-ok: values with no date leave the reading with none, and the page says so.
        let snapshot = dates.max().unwrap_or_default();
        Reading { rows, snapshot }
    }

    /// A row's Elo on one board; `None` when the model is not on it.
    fn elo(values: &Map<String, Value>, key: &str) -> Option<f64> {
        values.get(key).and_then(|said| said.get("value")).and_then(Coerce::float)
    }

    /// How a row ranks: by the boards in order, a model missing from a board after every model on it.
    fn rank(row: &SourceRow) -> Vec<Option<f64>> {
        Self::BOARDS.iter().map(|board| Self::elo(&row.values, board.key)).collect()
    }
}
