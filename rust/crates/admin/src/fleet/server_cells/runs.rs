//! When each assembly last stopped, as this controller hears its machine's reports (issue #158, the owner: «а ещё у остановленных — хотел
//! бы видеть дату "когда их последний раз останавливали"»). A run ends where a report of its machine no longer names it running or on its
//! way: a stop asked from the board, a crash, a start that failed, a machine that went down — all heard in one place, the same way. What was
//! heard is kept with the assembly, in its slot (`runs`), so it outlives a restart of the controller and of the scout; the board says it of a
//! stopped assembly (`last_stop`).
//!
//! The moment is this controller's clock at the first report that no longer names the run: within one report of the stop — 5 s while a
//! board is open, a minute without. Only while the machine was heard steadily (`HostRecord::liveness`): a run that ended while its machine
//! was silent, or while this controller did not run, ended at a moment nobody heard, and is kept so — never as the moment its machine came
//! back. A run heard to begin makes the stop before it no answer any more, until the next stop is heard.
//!
//! Since issue #737 the controller keeps a record of every run (`fleet/machine_runs.rs`), and the row of an assembly says its last one by it
//! (`LastStops`). The slot reckons no end of a process by itself: it takes the one that record says. Its own is the end of a start that came to no
//! process, which is no run there and a failure here; and its word is the row's where the record knows no run of the assembly, or nothing of the
//! moment of a later stop: a release that keeps no such record heard it.

use super::*;
use crate::domain::host::HostRecord;
use crate::domain::run_lines::End;
use crate::fleet::start_refusal::StartRefusal;

/// What a report says of a cell's run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Run {
    /// It runs, or its start is on its way.
    Up,
    /// Its start failed or its process died: the scout keeps it as an error.
    Failed,
}

/// The runs of the assemblies, as their slots keep them: `{since, state, stoppedAt}`.
/// - `since`: the moment this controller began keeping them, the slot's making. A slot made before, or for a cell a scout kept before this
///   controller heard of it, has none: what it did before is nobody's.
/// - `state`: what was last heard — "running" (a run began), "stopped" (it ended at `stoppedAt`), "lost" (it ended at a moment not heard).
pub struct AssemblyRuns;

