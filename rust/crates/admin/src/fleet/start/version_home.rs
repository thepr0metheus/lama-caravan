//! Which version of an engine's package a start runs on, and the folder it names (#229, #306, #322, #398, #424): the half of a start that
//! reads the machine's installs and the choices kept for it, apart from start.rs, which builds the request.

use super::ScoutStart;
use crate::domain::engine_adds::EngineAdds;
use crate::domain::engine_choices::{EnginePins, EngineUse};
use crate::domain::engine_ids::EngineIds;
use crate::domain::host::HostRecord;
use crate::domain::runner::Runner;
use crate::fleet::adapter_assets::AdapterAssets;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

impl ScoutStart<'_> {
    /// Whether a start of `runner` on the machine of `body` (`hostId`) runs on a version of its engine's package: refused in words where
    /// it would not (`line_home`, #424). What a command's preview for a machine says, and what every start of a cell hears before anything
    /// else of it is made (`cell_on_a_version`).
    pub(crate) fn preview_version(&self, body: &Value, runner: &dyn Runner) -> Result<(), AppError> {
        self.line_home(body, &self.host_record(body), runner).map(drop)
    }

    /// The same for a start of the cell `slot` (its settings) on the machine `host_id`, its runner found among the packages added by link
    /// as the controller's data holds them now (#322): the check a start of a cell meets first (`CellOps::start_body`), and its machine
    /// keeps as the controller's last word (`MachineCells`, `startRefused`), so that no path starts the engine on what the machine ran
    /// before the package.
    pub fn check_kept_start(&self, host_id: &str, slot: &Value) -> Result<(), AppError> {
        let (config, launch_row) = self.app.admin.read(|doc| {
            let linked = EngineAdds::linked(doc, &self.app.runners)?;
            let (engine, _, row) = EngineIds::slot_target(doc, &self.app.runners, slot)?;
            // A failed payload alone would let the scout reuse its previous request.
            if let Some(reason) = linked.assembly_refusal(&self.app.runners, &engine) {
                return Err(AppError::with_status(reason, 409));
            }
            let launch_row = row.filter(|r| r.launch.is_some());
            Ok::<_, AppError>((EngineIds::slot_config(doc, &self.app.runners, slot), launch_row))
        })?;
        if let Some(row) = launch_row {
            let adapter_assets = AdapterAssets::payload_assets(&row)?;
            let body = json!({"hostId": host_id, "engineId": slot.get("engineId")});
            if adapter_assets.is_some() {
                self.needs_scout(&body, Self::ADAPTER_ASSETS, "cannot sync engine id adapter files")?;
            }
            AdapterAssets::of(self.app).engine_home(&row, &self.host_record(&body), host_id)?;
            return Ok(());
        }
        self.preview_version(
            &json!({"hostId": host_id, "engineId": slot.get("engineId")}),
            self.app.runners.for_config(&config),
        )?;
        if self.app.runners.for_config(&config).starts_from_commands() {
            crate::domain::aliases::BuildValues::for_start(slot)?;
        }
        Ok(())
    }

    /// The folder of the version a start of `engine` on the machine of `body` (its record `host`) runs on (`EngineUse`), resolved through
    /// `EngineIds`. Refused in words where the engine ID has no engine or no whole version is installed on the machine.
    pub(super) fn version_folder(&self, body: &Value, host: &Value, engine: &str) -> Result<Option<String>, AppError> {
        let chosen = self.app.admin.read(|doc| EngineIds::start_exact_version(doc, &self.app.runners, body, host, engine))?;
        let pins = self.app.admin.read(|doc| EnginePins::of(doc, &self.app.runners))?;
        if !pins.packaged(engine) {
            return Ok(None);
        }
        let pin = pins.pin(engine);
        let found = EngineUse::of(host.get("installedEngines"), engine, pin, chosen.as_deref());
        if let Some(refused) = found.refusal(engine, &self.machine_of(body)) {
            return Err(refused);
        }
        Ok(found.folder().map(str::to_string))
    }

    /// The folder of the version a command line of `runner` runs on (`version_folder`), and the line's own promise beside it: a line that
    /// runs from that folder (`{home}` of its package's line, #398) never leaves with none — it would start from no folder at all.
    pub(super) fn line_home(&self, body: &Value, host: &Value, runner: &dyn Runner) -> Result<Option<String>, AppError> {
        let folder = self.version_folder(body, host, runner.row().id)?;
        Self::home_of_line(runner, folder, || self.machine_of(body))
    }

    /// The machine of `body` as the board calls it, for a refusal's words.
    pub(super) fn machine_of(&self, body: &Value) -> String {
        self.app.admin.read(|doc| HostRecord::shown_name(doc, &Coerce::text(body.get("hostId"))))
    }

    /// `folder`, the folder of the version in use, for a line of `runner`: refused where it is none and the line runs from it, in words
    /// that name the machine (`machine`) and where a version is installed. Every package's start with no version in use meets the refusal
    /// of `version_folder` first since #424; this one holds whatever else would hand such a line no folder.
    fn home_of_line(
        runner: &dyn Runner,
        folder: Option<String>,
        machine: impl FnOnce() -> String,
    ) -> Result<Option<String>, AppError> {
        if folder.is_some() || !runner.reads_home() {
            return Ok(folder);
        }
        let (engine, machine) = (runner.row().id, machine());
        let words = format!(
            "the start line of {engine} runs from the folder of its version ({{home}}): none is installed whole on {machine} — install one on /engines"
        );
        Err(AppError::with_status(words, 409).said("engineStartNoHome", [("engine", engine.to_string()), ("machine", machine)]))
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::domain::runner::{PackageShelf, RunnerDefaults, RunnerRegistry};

    /// Issue #398: a package's line that runs from the folder of its version (`{home}`) with no version in use on the machine is refused
    /// in words that name the engine, the machine and /engines — never sent to start from no folder at all; a line that does not run from
    /// it starts as before, and a version in use is the folder.
    #[test]
    fn a_line_that_runs_from_its_version_s_folder_with_none_in_use_is_refused_in_words() {
        let package =
            |id: &str, command: &str| format!("format = 1\n\n[engine]\nid = \"{id}\"\n\n[start]\ncommand = \"{command}\"\n");
        let (home, plain) = (package("sample", "{home}/bin/serve --port {port}"), package("plain", "serve --port {port}"));
        let mut texts: Vec<(&str, &str)> = PackageShelf::BUILT_IN.to_vec();
        texts.extend([("sample", home.as_str()), ("plain", plain.as_str())]);
        let defaults = RunnerDefaults { models_dir: "/m".into(), home: "/home/u".into() };
        let registry = RunnerRegistry::with(&defaults, PackageShelf::of(&texts).unwrap()).unwrap();
        let machine = || "box".to_string();
        let refused = ScoutStart::home_of_line(registry.get("sample"), None, machine).unwrap_err();
        assert_eq!(refused.status, 409);
        for word in ["sample", "{home}", "box", "/engines"] {
            assert!(refused.message.contains(word), "{word}: {}", refused.message);
        }
        let said = refused.answer();
        assert_eq!(
            (&said["key"], &said["params"]),
            (&json!("engineStartNoHome"), &json!({"engine": "sample", "machine": "box"}))
        );
        let folder = Some("/home/u/engines/sample/v1".to_string());
        assert_eq!(
            ScoutStart::home_of_line(registry.get("sample"), folder.clone(), machine).unwrap(),
            folder,
            "a version in use"
        );
        assert_eq!(
            ScoutStart::home_of_line(registry.get("plain"), None, machine).unwrap(),
            None,
            "negative: a line that does not run from the folder is given none here: whether it may start is version_folder's word"
        );
        assert_eq!(
            ScoutStart::home_of_line(registry.get("moonshine"), None, machine).unwrap(),
            None,
            "negative: a runner of the program"
        );
    }
}
