//! The move of the saved builds of the moved engines onto their values, at the start of a release (#651 steps 1–4): a build on its
//! fields, its fields moved (`LlamaFields::moved` for the llama.cpp family, its runner's reading of them for an engine whose cell starts by
//! a command line, `Runner::fields_as_read`, `Runner::kept_on_fields` and `Runner::unsaid_on_values`), goes onto its values only where
//! the line of its values says its line of before with no difference and its moved fields say it too by the line of fields — the line a
//! release of before starts it by. A draft's word its line of before left out is no value: its field stays as written (the owner's word
//! of 2026-12-13). Every other build stays on its fields with the reasons named. A copy of the document is kept beside it before the
//! first write.

use super::{LaunchLines, SavedBuild};
use crate::app::App;
use crate::config::args::{LlamaFields, ModelHeaders, MovedFields, TrainedWindow};
use crate::config::builder::{AppHeaders, CellCommand};
use crate::config::text::ConfigText;
use crate::domain::aliases::{
    AliasFlags, BuildValues, Discrepancy, FieldsToValues, LaunchWords, LineCheck, LineComparison, LineSource, LineUnit, OldLaunch,
};
use crate::domain::assembly::AssemblyFields;
use crate::domain::build_fields::{BuildFields, Field};
use crate::fleet::build_line::{BuildLine, LineAliases};
use crate::fleet::server_cells::RunMeasure;
use crate::models::locator::Locations;
use crate::models::model_list::ModelList;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// What the move does to one build on its fields: its fields moved, its values and their line against its line of before, and the line
/// of fields on its moved fields against its line of before (the way back: a release of before starts it by its moved fields).
pub struct MoveCheck {
    pub(super) moved: MovedFields,
    pub(super) check: LineCheck,
    pub(super) back: Vec<Discrepancy>,
    /// Its line of before.
    pub(super) old: OldLaunch,
}

impl MoveCheck {
    /// Whether the build moves: its fields say values its engine ID takes, both lines say its line of before.
    pub fn same(&self) -> bool {
        self.check.same() && self.back.is_empty()
    }

    /// Why it stays on its fields, one sentence each; empty where it moves.
    pub fn reasons(&self) -> Vec<String> {
        let mut out = self.check.reasons();
        out.extend(
            self.back.iter().map(|difference| format!("the line of fields on the moved fields: {}", difference.sentence())),
        );
        out
    }

    /// The number of differences of both lines with the line of before.
    pub fn differences(&self) -> usize {
        self.check.discrepancies.len() + self.back.len()
    }

    /// Whether every field said its value, its engine ID takes the values, and their line rendered: a build that differs, not one
    /// refused.
    pub fn translated(&self) -> bool {
        self.check.translation.accepted() && self.check.now.is_ok()
    }

    /// The fields the move writes.
    pub fn fields(&self) -> &BuildFields {
        &self.moved.config
    }

    /// The values the move writes.
    pub fn values(&self) -> &BuildValues {
        &self.check.translation.values
    }

    /// The fields its values leave out, kept among `fields` as written (`MovedFields::unsaid`).
    pub fn unsaid(&self) -> &[String] {
        &self.moved.unsaid
    }
}

/// What the move decided for one build: onto its values, with its fields moved, or on its fields, with why.
enum Moved {
    Values { config: BuildFields, values: BuildValues },
    Fields(Vec<String>),
}

impl<'app> LaunchLines<'app> {
    /// What the copy of the document before the move is called after the file's own name.
    const COPY_SUFFIX: &'static str = "bak-before-values";

