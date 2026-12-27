//! A process that takes its time to go down, as a real one does.

#![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::cells::ledger::Promises;
use crate::commands::SystemCommands;
use crate::tests::TestFolder;
use os::clock::SystemClock;
use rules::{MemoryNeed, ScopeCeiling, ScopeSizing};
use serde_json::{Map, json};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn parts_with(meminfo: &Path, proc_root: &Path) -> ProcessParts {
    ProcessParts {
        clock: Arc::new(SystemClock::new()),
        scope: Arc::new(MemoryScope::new(Arc::new(SystemCommands::default()), false)),
        patterns: Arc::new(LogPatterns::new().unwrap()),
        meminfo: meminfo.to_path_buf(),
        processes: HostProcesses::new(proc_root.to_path_buf(), Arc::new(SystemCommands::default())),
        home: "/home/scout".to_string(),
    }
}

fn process() -> CellProcess {
    CellProcess::new(parts_with(Path::new("/no/such/meminfo"), Path::new("/no/such/proc")), "c3f9a2b1")
}

#[test]
fn a_process_on_its_way_down_is_read_at_once_and_runs_until_it_is_gone_and_a_start_waits_for_that() {
    let folder = TestFolder::new("process-stop");
    let ready = folder.path.join("ready");
    let process = Arc::new(process());
    // It leaves a second after it is told to, and says when it can hear that.
    let line = format!("sleep 30 & sleeper=$!; trap 'kill $sleeper; sleep 1; exit 0' TERM; touch '{}'; wait", ready.display());
    let started = process.start_command(&line, Map::new(), None, &Map::new(), &ScopeSizing::default(), Promises::NONE);
    assert_eq!(started.get("ok"), Some(&json!(true)), "{started}");
    let limit = Instant::now() + Duration::from_secs(20);
    while !ready.exists() {
        assert!(Instant::now() < limit, "it never said it can hear");
        std::thread::sleep(Duration::from_millis(20));
    }
    let stopping = {
        let process = Arc::clone(&process);
        std::thread::spawn(move || process.stop())
    };
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        process.status().get("running"),
        Some(&json!(true)),
        "it still runs, and whoever asks hears that while the stop waits"
    );
    assert!(!stopping.is_finished(), "asked and answered while the stop went on");
    let again = process.start_command("sleep 30", Map::new(), None, &Map::new(), &ScopeSizing::default(), Promises::NONE);
    assert_eq!(again.get("ok"), Some(&json!(true)), "a start waits for the stop before it: {again}");
    assert_eq!(stopping.join().unwrap().get("ok"), Some(&json!(true)));
    assert_eq!(process.status().get("running"), Some(&json!(true)), "the new one");
    assert_eq!(process.stop().get("ok"), Some(&json!(true)));
    assert_eq!(process.status().get("running"), Some(&json!(false)));
}

