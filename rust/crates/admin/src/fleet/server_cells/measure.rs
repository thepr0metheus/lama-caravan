//! What an assembly took the last time it got ready (issue #301), as the scout of its machine measured it (`rules::RunReady`): the seconds
//! from the launch of its process to its first healthy answer, and the memory of each card and of the machine its processes held then.
//! Kept with the assembly, in its slot (`lastRun`), not with a group: an assembly is measured whether a group holds it or not, and one
//! that leaves a group keeps what it took. An on-demand group plans by it — whether an assembly fits the room, how long a change makes a
//! request wait (#302, #304) —, and so the core knows no engine: the figures are a run's, never a formula's.
//!
//! A run's measurement is kept with a print of what that run weighed by (`AssemblyFields::weighed`, and its machine) and with the engine
//! ID it began on (#724, `RunEngine`): settings changed since, a move to another machine or to another engine ID make it the measurement of
//! the assembly as it was — `stale` —, never the figure of the one that stands now. A report that says a run's measurement again leaves
//! the one kept as it is, print and all: a run of the settings before a change does not make itself the measurement of the settings
//! after it. Ugly as it is said: a run that got ready AFTER its settings were changed under it is kept with the print of the new ones —
//! the window is a load's seconds, and the next start measures again.

pub(super) mod peak;

use super::*;
use crate::domain::assembly::AssemblyFields;
use crate::domain::build_fields::BuildFields;
use crate::store::base::{Document, Store};
use crate::store::marks::MigrationMarks;
use rules::RunReady;

/// The slots' record of their last measured run.
pub struct RunMeasure;

impl RunMeasure {
    /// The slot's field.
    pub(super) const FIELD: &'static str = "lastRun";
    /// The print's field in it.
    const PRINT: &'static str = "of";
    /// The engine ID the run was measured under, in a record of a run — its measurement and its peak (#712) alike: a build moved to
    /// another engine ID is another assembly (#724), whatever its settings. Absent for a build on no engine ID.
    pub(super) const ENGINE: &'static str = "engine";
    /// The engine and the version the run began on, by their names (`RunEngine::named`, #760): the number of its engine ID says neither
    /// once that ID is reassigned. Null where nobody knows.
    const BEGAN: &'static str = "began";
    /// The document's one-off move that names the engine ID in the measurements kept before (#724), by its name in `migrations`.
    pub const ENGINE_MOVE: &'static str = "last-run-engine-2026-12";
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

    /// The last run of the assembly of `slot` measured ready, its settings those of now or not; none where no run of it is kept.
    pub fn kept(slot: &Value) -> Option<RunReady> {
        slot.get(Self::FIELD).and_then(RunReady::read)
    }

    /// The engine and the version the last run of the assembly of `slot` that got ready began on: what it is known to start on (#760). None
    /// where no such run is kept, nobody knows what it began on, or its engine has no versions.
    pub(crate) fn proved(slot: &Value) -> Option<(&str, &str)> {
        let began = slot.get(Self::FIELD)?.get(Self::BEGAN)?;
        let word = |key: &str| began.get(key).and_then(Value::as_str);
        word("engine").zip(word("version"))
    }

    /// The runs a `report` of machine `host` says got ready that their slots do not keep yet, by cell: each said by the first report of
    /// its run, at a moment other than the one kept. A report that says a run again says no new one, and a node of a cell that is no slot
    /// of this machine says none. One rule for whoever follows a new run: its measurement (`follow`), and the mark of the model it ran on
    /// its engine ID (`ModelFits::followed`, #720), which a report saying the same run again must not put back once somebody took it off.
    pub fn fresh(topology: &mut Topology, host: &str, report: &Value) -> Vec<(String, RunReady)> {
        Self::said(topology, host, report, |ready, kept| kept.is_none_or(|kept| kept.at != ready.at))
    }

    /// The runs a `report` of machine `host` says got ready, by cell, each in a slot of this machine and as `wanted` has it, given what the
    /// slot keeps.
    fn said(
        topology: &mut Topology,
        host: &str,
        report: &Value,
        wanted: impl Fn(&RunReady, Option<RunReady>) -> bool,
    ) -> Vec<(String, RunReady)> {
        let host = HostIds::canonical(host);
        AssemblyRuns::nodes(report)
            .into_iter()
            .filter_map(|(cell, node)| {
                let ready = node.get("ready").and_then(RunReady::read)?;
                let slot = topology.find_slot(&cell)?;
                let here = HostIds::canonical(&Coerce::stripped(slot.get("hostId"))) == host;
                (here && wanted(&ready, Self::kept(slot))).then_some((cell, ready))
            })
            .collect()
    }