    /// The move of the saved builds of the engines moved onto their values, at each start (#651 steps 1–5): each build of such an engine
    /// that keeps no values goes onto them where its move says the same line (`move_check`), and stays on its fields with today's reasons
    /// named otherwise — a build kept on its fields at a start before, or by a save, is decided again, with the aliases and the code of
    /// today (the coordinator's mail 2 on step 1, point 7: a reason kept from before would name what may be no more). `None` where no
    /// build changes: none waits, or each that stays holds today's reasons already; else the builds moved and the builds whose reasons
    /// were written. A copy of the document is kept beside it first (`<file>.bak-before-values-<stamp>`): no copy, no move.
    pub fn move_saved(app: &'app App) -> Result<Option<Value>, AppError> {
        let this = Self::of(app);
        let (builds, records) = this.saved()?;
        let waiting: Vec<&SavedBuild> =
            builds.iter().filter(|build| build.on_fields() && app.runners.get(&build.engine).starts_from_commands()).collect();
        if waiting.is_empty() {
            return Ok(None);
        }
        let aliases = LineAliases::of(records);
        let locations = ModelList::locations(app, false);
        let decided: Vec<(String, Option<Value>, Moved)> =
            waiting.iter().filter_map(|build| this.decided_again(build, &aliases, &locations)).collect();
        if decided.is_empty() {
            return Ok(None);
        }
        let assembly = AssemblyFields::read(&app.runners)?;
        this.keep_copy()?;
        app.admin.saving(|doc| {
            let mut slots = doc.get_mut("topology").and_then(|t| t.get_mut("serverSlots")).and_then(Value::as_object_mut);
            for (cell, kept, decided) in &decided {
                // A build saved since its check was read is the save's to decide: it keeps values, or reasons other than the ones read.
                let Some(slot) = slots.as_deref_mut().and_then(|slots| slots.get_mut(cell)).filter(|slot| {
                    slot.is_object() && slot.get(BuildValues::KEY).is_none() && slot.get(Self::REFUSED_KEY) == kept.as_ref()
                }) else {
                    continue;
                };
                match decided {
                    Moved::Values { config, values } => {
                        let before = slot.clone();
                        Coerce::put(slot, "config", Value::Object(config.clone().into_map()));
                        Self::keep(slot, &Ok(values.clone()));
                        RunMeasure::carried(&assembly, slot, &before);
                    }
                    Moved::Fields(reasons) => Self::keep(slot, &Err(reasons.clone())),
                }
            }
        });
        if let Err(error) = app.admin.save() {
            return Err(AppError::with_status(format!("the builds moved onto their values were not saved: {error}"), 500));
        }
        let (mut went, mut stayed) = (Vec::new(), Vec::new());
        for (cell, _, decided) in decided {
            match decided {
                Moved::Values { .. } => went.push(json!(cell)),
                Moved::Fields(reasons) => stayed.push(json!({"cell": cell, "reasons": reasons})),
            }
        }
        Ok(Some(json!({"moved": went, "stayed": stayed})))
    }

    /// What the move decides for build `build` today — onto its values, or on its fields with today's reasons —, with the reasons it
    /// keeps as read; none where it stays for the reasons it keeps, which are today's already: nothing to write.
    fn decided_again(
        &self,
        build: &SavedBuild,
        aliases: &LineAliases,
        locations: &Locations,
    ) -> Option<(String, Option<Value>, Moved)> {
        let decided = match self.move_check(build, aliases, locations) {
            Ok(check) if check.same() => {
                Moved::Values { config: Self::stored(build, check.moved.config), values: check.check.translation.values }
            }
            Ok(check) => Moved::Fields(check.reasons()),
            Err(why) => Moved::Fields(vec![why]),
        };
        let kept = build.reasons().cloned();
        let same = matches!(&decided, Moved::Fields(reasons) if kept.as_ref() == Some(&json!(reasons)));
        (!same).then(|| (build.cell.clone(), kept, decided))
    }

    /// The fields the move keeps of build `build`: its moved fields without the port its check stood in (a saved build keeps none).
    fn stored(build: &SavedBuild, mut moved: BuildFields) -> BuildFields {
        if build.slot.get("config").and_then(|config| Field::PORT.in_value(config)).is_none() {
            moved.take(Field::PORT);
        }
        moved
    }

    /// The document as it was, kept beside it under a name of its own before the move writes (`ClientIdsGiven` keeps its copy so): the
    /// way back is the release before and this copy (#651 «Откат»).
    fn keep_copy(&self) -> Result<(), AppError> {
        let path = self.app.admin.store().path();
        // No file is no copy, and no copy is no move (the review of #651 step 1, point 4): the builds that wait were read from a document
        // that is kept nowhere else, so the move would write over the only state there is.
        if !path.is_file() {
            return Err(AppError::with_status(
                format!("the copy before the move was not kept: {} is no file", path.display()),
                500,
            ));
        }
        let name = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let copy = path.with_file_name(format!("{name}.{}-{}", Self::COPY_SUFFIX, self.app.stamp()));
        // A copy of this second holds the document before a move already: a second move within it keeps that one.
        if copy.is_file() {
            return Ok(());
        }
        std::fs::copy(path, &copy)
            .map(drop)
            .map_err(|error| AppError::with_status(format!("the copy before the move was not kept: {error}"), 500))
    }

