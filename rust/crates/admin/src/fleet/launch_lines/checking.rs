//! The check of lines (`report`, `GET /api/aliases/lines`): for each build, its line of before, the line of its values, and every
//! difference, and a count by engine. It writes nothing. A part of its own, as the move is (`moving`): the move's decision on each build
//! and the check of every build change for their own reasons.

use super::{LaunchLines, SavedBuild};
use crate::config::args::ModelHeaders;
use crate::config::builder::{AppHeaders, CellCommand};
use crate::config::text::ConfigText;
use crate::domain::aliases::{
    AliasFlags, AliasRecord, Aliases, BuildLines, BuildValues, CaravanValues, Discrepancy, LineCheck, LineComparison, OldLaunch,
    Translation,
};
use crate::domain::engine_adds::EngineAdds;
use crate::fleet::build_line::{BuildLine, LineAliases};
use crate::models::locator::Locations;
use crate::models::model_list::ModelList;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// What the check of a build's lines read of the document (`LaunchLines::lines_read`): the build, and the alias records.
pub(crate) struct LinesRead {
    build: SavedBuild,
    records: Vec<AliasRecord>,
}

/// What one build's check says, as the count by engine adds it up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// The same line from its values.
    Same,
    /// Its fields cannot all be said as values, or a command did not render.
    Refused,
    /// The line from its values differs.
    Differs,
    /// There is no line of before to compare with: the build itself is refused, or its engine ID is gone.
    NoLine,
}

impl Verdict {
    fn word(self) -> &'static str {
        match self {
            Self::Same => "same",
            Self::Refused => "refused",
            Self::Differs => "differs",
            Self::NoLine => "noLine",
        }
    }

    fn of(check: &LineCheck, same: bool) -> Self {
        match (same, check.translation.accepted() && check.now.is_ok()) {
            (true, _) => Self::Same,
            (false, true) => Self::Differs,
            (false, false) => Self::Refused,
        }
    }
}

