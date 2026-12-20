//! What an assembly took the last time it got ready (issue #301), as the scout of its machine measured it (`rules::RunReady`): the seconds
//! from the launch of its process to its first healthy answer, and the memory of each card and of the machine its processes held then.
//! Kept with the assembly, in its slot (`lastRun`), not with a group: an assembly is measured whether a group holds it or not, and one
//! that leaves a group keeps what it took. An on-demand group plans by it — whether an assembly fits the room, how long a change makes a
//! request wait (#302, #304) —, and so the core knows no engine: the figures are a run's, never a formula's.
//!
//! A run's measurement is kept with a print of what that run weighed by (`AssemblyFields::weighed`, and its machine): settings changed
//! since, or a move to another machine, make it the measurement of the assembly as it was — `stale` —, never the figure of the one that
//! stands now. A report that says a run's measurement again leaves the one kept as it is, print and all: a run of the settings before a
//! change does not make itself the measurement of the settings after it. Ugly as it is said: a run that got ready AFTER its settings
//! were changed under it is kept with the print of the new ones — the window is a load's seconds, and the next start measures again.

pub(super) mod peak;

use super::*;
use crate::domain::assembly::AssemblyFields;
use crate::domain::build_fields::BuildFields;
use rules::RunReady;

/// The slots' record of their last measured run.
pub struct RunMeasure;

impl RunMeasure {
    /// The slot's field.
    const FIELD: &'static str = "lastRun";
    /// The print's field in it.
    const PRINT: &'static str = "of";
    /// How long a print is: the first hex digits of a SHA-256 of what the run weighed by.
    const PRINT_DIGITS: usize = 16;

    /// The settings a slot keeps, its values with its fields (`AssemblyFields::of_slot`, #651 step 5); none of a slot only reserved.
    fn config(slot: &Value) -> BuildFields {
        AssemblyFields::of_slot(slot)
    }

    /// What a report's node says of its run's readiness, as the record keeps it; none for a node that says none, or one that does not
    /// read: a measurement half read is none.
    pub fn clean(raw: Option<&Value>) -> Option<Value> {
        raw.and_then(RunReady::read).map(|ready| ready.json())
    }

    /// Whether a run of the assembly of `slot` was measured ready, its settings those of now or not: its model is one the caravan saw
    /// work (#313).
    pub fn got_ready(slot: &Value) -> bool {
        Self::kept(slot).is_some()
    }

    /// The last run of the assembly of `slot` measured ready, its settings those of now or not; none where no run of it is kept.
    pub fn kept(slot: &Value) -> Option<RunReady> {
        slot.get(Self::FIELD).and_then(RunReady::read)
    }

    /// The runs a `report` of machine `host` says got ready that their slots do not keep yet, by cell: each said by the first report of
    /// its run, at a moment other than the one kept. A report that says a run again says no new one, and a node of a cell that is no slot
    /// of this machine says none. One rule for whoever follows a new run: its measurement (`follow`), and the mark of the model it ran on
    /// its engine ID (`ModelFits::followed`, #720), which a report saying the same run again must not put back once somebody took it off.
    pub fn fresh(topology: &mut Topology, host: &str, report: &Value) -> Vec<(String, RunReady)> {
        let host = HostIds::canonical(host);
        AssemblyRuns::nodes(report)
            .into_iter()
            .filter_map(|(cell, node)| {
                let ready = node.get("ready").and_then(RunReady::read)?;
                let slot = topology.find_slot(&cell)?;
                let here = HostIds::canonical(&Coerce::stripped(slot.get("hostId"))) == host;
                let new = Self::kept(slot).is_none_or(|kept| kept.at != ready.at);
                (here && new).then_some((cell, ready))
            })
            .collect()
    }

    /// The print of what a run of the slot as it stands weighs by: the one a run's measurement or peak is kept with.
    pub(super) fn print_now(fields: &AssemblyFields, slot: &Value) -> String {
        Self::print(fields, &HostIds::canonical(&Coerce::stripped(slot.get("hostId"))), &Self::config(slot))
    }

