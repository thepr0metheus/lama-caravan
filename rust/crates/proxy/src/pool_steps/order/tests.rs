//! The order a usual request would go through a pool's rows, by values: beside a live row, for every state of the other one, and that a look at
//! it leaves nothing behind. That a real request goes the same way is asked of the whole program: `scripts/test_rust_next_row.py`.

use super::super::tests::{NOW, Stand, on_account, on_machine};
use super::*;
use crate::admission::Admission;
use crate::clock::Clock;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::atomic::Ordering;

impl Stand {
    fn look(&self) -> RowsOrder {
        let free = |output: &MachineOutput| !self.busy.contains(&output.name.as_str());
        let ask = PoolQuestion {
            settings: &self.settings,
            pool: &self.pool,
            body: b"",
            path: "/chat/completions",
            excluded: &BTreeSet::new(),
            free: &free,
            reads: false,
        };
        self.steps.order(&ask, &Admission::turns_away)
    }

    /// The rows a chat would go through, in order; `?` after one only its provider could say whether it serves.
    fn order(&self) -> String {
        let look = self.look();
        let unread = |id: &String| look.reasons.contains(&(id.clone(), "unread"));
        look.order.iter().map(|id| format!("{id}{}", if unread(id) { "?" } else { "" })).collect::<Vec<_>>().join(" ")
    }

    /// The word on the first row.
    fn reason(&self) -> &'static str {
        self.look().reasons[0].1
    }

    /// Everything the pools remember, as text.
    fn remembered(&self) -> String {
        format!("{:?} {} {}", self.steps.memory(), self.steps.usage.snapshot(), self.steps.health.snapshot(self.clock.epoch()))
    }
}

/// `row` first, a live model of the machine second; every request waits for a busy model.
fn beside_a_live_one(row: Value) -> Stand {
    Stand::with_policy(json!([row, on_machine("r2", "free")]), json!({"queueYieldSec": 60}))
}

#[test]
fn a_row_that_turns_a_request_away_is_passed_over() {
    let named = |id: &str| json!({"id": "r1", "output": format!("mm:{id}")});
    let cases: [(&str, Value, &str, &str); 14] = [
        ("on the card", named("on-card"), "r1 r2", "ready"),
        ("of its group, off the card: the request waits for its turn", named("parked"), "r1 r2", "ready"),
        ("its start failed", named("failing"), "r2", "turned_away"),
        ("its group is switched off", named("switched-off"), "r2", "turned_away"),
        ("of no group, and stands", named("still"), "r2", "stopped"),
        ("of no group, and no copy of it runs", named("fallen"), "r2", "turned_away"),
        ("a server that says nothing of its copies", named("quiet"), "r1 r2", "ready"),
        ("switched off by hand", json!({"id": "r1", "output": "mm:free", "enabled": false}), "r2", "disabled"),
        ("wired to nothing", json!({"id": "r1"}), "r2", "not_connected"),
        ("a model that is gone", named("nothing-here"), "r2", "output_missing"),
        ("a key's account", on_account("r1", "key", "m"), "r1 r2", "ready"),
        ("closed at every hour by a schedule of a file of before", on_account("r1", "key", "shut"), "r1 r2", "ready"),
        ("an account with no key", on_account("r1", "out", "m"), "r2", "credential_missing"),
        ("a model its provider does not list", on_account("r1", "listed", "m"), "r2", "model_unavailable"),
    ];
    for (what, row, order, reason) in cases {
        let stand = beside_a_live_one(row);
        assert_eq!((stand.order().as_str(), stand.reason()), (order, reason), "{what}");
    }
    let nobody = Stand::new(json!([named("switched-off"), {"id": "r2"}])).look();
    let reasons = vec![("r1".to_string(), "turned_away"), ("r2".to_string(), "not_connected")];
    assert_eq!(nobody, RowsOrder { order: Vec::new(), reasons }, "nobody is left to answer, and every row says why");
}

#[test]
fn a_busy_row_goes_first_only_where_requests_wait() {
    for (model, waits, order) in [("full", 60, "r1 r2"), ("full", 0, "r2 r1"), ("parked", 60, "r1 r2"), ("parked", 0, "r2 r1")] {
        let rows = json!([on_machine("r1", model), on_machine("r2", "free")]);
        let mut stand = Stand::with_policy(rows, json!({"queueYieldSec": waits}));
        stand.busy = vec!["full", "parked"];
        assert_eq!(stand.order(), order, "{model}, waited for {waits} s");
        assert_eq!(stand.served(&[]), &order[..2], "and the request itself");
    }
}

