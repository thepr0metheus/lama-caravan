//! The most an assembly's runs held (issue #712), as the scout of its machine saw it (`rules::RunPeak`): the machine's memory its
//! processes took at their largest and the most each card held for them, each figure with the moment a sample saw it rise. Kept with
//! the assembly, in its slot (`peak`), beside the last run's measurement (`lastRun`, `RunMeasure`) and by the same print of what a
//! run weighs by: one rule for what makes a record of a run the record of the assembly as it stands, or `stale` — the assembly
//! before its settings or its machine changed.
//!
//! The peak is the largest of the runs of the same settings, each figure by itself, the moment moving only where the figure grew; the
//! first run under other settings starts it again. A run counts for the settings it was first heard under: a run that goes on after
//! its settings were changed under it (the slot says which run it heard last, `run`, the pid) keeps adding to the peak of the
//! settings it began under, and that peak is `stale` — never the peak of the new ones. Ugly as it is said: a run first heard AFTER its
//! settings were changed is kept with the print of the new ones — the window is the seconds of a start, a report every 5 s while it
//! loads.
//!
//! Absence is said: no peak of an assembly is `{state: "unmeasured"}`, never a figure of 0; a memory or a card the scout could not
//! read stays `null`.

use super::*;
use crate::domain::assembly::AssemblyFields;
use crate::domain::build_fields::BuildFields;
use rules::RunPeak;

/// The slots' record of their peak.
pub struct PeakKeep;

impl PeakKeep {
    /// The slot's field.
    const FIELD: &'static str = "peak";
    /// The print's field in it: the one `RunMeasure` keeps its measurement by.
    const PRINT: &'static str = "of";
    /// The engine ID the peak was measured under (#712): a build moved to the next version of its engine is not the build measured, whatever
    /// its settings. Absent for a build with no engine ID (an engine of the catalog).
    const ENGINE: &'static str = "engine";
    /// The pid of the run it heard last in it.
    const RUN: &'static str = "run";
    /// What a forgotten peak leaves while its run goes on: the pid of the run that adds nothing to the next peak.
    const IGNORE: &'static str = "ignore";

    /// `node` with the peak its report says of the run (`peak`), as the record keeps it; the node as it was where it says none, says one that
    /// does not read, or one that read nothing: a peak half read is none, and a peak of nothing says nothing.
    pub fn said_in(mut node: Value, raw: &Value) -> Value {
        if let Some(peak) = raw.get("peak").and_then(RunPeak::read).filter(RunPeak::is_read) {
            Coerce::put(&mut node, "peak", peak.json());
        }
        node
    }

    /// Keeps, in the slots of machine `host`, the peak each node of its `report` says of its run: with what the slot kept of the same
    /// settings, each figure the larger; a node of a cell that is no slot of this machine keeps nothing. A peak that did not rise
    /// leaves the slot as it was, so the file is written when a figure grew, not at every report.
    pub fn follow(topology: &mut Topology, fields: &AssemblyFields, host: &str, report: &Value) {
        let host = HostIds::canonical(host);
        for (cell, node) in AssemblyRuns::nodes(report) {
            let Some(said) = node.get("peak").and_then(RunPeak::read).filter(RunPeak::is_read) else {
                continue;
            };
            let Some(slot) = topology.find_slot(&cell) else {
                continue;
            };
            if HostIds::canonical(&Coerce::stripped(slot.get("hostId"))) != host {
                continue;
            }
            let run = node.get("pid").and_then(Value::as_i64);
            if run.is_some() && slot.get(Self::FIELD).and_then(|kept| kept.get(Self::IGNORE)).and_then(Value::as_i64) == run {
                continue;
            }
            let record = Self::raised(fields, slot, &said, run);
            if slot.get(Self::FIELD) != Some(&record) {
                Coerce::put(slot, Self::FIELD, record);
            }
        }
    }