impl AssemblyRuns {
    /// The slot's field.
    pub(super) const FIELD: &'static str = "runs";
    /// What a scout says of a cell whose process ended by a fall.
    pub const CRASHED: &'static str = "crashed";
    /// The phases of a start on its way: a cell in one of them has a run as surely as a running one (the scout's cells/view.rs).
    const STARTING: [&'static str; 3] = ["resolving", "downloading", "loading"];

    /// The record of a slot made now: every run of it is this controller's to hear, so one with none heard never started.
    pub fn made(slot: &mut Value, now: i64) {
        Coerce::put(slot, Self::FIELD, json!({"since": now}));
    }

    /// A slot made for a cell its scout kept before this controller heard of it: what it did before is not known here.
    pub fn unheard(slot: &mut Value) {
        Coerce::take(slot, Self::FIELD);
    }

    /// The cells a report names, each by its id: its `llamaNodes`, or the one `llamaNode` of a record from before them. A node that names
    /// no cell is none. The loads it heard fail are read off the same nodes (fleet/load_failures.rs).
    pub fn nodes(record: &Value) -> Vec<(String, &Value)> {
        let nodes: Vec<&Value> = match record.get("llamaNodes").and_then(Value::as_array) {
            Some(nodes) if !nodes.is_empty() => nodes.iter().collect(),
            _ => record.get("llamaNode").into_iter().collect(),
        };
        nodes.into_iter().filter_map(|node| Some((ServerCells::node_cell(node)?, node))).collect()
    }

    /// Cell `cell` in a machine's `record`; none where the record does not name it.
    pub(crate) fn node<'record>(record: &'record Value, cell: &str) -> Option<&'record Value> {
        Self::nodes(record).into_iter().find_map(|(id, node)| (id == cell).then_some(node))
    }

    /// Cell `cell` of a machine's `record` said as `node` says it, or, for none, named no more; its other cells stay as they are (#772).
    pub(super) fn say(record: &mut Value, cell: &str, node: Option<&Value>) {
        if Self::node(record, cell) == node {
            return;
        }
        let others = Self::nodes(record).into_iter().filter(|(id, _)| id != cell).map(|(_, other)| other);
        let nodes: Vec<Value> = others.chain(node).cloned().collect();
        // The one node beside the list is its first, as a report has it: what is read of a record of an empty list.
        Coerce::put(record, "llamaNode", nodes.first().cloned().unwrap_or_else(|| json!({})));
        Coerce::put(record, "llamaNodes", Value::Array(nodes));
    }

    /// Whether a report names this node's start failed, or its process dead: the scout keeps it as an error. A phase that says nothing over
    /// a refusal is an error, as the board reads it (topology/server.rs `live_row_of`).
    pub fn failed(node: &Value) -> bool {
        let phase = Coerce::text(node.get("phase"));
        phase == "error" || (phase.is_empty() && !Coerce::stripped(node.get("lastError")).is_empty())
    }

    /// Whether a report names a failure of this node the report before it did not: a cell failed now and not before, or failed again —
    /// its words or its crash note are other ones.
    pub fn newly_failed(before: Option<&Value>, node: &Value) -> bool {
        Self::failed(node)
            && before.is_none_or(|old| {
                !Self::failed(old) || old.get("lastError") != node.get("lastError") || old.get("crash") != node.get("crash")
            })
    }

    /// Whether a report names this node with a run that holds its machine: running, or its start on its way, and not failed. What holds
    /// the cards of an on-demand group is read by this rule too (issue #333).
    pub fn up(node: &Value) -> bool {
        let phase = Coerce::text(node.get("phase"));
        !Self::failed(node) && (Coerce::truthy(node.get("running")) || Self::STARTING.contains(&phase.as_str()))
    }

    /// The cells machine `host` names with a run, by its last report.
    pub fn up_on(doc: &crate::store::base::Document, host: &str) -> BTreeSet<String> {
        let records = Topology::hosts_in(doc).into_iter().flatten().filter(|(id, _)| HostIds::canonical(id) == host);
        let nodes = records.flat_map(|(_, record)| Self::nodes(record));
        nodes.filter(|(_, node)| Self::up(node)).map(|(cell, _)| cell).collect()
    }

    /// How many starts of this node in a row did not take, the last of them among them, until one gets ready: its scout counts them
    /// (`crash.failedInRow`, issue #755). One of before says which start it owes the cell, the one after them.
    pub fn falls(node: &Value) -> i64 {
        let said = |key: &str| node.get("crash").and_then(|crash| crash.get(key)).and_then(Value::as_i64);
        // absent-ok: a node of no crash fell at no start.
        said("failedInRow").or_else(|| said("retryTry").map(|start| start - 1)).unwrap_or(0)
    }

    /// How many times this node fell since anybody asked its machine for a start: as its scout counts them (`crash.count`), and the fall it is yet to look at.
    fn fallen(node: &Value) -> i64 {
        // absent-ok: a node of no crash fell at no start.
        let counted = node.get("crash").and_then(|crash| crash.get("count")).and_then(Value::as_i64).unwrap_or(0);
        counted + i64::from(Self::just_fell(node))
    }

    /// Whether the machine of this node made its last run by itself after a fall. Of a run that fell the last fall is its own (#793).
    pub fn raised(node: &Value) -> bool {
        Self::fallen(node) > i64::from(Self::failed(node))
    }

    /// Whether `node` names the very fall `before` named, with what its watchdog makes of it (#793).
    pub fn same_fall(before: &Value, node: &Value) -> bool {
        Self::just_fell(before) && Self::fallen(before) == Self::fallen(node)
    }

    /// A report's `node` with the word that its process ended by a fall, where its scout says so in `raw`: no word at all of any other, as before there
    /// was one.
    pub fn said_in(mut node: Value, raw: &Value) -> Value {
        if Coerce::truthy(raw.get(Self::CRASHED)) {
            Coerce::put(&mut node, Self::CRASHED, json!(true));
        }
        node
    }

    /// Whether the process of this node died a moment ago and its scout has not looked at that yet: its watchdog looks every 2 s, and says only then
    /// which start it owes the cell (`crash.retryTry`), or that it leaves the cell down (`gaveUp`). Until then the note, where there is one, is of the
    /// fall before. A start that came to no process crashed nowhere, and nobody owes it another.
    pub fn just_fell(node: &Value) -> bool {
        let ruled = |key: &str| node.get("crash").is_some_and(|note| Coerce::truthy(note.get(key)));
        Coerce::truthy(node.get(Self::CRASHED)) && !ruled("retryTry") && !ruled("gaveUp")
    }

    /// Whether the machine of this node starts it again by itself after a fall: it said which start it owes, or is yet to look at the fall. The groups
    /// wait for that start, and the board says that it comes up (issue #772).
    pub fn owed(node: &Value) -> bool {
        node.get("crash").is_some_and(|note| Coerce::truthy(note.get("retryTry"))) || Self::just_fell(node)
    }

    /// Whether a process of this node's last start ran, and is over: its machine says of such a one whether it crashed, and nothing of a start that came to no
    /// process (issue #787).
    pub fn ran(node: &Value) -> bool {
        [Self::CRASHED, "crash"].iter().any(|word| node.get(*word).is_some_and(|said| !said.is_null()))
    }

    /// What this node failed of, in its machine's words. Where the controller refused to let the machine bring it back, the scout writes that refusal behind
    /// the reason, in English and by the numbers of the cell and its group. The reason alone is meant then: the refusal stands in `crash.refused` with the key
    /// of its words (#772).
    pub fn why_failed(node: &Value) -> String {
        let refused = node.get("crash").filter(|note| Coerce::truthy(note.get("refused")));
        Coerce::stripped(refused.map_or_else(|| node.get("lastError"), |note| note.get("reason")))
    }

    /// Each cell a report names with a run, by its id: up or failed. A cell it names with neither has none.
    fn heard(record: &Value) -> BTreeMap<String, Run> {
        Self::nodes(record)
            .into_iter()
            .filter_map(|(cell, node)| {
                let run = if Self::failed(node) {
                    Run::Failed
                } else if Self::up(node) {
                    Run::Up
                } else {
                    return None;
                };
                Some((cell, run))
            })
            .collect()
    }

    /// What changed between two reports of machine `host` — `previous` the record before, `report` the new one — kept at `now` in the slots of
    /// its cells. `ttl`: how long a machine may be silent and still be heard steadily. `over`: how the runs that this report no longer names ended,
    /// by their cells.
    pub fn follow(
        topology: &mut Topology,
        host: &str,
        (previous, report): (&Value, &Value),
        (now, ttl): (i64, i64),
        over: &BTreeMap<String, End>,
    ) {
        let (before, after) = (Self::heard(previous), Self::heard(report));
        // The stop's moment is this report's while the report before it was heard in time; else it is the moment its machine came back.
        let steady = HostRecord::liveness(previous, now, ttl).0 == "online";
        let host = HostIds::canonical(host);
        let cells: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
        for cell in cells {
            let (was, is) = (before.get(cell).copied(), after.get(cell).copied());
            // A start that failed between the two reports both began and ended there.
            let failed_at_once = was.is_none() && is == Some(Run::Failed);
            let began = (is == Some(Run::Up) && was != Some(Run::Up)) || failed_at_once;
            let ended = (was == Some(Run::Up) && is != Some(Run::Up)) || failed_at_once;
            if !began && !ended {
                continue;
            }
            let Some(slot) = topology.find_slot(cell) else {
                continue;
            };
            if HostIds::canonical(&Coerce::stripped(slot.get("hostId"))) != host {
                continue;
            }
            // A run that began answers the refusal of a start before it: its row no longer says why it does not stand (issue #346).
            if began && is == Some(Run::Up) {
                StartRefusal::erase(slot);
            }
            let Some(runs) = Self::record_of(slot) else {
                continue;
            };
            if began {
                runs.insert("state".to_string(), json!("running"));
                runs.shift_remove("stoppedAt");
            }
            let stopped = over.get(cell).map_or(steady.then_some(now), |end| end.heard.then_some(end.at));
            if let Some(at) = stopped.filter(|_| ended) {
                runs.insert("state".to_string(), json!("stopped"));
                runs.insert("stoppedAt".to_string(), json!(at));
            } else if ended {
                runs.insert("state".to_string(), json!("lost"));
                runs.shift_remove("stoppedAt");
            }
        }
    }

    /// The slot's record of its runs, made a map where it is none; none for a slot that is no map.
    fn record_of(slot: &mut Value) -> Option<&mut Map<String, Value>> {
        let record = slot.as_object_mut()?.entry(Self::FIELD.to_string()).or_insert_with(|| json!({}));
        if !record.is_object() {
            *record = json!({});
        }
        record.as_object_mut()
    }

    /// The board's word on an assembly's last stop: `{state: "known", at}` — its last run ended then, as heard; `{state: "never"}` — this
    /// controller made it and heard no run of it; `{state: "unknown"}` — anything else: a slot older than the record, a run that ended unheard,
    /// a run heard to begin and not to end.
    pub fn last_stop(slot: &Value) -> Value {
        let runs = slot.get(Self::FIELD).filter(|runs| runs.is_object());
        let state = runs.and_then(|runs| runs.get("state")).and_then(Value::as_str);
        let at = runs.and_then(|runs| runs.get("stoppedAt")).and_then(Value::as_i64);
        match (state, at) {
            (Some("stopped"), Some(at)) => json!({"state": "known", "at": at}),
            (None, _) if runs.is_some_and(|runs| runs.get("since").is_some()) => json!({"state": "never"}),
            _ => json!({"state": "unknown"}),
        }
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::fleet::reports::FleetReads;
    use crate::tests::{HandClock, TestApp, TestFolder};

    /// A report of machine `box` naming its cells: (id, running, phase, lastError).
    fn report(cells: &[(&str, bool, &str, &str)]) -> Value {
        let nodes: Vec<Value> = cells
            .iter()
            .map(|(id, running, phase, error)| json!({"id": id, "running": running, "phase": phase, "lastError": error}))
            .collect();
        json!({"host": {"id": "box", "name": "Box"}, "llamaNodes": nodes})
    }

    /// What the board says of cell `id`'s last stop.
    fn said(app: &App, id: &str) -> Value {
        AssemblyRuns::last_stop(&app.admin.change(|doc| Topology::of(doc).slot(id)))
    }

    /// A slot of `box` made the way the board makes one now, and one older than the record of runs.
    fn slots(app: &App) -> (&'static str, &'static str) {
        let made =
            ServerCells::of(app).fixture_slot("box", "c3f9a02b1", Some(&json!({"MODEL_FILE": "m.gguf"})), None, None).unwrap();
        assert_eq!(made["runs"], json!({"since": 1_000}), "a slot made now keeps its runs from its making");
        let old = json!({"id": "c22007", "hostId": "box", "config": {"MODEL_FILE": "m.gguf"}});
        app.admin.saving(|doc| Topology::of(doc).put_slot("c22007", old));
        ("c3f9a02b1", "c22007")
    }

    /// Issue #787: a start that came to no process says no end of one.
    #[test]
    fn a_process_of_a_start_ran_where_its_machine_says_how_it_ended() {
        for (node, ran) in [
            (json!({"phase": "downloading"}), false),
            (json!({"phase": "error", "lastError": "model file not found"}), false),
            (json!({"exitCode": 0, "crashed": false}), true),
            // One its scout took over and did not start itself: no exit code of it is seen.
            (json!({"exitCode": null, "crashed": true}), true),
            // The machine's own start after a fall came to none, and the run before it did.
            (json!({"phase": "error", "crash": {"count": 1, "startFailed": "model file not found"}}), true),
        ] {
            assert_eq!(AssemblyRuns::ran(&node), ran, "{node}");
        }
    }

    #[test]
    fn a_stop_heard_from_a_steady_machine_is_kept_with_its_moment() {
        let folder = TestFolder::new("runs-stop");
        let clock = HandClock::at(1_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let (fresh, old) = slots(&app);
        let reads = FleetReads::of(&app);
        assert_eq!(said(&app, fresh), json!({"state": "never"}), "made here, no run heard: it never ran");
        assert_eq!(said(&app, old), json!({"state": "unknown"}), "negative: older than the record — what it did is nobody's");
        reads.record(&report(&[]), false).unwrap();
        clock.pass(5);
        reads.record(&report(&[(fresh, false, "loading", ""), (old, true, "running", "")]), false).unwrap();
        assert_eq!(said(&app, fresh), json!({"state": "unknown"}), "a run began: no stop heard since");
        clock.pass(5);
        reads.record(&report(&[(fresh, true, "running", "")]), false).unwrap();
        assert_eq!(said(&app, old), json!({"state": "known", "at": 1_010}), "its run gone from the report: stopped then");
        assert_eq!(said(&app, fresh), json!({"state": "unknown"}), "negative: one still running has no stop to say");
        clock.pass(5);
        reads.record(&report(&[(fresh, false, "error", "exit 1"), (old, false, "", "")]), false).unwrap();
        assert_eq!(
            said(&app, fresh),
            json!({"state": "known", "at": 1_015}),
            "a crash ends the run too: it stopped running then"
        );
        assert_eq!(
            said(&app, old),
            json!({"state": "known", "at": 1_010}),
            "negative: a cell named idle starts no run and ends none"
        );
        clock.pass(5);
        reads.record(&report(&[(old, false, "", "")]), false).unwrap();
        assert_eq!(
            said(&app, fresh),
            json!({"state": "known", "at": 1_015}),
            "negative: a failed cell cleared away ends nothing more"
        );
    }

    #[test]
    fn a_run_that_began_again_makes_the_stop_before_it_no_answer_until_it_ends() {
        let folder = TestFolder::new("runs-again");
        let clock = HandClock::at(1_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let (fresh, _) = slots(&app);
        let reads = FleetReads::of(&app);
        reads.record(&report(&[(fresh, true, "running", "")]), false).unwrap();
        clock.pass(5);
        reads.record(&report(&[]), false).unwrap();
        assert_eq!(said(&app, fresh), json!({"state": "known", "at": 1_005}));
        clock.pass(5);
        reads.record(&report(&[(fresh, false, "resolving", "")]), false).unwrap();
        assert_eq!(
            said(&app, fresh),
            json!({"state": "unknown"}),
            "negative: the stop before a new run is not its last one any more"
        );
        let kept = app.admin.change(|doc| Topology::of(doc).slot(fresh))["runs"].clone();
        assert_eq!(
            kept,
            json!({"since": 1_000, "state": "running"}),
            "the slot keeps what was heard: a run began, and no stop since"
        );
        clock.pass(60);
        reads.record(&report(&[]), false).unwrap();
        assert_eq!(said(&app, fresh), json!({"state": "known", "at": 1_070}), "the new run's end is the last stop");
        clock.pass(5);
        reads.record(&report(&[(fresh, false, "error", "no such model")]), false).unwrap();
        assert_eq!(
            said(&app, fresh),
            json!({"state": "known", "at": 1_075}),
            "a start that failed between two reports began and ended there"
        );
    }

    #[test]
    fn a_run_that_ended_while_nobody_heard_has_no_moment() {
        let folder = TestFolder::new("runs-unheard");
        let clock = HandClock::at(1_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let (fresh, old) = slots(&app);
        let reads = FleetReads::of(&app);
        reads.record(&report(&[(fresh, true, "running", ""), (old, true, "running", "")]), false).unwrap();
        clock.pass(180);
        reads.record(&report(&[(old, true, "running", "")]), false).unwrap();
        assert_eq!(
            said(&app, fresh),
            json!({"state": "known", "at": 1_180}),
            "heard within the machine's time to report: steady"
        );
        clock.pass(181);
        reads.record(&report(&[]), false).unwrap();
        assert_eq!(
            said(&app, old),
            json!({"state": "unknown"}),
            "negative: the machine was silent — not the moment it came back"
        );
        app.admin.save().unwrap();
        drop(app);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        assert_eq!(said(&app, fresh), json!({"state": "known", "at": 1_180}), "a stop heard outlives the controller's restart");
        let reads = FleetReads::of(&app);
        reads.record(&report(&[(fresh, true, "running", "")]), false).unwrap();
        app.admin.save().unwrap();
        drop(app);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        clock.pass(5);
        FleetReads::of(&app).record(&report(&[]), false).unwrap();
        assert_eq!(
            said(&app, fresh),
            json!({"state": "unknown"}),
            "negative: a run that ended while the controller was down has no moment"
        );
    }

    #[test]
    fn only_a_slot_of_the_machine_that_reports_takes_its_runs() {
        let folder = TestFolder::new("runs-machine");
        let clock = HandClock::at(1_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let elsewhere = json!({"id": "c22030", "hostId": "far", "runs": {"since": 900}});
        app.admin.saving(|doc| Topology::of(doc).put_slot("c22030", elsewhere));
        let reads = FleetReads::of(&app);
        reads.record(&report(&[("c22030", true, "running", "")]), false).unwrap();
        clock.pass(5);
        reads.record(&report(&[]), false).unwrap();
        assert_eq!(said(&app, "c22030"), json!({"state": "never"}), "negative: another machine's report is not its cell's run");
        let kept = KeptCells::of(&app).adopt("box", Some(&json!({"c4a4a4a4a": {"config": {"MODEL_FILE": "k.gguf"}}}))).unwrap();
        assert_eq!(kept, ["c4a4a4a4a"]);
        assert_eq!(
            said(&app, "c4a4a4a4a"),
            json!({"state": "unknown"}),
            "a cell its scout kept before: what it did is not known here"
        );
    }

    #[test]
    fn the_board_s_word_reads_only_what_was_heard() {
        let word = |runs: Value| AssemblyRuns::last_stop(&json!({"runs": runs}));
        assert_eq!(word(json!({"state": "stopped", "stoppedAt": 5})), json!({"state": "known", "at": 5}));
        assert_eq!(word(json!({"since": 1})), json!({"state": "never"}));
        assert_eq!(word(json!({"since": 1, "state": "running"})), json!({"state": "unknown"}), "negative: a run heard to begin");
        assert_eq!(word(json!({"since": 1, "state": "lost"})), json!({"state": "unknown"}), "negative: an end not heard");
        assert_eq!(
            word(json!({"state": "stopped"})),
            json!({"state": "unknown"}),
            "negative: a stop with no moment is no moment"
        );
        assert_eq!(word(json!("x")), json!({"state": "unknown"}), "negative: a record that is no map");
        assert_eq!(AssemblyRuns::last_stop(&json!({})), json!({"state": "unknown"}), "negative: no record at all");
    }
}
