//! The peak of a run (issue #712), on a machine of the test's own (`ReadyRig`): a real process this scout launched, a sleep, a
//! scope of the kernel's laid for it in the test's folder with the `memory.peak` the kernel keeps, and `nvidia-smi` saying what the
//! run holds on the second of two cards. The clock is in the test's hand: a sample is taken when the test lets five seconds pass.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::cells::ready::tests::{CELL, ReadyRig};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

const MIB: i64 = 1 << 20;

/// The scope of the kernel's the run of `pid` stands in, laid in the rig's folder: a group made for one command, as a cell's is.
fn lay_scope(rig: &ReadyRig, pid: i64) -> PathBuf {
    let procs = rig.folder.path.join("proc").join(pid.to_string());
    std::fs::create_dir_all(&procs).unwrap();
    std::fs::write(procs.join("cgroup"), "0::/app/run-peak.scope\n").unwrap();
    let scope = rig.folder.path.join("cgroup/app/run-peak.scope");
    std::fs::create_dir_all(&scope).unwrap();
    scope
}

/// What the kernel says the group held at most, in MiB.
fn kernel_says(scope: &std::path::Path, mib: i64) {
    std::fs::write(scope.join("memory.peak"), format!("{}\n", mib * MIB)).unwrap();
}

#[test]
fn a_run_is_watched_from_its_launch_and_its_peak_only_rises() {
    let rig = ReadyRig::new("peak-rises");
    let watch = PeakWatch::new(Arc::clone(&rig.cells));
    let pid = rig.started();
    let scope = lay_scope(&rig, pid);
    kernel_says(&scope, 40_960);
    assert_eq!(rig.view().get("peak"), None, "negative: no sample, no word");
    watch.tick();
    assert_eq!(
        rig.view()["peak"],
        json!({"ramMiB": 40_960, "ramAt": 1_000, "vramMiB": [{"card": 1, "mib": 31_000, "at": 1_000}]}),
        "the run is still loading, and its memory and its card are already told, by the board's number of the card"
    );
    rig.tools.used_mib.store(20_000, Ordering::SeqCst);
    kernel_says(&scope, 43_008);
    rig.clock.pass(5);
    watch.tick();
    assert_eq!(
        rig.view()["peak"],
        json!({"ramMiB": 43_008, "ramAt": 1_005, "vramMiB": [{"card": 1, "mib": 31_000, "at": 1_000}]}),
        "the memory rose and took the moment; the card is lower now and keeps what it held at most, and when"
    );
    rig.stop();
    assert_eq!(rig.view().get("peak"), None, "negative: a stopped cell says no run's peak");
}

/// Issue #761: the cards and what their processes hold are one look now, and it is kept no longer than the watch rests: no turn reads the figure of the one
/// before.
#[test]
fn each_turn_sees_what_the_run_took_since_the_turn_before() {
    let rig = ReadyRig::new("peak-each-turn");
    let watch = PeakWatch::new(Arc::clone(&rig.cells));
    rig.started();
    let turn = |mib: i64| {
        rig.tools.used_mib.store(mib, Ordering::SeqCst);
        rig.clock.pass(PeakWatch::EVERY.as_secs());
        watch.tick();
        rig.view()["peak"]["vramMiB"][0]["mib"].clone()
    };
    assert_eq!([20_000, 20_500, 21_000, 21_500].map(turn), [20_000, 20_500, 21_000, 21_500].map(|mib| json!(mib)));
    rig.stop();
}

