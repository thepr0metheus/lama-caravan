//! Idempotent transfer of old runner presets and the maker table, preserving the original records.

use super::launch_sets::MakerSets;
use super::{
    aliases::{LegacyFields, ready::ReadyAliasesTable},
    runner::RunnerRegistry,
};
use crate::app::App;
use crate::store::base::{Document, Store};
use plumbing::Log;
use rules::AppError;
use serde_json::json;

/// A startup migration with a clock supplied by its caller.
pub struct LaunchSetsMigration;

impl LaunchSetsMigration {
    /// The migration as a start runs it: the file is saved where the document changed, and a refusal is said and does not stop the start.
    pub fn at_start(app: &App) {
        match app.admin.change(|doc| Self::apply(doc, &app.runners, &app.stamp())) {
            Ok(true) => {
                if let Err(error) = app.admin.save() {
                    Log::line(&format!("launch sets not saved: {error}"));
                }
            }
            Ok(false) => {}
            Err(error) => Log::line(&format!("launch sets migration skipped: {}", error.message)),
        }
    }

    /// Returns whether the document changed. Edited maker sets are never overwritten.
    pub fn apply(doc: &mut Document, registry: &RunnerRegistry, now: &str) -> Result<bool, AppError> {
        let before = doc.clone();
        let mut changed = doc.clone();
        super::param_entries::ParamEntries::section(&mut changed, "launchSets")?;
        Self::legacy(&mut changed, registry, now)?;
        Self::makers(&mut changed, registry, now)?;
        *doc = changed;
        Ok(*doc != before)
    }

    fn legacy(doc: &mut Document, registry: &RunnerRegistry, now: &str) -> Result<(), AppError> {
        if doc.contains_key("runnerPresetsRetired") {
            return Ok(());
        }
        let Some(legacy) = doc.get("runnerPresets").cloned() else { return Ok(()) };
        let table = ReadyAliasesTable::get()?;
        let mut unread = 0;
        for (runner, sets) in legacy.as_object().into_iter().flatten() {
            for (name, fields) in sets.as_object().into_iter().flatten() {
                let Some(values) = LegacyFields::preset(registry.get(runner).row(), fields, &table) else {
                    unread += 1;
                    continue;
                };
                let mut n = 1;
                while doc.get("launchSets").and_then(|s| s.get(format!("s-legacy-{n}"))).is_some() {
                    n += 1;
                }
                let id = format!("s-legacy-{n}");
                Store::section(doc, "launchSets", &[])
                    .insert(id.clone(), json!({"id": id, "name": name, "source": "owner", "values": values, "changed": now}));
            }
            if !sets.is_object() {
                unread += 1;
            }
        }
        if !legacy.is_object() {
            unread += 1;
        }
        doc.insert("runnerPresetsRetired".into(), json!({"at": now, "presets": legacy, "unread": unread}));
        doc.shift_remove("runnerPresets");
        Ok(())
    }

    /// The maker's set of each folder its flags give values for (`MakerSets`): made where none is, put back to the maker's word where
    /// the owner did not edit it and the word changed. A folder whose flags give no value on the ID is left as it is: an empty set is
    /// no set, and the answer of the sets names what no alias takes (`makerSkipped`).
    fn makers(doc: &mut Document, registry: &RunnerRegistry, now: &str) -> Result<(), AppError> {
        let makers = MakerSets::of(doc, registry)?;
        for (model, values) in makers.values() {
            let rows = Store::section(doc, "launchSets", &[]);
            let previous = rows
                .iter()
                .find(|(_, set)| {
                    super::param_entries::ParamEntries::at(set, "source") == "maker"
                        && super::param_entries::ParamEntries::at(set, "model") == model.as_str()
                })
                .map(|(id, set)| (id.clone(), set.clone()));
            if previous.as_ref().is_some_and(|(_, set)| {
                super::param_entries::ParamEntries::at(set, "edited") != false
                    || super::param_entries::ParamEntries::at(set, "seed") == values
            }) {
                continue;
            }
            let id = previous.map_or_else(
                || {
                    let mut number = 1;
                    while rows.contains_key(&format!("s-maker-{number}")) {
                        number += 1;
                    }
                    format!("s-maker-{number}")
                },
                |(id, _)| id,
            );
            rows.insert(id.clone(), json!({"id": id, "name": model, "model": model, "source": "maker", "values": values, "seed": values, "edited": false, "editedAt": null, "changed": now}));
        }
        Ok(())
    }
}
