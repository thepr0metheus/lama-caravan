//! A runner's row as the browser reads it.

use super::line_texts::LineTexts;
use super::{PageSpec, RunnerRow, StartSpec};
use crate::config::args::{OwnSwitches, ProjectorSwitch};
use crate::config::shell::ShellSplit;
use crate::domain::aliases::BuildRoles;
use crate::domain::build_fields::{BuildFields, Field};
use crate::models::model_tables::ModelTables;
use rules::Coerce;
use serde_json::{Map, Value, json};

/// The registry row as the frontend has always received it.
pub(super) struct RowJson;

impl RowJson {
    /// A row as a model's engine mark reads it (issue #23): the id, the icon, the dictionary key for the name and the
    /// word of the engine's own description where it has one. The marks travel with these rows, so every page draws the same set the same
    /// way without a registry of its own — and tells what a folder of the library does by them (#363): the safetensors architectures
    /// the package claims (`stArchs`) and, from the registry, the jobs it says (`jobs`).
    pub(super) fn mark(row: &RunnerRow) -> Value {
        let mut out = json!({"id": row.id, "icon": row.icon, "labelKey": row.label_key, "stArchs": row.st_archs});
        row.say_note_key(&mut out);
        out
    }

    pub(super) fn of(row: &RunnerRow, plan: Value, keeps_ram: bool, ram_plan: Value) -> Value {
        let mut out = Map::new();
        out.insert("id".to_string(), json!(row.id));
        out.insert("sharedPicker".to_string(), json!(row.shared_picker));
        out.insert("modelField".to_string(), json!(row.model_field));
        out.insert("icon".to_string(), json!(row.icon));
        out.insert("labelKey".to_string(), json!(row.label_key));
        out.insert("benefitsKey".to_string(), json!(row.benefits_key));
        out.insert("formats".to_string(), json!(row.formats));
        out.insert("artifacts".to_string(), json!(row.artifacts));
        out.insert("health".to_string(), json!(row.health));
        out.insert("api".to_string(), json!(row.api));
        out.insert("minCompute".to_string(), Value::Null);
        out.insert("tokenContext".to_string(), json!(row.token_context));
        out.insert("commandPath".to_string(), json!(row.command_path));
        out.insert("llamaConfig".to_string(), json!(row.llama_config));
        out.insert("editorTab".to_string(), json!(row.editor_tab));
        out.insert("engineCell".to_string(), json!(row.engine_cell));
        out.insert("ggufArchs".to_string(), json!(row.gguf_archs));
        out.insert("stArchs".to_string(), json!(row.st_archs));
        // The fields a build on fields keeps each role in (#650 step 3): the page reads a role by them, the window among them.
        out.insert("roleFields".to_string(), Value::Object(row.role_fields()));
        out.insert("vramPlan".to_string(), plan);
        out.insert("keepsRam".to_string(), json!(keeps_ram));
        // Said only when there is something to say (issue #144): a row with no rule of its RAM reads as before.
        if !ram_plan.is_null() {
            out.insert("ramPlan".to_string(), ram_plan);
        }
        Self::add_said_ones(row, &mut out);
        let mut said = Value::Object(out);
        row.say_note_key(&mut said);
        said
    }

    /// The shape of a GGUF architecture a runner's engine is built for (`Runner::gguf_shape`, #546), as `ggufShape` beside its claims:
    /// the form offers a file of a claimed architecture and another shape to llama.cpp alone. Said only by a runner that says one.
    pub(super) fn say_shape(shape: &[(&str, i64)], row: &mut Value) {
        if shape.is_empty() {
            return;
        }
        if let Value::Object(out) = row {
            let facts: Map<String, Value> = shape.iter().map(|(key, said)| ((*key).to_string(), json!(said))).collect();
            out.insert("ggufShape".to_string(), Value::Object(facts));
        }
    }

