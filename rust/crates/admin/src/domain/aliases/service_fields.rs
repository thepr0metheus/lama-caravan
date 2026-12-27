//! The fields a build on values keeps beside its values (#651 step 5, P5): what the caravan reads of such a build that no alias says.
//! The form of such a build shows them with its values, and no other field: a field outside them changes nothing of its start (the test
//! of P5 in `fleet/launch_lines.rs`), and a form that showed one would draw a word nothing reads as a setting of the build.

use super::{CaravanValues, OwnWords};
use crate::domain::engine_ids::{EngineIdRow, OwnLine};
use crate::domain::runner::{CardsBy, Runner, RunnerRow};
use rules::NAMED_HIGH_FIELD;

/// The fields of the builds on values of one engine ID (`serviceFields` of its row of `GET /api/aliases`).
pub struct ServiceFields;

impl ServiceFields {
    /// What the caravan reads of every build beside the service part of its line, each by its reader: the runner it starts by and the
    /// kind of its cell (`RunnerRegistry::for_config`); its name at the entry and on the board, its model name else its alias (vLLM's
    /// `served_name`, Strata's `name_words`, a package's `{name}`, llama.cpp's `--alias`, the board's `MachineCells`); the variables its
    /// start exports, the folder a command starts in and the folder of the models it exports (`LaunchScript`); the path a command's
    /// health is asked at (`Runner::health_path`); the ceiling of its memory (`NAMED_HIGH_FIELD`).
    const CARAVAN: [&'static str; 9] =
        ["RUNNER", "CELL_KIND", "MODEL_NAME", "ALIAS", "ENV", "WORKDIR", "LLAMA_MODELS_DIR", "HEALTH_PATH", NAMED_HIGH_FIELD];

    /// The fields of the builds on values of engine ID `row`, of `runner`: by its own line where it has one, else by its runner. None where such builds
    /// start from their fields.
    pub fn on(row: Option<&EngineIdRow>, runner: &dyn Runner) -> Option<Vec<&'static str>> {
        row.and_then(|row| OwnLine::of(row, runner)).map_or_else(|| Self::of(runner), |line| Self::of_line(&line))
    }

    /// The fields of the builds on values of `runner`, each once: its model's field and files (`RunnerRow::model_field`, `model_files`),
    /// the field its cards are named in, the fields of its service part (`Runner::service_fields`), the fields the caravan computes its
    /// own values by (`CaravanValues::FIELDS`), its own words where its line takes them, and the caravan's. None for a runner whose
    /// builds start from their fields: its form shows its fields.
    pub fn of(runner: &dyn Runner) -> Option<Vec<&'static str>> {
        if !runner.starts_from_commands() {
            return None;
        }
        let own = runner.takes_extra_args().then_some(OwnWords::FIELD);
        Some(Self::kept(runner.row(), runner.service_fields(), own))
    }

    /// The fields of the builds on values of an engine ID's own line (`OwnLine::keeps_values`, #721), each once: what the line's start
    /// reads of them (`AdapterAssets::build_start`) — the model's field and files and the cards' field of the runner the line starts
    /// with, the fields the caravan computes the values of `{commands}` by, the build's own words where the line takes `{extra}`, and
    /// the caravan's. No runner's service part: the line stands in its place. None for a line whose builds start from their fields.
    pub fn of_line(line: &OwnLine) -> Option<Vec<&'static str>> {
        if !line.keeps_values() {
            return None;
        }
        let own = line.takes_own_words().then_some(OwnWords::FIELD);
        Some(Self::kept(line.runner().row(), Vec::new(), own))
    }

    /// Of the fields of the builds on values of engine ID `row`, of `runner`, those a start reads beside the words of its service part
    /// (`Runner::service_fields`): its files and its cards, what the caravan computes a word by, its own words, and the caravan's.
    pub(crate) fn beside(row: &EngineIdRow, runner: &dyn Runner) -> Vec<&'static str> {
        let own = OwnLine::of(row, runner).map_or_else(|| runner.takes_extra_args(), |line| line.takes_own_words());
        Self::kept(runner.row(), Vec::new(), own.then_some(OwnWords::FIELD))
    }

    fn kept(row: &RunnerRow, service: Vec<&'static str>, own: Option<&'static str>) -> Vec<&'static str> {
        let cards = row.cards_by.and_then(CardsBy::named_in).map(|cards| cards.field());
        let every = row
            .model_field
            .into_iter()
            .chain(row.model_files.iter().copied())
            .chain(cards)
            .chain(service)
            .chain(CaravanValues::FIELDS)
            .chain(own)
            .chain(Self::CARAVAN);
        let mut fields: Vec<&'static str> = Vec::new();
        for field in every {
            if !fields.contains(&field) {
                fields.push(field);
            }
        }
        fields
    }
}
