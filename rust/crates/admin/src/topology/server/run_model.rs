//! A card can show a run of a model other than the one configured for the next start (#772).
use super::*;
use crate::models::model_tables::ModelTables;

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;

/// The name of the running model and the fallback for its header, when the saved model cannot stand for it.
pub(super) struct RunModel {
    pub name: String,
    pub place: String,
}

impl RunModel {
    /// A path through the machine's cache ends in the same relative path as the library's own.
    fn from_path(app: &App, reading: &ServerReading<'_>, row: &LiveRow<'_>, path: &str, saved: &str) -> Option<Self> {
        let runner = app.runners.for_config(&row.config).row();
        let table = ModelTables::of(runner, &row.config);
        let configured = table.as_ref().map_or(saved, |pick| pick.folder()).trim_end_matches('/');
        let relative =
            Path::new(configured).strip_prefix(reading.models_dir).or_else(|_| Path::new(configured).strip_prefix("~"));
        if !configured.is_empty() && Path::new(path).ends_with(relative.unwrap_or_else(|_| Path::new(configured))) {
            return None;
        }
        let tables = ModelTables::new(&app.runners);
        let relative = path.trim_matches('/');
        for place in std::iter::successors(Some(relative), |part| part.split_once('/').map(|(_, tail)| tail)) {
            if place.is_empty() || place.starts_with('/') || place.split('/').any(|p| p == "..") {
                continue;
            }
            if let Some(found) = tables.at(place) {
                return Some(Self { name: found.word().to_owned(), place: place.to_owned() });
            }
            if reading.locations.holds(place, reading.models_dir) {
                return Some(Self { name: ModelCheckpoints::display_name(place), place: place.to_owned() });
            }
        }
        Some(Self { name: ModelCheckpoints::display_name(path), place: path.to_owned() })
    }

    /// Health may add a repository or a tag. A tag specified on both sides must agree.
    fn same_word(left: &str, right: &str) -> bool {
        fn parts(s: &str) -> (&str, &str) {
            let last = s.rsplit('/').next().unwrap_or(s);
            last.split_once(':').unwrap_or((last, ""))
        }
        let ((a, x), (b, y)) = (parts(left), parts(right));
        a.eq_ignore_ascii_case(b) && (x.eq_ignore_ascii_case(y) || x.is_empty() || y.is_empty())
    }

    pub(super) fn changed(
        app: &App,
        reading: &ServerReading<'_>,
        row: &LiveRow<'_>,
        saved: &str,
        health: &live::LiveHealth,
        path: &str,
    ) -> Option<Self> {
        let slot = row.slot.filter(|_| row.running)?;
        if !path.is_empty() {
            return Self::from_path(app, reading, row, path, saved);
        }
        let started = RunEngine::kept(slot);
        let runner =
            started.as_ref().map_or_else(|| app.runners.for_config(&row.config), |run| app.runners.get(&run.engine)).row();
        if !runner.engine_cell && runner.model_table.is_none() && runner.model_choices.is_empty() {
            return None;
        }
        let word = health.body.as_ref()?.get("meta")?.get("model")?.as_str()?.trim();
        let model =
            if runner.model_table.is_some() { word.strip_prefix(&format!("{}-", runner.id)).unwrap_or(word) } else { word };
        if model.is_empty() || Self::same_word(model, saved) {
            return None;
        }
        Some(Self { name: ModelCheckpoints::display_name(model), place: model.to_owned() })
    }
}