#[test]
fn a_probe_is_the_last_to_be_asked() {
    let stand = beside_a_live_one(on_machine("r1", "seer"));
    stand.steps.health.note_error("mm:seer", None, "connect", "refused", NOW);
    assert_eq!(stand.order(), "r2", "a fresh verdict keeps it out");
    stand.clock.set(NOW + 30.0);
    let before = stand.remembered();
    assert_eq!(stand.order(), "r2 r1", "its probe is due, and goes after every sound row");
    assert_eq!(stand.order(), "r2 r1");
    assert_eq!(stand.remembered(), before, "a look does not claim the probe");
}

#[test]
fn a_provider_that_failed_is_named_after_every_sound_row() {
    let stand = beside_a_live_one(on_account("r1", "key", "m"));
    stand.fails("key", "m");
    assert_eq!((stand.order().as_str(), stand.reason()), ("r2 r1", "failing"));
    stand.clock.set(NOW + 30.0);
    let before = stand.remembered();
    assert_eq!((stand.order().as_str(), stand.reason()), ("r1 r2", "ready"), "the next request asks it again");
    assert_eq!(stand.order(), "r1 r2");
    assert_eq!(stand.remembered(), before, "a look does not take the turn of that request");
}

/// What the account's last reading says, how long ago it was read, and the order beside a live row.
#[test]
fn a_limit_is_weighed_by_its_last_reading_whatever_its_age() {
    let (ahead, past) = (Some(NOW as i64 + 1000), Some(NOW as i64 - 1000));
    let cases: [(&str, i64, Option<i64>, &str, &str); 9] = [
        ("levelled", 50, ahead, "r1 r2: ready", "enough is left"),
        ("levelled", 71, ahead, "r2 r1: switch", "at its switch level it goes after the others"),
        ("levelled", 96, ahead, "r2: reserve", "at its stop level it does not go at all"),
        ("plain", 100, ahead, "r2: quota", "spent, and not back yet"),
        ("levelled", 71, past, "r1 r2: ready", "the window it speaks of is over"),
        ("levelled", 96, past, "r1 r2: ready", "the window it speaks of is over"),
        ("plain", 100, past, "r1 r2: ready", "spent once, and back since"),
        ("levelled", 50, None, "r2: usage_unknown", "a level on a window that says no reset is a limit nobody can answer for"),
        ("plain", 50, None, "r1 r2: ready", "no level, no question"),
    ];
    for (model, used, reset_at, look, why) in cases {
        let stand = beside_a_live_one(on_account("r1", "sub", model));
        for age in [10.0, 40_000.0] {
            stand.clock.set(NOW - age);
            stand.reads(used, reset_at);
            stand.clock.set(NOW);
            let said = format!("{}: {}", stand.order(), stand.reason());
            assert_eq!(said, look, "{model} at {used}, read {age} s ago: {why}");
        }
        assert_eq!(stand.page.asked.load(Ordering::SeqCst), 0, "{model} at {used}: a look asks no provider");
    }
}

#[test]
fn a_limit_nobody_read_makes_its_row_unknown_and_no_other() {
    let stand = beside_a_live_one(on_account("r1", "sub", "plain"));
    assert_eq!(stand.order(), "r1? r2", "whether it serves only its provider could say");
    let below = json!([on_machine("r1", "free"), on_account("r2", "sub", "plain")]);
    assert_eq!(Stand::new(below).order(), "r1 r2?", "a live row above it serves whatever the limit is");
    assert_eq!(stand.page.asked.load(Ordering::SeqCst), 0);
}

#[test]
fn a_question_the_page_did_not_answer_is_no_reading() {
    let stand = beside_a_live_one(on_account("r1", "sub", "plain"));
    stand.reads(50, Some(NOW as i64 + 9000));
    assert_eq!(stand.order(), "r1 r2");
    // A request came when the reading was old, and the page said nothing: that request was refused the row.
    stand.clock.set(NOW + 400.0);
    assert_eq!(stand.first_reason(&[]), "usage_unknown");
    assert_eq!(stand.order(), "r2", "so is the next one, until the page may be asked again");
    stand.clock.set(NOW + 430.0);
    assert_eq!(stand.order(), "r1? r2", "then only the page could say");
    assert_eq!(stand.page.asked.load(Ordering::SeqCst), 1, "the request's own question, and none of a look's");
}

/// Its window ended seconds after its page was read: a request finds the reading over and may not ask the page again yet.
#[test]
fn a_window_that_ended_before_its_page_may_be_asked_again_holds_the_row() {
    let stand = beside_a_live_one(on_account("r1", "sub", "plain"));
    let window = json!({"used_percent": 50, "limit_window_seconds": 18_000, "reset_at": NOW as i64 + 10});
    *stand.page.says.lock().unwrap() = Some(json!({"rate_limit": {"allowed": true, "primary_window": window}}));
    assert_eq!(stand.first_reason(&[]), "ready", "a request asked the page");
    assert_eq!(stand.order(), "r1 r2");
    stand.clock.set(NOW + 15.0);
    assert_eq!(stand.order(), "r2", "the window is over, and the page was asked 15 s ago");
    assert_eq!(stand.first_reason(&[]), "usage_unknown", "the request itself is refused the row");
    stand.clock.set(NOW + 30.0);
    assert_eq!(stand.order(), "r1 r2", "from now on a request reads it anew");
    assert_eq!(stand.page.asked.load(Ordering::SeqCst), 1);
}

