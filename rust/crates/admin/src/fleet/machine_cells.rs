//! The cells the controller keeps for a machine, as the machine's scout is told them.

use crate::app::App;
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use crate::domain::runner::{Runner, RunnerRegistry};
use crate::fleet::on_demand::OnDemandGroups;
use crate::fleet::server_cells::KeptCells;
use crate::fleet::start::ScoutStart;
use crate::paths::HostIds;
use rules::Coerce;
use serde_json::{Map, Value, json};

/// What a cell the controller keeps has to serve.
pub struct SlotModel;

impl SlotModel {
    fn config_of(slot: &Value) -> BuildFields {
        slot.get("config").map_or_else(BuildFields::new, BuildFields::of_value)
    }

    /// The model it names.
    pub fn path(app: &App, slot: &Value) -> String {
        Self::named(&app.runners, slot)
    }

    /// The model it names, by the runners alone (`of`). What a reader with no controller reads by — the document's move at its opening
    /// (`ModelFitsMove`, #720) — and the board alike.
    pub fn named(runners: &RunnerRegistry, slot: &Value) -> String {
        let config = Self::config_of(slot);
        Self::of(runners.for_config(&config), &config, slot)
    }

    /// The model of the build of `slot`, whose settings `config` are of `runner`: the word of the field `runner` keeps it in, as the build's form
    /// shows it and a start runs it. An empty field names none, whatever the record says beside it (#772): the board showed the record's word on
    /// a build its form showed with no model, and a start refused. The record's word is the model of a runner with no such field, a command
    /// somebody typed.
    pub fn of(runner: &dyn Runner, config: &BuildFields, slot: &Value) -> String {
        match runner.row().model_field {
            Some(_) => runner.model_ref(config),
            None => Coerce::stripped(slot.get("model")),
        }
    }

    /// The launch line of a command cell; empty when it renders none.
    pub fn command(app: &App, slot: &Value) -> String {
        let config = Self::config_of(slot);
        let runner = app.runners.for_config(&config);
        if !runner.row().command_path || runner.starts_from_commands() {
            return String::new();
        }
        runner.own_command(&config).map_or_else(|_| String::new(), |line| Coerce::strip(&line).to_string())
    }

    /// Whether it has anything to serve.
    pub fn configured(app: &App, slot: &Value) -> bool {
        if !Self::path(app, slot).is_empty() {
            return true;
        }
        let config = Self::config_of(slot);
        let runner = app.runners.for_config(&config);
        if runner.starts_from_commands() {
            return runner.row().command_path && runner.preflight_start(&config, "").is_ok();
        }
        !Self::command(app, slot).is_empty()
    }
}

/// A slot of the topology, with the id of its cell.
type SlotById<'slots> = (&'slots String, &'slots Value);

/// The configured cells of one machine, and the ones whose record waits (`KeptCells::waits`), in the shape its scout reads.
pub struct MachineCells;