#[test]
fn a_figure_that_did_not_come_is_none_never_nothing() {
    let rig = ReadyRig::new("peak-unread");
    let watch = PeakWatch::new(Arc::clone(&rig.cells));
    let pid = rig.started();
    watch.tick();
    assert_eq!(
        rig.view()["peak"],
        json!({"ramMiB": null, "ramAt": null, "vramMiB": [{"card": 1, "mib": 31_000, "at": 1_000}]}),
        "a run in no scope of the kernel's has no memory told, which is not 0"
    );
    let scope = lay_scope(&rig, pid);
    std::fs::write(scope.join("memory.current"), "1\n").unwrap();
    rig.clock.pass(5);
    watch.tick();
    assert_eq!(
        rig.view()["peak"]["ramMiB"],
        Value::Null,
        "negative: a scope with no `memory.peak` (a kernel before 5.19) is still none"
    );
    kernel_says(&scope, 100);
    rig.tools.no_cards.store(true, Ordering::SeqCst);
    rig.clock.pass(5);
    watch.tick();
    assert_eq!(
        rig.view()["peak"],
        json!({"ramMiB": 100, "ramAt": 1_010, "vramMiB": [{"card": 1, "mib": 31_000, "at": 1_000}]}),
        "negative: cards that are not read now take back nothing of what they held before"
    );
    rig.stop();
}

#[test]
fn nothing_read_at_all_is_no_peak() {
    let rig = ReadyRig::new("peak-mute");
    let watch = PeakWatch::new(Arc::clone(&rig.cells));
    rig.started();
    rig.tools.mute.store(true, Ordering::SeqCst);
    watch.tick();
    assert_eq!(rig.view().get("peak"), None, "negative: no scope and no cards read is no word, not a peak of none");
    assert!(rig.cells.table.at(CELL).facts().peak.is_none());
    rig.stop();
}

#[test]
fn a_run_that_holds_nothing_on_a_card_says_no_card() {
    let rig = ReadyRig::new("peak-no-card");
    let watch = PeakWatch::new(Arc::clone(&rig.cells));
    let pid = rig.started();
    rig.tools.used_mib.store(0, Ordering::SeqCst);
    watch.tick();
    assert_eq!(
        rig.view().get("peak"),
        None,
        "negative: a card machine and a run on none of its cards is no peak, not an empty list of cards"
    );
    kernel_says(&lay_scope(&rig, pid), 100);
    rig.clock.pass(5);
    watch.tick();
    assert_eq!(rig.view()["peak"], json!({"ramMiB": 100, "ramAt": 1_005, "vramMiB": null}), "the memory alone is told");
    rig.stop();
}

#[test]
fn a_run_this_scout_did_not_launch_is_watched_too() {
    let rig = ReadyRig::new("peak-adopted");
    let watch = PeakWatch::new(Arc::clone(&rig.cells));
    let pid = rig.started();
    let cell = rig.cells.table.at(CELL);
    let launch = cell.process.launch_spec();
    rig.stop();
    // A process of the cell that outlived a scout before this one: its group's `memory.peak` is what the kernel kept since its launch.
    let mut survivor = std::process::Command::new("sleep").arg("30").spawn().unwrap();
    let found = i64::from(survivor.id());
    assert_ne!(found, pid);
    cell.process.adopt(found, serde_json::Map::new(), None, 900, launch, None);
    *rig.tools.run.lock().unwrap() = Some(found);
    let scope = lay_scope(&rig, found);
    kernel_says(&scope, 44_000);
    watch.tick();
    assert_eq!(
        rig.view()["peak"]["ramMiB"],
        json!(44_000),
        "a scout that came after the run reads the peak the kernel kept, not one counted from its own start"
    );
    drop(survivor.kill());
    drop(survivor.wait());
    cell.process.stop();
}

#[test]
fn a_new_run_counts_its_own_peak() {
    let rig = ReadyRig::new("peak-new-run");
    let watch = PeakWatch::new(Arc::clone(&rig.cells));
    let first = rig.started();
    kernel_says(&lay_scope(&rig, first), 40_960);
    watch.tick();
    assert_eq!(rig.view()["peak"]["ramMiB"], json!(40_960));
    rig.stop();
    rig.clock.pass(5);
    let second = rig.started();
    assert_ne!(first, second);
    kernel_says(&lay_scope(&rig, second), 100);
    watch.tick();
    assert_eq!(
        rig.view()["peak"]["ramMiB"],
        json!(100),
        "negative: the peak of the run before is not this run's: the controller keeps the largest of the runs, the scout says one"
    );
    rig.stop();
}