#[test]
fn an_account_with_no_limits_serves_long_after_its_page_said_so() {
    let stand = beside_a_live_one(on_account("r1", "sub", "plain"));
    *stand.page.says.lock().unwrap() =
        Some(json!({"rate_limit": {"allowed": true, "limit_reached": false, "primary_window": null}}));
    assert_eq!(stand.first_reason(&[]), "ready");
    stand.clock.set(NOW + 40_000.0);
    assert_eq!(stand.order(), "r1 r2");
    assert_eq!(stand.page.asked.load(Ordering::SeqCst), 1);
}

#[test]
fn a_reset_by_hand_frees_the_row_and_is_not_written_down() {
    let mut stand = beside_a_live_one(on_account("r1", "sub", "plain"));
    stand.reads(100, Some(NOW as i64 + 1000));
    assert!(stand.steps.failed(&stand.provider("sub"), 429, Some("1000")));
    assert_eq!(stand.order(), "r2", "spent, and refused for it");
    stand.clock.set(NOW + 10.0);
    stand.settings.resets.insert("sub".to_string(), NOW + 5.0);
    let before = stand.remembered();
    assert_eq!(stand.order(), "r1? r2", "the reset is later than both: what is left now only the provider could say");
    assert_eq!(stand.remembered(), before, "the refusal is still there for the request to lift");
    stand.reads(3, Some(NOW as i64 + 9000));
    assert_eq!(stand.order(), "r1 r2", "read since the reset");
    let mut refused = beside_a_live_one(on_account("r1", "key", "m"));
    assert!(refused.steps.failed(&refused.provider("key"), 401, None));
    refused.settings.resets.insert("key".to_string(), NOW + 1.0);
    assert_eq!(refused.order(), "r2", "negative: a reset gives a limit back and no sign-in");
    let mut asked = beside_a_live_one(on_account("r1", "sub", "plain"));
    assert_eq!(asked.first_reason(&[]), "usage_unknown", "a request asked the page, and it said nothing");
    assert_eq!(asked.order(), "r2");
    asked.settings.resets.insert("sub".to_string(), NOW + 1.0);
    asked.clock.set(NOW + 2.0);
    assert_eq!(asked.order(), "r1? r2", "that try is over with the reset: the next request asks anew");
}

#[test]
fn a_restart_changes_neither_the_choice_nor_the_order() {
    let ahead = Some(NOW as i64 + 9000);
    for (used, age, served, order, pages) in
        [(50, 10.0, "r1", "r1 r2", 0), (96, 299.0, "r2", "r2", 0), (100, 10.0, "r2", "r2", 0), (50, 300.0, "r2", "r1 r2", 1)]
    {
        let row = on_account("r1", "sub", "levelled");
        let (before, after) = (beside_a_live_one(row.clone()), beside_a_live_one(row));
        before.clock.set(NOW - age);
        before.reads(used, ahead);
        before.clock.set(NOW);
        after.steps.usage.recall(&json!({"subscriptionUsage": before.steps.usage.snapshot()}), NOW);
        assert_eq!((before.order().as_str(), after.order().as_str()), (order, order), "{used} read {age} s ago");
        assert_eq!((before.served(&[]).as_str(), after.served(&[]).as_str()), (served, served), "{used} read {age} s ago");
        let asked = |stand: &Stand| stand.page.asked.load(Ordering::SeqCst);
        assert_eq!((asked(&before), asked(&after)), (pages, pages), "a reading past its time is asked for anew, as it was");
    }
}

#[test]
fn a_look_leaves_nothing_behind() {
    let rows = json!([
        on_account("r1", "sub", "levelled"),
        on_machine("r2", "failing"),
        on_machine("r3", "parked"),
        on_machine("r4", "free")
    ]);
    let mut stand = Stand::with_policy(rows, json!({"queueYieldSec": 60}));
    stand.reads(96, Some(NOW as i64 - 1));
    stand.settings.resets.insert("sub".to_string(), NOW - 5.0);
    let before = stand.remembered();
    for at in 0..600 {
        stand.clock.set(NOW + f64::from(at));
        assert_eq!(stand.order(), "r1 r3 r4");
    }
    stand.clock.set(NOW);
    assert_eq!(stand.remembered(), before, "no state, no choice, no switch in the history, no try at a page, no reset seen");
    assert_eq!(stand.page.asked.load(Ordering::SeqCst), 0, "and no provider was asked in ten minutes of looks");
}