    /// What the move does to build `build` on its fields (`MoveCheck`).
    pub(super) fn move_check(
        &self,
        build: &SavedBuild,
        aliases: &LineAliases,
        locations: &Locations,
    ) -> Result<MoveCheck, String> {
        let engine_id = build.engine_id.as_deref().map_err(Clone::clone)?;
        self.move_of(&build.config, engine_id, aliases, locations)
    }

    /// What the move does to build `config` on its fields on engine ID `engine_id`, its files where `locations` find them: its fields
    /// moved (`LlamaFields::moved`, with what its model's header says, for the llama.cpp family; as its runner's line of fields reads them
    /// for any other, `Runner::fields_as_read`), said as values, and both lines against its line of before.
    pub fn move_of(
        &self,
        config: &BuildFields,
        engine_id: &str,
        aliases: &LineAliases,
        locations: &Locations,
    ) -> Result<MoveCheck, String> {
        let runner = self.app.runners.for_config(config);
        let old = self.old(config, locations)?;
        let merged = ConfigText::merged(config);
        let llama = runner.row().llama_config;
        let moved = if llama {
            let found = CellCommand::of(self.app).model_paths(&merged, Some(locations));
            let header = AppHeaders::of(self.app).model_header(&merged, &found.path("MODEL_FILE"));
            LlamaFields::of(config).moved(&runner.own_switches(), TrainedWindow::of(&header).as_ref())
        } else {
            MovedFields {
                config: runner.fields_as_read(config),
                appended: Vec::new(),
                kept: runner.kept_on_fields(config),
                unsaid: runner.unsaid_on_values(config),
            }
        };
        let back = self.old(&moved.config, locations)?;
        let flags = AliasFlags::of(&aliases.records, engine_id);
        // A draft's word the line of before left out is no value: the build moves without it, and its field stays as written
        // (`MovedFields::unsaid`, the owner's word of 2026-12-13).
        let source = FieldsToValues::new(&aliases.records, engine_id, runner.row());
        let mut translation = if self.app.runners.catalog_facts(runner.row().id).is_none() && runner.row().start.is_some() {
            source.linked_translation(&moved.said(), runner)
        } else {
            source.translate(&moved.said())
        };
        // Any other word the move kept that the line of before left out: as a value it would change the line, so the build stays on its
        // fields, refused by it, and its fields stay as they are (`MovedFields::kept`).
        translation.refused.extend(moved.kept.iter().cloned());
        if translation.accepted()
            && let Err(error) = translation.values.check(&aliases.records, engine_id)
        {
            translation.refused.push(error.message);
        }
        let now = BuildLine::of(self.app)
            .local(&moved.config, &translation.values, engine_id, aliases, Some(locations))
            .map_err(|error| error.message);
        let discrepancies = match &now {
            Ok(now) => LineComparison::new(&flags).with_defaults(runner.launcher_defaults()).of(
                &old,
                &now.with_own_appended(&moved.appended),
                &back.env,
            ),
            Err(_) => Vec::new(),
        };
        // The way back word for word: a release of before starts the build by this line, the same program as the line of before. Word
        // for word, the own words are words of both lines like any other: neither line holds them apart.
        let back_words = LaunchWords::of(vec![LineUnit::of(LineSource::Service, back.args.clone())]);
        let back = LineComparison::new(&flags).of(&old.clone().with_own(None), &back_words, &back.env);
        Ok(MoveCheck { moved, check: LineCheck { translation, now, discrepancies }, back, old })
    }

    /// What the start's log says of a move (`Startup::migrations`): the builds moved, and the builds that stayed with their reasons.
    pub fn said(done: &Value) -> String {
        let joined = |names: Option<&Value>| {
            let listed: Vec<String> =
                names.and_then(Value::as_array).into_iter().flatten().map(|name| Coerce::str_of(Some(name))).collect();
            if listed.is_empty() { "none".to_string() } else { listed.join(", ") }
        };
        let stayed: Vec<String> = done
            .get("stayed")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|row| {
                format!(
                    "{} ({})",
                    Coerce::text(row.get("cell")),
                    row.get("reasons").map_or_else(String::new, |raw| BuildValues::diagnoses(raw).join(" "))
                )
            })
            .collect();
        format!(
            "builds: onto their values, the line of before kept — {}; on their fields, start refused until alias values are saved — {}",
            joined(done.get("moved")),
            if stayed.is_empty() { "none".to_string() } else { stayed.join("; ") }
        )
    }
}