    /// Whether `ready` is the measurement `kept` said again with the cards that one named none of: `nvidia-smi` had left the run's process
    /// out at its first answer, and a later look of its scout named it (#772).
    fn names_its_cards(ready: &RunReady, kept: Option<RunReady>) -> bool {
        let named = |run: &RunReady| run.vram_mib.as_ref().is_some_and(|cards| !cards.is_empty());
        kept.is_some_and(|kept| kept.at == ready.at && !named(&kept)) && named(ready)
    }

    /// The print of what a run of the slot as it stands weighs by: the one a run's measurement or peak is kept with.
    pub(super) fn print_now(fields: &AssemblyFields, slot: &Value) -> String {
        Self::print(fields, &HostIds::canonical(&Coerce::stripped(slot.get("hostId"))), &Self::config(slot))
    }

    /// The settings a start of `slot` goes by, in one word: that print, and the engine ID (#751).
    pub fn settings_of(fields: &AssemblyFields, slot: &Value) -> String {
        format!("{} {}", Self::print_now(fields, slot), PeakKeep::engine_of(slot))
    }

    /// Whether what is `kept` (a record that carries the print of its run, `of`, and the engine ID it was measured under) is of a run of
    /// `config` with `values` on engine ID `engine_id` ("" for none) on machine `host`: `measured`, or `stale`. The one comparison every
    /// record of a run goes by, a measurement and a peak alike.
    pub(super) fn state_of(
        fields: &AssemblyFields,
        host: &str,
        config: &BuildFields,
        values: Option<&Value>,
        engine_id: &str,
        kept: &Value,
    ) -> &'static str {
        let config = AssemblyFields::with_values(config, values);
        let printed = kept.get(Self::PRINT).and_then(Value::as_str);
        // absent-ok: a record that names no engine was measured under none.
        let measured_under = kept.get(Self::ENGINE).and_then(Value::as_str).unwrap_or_default();
        let alike = printed == Some(Self::print(fields, &HostIds::canonical(host), &config).as_str());
        if alike && measured_under == engine_id.trim() { "measured" } else { "stale" }
    }

    /// `record`, a record of a run, with the engine ID `engine` it was made on, "" for none.
    fn under_engine(mut record: Value, engine: &str) -> Value {
        if !engine.is_empty() {
            Coerce::put(&mut record, Self::ENGINE, json!(engine));
        }
        record
    }

    /// The print of what a run of `config` weighs by, on machine `host`.
    fn print(fields: &AssemblyFields, host: &str, config: &BuildFields) -> String {
        let said = json!({"hostId": host, "fields": fields.weighed(config)}).to_string();
        let digest = net::Sha256::of(said.as_bytes());
        digest.chars().take(Self::PRINT_DIGITS).collect()
    }

    /// Keeps, in the slots of machine `host`, the measurement each node of its `report` says of its run: a run measured for the first
    /// time here (`fresh`) is kept with the print of its slot as it stands; one kept already (the same moment) is left as it was, but for
    /// the cards it named none of (`names_its_cards`). A node of a cell that is no slot of this machine keeps nothing, as a run of it is no
    /// run of an assembly here.
    pub fn follow(topology: &mut Topology, fields: &AssemblyFields, host: &str, report: &Value) {
        let host = HostIds::canonical(host);
        for (cell, ready) in Self::said(topology, &host, report, Self::names_its_cards) {
            if let Some(record) = topology.find_slot(&cell).and_then(|slot| slot.get_mut(Self::FIELD)) {
                Coerce::extend(record, &ready.json());
            }
        }
        for (cell, ready) in Self::fresh(topology, &host, report) {
            let Some(slot) = topology.find_slot(&cell) else {
                continue;
            };
            let mut record = ready.json();
            Coerce::put(&mut record, Self::PRINT, json!(Self::print_now(fields, slot)));
            Coerce::put(&mut record, Self::BEGAN, RunEngine::kept(slot).map_or(Value::Null, |run| run.named()));
            let record = Self::under_engine(record, &RunEngine::number_of(slot));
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
        Self::against(fields, &host, &config, slot.get(BuildValues::KEY), &PeakKeep::engine_of(slot), slot)
    }

    /// A different target of the same engine ID keeps the estimate. Name the version it came from only when
    /// the engine or version is known to differ. A new measurement or a return to that target clears the note.
    pub(crate) fn for_target(app: &App, doc: &Document, slot: &Value, mut reading: Value) -> Value {
        if reading.get("state").and_then(Value::as_str) == Some("measured")
            && let Some((engine, version)) = Self::proved(slot)
            && let Some(run) = RunEngine::of_start(doc, &app.runners, slot, app.now_whole())
            && (run.engine != engine || run.version.as_deref().is_some_and(|target| target != version))
        {
            Coerce::put(&mut reading, "formerVersion", json!(version));
        }
        reading
    }

    /// The same word on `slot`'s last run, weighed against `config` with `values` on engine ID `engine_id` on machine `host` instead of
    /// the slot's own settings: `measured` only where a run of them there prints as the run kept, under that ID — by the one print `of`
    /// reads, so a draft that is the same assembly as a kept one (issue #349) is measured or stale by the very rule the group plans by,
    /// never by a second comparison of settings.
    pub fn against(
        fields: &AssemblyFields,
        host: &str,
        config: &BuildFields,
        values: Option<&Value>,
        engine_id: &str,
        slot: &Value,
    ) -> Value {
        let kept = slot.get(Self::FIELD);
        let Some(ready) = kept.and_then(RunReady::read) else {
            return json!({"state": "unmeasured"});
        };
        let state = kept.map_or("stale", |kept| Self::state_of(fields, host, config, values, engine_id, kept));
        let mut said = json!({"state": state});
        Coerce::extend(&mut said, &ready.json());
        said
    }

    /// A run a release before measured named no engine ID: each such measurement of a build kept on an ID is taken as measured under that
    /// ID (#724). The ID a build was on at its last run nobody kept, and the measurements stand as they stood, rather than go stale for a
    /// word they were never given; a build moved to another ID before this release keeps the measurement it had, as it did. Once, by its
    /// name in the document's `migrations`: a run measured after it names its ID itself, or none for a build on none. How many it named;
    /// `None` where it was done before.
    pub fn name_engines(doc: &mut Document) -> Option<usize> {
        if MigrationMarks::has(doc, Self::ENGINE_MOVE) {
            return None;
        }
        let slots = doc.get_mut("topology").and_then(|topology| topology.get_mut("serverSlots")).and_then(Value::as_object_mut);
        let mut named = 0;
        for slot in slots.into_iter().flat_map(|slots| slots.values_mut()) {
            let unnamed = slot.get(Self::FIELD).is_some_and(|record| record.is_object() && record.get(Self::ENGINE).is_none());
            if unnamed && let Some(record) = slot.get(Self::FIELD).cloned() {
                let record = Self::under_engine(record, &PeakKeep::engine_of(slot));
                named += usize::from(record.get(Self::ENGINE).is_some());
                Coerce::put(slot, Self::FIELD, record);
            }
        }
        MigrationMarks::put(doc, Self::ENGINE_MOVE);
        Some(named)
    }

    /// A run a release before kept says what it began on by the number of its engine ID alone: it is taken as begun on the version that ID
    /// names at this opening of the document. Read by the number any later, it would be the version the ID was reassigned to since. Under no
    /// name in `migrations`: a release put back keeps such runs again. How many runs it told of; of one on an ID that is gone nobody knows, and
    /// the record says so.
    fn name_versions(doc: &mut Document, runners: &RunnerRegistry) -> usize {
        let unsaid = |record: &&Value| record.is_object() && record.get(Self::BEGAN).is_none();
        let slots = Topology::slots_in(doc).into_iter().flatten();
        let said: Vec<(String, Value)> = slots
            .filter_map(|(cell, slot)| {
                let number = slot.get(Self::FIELD).filter(unsaid)?.get(Self::ENGINE).cloned().unwrap_or(Value::Null);
                let mut ran = slot.clone();
                Coerce::put(&mut ran, "engineId", number);
                let began = RunEngine::of_start(doc, runners, &ran, 0);
                Some((cell.clone(), began.map_or(Value::Null, |run| run.named())))
            })
            .collect();
        let mut topology = Topology::of(doc);
        for (cell, began) in &said {
            if let Some(record) = topology.find_slot(cell).and_then(|slot| slot.get_mut(Self::FIELD)) {
                Coerce::put(record, Self::BEGAN, began.clone());
            }
        }
        said.len()
    }

    /// `name_engines` and `name_versions` over `store`'s document, at its opening: after the move of the engine IDs, which gives a slot of
    /// before its ID, and said in the log where they named any. Whether they changed the document.
    pub fn name_engines_on(store: &Store, runners: &RunnerRegistry) -> bool {
        let (named, begun) = store.change(|doc| (Self::name_engines(doc), Self::name_versions(doc, runners)));
        if let Some(count) = named.filter(|count| *count > 0) {
            Log::line(&format!("store: the last runs kept are measured under the engine IDs their builds are kept on: {count}"));
        }
        if begun > 0 {
            Log::line(&format!("store: the last runs kept say the version their engine IDs name now: {begun}"));
        }
        named.is_some() || begun > 0
    }
}