    /// The record `slot` keeps once `said`, the peak of the run of `run`, is heard: what it kept if that is the peak of this run or of
    /// the settings it has now, and `said` over it; else `said` alone, under the print of now.
    fn raised(fields: &AssemblyFields, slot: &Value, said: &RunPeak, run: Option<i64>) -> Value {
        let kept = slot.get(Self::FIELD);
        let held = kept.and_then(RunPeak::read);
        let of = kept.and_then(|kept| kept.get(Self::PRINT)).and_then(Value::as_str);
        let now = RunMeasure::print_now(fields, slot);
        let engine = Self::engine_of(slot);
        // absent-ok: a peak kept before there was a build with an engine ID, or of a build with none, names no engine.
        let measured_under = kept.and_then(|kept| kept.get(Self::ENGINE)).and_then(Value::as_str).unwrap_or_default();
        let same_run = run.is_some() && kept.and_then(|kept| kept.get(Self::RUN)).and_then(Value::as_i64) == run;
        let (base, print, engine) = match held {
            Some(held) if same_run => (held, of.map_or(now, str::to_string), measured_under.to_string()),
            Some(held) if of == Some(now.as_str()) && measured_under == engine => (held, now, engine),
            _ => (RunPeak::default(), now, engine),
        };
        let mut record = base.raised_by(said).json();
        Coerce::put(&mut record, Self::PRINT, json!(print));
        if !engine.is_empty() {
            Coerce::put(&mut record, Self::ENGINE, json!(engine));
        }
        if let Some(run) = run {
            Coerce::put(&mut record, Self::RUN, json!(run));
        }
        record
    }

    /// The print of the build `slot` as it stands, the one its peak is kept by: what a figure worked out for the build (the plan's, #712) is
    /// kept under, with its machine and engine ID.
    pub(crate) fn print_of(fields: &AssemblyFields, slot: &Value) -> String {
        RunMeasure::print_now(fields, slot)
    }

    /// The engine ID of the build `slot` keeps, "" for a build with none.
    pub(crate) fn engine_of(slot: &Value) -> String {
        Coerce::stripped(slot.get("engineId"))
    }

    /// Forgets the peak `slot` keeps (the operator's word, #712): the assembly has none until its next run. The run that goes on — `running`,
    /// its pid as its machine's report names it — gives none: it is the run whose figures were just forgotten, and its next report
    /// would bring them all back. Where no run goes on, nothing is left behind.
    pub fn forget(slot: &mut Value, running: Option<i64>) {
        Coerce::take(slot, Self::FIELD);
        if let Some(pid) = running {
            Coerce::put(slot, Self::FIELD, json!({Self::IGNORE: pid}));
        }
    }

    /// A build the move put onto its values runs the line it ran (#651 step 5): a peak that was its own by the settings it had
    /// (`before`) stays its own, printed by its settings now; a stale one stays stale.
    pub fn carried(fields: &AssemblyFields, slot: &mut Value, before: &Value) {
        if Self::of(fields, before).get("state").and_then(Value::as_str) != Some("measured") {
            return;
        }
        let print = RunMeasure::print_now(fields, slot);
        if let Some(kept) = slot.get_mut(Self::FIELD) {
            Coerce::put(kept, Self::PRINT, json!(print));
        }
    }

    /// The word on an assembly's peak, as an API says it: `{state: "measured", ramMiB, ramAt, vramMiB}` — a peak of the assembly as it
    /// stands; `{state: "stale", …}` the same figures of the assembly before its settings or its machine changed; `{state:
    /// "unmeasured"}` — no run of it was seen to hold anything: its runs are not watched yet, or its scout watches none.
    pub fn of(fields: &AssemblyFields, slot: &Value) -> Value {
        let host = HostIds::canonical(&Coerce::stripped(slot.get("hostId")));
        let config = slot.get("config").map_or_else(BuildFields::new, BuildFields::of_value);
        Self::against(fields, &host, &config, slot.get(BuildValues::KEY), &Self::engine_of(slot), slot)
    }

    /// The same word on `slot`'s peak, weighed against `config` with `values` and engine ID `engine_id` on machine `host` instead of the
    /// slot's own: by the print `RunMeasure::against` reads, so a draft that is the same assembly as a kept one is measured or stale by the
    /// very rule its measurement is — and by the engine ID the peak was measured under: another one is `stale` too.
    pub fn against(
        fields: &AssemblyFields,
        host: &str,
        config: &BuildFields,
        values: Option<&Value>,
        engine_id: &str,
        slot: &Value,
    ) -> Value {
        let kept = slot.get(Self::FIELD);
        let Some((peak, kept)) = kept.and_then(|kept| Some((RunPeak::read(kept).filter(RunPeak::is_read)?, kept))) else {
            return json!({"state": "unmeasured"});
        };
        // absent-ok: a peak that names no engine was measured under none.
        let measured_under = kept.get(Self::ENGINE).and_then(Value::as_str).unwrap_or_default();
        let state = match RunMeasure::state_of(fields, host, config, values, kept) {
            "measured" if measured_under != engine_id.trim() => "stale",
            state => state,
        };
        let mut said = json!({"state": state});
        Coerce::extend(&mut said, &peak.json());
        said
    }
}