impl MachineCells {
    const NAME_FIELDS: [&'static str; 6] = ["MODEL_NAME", "ALIAS", "RUNNER", "WHISPER_MODEL", "MOONSHINE_MODEL", "MODEL_FILE"];

    /// The cells of `host_id` among `slots`, by id: what each serves, and no port — the scout leases one at a start —, and whether a
    /// start of it is refused now (`startRefused`, issue #355): the words a start of it would hear (`CellOps::start_body`) — of the
    /// on-demand groups, else of a start on no version of its package (#424) —, null where it would be let through. The scout keeps them
    /// as this controller's last word, and goes by it while this controller does not answer: it starts nothing of before in their place.
    /// A record that waits — its scout's request this controller could not take (`KeptCells::REFUSED`) — is said as that request says
    /// it, its start refused by the reason it waits with (the review's finding 2 on !1149): no boot and no watchdog of its machine starts
    /// it while this controller is silent, until the record is taken.
    pub fn of(app: &App, slots: &Map<String, Value>, host_id: &str) -> Vec<Value> {
        let host = HostIds::canonical(host_id);
        if host.is_empty() {
            return Vec::new();
        }
        let (waiting, kept): (Vec<SlotById<'_>>, Vec<SlotById<'_>>) = slots
            .iter()
            .filter(|(_, slot)| slot.is_object())
            .filter(|(_, slot)| HostIds::canonical(&Coerce::text(slot.get("hostId"))) == host)
            .partition(|(_, slot)| KeptCells::waits(slot));
        let mine: Vec<SlotById<'_>> = kept.into_iter().filter(|(_, slot)| SlotModel::configured(app, slot)).collect();
        let refused = OnDemandGroups::of(app).refused_starts(&mine);
        let start = ScoutStart::of(app);
        let mut cells = Vec::new();
        for (id, slot) in mine {
            let refusal =
                refused.get(id).cloned().or_else(|| start.check_kept_start(&host, slot).err().map(|error| error.message));
            cells.push((id.clone(), Self::cell(id, &SlotModel::config_of(slot), SlotModel::path(app, slot), refusal)));
        }
        for (id, slot) in waiting {
            let request = KeptCells::request(slot);
            let config = request.and_then(|request| request.get("config")).map_or_else(BuildFields::new, BuildFields::of_value);
            let model = Coerce::text(request.and_then(|request| request.get("modelPath")));
            cells.push((id.clone(), Self::cell(id, &config, model, KeptCells::refusal(slot).map(|error| error.message))));
        }
        cells.sort_by(|a, b| a.0.cmp(&b.0));
        cells.into_iter().map(|row| row.1).collect()
    }

    /// Cell `id` as its scout reads it: the fields of `config` its model's name is made of, its runner, the model at `model_path`, and
    /// the words a start of it is refused in, if one is.
    fn cell(id: &str, config: &BuildFields, model_path: String, refusal: Option<String>) -> Value {
        let mut named = Map::new();
        for key in Self::NAME_FIELDS {
            if !Coerce::stripped(config.get_named(key)).is_empty() {
                named.insert(key.to_string(), json!(Coerce::str_of(config.get_named(key))));
            }
        }
        named.insert(Field::RUNNER.name().to_string(), json!(RunnerRegistry::runner_id(config)));
        json!({"id": id, "modelPath": model_path, "config": named, "startRefused": refusal})
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{TestApp, TestFolder};

    #[test]
    fn a_reservation_and_an_unready_build_are_not_working_pathless_cells() {
        let folder = TestFolder::new("configured-pathless");
        let app = TestApp::over(&folder.path, &[]);
        app.admin.read(|_| {
            assert!(!SlotModel::configured(&app, &json!({"hostId":"box"})));
            assert!(!SlotModel::configured(&app, &json!({"config":{"RUNNER":"vllm"}})));
            assert!(SlotModel::configured(&app, &json!({"config":{"RUNNER":"custom","COMMAND":"echo synthetic"}})));
            assert!(SlotModel::configured(&app, &json!({"config":{"MODEL_FILE":"m.gguf"},"valuesRefused":["message"]})));
        });
    }

    /// Issue #772: a build whose settings name no model serves none, whatever its record still says: its form shows no model and its start is
    /// refused, so its machine is told of no such cell. What a typed command serves its record alone names.
    #[test]
    fn a_machine_is_not_told_of_a_model_the_settings_of_a_build_do_not_name() {
        let folder = TestFolder::new("told-no-model");
        let app = TestApp::over(&folder.path, &[]);
        let slot = |config: Value| json!({"hostId": "box", "model": "maker/first.gguf", "config": config});
        let slots = Coerce::fields(&json!({
            "c00000001": slot(json!({"RUNNER": "vllm", "VLLM_MODEL": ""})),
            "c00000002": slot(json!({"RUNNER": "llama-server"})),
            "c00000003": slot(json!({"RUNNER": "llama-server", "MODEL_FILE": "maker/second.gguf"})),
            "c00000004": slot(json!({"RUNNER": "custom", "COMMAND": "echo synthetic"})),
        }));
        let told: Vec<(Value, Value)> =
            MachineCells::of(&app, &slots, "box").iter().map(|cell| (cell["id"].clone(), cell["modelPath"].clone())).collect();
        let named = |id: &str, model: &str| (json!(id), json!(model));
        assert_eq!(told, [named("c00000003", "maker/second.gguf"), named("c00000004", "maker/first.gguf")]);
    }
}