    /// Whether what is `kept` (a record that carries the print of its run, `of`) is of a run of `config` with `values` on machine
    /// `host`: `measured`, or `stale`. The one comparison every record of a run goes by, a measurement and a peak alike.
    pub(super) fn state_of(
        fields: &AssemblyFields,
        host: &str,
        config: &BuildFields,
        values: Option<&Value>,
        kept: &Value,
    ) -> &'static str {
        let config = AssemblyFields::with_values(config, values);
        let printed = kept.get(Self::PRINT).and_then(Value::as_str);
        if printed == Some(Self::print(fields, &HostIds::canonical(host), &config).as_str()) { "measured" } else { "stale" }
    }

    /// The print of what a run of `config` weighs by, on machine `host`.
    fn print(fields: &AssemblyFields, host: &str, config: &BuildFields) -> String {
        let said = json!({"hostId": host, "fields": fields.weighed(config)}).to_string();
        let digest = net::Sha256::of(said.as_bytes());
        digest.chars().take(Self::PRINT_DIGITS).collect()
    }

    /// Keeps, in the slots of machine `host`, the measurement each node of its `report` says of its run: a run measured for the first
    /// time here (`fresh`) is kept with the print of its slot as it stands; one kept already (the same moment) is left as it was. A node of
    /// a cell that is no slot of this machine keeps nothing, as a run of it is no run of an assembly here.
    pub fn follow(topology: &mut Topology, fields: &AssemblyFields, host: &str, report: &Value) {
        let host = HostIds::canonical(host);
        for (cell, ready) in Self::fresh(topology, &host, report) {
            let Some(slot) = topology.find_slot(&cell) else {
                continue;
            };
            let mut record = ready.json();
            Coerce::put(&mut record, Self::PRINT, json!(Self::print_now(fields, slot)));
            Coerce::put(slot, Self::FIELD, record);
        }
    }

    /// A build the move put onto its values runs the line it ran (#651 step 5): a measurement that was its own by the settings it had
    /// (`before`) stays its own, printed by its settings now; a stale one stays stale.
    pub fn carried(fields: &AssemblyFields, slot: &mut Value, before: &Value) {
        PeakKeep::carried(fields, slot, before);
        if Self::of(fields, before).get("state").and_then(Value::as_str) != Some("measured") {
            return;
        }
        let print = Self::print_now(fields, slot);
        if let Some(kept) = slot.get_mut(Self::FIELD) {
            Coerce::put(kept, Self::PRINT, json!(print));
        }
    }

    /// The word on an assembly's last measured run, as an API says it: `{state: "measured", at, healthSeconds, vramMiB, ramMiB}` — a run
    /// of the assembly as it stands; `{state: "stale", …}` the same figures of the assembly before its settings or its machine changed;
    /// `{state: "unmeasured"}` — no run of it is kept: none got ready since the measurement came to be, or its scout measures none.
    pub fn of(fields: &AssemblyFields, slot: &Value) -> Value {
        let host = HostIds::canonical(&Coerce::stripped(slot.get("hostId")));
        let config = slot.get("config").map_or_else(BuildFields::new, BuildFields::of_value);
        Self::against(fields, &host, &config, slot.get(BuildValues::KEY), slot)
    }

    /// The same word on `slot`'s last run, weighed against `config` with `values` on machine `host` instead of the slot's own settings:
    /// `measured` only where a run of them there prints as the run kept — by the one print `of` reads, so a draft that is the same
    /// assembly as a kept one (issue #349) is measured or stale by the very rule the group plans by, never by a second comparison of
    /// settings.
    pub fn against(fields: &AssemblyFields, host: &str, config: &BuildFields, values: Option<&Value>, slot: &Value) -> Value {
        let kept = slot.get(Self::FIELD);
        let Some(ready) = kept.and_then(RunReady::read) else {
            return json!({"state": "unmeasured"});
        };
        let state = kept.map_or("stale", |kept| Self::state_of(fields, host, config, values, kept));
        let mut said = json!({"state": state});
        Coerce::extend(&mut said, &ready.json());
        said
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fleet::reports::FleetReads;
    use crate::tests::{HandClock, TestApp, TestFolder};

    /// A report of machine `box` whose one cell runs, measured at `at` with these figures, or not measured at all.
    fn report(cell: &str, ready: Option<Value>) -> Value {
        let mut node = json!({"id": cell, "running": true, "phase": "running", "pid": 4242, "uptimeSec": 50});
        if let Some(ready) = ready {
            Coerce::put(&mut node, "ready", ready);
        }
        json!({"host": {"id": "box", "name": "Box"}, "llamaNodes": [node]})
    }

    fn said(app: &App, cell: &str) -> Value {
        let fields = AssemblyFields::read(&app.runners).unwrap();
        RunMeasure::of(&fields, &app.admin.change(|doc| Topology::of(doc).slot(cell)))
    }

    /// Reproduce each fingerprint of the isolated on-demand scenario, changing only the explicit alias values.
    #[test]
    fn measured_slots_keep_their_readings_when_context_becomes_an_alias() {
        let folder = TestFolder::new("measure-context");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let fields = AssemblyFields::read(&app.runners).unwrap();
        for (window, card, mib, was, now) in [
            ("4096", 0, 9000, "7cb1e2785ce707ec", "c57c998b72697967"),
            ("8192", 0, 12000, "aec52e12427e414c", "66dd0e011caf4889"),
            ("131072", 1, 31744, "5bc8775533e0ec6d", "5fb2398dcedac5ea"),
        ] {
            let before = json!({"hostId":"foxtrot","config":{"MODEL_FILE":"Qwen/author/Q4/qwen-Q4.gguf",
                "CTX_SIZE":window,"DEVICE":format!("CUDA{card}")},
                "lastRun":{"at":1000,"healthSeconds":20.5,"vramMiB":[{"card":card,"mib":mib}],"ramMiB":4096,"of":was}});
            let reading = RunMeasure::of(&fields, &before);
            assert_eq!(reading["state"], "measured");
            let mut after = before.clone();
            after["values"] = json!({"context":window});
            assert_eq!(RunMeasure::of(&fields, &after)["state"], "stale");
            RunMeasure::carried(&fields, &mut after, &before);
            assert_eq!(after["lastRun"]["of"], now);
            assert_eq!(RunMeasure::of(&fields, &after), reading);
        }
    }

    #[test]
    fn after_its_start_an_assembly_carries_what_its_run_took() {
        let folder = TestFolder::new("measure-kept");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let config = json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "4096", "DEVICE": "CUDA1"});
        ServerCells::of(&app).fixture_slot("box", "c3f9a02b1", Some(&config), None, None).unwrap();
        let reads = FleetReads::of(&app);
        reads.record(&report("c3f9a02b1", None), false).unwrap();
        assert_eq!(
            said(&app, "c3f9a02b1"),
            json!({"state": "unmeasured"}),
            "a run not ready yet has taken nothing that was measured"
        );
        let ready = json!({"at": 1_040, "healthSeconds": 42.6, "vramMiB": [{"card": 1, "mib": 32_412}], "ramMiB": 2_048});
        reads.record(&report("c3f9a02b1", Some(ready.clone())), false).unwrap();
        let mut measured = json!({"state": "measured"});
        Coerce::extend(&mut measured, &ready);
        assert_eq!(said(&app, "c3f9a02b1"), measured, "the run's seconds to ready, its card's memory and the machine's");
        reads.record(&report("c3f9a02b1", None), false).unwrap();
        reads.record(&json!({"host": {"id": "box", "name": "Box"}, "llamaNodes": []}), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1"), measured, "the last measurement stays after its run is gone");
        app.admin.save().unwrap();
        drop(app);
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(2_000));
        assert_eq!(said(&app, "c3f9a02b1"), measured, "and after a restart of the controller");
    }

    #[test]
    fn a_figure_not_measured_is_said_as_none_never_as_nothing() {
        let folder = TestFolder::new("measure-none");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        ServerCells::of(&app).fixture_slot("box", "c3f9a02b1", Some(&json!({"MODEL_FILE": "m.gguf"})), None, None).unwrap();
        let unread = json!({"at": 1_040, "healthSeconds": 3.5, "vramMiB": null, "ramMiB": null});
        FleetReads::of(&app).record(&report("c3f9a02b1", Some(unread)), false).unwrap();
        let kept = said(&app, "c3f9a02b1");
        assert_eq!(
            (kept["vramMiB"].clone(), kept["ramMiB"].clone()),
            (Value::Null, Value::Null),
            "not measured, never 0: {kept}"
        );
        assert_eq!(kept["healthSeconds"], json!(3.5));
        let broken = json!({"at": 1_050, "healthSeconds": 3.5, "vramMiB": [{"card": 0}], "ramMiB": 1});
        FleetReads::of(&app).record(&report("c3f9a02b1", Some(broken)), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1")["at"], json!(1_040), "negative: a measurement that does not read is no measurement");
    }

    #[test]
    fn changed_settings_make_the_measurement_stale_and_the_old_run_cannot_mend_it() {
        let folder = TestFolder::new("measure-stale");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        let cells = ServerCells::of(&app);
        let save = |config: &Value, window: &str| {
            let values = json!({"context": window});
            cells
                .save_build(
                    "box",
                    "c3f9a02b1",
                    &super::super::BuildSave { config: Some(config), values: Some(&values), ..Default::default() },
                )
                .unwrap();
        };
        save(&json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "4096"}), "4096");
        let ready = json!({"at": 1_040, "healthSeconds": 42.6, "vramMiB": [{"card": 1, "mib": 32_412}], "ramMiB": 2_048});
        let reads = FleetReads::of(&app);
        reads.record(&report("c3f9a02b1", Some(ready.clone())), false).unwrap();
        let renamed = json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "4096", "MODEL_NAME": "coder", "PORT": "22001"});
        save(&renamed, "4096");
        assert_eq!(said(&app, "c3f9a02b1")["state"], "measured", "a name is no part of what a run takes");
        save(&renamed, "8192");
        assert_eq!(said(&app, "c3f9a02b1")["state"], "stale", "negative: another window is another run");
        reads.record(&report("c3f9a02b1", Some(ready.clone())), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1")["state"], "stale", "negative: the run before the change says itself again");
        let next = json!({"at": 1_200, "healthSeconds": 44.0, "vramMiB": [{"card": 1, "mib": 33_000}], "ramMiB": 2_100});
        reads.record(&report("c3f9a02b1", Some(next)), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1")["state"], "measured", "a new run of the new settings is their measurement");
        app.admin.saving(|doc| Coerce::put(Topology::of(doc).find_slot("c3f9a02b1").unwrap(), "hostId", json!("far")));
        assert_eq!(said(&app, "c3f9a02b1")["state"], "stale", "negative: a measurement of another machine");
    }

    #[test]
    fn only_a_slot_of_the_machine_that_reports_keeps_its_run() {
        let folder = TestFolder::new("measure-machine");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        app.admin.saving(|doc| Topology::of(doc).put_slot("c22030", json!({"id": "c22030", "hostId": "far", "config": {}})));
        let ready = json!({"at": 1_040, "healthSeconds": 1.0, "vramMiB": [], "ramMiB": 1});
        FleetReads::of(&app).record(&report("c22030", Some(ready)), false).unwrap();
        assert_eq!(
            said(&app, "c22030"),
            json!({"state": "unmeasured"}),
            "negative: another machine's report is not its cell's run"
        );
    }

    #[test]
    fn a_run_is_the_measurement_of_another_config_only_where_it_prints_alike() {
        let folder = TestFolder::new("run-measure-against");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let fields = AssemblyFields::read(&app.runners).unwrap();
        let config = json!({"RUNNER": "llama-server", "MODEL_FILE": "m/q.gguf", "CTX_SIZE": "4096"});
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            topology.slots().insert("c0a1b2c3d".to_string(), json!({"hostId": "box", "config": config}));
            let ready = json!({"at": 1_040, "healthSeconds": 4.0, "vramMiB": [{"card": 0, "mib": 9_000}], "ramMiB": 1});
            RunMeasure::follow(&mut topology, &fields, "box", &report("c0a1b2c3d", Some(ready)));
        });
        let slot = app.admin.change(|doc| Topology::of(doc).slot("c0a1b2c3d"));
        let against =
            |config: &Value| RunMeasure::against(&fields, "box", &BuildFields::of_value(config), None, &slot)["state"].clone();
        assert_eq!(against(&config), RunMeasure::of(&fields, &slot)["state"], "the slot's own settings: the word `of` says");
        assert_eq!(against(&config), json!("measured"));
        let wider = json!({"RUNNER": "llama-server", "MODEL_FILE": "m/q.gguf", "CTX_SIZE": "8192"});
        assert_eq!(against(&wider), json!("stale"), "negative: another window is another run");
        let elsewhere = RunMeasure::against(&fields, "other", &BuildFields::of_value(&config), None, &slot);
        assert_eq!(elsewhere["state"], "stale", "negative: another machine is another run");
    }
}