impl ServerCells<'_> {
    /// The operator's word «forget the peak» on a cell (#712): the assembly has no peak until its next run, and a run that goes on — the
    /// one its machine's last report names for the cell — adds none to it (`PeakKeep::forget`). No question is asked: a peak is no
    /// person's data, and the next run measures it again.
    pub fn forget_peak(&self, id: &str) -> Result<Value, AppError> {
        let done = self.app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let host = HostIds::canonical(&Coerce::stripped(topology.slot(id).get("hostId")));
            let record = topology.hosts().get(&host).cloned().unwrap_or(Value::Null);
            let running = AssemblyRuns::nodes(&record)
                .into_iter()
                .find(|(cell, node)| cell == id && AssemblyRuns::up(node))
                .and_then(|(_, node)| node.get("pid").and_then(Value::as_i64));
            let Some(slot) = topology.find_slot(id) else {
                return false;
            };
            PeakKeep::forget(slot, running);
            true
        });
        if !done {
            return Err(AppError::with_status(format!("no cell {id}"), 404));
        }
        Ok(json!({"cellId": id}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fleet::reports::FleetReads;
    use crate::tests::{HandClock, TestApp, TestFolder};

    /// A report of machine `box` whose one cell runs as process `pid`, with this peak or none.
    fn report(cell: &str, pid: i64, peak: Option<Value>) -> Value {
        let mut node = json!({"id": cell, "running": true, "phase": "running", "pid": pid, "uptimeSec": 50});
        if let Some(peak) = peak {
            Coerce::put(&mut node, "peak", peak);
        }
        json!({"host": {"id": "box", "name": "Box"}, "llamaNodes": [node]})
    }

    fn peak(ram: i64, ram_at: i64, card_mib: i64, card_at: i64) -> Value {
        json!({"ramMiB": ram, "ramAt": ram_at, "vramMiB": [{"card": 1, "mib": card_mib, "at": card_at}]})
    }

    fn said(app: &App, cell: &str) -> Value {
        let fields = AssemblyFields::read(&app.runners).unwrap();
        PeakKeep::of(&fields, &app.admin.change(|doc| Topology::of(doc).slot(cell)))
    }

    fn with_state(state: &str, figures: &Value) -> Value {
        let mut said = json!({"state": state});
        Coerce::extend(&mut said, figures);
        said
    }

    #[test]
    fn an_assembly_carries_the_most_its_runs_held_figure_by_figure() {
        let folder = TestFolder::new("peak-kept");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let config = json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "4096", "DEVICE": "CUDA1"});
        ServerCells::of(&app).fixture_slot("box", "c3f9a02b1", Some(&config), None, None).unwrap();
        let reads = FleetReads::of(&app);
        reads.record(&report("c3f9a02b1", 4242, None), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1"), json!({"state": "unmeasured"}), "a run nothing was read of has no peak");
        let first = peak(40_960, 1_100, 20_000, 1_100);
        reads.record(&report("c3f9a02b1", 4242, Some(first.clone())), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1"), with_state("measured", &first));
        // The same run, its memory a little higher and its card no higher: each figure by itself, a moment where a figure grew.
        reads.record(&report("c3f9a02b1", 4242, Some(peak(41_000, 1_200, 19_000, 1_200))), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1"), with_state("measured", &peak(41_000, 1_200, 20_000, 1_100)));
        // A new run, smaller in the memory and larger on the card: the peak of the assembly is the largest of its runs.
        reads.record(&report("c3f9a02b1", 5000, Some(peak(30_000, 1_500, 22_000, 1_500))), false).unwrap();
        let kept = peak(41_000, 1_200, 22_000, 1_500);
        assert_eq!(said(&app, "c3f9a02b1"), with_state("measured", &kept), "negative: a smaller run lowers nothing");
        reads.record(&report("c3f9a02b1", 5000, None), false).unwrap();
        reads.record(&json!({"host": {"id": "box", "name": "Box"}, "llamaNodes": []}), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1"), with_state("measured", &kept), "the peak stays after its run is gone");
        app.admin.save().unwrap();
        drop(app);
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(2_000));
        assert_eq!(said(&app, "c3f9a02b1"), with_state("measured", &kept), "and after a restart of the controller");
    }

    #[test]
    fn a_peak_that_reads_as_nothing_is_no_peak() {
        let folder = TestFolder::new("peak-none");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        ServerCells::of(&app).fixture_slot("box", "c3f9a02b1", Some(&json!({"MODEL_FILE": "m.gguf"})), None, None).unwrap();
        let reads = FleetReads::of(&app);
        for (peak, why) in [
            (json!({"ramMiB": null, "ramAt": null, "vramMiB": null}), "a scout that read nothing"),
            (json!({"ramMiB": 5}), "a memory with no moment"),
            (json!({"vramMiB": [{"card": 0}]}), "a card that does not read"),
            (json!("peak"), "no object"),
        ] {
            reads.record(&report("c3f9a02b1", 4242, Some(peak)), false).unwrap();
            assert_eq!(said(&app, "c3f9a02b1"), json!({"state": "unmeasured"}), "negative: {why}");
        }
        let unread = json!({"ramMiB": null, "ramAt": null, "vramMiB": [{"card": 1, "mib": 7, "at": 1_100}]});
        reads.record(&report("c3f9a02b1", 4242, Some(unread)), false).unwrap();
        let kept = said(&app, "c3f9a02b1");
        assert_eq!(
            (kept["state"].clone(), kept["ramMiB"].clone()),
            (json!("measured"), Value::Null),
            "not read, never 0: {kept}"
        );
    }

    #[test]
    fn changed_settings_make_the_peak_stale_and_the_run_under_them_cannot_mend_it() {
        let folder = TestFolder::new("peak-stale");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        let cells = ServerCells::of(&app);
        let save = |config: &Value, window: &str| {
            let values = json!({"context": window});
            cells
                .save_build(
                    "box",
                    "c3f9a02b1",
                    &super::super::super::BuildSave { config: Some(config), values: Some(&values), ..Default::default() },
                )
                .unwrap();
        };
        save(&json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "4096"}), "4096");
        let reads = FleetReads::of(&app);
        let before = peak(40_960, 1_100, 20_000, 1_100);
        reads.record(&report("c3f9a02b1", 4242, Some(before.clone())), false).unwrap();
        let renamed = json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "4096", "MODEL_NAME": "coder", "PORT": "22001"});
        save(&renamed, "4096");
        assert_eq!(said(&app, "c3f9a02b1")["state"], "measured", "a name is no part of what a run holds");
        save(&renamed, "8192");
        assert_eq!(said(&app, "c3f9a02b1"), with_state("stale", &before), "negative: another window is another run");
        let higher = peak(43_000, 1_300, 20_000, 1_100);
        reads.record(&report("c3f9a02b1", 4242, Some(higher.clone())), false).unwrap();
        assert_eq!(
            said(&app, "c3f9a02b1"),
            with_state("stale", &higher),
            "negative: the run that began before the change goes on and is still the run of the settings it began under"
        );
        let next = peak(30_000, 1_500, 15_000, 1_500);
        reads.record(&report("c3f9a02b1", 5000, Some(next.clone())), false).unwrap();
        assert_eq!(
            said(&app, "c3f9a02b1"),
            with_state("measured", &next),
            "a new run of the new settings is their peak, and the larger figures of the settings before do not carry over"
        );
        app.admin.saving(|doc| Coerce::put(Topology::of(doc).find_slot("c3f9a02b1").unwrap(), "hostId", json!("far")));
        assert_eq!(said(&app, "c3f9a02b1")["state"], "stale", "negative: a peak of another machine");
    }

    #[test]
    fn only_a_slot_of_the_machine_that_reports_keeps_its_peak() {
        let folder = TestFolder::new("peak-machine");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        app.admin.saving(|doc| Topology::of(doc).put_slot("c22030", json!({"id": "c22030", "hostId": "far", "config": {}})));
        FleetReads::of(&app).record(&report("c22030", 4242, Some(peak(1, 1_100, 1, 1_100))), false).unwrap();
        assert_eq!(
            said(&app, "c22030"),
            json!({"state": "unmeasured"}),
            "negative: another machine's report is not its cell's run"
        );
    }

    #[test]
    fn a_peak_that_did_not_rise_leaves_the_slot_as_it_was() {
        let folder = TestFolder::new("peak-quiet");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        ServerCells::of(&app).fixture_slot("box", "c3f9a02b1", Some(&json!({"MODEL_FILE": "m.gguf"})), None, None).unwrap();
        let reads = FleetReads::of(&app);
        reads.record(&report("c3f9a02b1", 4242, Some(peak(40_960, 1_100, 20_000, 1_100))), false).unwrap();
        let slot = |app: &App| app.admin.change(|doc| Topology::of(doc).slot("c3f9a02b1"));
        let kept = slot(&app);
        reads.record(&report("c3f9a02b1", 4242, Some(peak(40_000, 1_200, 19_000, 1_200))), false).unwrap();
        assert_eq!(slot(&app)["peak"], kept["peak"], "negative: a lower sample writes nothing, and moves no moment");
    }

    #[test]
    fn a_forgotten_peak_is_none_until_the_next_run_and_the_run_that_goes_on_gives_none() {
        let folder = TestFolder::new("peak-forget");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        ServerCells::of(&app).fixture_slot("box", "c3f9a02b1", Some(&json!({"MODEL_FILE": "m.gguf"})), None, None).unwrap();
        let reads = FleetReads::of(&app);
        reads.record(&report("c3f9a02b1", 4242, Some(peak(40_960, 1_100, 20_000, 1_100))), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1")["state"], "measured");
        let forget = |running: Option<i64>| {
            app.admin.saving(|doc| PeakKeep::forget(Topology::of(doc).find_slot("c3f9a02b1").unwrap(), running))
        };
        forget(Some(4242));
        assert_eq!(said(&app, "c3f9a02b1"), json!({"state": "unmeasured"}), "nothing is kept");
        reads.record(&report("c3f9a02b1", 4242, Some(peak(41_000, 1_200, 20_000, 1_100))), false).unwrap();
        assert_eq!(
            said(&app, "c3f9a02b1"),
            json!({"state": "unmeasured"}),
            "negative: the run that went on says its figures again and they are not kept"
        );
        let next = peak(30_000, 1_500, 15_000, 1_500);
        reads.record(&report("c3f9a02b1", 5000, Some(next.clone())), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1"), with_state("measured", &next), "the next run gives its own, not what was forgotten");
        forget(None);
        assert_eq!(
            said(&app, "c3f9a02b1"),
            json!({"state": "unmeasured"}),
            "with no run named, a peak is none and nothing is left behind"
        );
    }

    #[test]
    fn the_operator_s_word_forgets_the_peak_and_the_run_the_machine_names_adds_none() {
        let folder = TestFolder::new("peak-forget-word");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        ServerCells::of(&app).fixture_slot("box", "c3f9a02b1", Some(&json!({"MODEL_FILE": "m.gguf"})), None, None).unwrap();
        let reads = FleetReads::of(&app);
        reads.record(&report("c3f9a02b1", 4242, Some(peak(40_960, 1_100, 20_000, 1_100))), false).unwrap();
        let done = ServerCells::of(&app).forget_peak("c3f9a02b1").unwrap();
        assert_eq!(done, json!({"cellId": "c3f9a02b1"}));
        assert_eq!(said(&app, "c3f9a02b1"), json!({"state": "unmeasured"}));
        reads.record(&report("c3f9a02b1", 4242, Some(peak(41_000, 1_200, 20_000, 1_100))), false).unwrap();
        assert_eq!(
            said(&app, "c3f9a02b1"),
            json!({"state": "unmeasured"}),
            "negative: the run the machine names for the cell adds none"
        );
        let next = peak(30_000, 1_500, 15_000, 1_500);
        reads.record(&report("c3f9a02b1", 5000, Some(next.clone())), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1"), with_state("measured", &next), "the next run measures it again");
        let error = ServerCells::of(&app).forget_peak("c0000dead").unwrap_err();
        assert_eq!(error.status, 404, "negative: no cell, no peak to forget");
    }

    #[test]
    fn a_move_of_values_keeps_a_peak_that_was_its_own() {
        let folder = TestFolder::new("peak-carried");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let fields = AssemblyFields::read(&app.runners).unwrap();
        let before = json!({"hostId": "foxtrot", "config": {"MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf", "CTX_SIZE": "4096", "DEVICE": "CUDA0"}});
        let mut measured = before.clone();
        let mut record = peak(40_960, 1_100, 20_000, 1_100);
        Coerce::put(&mut record, "of", json!(RunMeasure::print_now(&fields, &before)));
        Coerce::put(&mut measured, "peak", record);
        assert_eq!(PeakKeep::of(&fields, &measured)["state"], "measured");
        let mut after = measured.clone();
        after["values"] = json!({"context": "4096"});
        assert_eq!(PeakKeep::of(&fields, &after)["state"], "stale", "the values moved the print");
        RunMeasure::carried(&fields, &mut after, &measured);
        assert_eq!(
            PeakKeep::of(&fields, &after),
            PeakKeep::of(&fields, &measured),
            "a peak that was its own is its own after the move"
        );
        let mut stale = measured.clone();
        stale["config"]["CTX_SIZE"] = json!("8192");
        let mut moved = stale.clone();
        RunMeasure::carried(&fields, &mut moved, &stale);
        assert_eq!(PeakKeep::of(&fields, &moved)["state"], "stale", "negative: a stale one stays stale");
    }

    #[test]
    fn a_build_moved_to_another_engine_id_has_a_stale_peak_until_its_new_run() {
        let folder = TestFolder::new("peak-engine-id");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        ServerCells::of(&app).fixture_slot("box", "c3f9a02b1", Some(&json!({"MODEL_FILE": "m.gguf"})), None, None).unwrap();
        let engine = |id: Option<&str>| {
            app.admin.saving(|doc| {
                let mut topology = Topology::of(doc);
                let slot = topology.find_slot("c3f9a02b1").unwrap();
                match id {
                    Some(id) => Coerce::put(slot, "engineId", json!(id)),
                    None => drop(Coerce::take(slot, "engineId")),
                }
            })
        };
        let reads = FleetReads::of(&app);
        engine(Some("E40"));
        let old = peak(40_960, 1_100, 20_000, 1_100);
        reads.record(&report("c3f9a02b1", 4242, Some(old.clone())), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1"), with_state("measured", &old), "the peak of the engine ID it was measured under");
        // The build goes to the next version of the engine: its peak is the old version's, shown and decides nothing.
        engine(Some("E41"));
        assert_eq!(
            said(&app, "c3f9a02b1"),
            with_state("stale", &old),
            "another engine ID: the peak is stale, as after a change of settings"
        );
        // The run that was going goes on under the old ID: it adds to the old version's peak, which stays stale.
        let higher = peak(43_000, 1_300, 20_000, 1_100);
        reads.record(&report("c3f9a02b1", 4242, Some(higher.clone())), false).unwrap();
        assert_eq!(
            said(&app, "c3f9a02b1"),
            with_state("stale", &higher),
            "negative: the run of the version before does not mend it"
        );
        // A new run on the new version is its peak alone: the larger figures of the version before do not carry over.
        let next = peak(30_000, 1_500, 15_000, 1_500);
        reads.record(&report("c3f9a02b1", 5000, Some(next.clone())), false).unwrap();
        assert_eq!(
            said(&app, "c3f9a02b1"),
            with_state("measured", &next),
            "the first run on the new ID gives a peak of its own, measured"
        );
        // A build that keeps its ID stays measured; a build with no ID (an engine of the catalog) works as before.
        reads.record(&report("c3f9a02b1", 5000, Some(peak(31_000, 1_600, 15_000, 1_500))), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1")["state"], "measured", "negative: nothing changed, nothing stale");
        engine(None);
        assert_eq!(
            said(&app, "c3f9a02b1")["state"],
            "stale",
            "a build that lost its ID is another build than the one measured under one"
        );
        reads.record(&report("c3f9a02b1", 6000, Some(peak(1_000, 1_700, 1_000, 1_700))), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1")["state"], "measured");
        reads.record(&report("c3f9a02b1", 6000, Some(peak(1_200, 1_800, 1_000, 1_700))), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1")["state"], "measured", "negative: no ID before and no ID after is the same as it was");
    }
}
