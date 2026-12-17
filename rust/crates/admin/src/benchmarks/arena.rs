//! LMArena: the human-preference Elo, read from the leaderboard dataset the arena publishes on
//! Hugging Face (`lmarena-ai/leaderboard-dataset`, split `latest`). Two of its boards are carried,
//! each a benchmark of its own: the text arena (config `text`) and the web-development arena
//! (config `webdev`, issue #336 — the one board on the page that measures the front end). Only a
//! board's `overall` category is carried: a category's Elo is a different measurement. So is
//! another board's Elo: the two are never compared and never merged into one number — a model on
//! both boards carries both values. The dataset's publish date is each value's snapshot.

use super::quality::BenchMemory;
use super::sources::{PageFetch, Reading, SourceRow, Values};
use crate::app::App;
use rules::Coerce;
use serde_json::{Map, Value};
use std::cmp::Ordering;
use wire::Percent;

/// One board of the dataset: the config that holds it, and the benchmark key its rating stands under.
pub struct Board {
    /// The dataset's config; also the version word its values carry.
    pub config: &'static str,
    /// The catalogue's key for its rating.
    pub key: &'static str,
}

/// The reader.
pub struct Arena<'app> {
    app: &'app App,
}

impl<'app> Arena<'app> {
    const PAGE: i64 = 100;
    const MAX_ROWS: i64 = 600;
    /// The boards carried, in the order the rows rank by: the text arena first, as before #336.
    pub const BOARDS: [Board; 2] = [Board { config: "text", key: "arena_elo" }, Board { config: "webdev", key: "arena_webdev" }];

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Read every board's overall leaderboard. A board that does not answer fails the whole read,
    /// naming the board: the source then says so and keeps its last good reading, rather than a
    /// reading that lost one board without a word.
    pub fn read(&self) -> Result<Reading, String> {
        let fetch = PageFetch::of(self.app);
        let mut boards: Vec<(&Board, Vec<Value>)> = Vec::new();
        for board in &Self::BOARDS {
            let rows = Self::board_rows(&fetch, board).map_err(|why| format!("{} board: {why}", board.config))?;
            boards.push((board, rows));
        }
        Self::parse(&boards, &self.app.bench)
    }

    /// One board's overall rows, page by page.
    fn board_rows(fetch: &PageFetch<'_>, board: &Board) -> Result<Vec<Value>, String> {
        let mut rows: Vec<Value> = Vec::new();
        let mut offset = 0i64;
        loop {
            let url = format!(
                "https://datasets-server.huggingface.co/filter?dataset=lmarena-ai%2Fleaderboard-dataset&config={}&split=latest&where={}&offset={offset}&limit={}",
                board.config,
                Percent::encode_path("\"category\"='overall'"),
                Self::PAGE
            );
            let data = fetch.json(&url)?;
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

    /// The boards' rows as the page carries them: one row a model (the page's slug, which drops the
    /// effort tail), and on it one value for each board the model stands on — the board's best
    /// variant of it, the rating an Elo, NOT scaled. A board with no usable row is no leaderboard:
    /// the reading fails and names it.
    pub fn parse(boards: &[(&Board, Vec<Value>)], memory: &BenchMemory) -> Result<Reading, String> {
        let mut out: Vec<SourceRow> = Vec::new();
        let mut snapshot = String::new();
        for (board, rows) in boards {
            let mut found = 0usize;
            for row in rows.iter().filter(|row| row.is_object()) {
                let name = Coerce::stripped(row.get("model_name"));
                let Some(rating) = Values::number(row.get("rating")) else {
                    continue;
                };
                if name.is_empty() {
                    continue;
                }
                found += 1;
                let date = Coerce::stripped(row.get("leaderboard_publish_date"));
                if date > snapshot {
                    snapshot.clone_from(&date);
                }
                let slug = memory.page_slug(&name);
                let value = Values::of(rating, board.config, &date, None, "");
                match out.iter_mut().find(|said| said.slug == slug) {
                    Some(said) => {
                        if Self::elo(&said.values, board.key).is_none_or(|kept| rating > kept) {
                            said.values.insert(board.key.to_string(), value);
                        }
                    }
                    None => {
                        let mut values = Map::new();
                        values.insert(board.key.to_string(), value);
                        out.push(SourceRow { slug, name, values });
                    }
                }
            }
            if found == 0 {
                return Err(format!("no arena rows on the {} board", board.config));
            }
        }
        out.sort_by(|left, right| Self::rank(right).partial_cmp(&Self::rank(left)).unwrap_or(Ordering::Equal));
        Ok(Reading { rows: out, snapshot })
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