    /// The optional switches a build that says nothing of them has on with this engine alone, as `optionalOn`: the page has a table of its
    /// own for the ones that are on with every engine. The projector's, by the reading its line is made with (`ProjectorSwitch`), so that
    /// the form's box says what the start does (#758). Said only by a runner that has one.
    pub(super) fn say_switches(own: &OwnSwitches, row: &mut Value) {
        if ProjectorSwitch::of(&BuildFields::default(), own).on_card() {
            Coerce::put(row, "optionalOn", json!([Field::OFFLOAD_MMPROJ.name()]));
        }
    }

    /// Said only when there is something to say: a row without them reads as before.
    fn add_said_ones(row: &RunnerRow, out: &mut Map<String, Value>) {
        if !row.minus_key.is_empty() {
            out.insert("minusKey".to_string(), json!(row.minus_key));
        }
        if !row.needs_key.is_empty() {
            out.insert("needsKey".to_string(), json!(row.needs_key));
        }
        for (said, key) in [
            (row.gpu_only, "gpuOnly"),
            (row.cpu_only, "cpuOnly"),
            (row.one_card, "oneCard"),
            (row.auto_device, "autoDevice"),
            (row.work_folder, "workFolder"),
        ] {
            if said {
                out.insert(key.to_string(), json!(true));
            }
        }
        if !row.own_companions.is_empty() {
            out.insert("ownCompanions".to_string(), json!(row.own_companions));
        }
        // The fields whose files the engine reads (issue #504): the machine page lists an assembly's parts by them, so a file a config
        // keeps in a field this engine never reads (an MMPROJ_FILE left in a Basalt cell) is no part of it. Said as the package says it.
        if !row.model_files.is_empty() {
            out.insert("modelFiles".to_string(), json!(row.model_files));
        }
        if !row.format_requirements.is_empty() {
            let gates: Map<String, Value> =
                row.format_requirements.iter().map(|(quant, compute)| ((*quant).to_string(), json!(compute))).collect();
            out.insert("formatRequirements".to_string(), Value::Object(gates));
        }
        if !row.talk.modes.is_empty() {
            out.insert("talk".to_string(), row.talk.as_json());
        }
        if !row.live.path.is_empty() {
            out.insert("live".to_string(), json!({"protocol": row.live.protocol}));
        }
        if !row.page.field.is_empty() {
            out.insert("page".to_string(), json!({"field": row.page.field, "pattern": PageSpec::PATTERN}));
        }
        if let Some(launcher) = &row.launcher {
            Self::launcher(out, launcher.launcher, json!(launcher.args), launcher.folder_rule);
        }
        // Its package's table of models (#437): the words its field takes, each with its folder of the library — said once, here (#438).
        if let Some(table) = ModelTables::picker(row) {
            out.insert("table".to_string(), table);
        }
        // What its package's start line says to the form (#398): the config fields it names, and whether it takes the operator's words
        // (`{extra}`). The form edits a build on its fields: where the package says the line of such a build (`[start.fields_line]`, #651
        // step 3), it is that line's. A line that does not read says why: the program's defect, never a line of no fields.
        if let Some(start) = &row.start {
            let texts = LineTexts::read_on_fields(start).transpose().unwrap_or_else(|| LineTexts::read(start));
            let said = texts.map_or_else(|why| json!({"unreadable": why}), |texts| texts.json());
            out.insert("start".to_string(), said);
            Self::start_launcher(out, start);
        }
    }

    /// The launcher keys the browser reads until F1 (#399). Project the named, single-head launcher lines from their start — the line of
    /// a build on its fields where the package says one (#651 step 3), the line the form's fields feed; groups can depend on settings and
    /// do not have a flat list of legacy arguments.
    fn start_launcher(out: &mut Map<String, Value>, start: &StartSpec) {
        let (command, args) = start.fields_line.map_or((start.command, start.args), |line| (line.command, line.args));
        if start.display_name.is_none() || !args.is_empty() {
            return;
        }
        let Ok(words) = ShellSplit::split(command) else { return };
        if let [shell, path, port, args @ ..] = words.as_slice()
            && shell == "bash"
            && port == "{port}"
            && let Some(script) = path.strip_prefix("$HOME/")
        {
            Self::launcher(out, script, json!(args), start.folder_rule.word());
        }
    }