/// What the scout has to say of a run stands in its log before the first word of its process, and that writes on after it.
#[test]
fn the_scout_s_words_stand_before_those_of_the_run() {
    let folder = TestFolder::new("process-log-head");
    let path = folder.path.join("command-cell.c3f9a2b1.log");
    let process = process();
    let log = RunLog::new(&path, vec!["one".to_string(), "two".to_string()]);
    let started = process.start_command(
        "echo three; exec sleep 30",
        Map::new(),
        Some(log),
        &Map::new(),
        &ScopeSizing::default(),
        Promises::NONE,
    );
    assert_eq!(started.get("ok"), Some(&json!(true)), "{started}");
    let text = || std::fs::read_to_string(&path).unwrap();
    let limit = Instant::now() + Duration::from_secs(20);
    while !text().contains("three") {
        assert!(Instant::now() < limit, "it never wrote: {}", text());
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(process.stop().get("ok"), Some(&json!(true)));
    assert_eq!(text(), "[caravan-scout] one\n[caravan-scout] two\nthree\n");
}

#[test]
fn a_cell_is_this_scout_s_when_it_says_so_or_says_nothing_of_whose() {
    let folder = TestFolder::new("process-home");
    let write = |pid: i64, environment: &str| {
        std::fs::create_dir_all(folder.path.join(pid.to_string())).unwrap();
        std::fs::write(folder.path.join(pid.to_string()).join("environ"), environment.replace(' ', "\0")).unwrap();
    };
    write(10, "A=1 CARAVAN_SCOUT_CELL=c3f9a2b1 CARAVAN_SCOUT_PORT=22007 CARAVAN_SCOUT_HOME=/home/scout Z=2");
    write(11, "CARAVAN_SCOUT_CELL=22004");
    write(12, "CARAVAN_SCOUT_CELL=c00000005 CARAVAN_SCOUT_HOME=/tmp/another");
    write(13, "CARAVAN_SCOUT_HOME=/home/scout");
    write(14, "CARAVAN_SCOUT_CELL=22003 CARAVAN_SCOUT_HOME=/home/scout");
    write(15, "CARAVAN_SCOUT_CELL=c22009 CARAVAN_SCOUT_HOME=/home/scout");
    write(16, "CARAVAN_SCOUT_CELL=not-a-name CARAVAN_SCOUT_PORT=22010");
    let processes =
        HostProcesses::new(folder.path.clone(), Arc::new(SystemCommands::default())).of_scout(Path::new("/home/scout"));
    let cell = |pid: i64| processes.cell_of(pid);
    assert_eq!(cell(10).as_deref(), Some("c3f9a2b1"), "started by this scout, known by its name");
    assert_eq!(processes.port_said(10), Some(22007), "and the port its run was leased beside it");
    assert_eq!(
        cell(11).as_deref(),
        Some("c22004"),
        "started before scouts said whose, by its port: the cell of that port's name"
    );
    assert_eq!(processes.port_said(11), Some(22004), "its mark of then is its port");
    assert_eq!(cell(14).as_deref(), Some("c22003"), "a mark of before by this scout");
    assert_eq!(cell(12), None, "another scout's: its cell is its own");
    assert_eq!(processes.port_said(12), None);
    assert_eq!(cell(13), None, "no cell");
    assert_eq!(processes.port_said(15), None, "a cell of now that says no port says none: its name is no port");
    assert_eq!(cell(16), None, "a mark that is no cell's name is no cell");
    assert_eq!(processes.owned(12), Some(true), "and it is still a scout's, for what asks only that");
    let tagged = processes.tagged_cells();
    assert_eq!(tagged.keys().map(String::as_str).collect::<Vec<_>>(), ["c22003", "c22004", "c22009", "c3f9a2b1"]);
    assert_eq!(processes.carrier("c3f9a2b1", 10), 10);
    assert_eq!(processes.carrier("c3f9a2b1", 11), 10, "a pid that carries another cell's mark is not preferred");
}

#[test]
fn a_cell_s_scope_is_a_scope_made_for_a_command_alone_and_holds_what_stands_in_it() {
    let folder = TestFolder::new("process-scope");
    let (procs, groups) = (folder.path.join("proc"), folder.path.join("groups"));
    let stands_in = |pid: i64, group: &str| {
        std::fs::create_dir_all(procs.join(pid.to_string())).unwrap();
        std::fs::write(procs.join(pid.to_string()).join("cgroup"), format!("0::{group}\n")).unwrap();
    };
    let app = "/user.slice/user-1000.slice/user@1000.service/app.slice";
    stands_in(10, &format!("{app}/run-r80aee.scope"));
    stands_in(11, &format!("{app}/caravan-scout.service"));
    stands_in(12, "/user.slice/user-1000.slice/session-3.scope");
    stands_in(13, &format!("{app}/run-rmine.scope"));
    stands_in(i64::from(std::process::id()), &format!("{app}/run-rmine.scope"));
    let group = groups.join(format!("{}/run-r80aee.scope", app.trim_start_matches('/')));
    std::fs::create_dir_all(&group).unwrap();
    std::fs::write(group.join("cgroup.procs"), "4094950\n4094951\n").unwrap();
    let processes = HostProcesses::new(procs, Arc::new(SystemCommands::default())).groups_under(groups);
    assert_eq!(
        processes.scope_of(10).unwrap().pids(),
        [4094950, 4094951],
        "whoever stands there, whatever it did to its environment"
    );
    assert!(processes.scope_of(11).is_none(), "a service's group: a cell with no limits stands in the scout's");
    assert!(processes.scope_of(12).is_none(), "a login's: nothing of a session is a cell's to lose");
    assert!(processes.scope_of(13).is_none(), "the scope the scout itself stands in");
    assert!(processes.scope_of(99).is_none(), "no such process");
    std::fs::remove_file(group.join("cgroup.procs")).unwrap();
    assert_eq!(processes.scope_of(10).unwrap().pids(), Vec::<i64>::new(), "a scope gone with its last process holds nothing");
}

#[test]
fn what_a_scope_says_of_memory_is_its_charge_against_the_ceilings_it_was_given() {
    let folder = TestFolder::new("scope-memory");
    let (procs, groups) = (folder.path.join("proc"), folder.path.join("groups"));
    let app = "/user.slice/user-1000.slice/user@1000.service/app.slice";
    // A pid that stands in a scope made for a command alone, and the folder of that scope, empty to begin with.
    let stands_in = |pid: i64, name: &str| -> std::path::PathBuf {
        std::fs::create_dir_all(procs.join(pid.to_string())).unwrap();
        std::fs::write(procs.join(pid.to_string()).join("cgroup"), format!("0::{app}/{name}\n")).unwrap();
        let scope = groups.join(format!("{}/{name}", app.trim_start_matches('/')));
        std::fs::create_dir_all(&scope).unwrap();
        scope
    };
    let filled = stands_in(10, "run-rfull.scope");
    std::fs::write(filled.join("memory.current"), "45920743424\n").unwrap();
    std::fs::write(filled.join("memory.high"), "49392123904\n").unwrap();
    std::fs::write(filled.join("memory.max"), "51939151872\n").unwrap();
    std::fs::write(filled.join("memory.events"), "low 0 high 6642355 max 0 oom 0 oom_kill 0\n").unwrap();
    std::fs::write(
        filled.join("memory.pressure"),
        "some avg10=0.00 avg60=0.00 avg300=0.00 total=131265686 full avg10=0.00 avg60=0.00 total=131262264\n",
    )
    .unwrap();
    // A cell whose runner asked for no ceiling of its own: the system says `max`, which is no ceiling, and no figure.
    let bare = stands_in(11, "run-rbare.scope");
    std::fs::write(bare.join("memory.current"), "3106480128\n").unwrap();
    std::fs::write(bare.join("memory.high"), "max\n").unwrap();
    std::fs::write(bare.join("memory.max"), "max\n").unwrap();
    // A group the system accounts no memory for at all.
    stands_in(12, "run-ramnesia.scope");
    let processes = HostProcesses::new(procs, Arc::new(SystemCommands::default())).groups_under(groups);
    assert_eq!(
        processes.scope_of(10).unwrap().memory().unwrap().json(ScopeCeiling::SAID_BY_OPERATOR),
        json!({ "chargeBytes": 45920743424_i64, "highBytes": 49392123904_i64, "maxBytes": 51939151872_i64,
                "highEvents": 6642355_i64, "stallMicros": 131265686_i64, "highSaid": "operator" }),
        "the charge, both ceilings, and how far it was pushed under them"
    );
    assert_eq!(
        processes.scope_of(11).unwrap().memory().unwrap().json(ScopeCeiling::SAID_BY_RULE),
        json!({ "chargeBytes": 3106480128_i64, "highBytes": null, "maxBytes": null, "highEvents": null, "stallMicros": null,
                "highSaid": "rule" }),
        "what the cell holds is told; the ceilings it was never given are not, and never a zero"
    );
    assert!(
        processes.scope_of(12).unwrap().memory().is_none(),
        "negative: a folder that says nothing is not a charge of nothing"
    );
}

/// The machine's figures belong to the moment of the start, not to the scout's boot (issue #203, step A1.1): a restart reads
/// the machine as it stands when the previous run is over — the read is taken after the stop that every path performs.
#[test]
fn a_restart_reads_the_machine_afresh_after_the_old_instance_is_gone() {
    let folder = TestFolder::new("process-bound");
    let meminfo = folder.path.join("meminfo");
    // sierra-pc as the A1.1 note read it: 60,46 GiB whole and 4,36 free — 57 446 MiB resident while the old cell's 45,5 GiB
    // still stood where they stood.
    let machine =
        |available_mib: i64| format!("MemTotal: {} kB\nMemAvailable: {} kB\nOther: 1 kB\n", 61_911 * 1024, available_mib * 1024);
    std::fs::write(&meminfo, machine(4_465)).unwrap();
    let process = CellProcess::new(parts_with(&meminfo, Path::new("/no/such/proc")), "c3f9a2b1");
    // The shape of the landmine against a machine held: 61 911 − 57 446 − 0 − 2 048 = 2 417 MiB — 2,36 GiB of room.
    let before = process.bound(Promises::NONE);
    assert!((before.highest_mib().unwrap() - 2_417.0).abs() < 1.0, "{before:?}");
    // The old instance is let go — the stop stands above every start, the board's own and the watchdog's alike — and the
    // machine gives its memory back; the next start's read must see that, and not the figures of the scout's boot.
    let started = process.start_command("exec sleep 30", Map::new(), None, &Map::new(), &ScopeSizing::default(), Promises::NONE);
    assert_eq!(started.get("ok"), Some(&json!(true)), "{started}");
    assert_eq!(process.stop().get("ok"), Some(&json!(true)));
    std::fs::write(&meminfo, machine(51_057)).unwrap();
    let after = process.bound(Promises::NONE);
    assert!((after.highest_mib().unwrap() - 49_009.0).abs() < 1.0, "the memory let go is room again: {after:?}");
}

/// The cell being started is no neighbour of itself (issue #203, step A1.1): what its previous run's scope still holds comes
/// off the residents; where no such scope stands — a first start, or memory already let go — there is nothing to subtract,
/// and that absence is a `None`, never a zero drawn for it.
#[test]
fn a_cell_is_no_neighbour_of_itself_at_its_restart() {
    let folder = TestFolder::new("process-own-scope");
    let (procs, groups, meminfo) = (folder.path.join("proc"), folder.path.join("groups"), folder.path.join("meminfo"));
    // The same machine and the same residents as the note; a previous run's scope is what the next test adds.
    std::fs::write(&meminfo, format!("MemTotal: {} kB\nMemAvailable: {} kB\n", 61_911 * 1024, 4_465 * 1024)).unwrap();
    let parts = |proc_root: &Path| {
        let mut parts = parts_with(&meminfo, proc_root);
        parts.processes = parts.processes.groups_under(groups.clone());
        parts
    };
    // The first start: no previous run of this cell stands in a scope — nothing of its own to subtract.
    let fresh = CellProcess::new(parts(&procs), "c3f9a2b1");
    assert_eq!(fresh.bound(Promises::NONE).own_scope_mib, None, "negative: no own footprint is an absence, not a zero");
    // The restart: the old run's process still stands in its scope while its pages drain — Basalt's 45,5 GiB, as the GPU machine had them.
    let app = "/user.slice/user-1000.slice/user@1000.service/app.slice";
    std::fs::create_dir_all(procs.join("4194001")).unwrap();
    std::fs::write(procs.join("4194001").join("environ"), "CARAVAN_SCOUT_CELL=c3f9a2b1").unwrap();
    std::fs::write(procs.join("4194001").join("cgroup"), format!("0::{app}/run-c1d2e3.scope\n")).unwrap();
    let scope = groups.join(format!("{}/run-c1d2e3.scope", app.trim_start_matches('/')));
    std::fs::create_dir_all(&scope).unwrap();
    std::fs::write(scope.join("memory.current"), format!("{}\n", 46_592_i64 * 1024 * 1024)).unwrap();
    let again = CellProcess::new(parts(&procs), "c3f9a2b1");
    let bound = again.bound(Promises::NONE);
    assert_eq!(bound.own_scope_mib, Some(46_592.0), "the charge of its own scope, in the same MiB as the residents");
    // The landmine, unarmed: not the 2 417 MiB of room that counting the cell among its neighbours would give, but the
    // 49 009 MiB (≈47,9 GiB) of machine that is left beside everyone else's memory.
    assert!((bound.highest_mib().unwrap() - 49_009.0).abs() < 1.0, "{bound:?}");
}

/// Issue #192, the half of the field the machine keeps: a launch writes the figure its scope was drawn at beside its own words,
/// so the restart after a crash repeats that ceiling and not the shares the machine would hand out today. The numbers themselves
/// are `rules`'s (`ScopeCeiling`, `ScopeSizing`); what this test pins is that a start of `CellProcess` keeps them with the launch.
#[test]
fn a_ceiling_the_operator_named_travels_with_the_launch_it_sized() {
    let folder = TestFolder::new("process-named-ceiling");
    let meminfo = folder.path.join("meminfo");
    std::fs::write(&meminfo, format!("MemTotal: {} kB\nMemAvailable: {} kB\n", 61_911 * 1024, 51_057 * 1024)).unwrap();
    let process = CellProcess::new(parts_with(&meminfo, Path::new("/no/such/proc")), "c3f9a2b1");
    let sizing = ScopeSizing { need: MemoryNeed::promised(8_192.0), named_high_mib: Some(46.0 * 1024.0) };
    let started = process.start_command("exec sleep 30", Map::new(), None, &Map::new(), &sizing, Promises::NONE);
    assert_eq!(started.get("ok"), Some(&json!(true)), "{started}");
    let spec = process.launch_spec().unwrap();
    assert_eq!(spec["namedHighMiB"], 47_104, "the operator's 46 GiB, in the MiB the launch counts in");
    // A restart repeats this launch: it reads its sizing back from the kept launch, and the ceiling it draws is the one it drew
    // first — whose figure it is comes with it, which is what the card and the log read (`memory.highSaid`).
    let again = ScopeSizing::repeated(&spec);
    assert_eq!(again, sizing, "the same pair, read back whole");
    assert_eq!(again.high_said(), ScopeCeiling::SAID_BY_OPERATOR, "and said as the operator's own number");
    // A launch of nobody's number keeps no key of it, and its restart says whose ceiling it is the other way.
    let plain = CellProcess::new(parts_with(&meminfo, Path::new("/no/such/proc")), "c3f9a2b2");
    plain.start_command("exec sleep 30", Map::new(), None, &Map::new(), &ScopeSizing::default(), Promises::NONE);
    let spec = plain.launch_spec().unwrap();
    assert!(!spec.as_object().unwrap().contains_key(ScopeSizing::NAMED_HIGH_KEY), "an absence is not written as a figure");
    assert_eq!(ScopeSizing::repeated(&spec).high_said(), ScopeCeiling::SAID_BY_RULE);
    plain.stop();
    process.stop();
}

/// Issue #203 step A3b: a restart whose need no longer stands under the machine's bound is refused before the process is
/// made, in the very words the request is refused by — the watchdog hears the same answer it would hear from the board's
/// start, and the cell keeps the reason as its last error, where the crash note and the board's card read it. The quiet
/// restart loop into a bound the machine cannot lift is the death cycle of step A1.1 brought back by the scout's own hand;
/// the watchdog's burst rule ends the tries, and the card says why.
#[test]
fn a_relaunch_the_machine_cannot_hold_is_refused_in_the_starting_words() {
    let folder = TestFolder::new("process-relaunch-refused");
    let meminfo = folder.path.join("meminfo");
    let machine =
        |available_mib: i64| format!("MemTotal: {} kB\nMemAvailable: {} kB\nOther: 1 kB\n", 61_911 * 1024, available_mib * 1024);
    std::fs::write(&meminfo, machine(51_057)).unwrap();
    let process = CellProcess::new(parts_with(&meminfo, Path::new("/no/such/proc")), "c3f9a2b1");
    // The run beside room to spare: 23 GiB of need stood under the 47,9 GiB this machine gave it then.
    let need = MemoryNeed {
        weights_mib: 1_024.0,
        kv_mib: Some(22_528.0),
        buffers_mib: Some(0.0),
        draft_mib: Some(0.0),
        experts_mib: Some(0.0),
        placed: false,
        cache_mib: Some(0.0),
    };
    let sizing = ScopeSizing { need, named_high_mib: None };
    let started = process.start_command("exec sleep 30", Map::new(), None, &Map::new(), &sizing, Promises::NONE);
    assert_eq!(started.get("ok"), Some(&json!(true)), "{started}");
    assert_eq!(process.stop().get("ok"), Some(&json!(true)));
    // The machine is held by others in the minute before the restart — the bound falls to 2,4 GiB under the same need.
    std::fs::write(&meminfo, machine(4_465)).unwrap();
    let refused = process.relaunch(Promises::NONE);
    let words = "no room on this machine for a cell that needs 24.0 GiB: what is left of its memory beside residents and promises is 2.4 GiB — this start is refused (issue #203)";
    assert_eq!(
        refused,
        json!({"ok": false, "error": words}),
        "the watchdog hears the refusal the request is answered with: {refused}"
    );
    assert_eq!(process.status().get("lastError"), Some(&json!(words)), "and the cell keeps the reason where the card reads it");
    assert_eq!(process.status().get("running"), Some(&json!(false)), "negative: no process was made for a refused restart");
}

/// Issue #316: a restart of a cell whose runner promises nothing is refused before the process is made when the machine has less than
/// a GiB free for it beside the reserve, in the words the start is refused with — the watchdog brought Basalt back four times into a
/// machine another engine held, and each try only crashed. With room, the restart goes on.
#[test]
fn a_relaunch_of_no_promise_on_a_full_machine_is_refused_in_the_starting_words() {
    let folder = TestFolder::new("process-relaunch-no-room");
    let meminfo = folder.path.join("meminfo");
    let machine = |available_mib: i64| format!("MemTotal: {} kB\nMemAvailable: {} kB\n", 61_916 * 1024, available_mib * 1024);
    std::fs::write(&meminfo, machine(40_000)).unwrap();
    let process = CellProcess::new(parts_with(&meminfo, Path::new("/no/such/proc")), "c3f9a2b2");
    let started = process.start_command("exec sleep 30", Map::new(), None, &Map::new(), &ScopeSizing::default(), Promises::NONE);
    assert_eq!(started.get("ok"), Some(&json!(true)), "{started}");
    assert_eq!(process.stop().get("ok"), Some(&json!(true)));
    // Another engine takes the machine in the minute before the restart: 2 500 MiB available, 452 beside the reserve.
    std::fs::write(&meminfo, machine(2_500)).unwrap();
    let refused = process.relaunch(Promises::NONE);
    let words = "an engine that promises no memory has 0.4 GiB free on this machine beside what runs there and the cells still loading, 2.0 GiB kept free, less than the 1.0 GiB such an engine is given at least — this start is refused (issue #316)";
    assert_eq!(refused, json!({"ok": false, "error": words}), "{refused}");
    assert_eq!(process.status().get("running"), Some(&json!(false)), "negative: no process was made for a refused restart");
    std::fs::write(&meminfo, machine(8_000)).unwrap();
    let again = process.relaunch(Promises::NONE);
    assert_eq!(again.get("ok"), Some(&json!(true)), "with room the restart goes on: {again}");
    assert_eq!(process.stop().get("ok"), Some(&json!(true)));
}