#[cfg(not(feature = "half_one"))]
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
        let folder = TestFolder::new("measure-of-a-run");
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

    /// Issue #772 (Н046): the measurement of a run that named no card is said again with its cards, once its scout saw them. Kept as it was said first, it made a
    /// model that holds a whole card one that needs none.
    #[test]
    fn a_measurement_said_again_with_its_cards_is_completed_and_not_made_anew() {
        let folder = TestFolder::new("measure-completed");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let kept = |cell: &str| app.admin.change(|doc| Topology::of(doc).slot(cell)["lastRun"].clone());
        let cards = json!([{"card": 1, "mib": 32_412}]);
        for (cell, first) in [("c3f9a02b1", json!([])), ("c3f9a02b2", Value::Null)] {
            ServerCells::of(&app).fixture_slot("box", cell, Some(&json!({"MODEL_FILE": "m.gguf"})), None, None).unwrap();
            let tell = |at: i64, vram: &Value| {
                let ready = json!({"at": at, "healthSeconds": 42.6, "vramMiB": vram, "ramMiB": 2_048});
                FleetReads::of(&app).record(&report(cell, Some(ready)), false).unwrap();
            };
            tell(1_040, &first);
            let was = kept(cell);
            tell(1_040, &first);
            assert_eq!(kept(cell), was, "{first}: negative: the same word changes nothing");
            tell(1_040, &cards);
            let mut whole = was.clone();
            Coerce::put(&mut whole, "vramMiB", cards.clone());
            assert_eq!(kept(cell), whole, "{first}: the cards, and all the rest as it was");
            tell(1_040, &json!([{"card": 0, "mib": 1}]));
            tell(1_040, &first);
            assert_eq!(kept(cell), whole, "{first}: negative: cards once named are the measurement");
        }
        // Settings changed since the run make it the measurement of the assembly as it was, whenever its cards are named.
        let ready = |vram: Value| json!({"at": 1_200, "healthSeconds": 42.6, "vramMiB": vram, "ramMiB": 2_048});
        FleetReads::of(&app).record(&report("c3f9a02b1", Some(ready(json!([])))), false).unwrap();
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let slot = topology.find_slot("c3f9a02b1").unwrap();
            Coerce::put(slot, "config", json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "8192"}));
        });
        FleetReads::of(&app).record(&report("c3f9a02b1", Some(ready(cards.clone()))), false).unwrap();
        let word = said(&app, "c3f9a02b1");
        assert_eq!(
            (&word["state"], &word["vramMiB"]),
            (&json!("stale"), &cards),
            "negative: it is not the run of the settings after it"
        );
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
        let against = |config: &Value| {
            RunMeasure::against(&fields, "box", &BuildFields::of_value(config), None, "", &slot)["state"].clone()
        };
        assert_eq!(against(&config), RunMeasure::of(&fields, &slot)["state"], "the slot's own settings: the word `of` says");
        assert_eq!(against(&config), json!("measured"));
        let wider = json!({"RUNNER": "llama-server", "MODEL_FILE": "m/q.gguf", "CTX_SIZE": "8192"});
        assert_eq!(against(&wider), json!("stale"), "negative: another window is another run");
        let elsewhere = RunMeasure::against(&fields, "other", &BuildFields::of_value(&config), None, "", &slot);
        assert_eq!(elsewhere["state"], "stale", "negative: another machine is another run");
    }

    /// Issue #724: a run is measured under the engine ID its build is kept on, as its peak is (#712): a build moved to another engine ID
    /// is another assembly, and the run of the one before is no measurement of it — `stale`, which an on-demand group does not plan by —
    /// until a run on the new ID. A build that keeps its ID stays measured.
    #[test]
    fn a_build_moved_to_another_engine_id_has_a_stale_last_run_until_a_run_on_it() {
        let folder = TestFolder::new("measure-engine-id");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let config = json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "4096"});
        ServerCells::of(&app).fixture_slot("box", "c3f9a02b1", Some(&config), None, None).unwrap();
        let engine = |id: &str| {
            app.admin.saving(|doc| Coerce::put(Topology::of(doc).find_slot("c3f9a02b1").unwrap(), "engineId", json!(id)));
        };
        let ready = |at: i64| json!({"at": at, "healthSeconds": 20.5, "vramMiB": [{"card": 0, "mib": 9_000}], "ramMiB": 4_096});
        let reads = FleetReads::of(&app);
        engine("E40");
        reads.record(&report("c3f9a02b1", Some(ready(1_100))), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1")["state"], "measured", "the run of the engine ID it was measured under");
        engine("E41");
        assert_eq!(
            said(&app, "c3f9a02b1")["state"],
            "stale",
            "another engine ID: the run is of the build before, as after a change of settings"
        );
        reads.record(&report("c3f9a02b1", Some(ready(1_100))), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1")["state"], "stale", "negative: the run before the move said again does not mend it");
        reads.record(&report("c3f9a02b1", Some(ready(1_300))), false).unwrap();
        assert_eq!(said(&app, "c3f9a02b1")["state"], "measured", "a run on the new ID is its measurement");
        engine("E40");
        assert_eq!(said(&app, "c3f9a02b1")["state"], "stale", "negative: moved back, the run on E41 is no run of E40");
    }

    /// Issue #724: a run a release before kept named no engine ID. At the opening of its document, once, each such measurement is taken
    /// as measured under the ID its build is kept on now — the measurements stand as they stood, and none goes stale for a word it was
    /// never given; a build on no ID keeps one that names none. The move's name stays in `migrations`, and a reopening moves nothing.
    #[test]
    fn a_measurement_of_before_is_of_the_engine_id_its_build_is_kept_on_once() {
        let folder = TestFolder::new("measure-engine-move");
        let runners = crate::domain::runner::RunnerRegistry::new(&crate::domain::runner::RunnerDefaults {
            models_dir: "/m".into(),
            home: "/h".into(),
        })
        .unwrap();
        let fields = AssemblyFields::read(&runners).unwrap();
        let config = json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "4096"});
        let slot = |id: &str, engine: Option<&str>| {
            let mut slot = json!({"id": id, "hostId": "box", "config": config});
            let print = RunMeasure::print_now(&fields, &slot);
            Coerce::put(&mut slot, "lastRun", json!({"at": 900, "healthSeconds": 20.5, "ramMiB": 4_096, "of": print}));
            if let Some(engine) = engine {
                Coerce::put(&mut slot, "engineId", json!(engine));
            }
            slot
        };
        let ids = json!({"next": 3, "ids": [
            {"number": "E1", "name": null, "engine": "llama-server", "version": {"kind": "package"}, "place": 1},
            {"number": "E2", "name": null, "engine": "llama-server", "version": {"kind": "exact", "value": "b12854"}, "place": 2}]});
        let before = json!({"engineIds": ids, "migrations": ["metrics-unsaid-2026-10", "threads-placed-2026-11"],
            "topology": {"serverSlots": {"c0000000a": slot("c0000000a", Some("E2")), "c0000000b": slot("c0000000b", None)}}});
        let path = folder.path.join("admin.json");
        std::fs::write(&path, before.to_string()).unwrap();
        let store = crate::store::admin::AdminStore::open(path.clone(), 600, &runners, "20261220-120000");
        let kept =
            |store: &crate::store::admin::AdminStore, id: &str| store.read(|doc| doc["topology"]["serverSlots"][id].clone());
        let named = kept(&store, "c0000000a");
        assert_eq!(named["lastRun"]["engine"], json!("E2"), "the measurement of before is of the ID its build is kept on");
        assert_eq!(RunMeasure::proved(&named), Some(("llama-server", "b12854")), "and of the version that ID names (#760)");
        assert_eq!(RunMeasure::of(&fields, &named)["state"], "measured", "and stands measured, as it stood");
        let unnamed = kept(&store, "c0000000b");
        assert_eq!(unnamed["lastRun"].get("engine"), None, "negative: a build on no ID keeps a measurement that names none");
        assert_eq!(RunMeasure::of(&fields, &unnamed)["state"], "measured");
        let marks = store.read(|doc| doc["migrations"].clone());
        assert!(marks.as_array().unwrap().contains(&json!("last-run-engine-2026-12")), "the move's name in the list: {marks}");
        store.saving(|doc| {
            let slot = &mut doc["topology"]["serverSlots"]["c0000000a"];
            Coerce::put(slot, "engineId", json!("E1"));
        });
        store.save().unwrap();
        drop(store);
        let again = crate::store::admin::AdminStore::open(path, 600, &runners, "20261220-130000");
        let moved = kept(&again, "c0000000a");
        assert_eq!(moved["lastRun"]["engine"], json!("E2"), "negative: reopened, the move does not run again");
        assert_eq!(RunMeasure::of(&fields, &moved)["state"], "stale", "and the build moved to E1 since has a stale measurement");
    }

    /// Issue #760: a run a release before kept names its engine ID by its number alone. At the opening of the document it is taken as begun on the
    /// version that ID names then, and says it by name from there on, whatever the ID is reassigned to. Nobody knows what a run on an ID that is gone
    /// began on. A release put back keeps such runs again: every opening looks for them, and what it named is on the disk.
    #[test]
    fn a_run_of_before_says_the_version_its_engine_id_names_at_the_opening() {
        let folder = TestFolder::new("measure-version-named");
        let runners = crate::domain::runner::RunnerRegistry::new(&crate::domain::runner::RunnerDefaults {
            models_dir: "/m".into(),
            home: "/h".into(),
        })
        .unwrap();
        let slot = |id: &str, on: Value, ran: Value| {
            let run = json!({"at": 900, "healthSeconds": 20.5, "ramMiB": 4_096, "engine": ran});
            json!({"id": id, "hostId": "box", "engineId": on, "config": {"MODEL_FILE": "m.gguf"}, "lastRun": run})
        };
        let mut said = slot("c0000000d", json!("E1"), json!("E1"));
        said["lastRun"]["began"] = json!({"engine": "llama-server", "version": "b1"});
        let ids = json!({"next": 4, "ids": [
            {"number": "E1", "name": null, "engine": "llama-server", "version": {"kind": "exact", "value": "b10"}, "place": 1},
            {"number": "E2", "name": null, "engine": "llama-server", "version": {"kind": "exact", "value": "b12"}, "place": 2}]});
        let before = json!({"engineIds": ids, "migrations": [RunMeasure::ENGINE_MOVE], "topology": {"serverSlots": {
            "c0000000a": slot("c0000000a", json!("E1"), json!("E2")), "c0000000b": slot("c0000000b", json!("E1"), json!("gone")),
            "c0000000c": slot("c0000000c", Value::Null, Value::Null), "c0000000d": said,
            "c0000000e": {"id": "c0000000e", "hostId": "box", "engineId": "E1", "config": {}}}}});
        let path = folder.path.join("admin.json");
        let disk = || serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap()).unwrap();
        let open = |doc: &Value| {
            std::fs::write(&path, doc.to_string()).unwrap();
            drop(crate::store::admin::AdminStore::open(path.clone(), 600, &runners, "20261224-080000"));
            disk()
        };
        let began = |doc: &Value| {
            let slot = |cell: &str| doc["topology"]["serverSlots"][cell]["lastRun"].get("began").cloned();
            ["c0000000a", "c0000000b", "c0000000c", "c0000000d", "c0000000e"].map(slot)
        };
        let on = |version: &str| Some(json!({"engine": "llama-server", "version": version}));
        let mut doc = open(&before);
        let first = [on("b12"), Some(Value::Null), on("b10"), on("b1"), None];
        assert_eq!(
            began(&doc),
            first,
            "by its number, an ID that is gone, on no ID (its engine's first), said already, never ready"
        );
        assert_eq!(RunMeasure::proved(&doc["topology"]["serverSlots"]["c0000000a"]), Some(("llama-server", "b12")));
        assert_eq!(RunMeasure::proved(&doc["topology"]["serverSlots"]["c0000000b"]), None);
        doc["engineIds"]["ids"][1]["version"]["value"] = json!("b14");
        doc = open(&doc);
        assert_eq!(began(&doc), first, "E2 is reassigned: the runs of before it are what they were");
        doc["topology"]["serverSlots"]["c0000000d"]["lastRun"] =
            json!({"at": 1_900, "healthSeconds": 9.5, "ramMiB": 4_096, "engine": "E2"});
        assert_eq!(
            began(&open(&doc)),
            [on("b12"), Some(Value::Null), on("b10"), on("b14"), None],
            "a run a release put back kept"
        );
    }
}