    fn launcher(out: &mut Map<String, Value>, script: &str, args: Value, folder_rule: &str) {
        out.insert("launcher".to_string(), json!(script));
        out.insert("launcherArgs".to_string(), args);
        out.insert("folderRule".to_string(), json!(folder_rule));
    }
}

impl RunnerRow {
    /// The fields a build of this engine keeps each role in (#650 step 3: `BuildRoles::fields_by_role`, and the fields of its memory),
    /// as a page reads them (`roleFields`): the registry's row says them, and so does an engine ID's own line of an engine the registry has
    /// no row of (`OwnLine::form`, #721), by which a plan of the machine's map places a build on the line (the review of !1202, finding 1).
    pub fn role_fields(&self) -> Map<String, Value> {
        let mut fields = BuildRoles::fields_by_role(self);
        for (role, field) in self.memory_fields.bindings() {
            fields.insert(role.id().into(), json!([field]));
        }
        fields
    }

    /// Puts the word of the engine's own description (issue #143) on a row the pages read — the registry's, a mark's, an engine catalog's —
    /// when it has one: no description, no key. The page says it where the owner's note stands until he writes one (engine-note.js).
    pub fn say_note_key(&self, out: &mut Value) {
        if !self.note_key.is_empty() {
            Coerce::put(out, "noteKey", json!(self.note_key));
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::super::{RunnerDefaults, RunnerRegistry};
    use serde_json::json;

    /// Issue #504: the browser's row names the fields whose files the engine reads, the package's own list — llama.cpp reads its
    /// projector and its draft beside the model, Basalt its model alone, so a Basalt cell's MMPROJ_FILE is named by no row of it.
    #[test]
    fn the_row_names_the_files_its_engine_reads_and_no_other() {
        let registry =
            RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".to_string(), home: "/home/u".to_string() }).unwrap();
        let row = |id: &str| registry.get(id).as_json();
        assert_eq!(row("llama-server")["modelFiles"], json!(["MODEL_FILE", "MMPROJ_FILE", "SPEC_DRAFT_MODEL_FILE"]));
        assert_eq!(row("basalt")["modelFiles"], json!(["MODEL_FILE"]));
        let basalt = row("basalt")["modelFiles"].as_array().cloned().unwrap();
        assert!(!basalt.contains(&json!("MMPROJ_FILE")), "negative: Basalt does not read a projector, whatever its config keeps");
        assert_eq!(
            row("strata-ds")["modelFiles"],
            json!(["MODEL_FILE", "STRATA_ENGRAM_FILE", "STRATA_META_FILE", "SPEC_DRAFT_MODEL_FILE", "MMPROJ_FILE"])
        );
        assert!(row("custom").get("modelFiles").is_none(), "a runner that names no files says no list, not an empty one");
    }

    /// Issue #438: a runner of a package's table of models names the folders of its table once, under `table`. Until then the rows of
    /// whisper's and NLLB's tables stood again under a key of each (`whisperCatalog`, `translateCatalog`), with a `cache` nothing reads.
    #[test]
    fn a_runner_names_the_folders_of_its_table_once_under_table() {
        let registry =
            RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".to_string(), home: "/home/u".to_string() }).unwrap();
        for id in ["whisper", "translate", "moonshine", "voice-clone"] {
            let mut row = registry.get(id).as_json();
            let table = row.as_object_mut().unwrap().remove("table").unwrap();
            let folders: Vec<String> =
                table["rows"].as_array().unwrap().iter().map(|model| model["path"].as_str().unwrap().to_string()).collect();
            assert!(!folders.is_empty(), "{id}: its table names its folders");
            let elsewhere: Vec<&String> = folders.iter().filter(|folder| row.to_string().contains(folder.as_str())).collect();
            assert!(elsewhere.is_empty(), "{id}: no other key of its row names {elsewhere:?}");
        }
    }
}