impl LaunchLines<'_> {
    /// Every build of the caravan checked, and the count by engine (`GET /api/aliases/lines`). A build on values of an engine in `moved`
    /// is checked by its values; a build of such an engine on its fields by what its move would do now; a build of any other engine by
    /// its fields translated, on the transitional service part (`BuildLines`). The count of differences is of the builds whose fields
    /// say their values: a build they cannot say stays on its fields and keeps its line, and its row names what would differ. Nothing
    /// is written.
    pub fn report(&self) -> Result<Value, AppError> {
        self.report_on(None)
    }

    /// The check of lines of build `only` alone, or of every build where none is named (`GET /api/aliases/lines?cell=`): the build form
    /// of a build of a moved engine still on its fields reads in its row what its move would make of them now — the values, and the
    /// reasons it stays (#651 step 5, the coordinator's variant 1: the list is the move module's, the page reads no table of it). A build
    /// named that the caravan does not keep is a 404.
    pub fn report_on(&self, only: Option<&str>) -> Result<Value, AppError> {
        let ((mut builds, records), linked) = self.app.admin.read(|doc| {
            // A malformed set cannot establish a refusal for any particular engine.
            let linked = EngineAdds::linked(doc, &self.app.runners).ok();
            self.saved_in(doc).map(|saved| (saved, linked))
        })?;
        if let Some(cell) = only {
            builds.retain(|build| build.cell == cell);
            if builds.is_empty() {
                return Err(AppError::with_status(format!("no build {cell}"), 404));
            }
        }
        let aliases = LineAliases::of(records);
        let locations = ModelList::locations(self.app, false);
        let mut rows = Vec::with_capacity(builds.len());
        let mut engines: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
        let mut on_moved = 0;
        for build in &builds {
            let rejection = linked
                .as_ref()
                .filter(|_| build.engine_resolved)
                .and_then(|packages| packages.assembly_refusal(&self.app.runners, &build.engine));
            let (mut said, verdict, differences) = if rejection.is_some() {
                (Self::saved_row(build, &BuildValues::stored(&build.slot)), Verdict::NoLine, 0)
            } else if self.app.runners.get(&build.engine).starts_from_commands() {
                on_moved += 1;
                self.one_moved(build, &aliases, &locations)
            } else {
                self.one(build, &aliases.records, &locations)
            };
            for key in ["reasons", "keptRefused", "refused"] {
                if let Some(raw) = said.get_mut(key) {
                    *raw = json!(BuildValues::diagnoses(raw));
                }
            }
            for key in ["nowError", "error"] {
                if let Some(raw) = said.get_mut(key)
                    && let Some(text) = raw.as_str()
                {
                    *raw = json!(BuildValues::diagnosis(text));
                }
            }
            // Only the package reader's safe category bypasses the alias diagnosis.
            if let Some(reason) = rejection {
                Coerce::put(&mut said, "error", json!(reason));
            }
            Coerce::put(&mut said, "verdict", json!(verdict.word()));
            rows.push(said);
            let count = engines.entry(build.engine.clone()).or_default();
            let differences = if verdict == Verdict::Refused { 0 } else { differences };
            for (key, add) in [("builds", 1), (verdict.word(), 1), ("discrepancies", differences)] {
                let was = count.get(key).and_then(Value::as_u64).unwrap_or(0); // absent-ok: a count not yet started is 0
                count.insert(key.to_string(), json!(was + add));
            }
        }
        Ok(json!({"builds": rows, "engines": engines, "moved": on_moved}))
    }

    /// One build of an engine not moved: its row of the report, its verdict, and its number of differences.
    fn one(&self, build: &SavedBuild, aliases: &[AliasRecord], locations: &Locations) -> (Value, Verdict, u64) {
        let mut row =
            json!({"cell": build.cell, "engine": build.engine, "engineId": build.engine_id.as_ref().ok(), "basis": "fields"});
        match self.answer(build, aliases, locations) {
            Ok((check, old)) => {
                let verdict = Verdict::of(&check, check.same());
                let differences = check.discrepancies.len() as u64;
                if let (Value::Object(row), Value::Object(said)) = (&mut row, check.json(&old)) {
                    row.extend(said);
                }
                (row, verdict, differences)
            }
            Err(why) => {
                Coerce::put(&mut row, "error", json!(why));
                (row, Verdict::NoLine, 0)
            }
        }
    }

    /// A package error prevents comparison, but cannot change the basis stored on the build.
    fn saved_row(build: &SavedBuild, values: &Result<Option<BuildValues>, AppError>) -> Value {
        let mut row = json!({"cell": build.cell, "engine": build.engine, "engineId": build.engine_id.as_ref().ok()});
        let basis = match values {
            Ok(Some(_)) => "values",
            Ok(None) => "fields",
            Err(_) => "unread",
        };
        Coerce::put(&mut row, "basis", json!(basis));
        if let Some(kept) = build.slot.get(Self::REFUSED_KEY) {
            Coerce::put(&mut row, "keptRefused", kept.clone());
        }
        row
    }

    /// One build of a moved engine: on values, its line of before by the line of fields on the fields it keeps against the line of its
    /// values; on its fields, what its move would do now — the reasons it would stay there today (`reasons`, `MoveCheck::reasons`: none
    /// where it would move), beside the ones kept from its move or its save.
    fn one_moved(&self, build: &SavedBuild, aliases: &LineAliases, locations: &Locations) -> (Value, Verdict, u64) {
        let values = BuildValues::stored(&build.slot);
        let mut row = Self::saved_row(build, &values);
        let answered = match values.as_ref().ok().and_then(Option::as_ref) {
            Some(values) => self.values_check(build, values, aliases, locations).map(|(check, old)| {
                let same = check.same();
                (check, old, same, Vec::new(), None)
            }),
            None => self.move_check(build, aliases, locations).map(|check| {
                let same = check.same();
                let back: Vec<Value> = check.back.iter().map(Discrepancy::json).collect();
                let reasons = check.reasons();
                (check.check, check.old, same, back, Some(reasons))
            }),
        };
        match answered {
            Ok((check, old, same, back, reasons)) => {
                let verdict = Verdict::of(&check, same);
                let differences = (check.discrepancies.len() + back.len()) as u64;
                if let (Value::Object(row), Value::Object(said)) = (&mut row, check.json(&old)) {
                    row.extend(said);
                }
                Coerce::put(&mut row, "same", json!(same));
                if !back.is_empty() {
                    Coerce::put(&mut row, "wayBack", json!(back));
                }
                if let Some(reasons) = reasons {
                    Coerce::put(&mut row, "reasons", json!(reasons));
                }
                (row, verdict, differences)
            }
            Err(why) => {
                Coerce::put(&mut row, "error", json!(why));
                (row, Verdict::NoLine, 0)
            }
        }
    }

    /// What the check of build `slot`'s lines (`values_against_fields`) reads of `doc`: the build with its engine and engine ID, and the
    /// alias records its line is laid from. Read in its caller's read of the document, with what the caller holds the check to (the review's
    /// I2 on 03f2ef762: `HeldValues::read`).
    pub(crate) fn lines_read(&self, doc: &Document, cell: &str, slot: &Value) -> Result<LinesRead, AppError> {
        let registry = &self.app.runners;
        let port = self.app.paths.cell_ports.base.to_string();
        let (records, _) = Aliases::rows(doc, registry)?;
        Ok(LinesRead { build: Self::build(doc, registry, cell, slot, &port), records })
    }

    /// Why the values build `slot` keeps say another line than its fields, one sentence each, of what the check read of the document
    /// (`lines_read`): the check of a build on values (`values_check`), the line of fields on the fields it keeps against the line of its
    /// values; none where they say the same line, and for a build that keeps no values. What a save that sends no values and changes the
    /// build's line reads before it lets them go (`BuildSave::decide`, the review's I1 on !1149). A line that cannot be said is a reason too:
    /// values are let go only where both lines are said, and alike.
    pub(crate) fn values_against_fields(&self, slot: &Value, read: LinesRead) -> Result<Vec<String>, AppError> {
        let Some(kept) = slot.get(BuildValues::KEY) else {
            return Ok(Vec::new());
        };
        let values = BuildValues::read(Some(kept))?;
        let locations = ModelList::locations(self.app, false);
        Ok(match self.values_check(&read.build, &values, &LineAliases::of(read.records), &locations) {
            Ok((check, _)) => check.reasons(),
            Err(why) => vec![why],
        })
    }

    /// A build on values: its line of before, the line of fields on the fields it keeps, against the line of its values.
    fn values_check(
        &self,
        build: &SavedBuild,
        values: &BuildValues,
        aliases: &LineAliases,
        locations: &Locations,
    ) -> Result<(LineCheck, OldLaunch), String> {
        let engine_id = build.engine_id.as_deref().map_err(Clone::clone)?;
        let runner = self.app.runners.get(&build.engine);
        let old = self.old(&build.config, locations)?;
        let flags = AliasFlags::of(&aliases.records, engine_id);
        let now =
            BuildLine::of(self.app).local(&build.config, values, engine_id, aliases, Some(locations)).map_err(|e| e.message);
        let discrepancies = match &now {
            Ok(now) => LineComparison::new(&flags).with_defaults(runner.launcher_defaults()).of(&old, now, &old.env),
            Err(_) => Vec::new(),
        };
        let translation = Translation { values: values.clone(), refused: Vec::new() };
        Ok((LineCheck { translation, now, discrepancies }, old))
    }

    /// The check of one build of an engine not moved: its line of before as the start script says it on this controller, and its line
    /// from its fields translated, on the transitional service part. None, with the reason, where there is no line of before or no
    /// engine ID to read commands on.
    fn answer(
        &self,
        build: &SavedBuild,
        aliases: &[AliasRecord],
        locations: &Locations,
    ) -> Result<(LineCheck, OldLaunch), String> {
        let engine_id = build.engine_id.as_deref().map_err(Clone::clone)?;
        let old = self.old(&build.config, locations)?;
        let runner = self.app.runners.get(&build.engine);
        let merged = ConfigText::merged(&build.config);
        let found = CellCommand::of(self.app).model_paths(&merged, Some(locations));
        let llama = runner.row().llama_config;
        let window = llama
            .then(|| {
                AppHeaders::of(self.app)
                    .model_header(&merged, &found.path("MODEL_FILE"))
                    .get("contextLength")
                    .and_then(Value::as_i64)
            })
            .flatten();
        let caravan = CaravanValues::of(&merged, runner.zero_window(&merged, window), found.over_network());
        let check = BuildLines::new(aliases, engine_id, runner).check(&merged, None, &old, &caravan);
        Ok((check, old))
    }
}
