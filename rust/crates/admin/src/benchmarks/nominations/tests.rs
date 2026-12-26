//! What the page says of the models nobody knows yet, over a hub of the test's own and a clock in its hand. The names are made up.

use super::super::attempt::Attempt;
use super::super::tests::Stand;
use super::*;
use crate::tests::{HandClock, StandIn};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const NOW: u64 = 1_000_000;

/// The answer's word of them, over participants of these files: `(id, file)`.
fn unidentified(stand: &Stand, files: &[(&str, &str)]) -> Value {
    let one = |(id, file): &(&str, &str)| ((*id).to_string(), json!({"file": file, "passes": 0}));
    let participants: Map<String, Value> = files.iter().map(one).collect();
    let mut page = json!({"nominations": {"code": {"source": "livebench_coding"}}, "participants": participants});
    // None of these has scores of others, whatever their cards say.
    page["participants"]["hidden"] = json!({"file": "Heron/lost/a.gguf", "passes": 0, "hidden": true});
    page["participants"]["built"] = json!({"file": "Heron/lost/a.gguf", "passes": 0, "builtIn": true});
    page["participants"]["looped"] = json!({"file": "Heron/lost/a.gguf", "passes": 2});
    page["participants"]["changed"] = json!({"file": "Heron-Uncensored/lost/a.gguf", "passes": 0});
    page["participants"]["nobodys"] = json!({"file": "a.gguf", "passes": 0});
    Benchmarks::of(&stand.app).nominations(&mut page);
    page["unidentified"].take()
}

#[test]
fn a_participant_whose_card_did_not_come_is_named_with_the_time_it_is_asked_for_again() {
    let clock = HandClock::at(NOW);
    let (speaks, up) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let whole = Arc::clone(&up);
    // The card of the copy comes; that of the model it was packed out of does not, nor does the one of a model of its own.
    let hub = Stand::silent("", &speaks, move |head| {
        let labels = if head.contains("/packer/") { r#""base_model:quantized:lost/Otter""# } else { "" };
        if head.contains("/lost/") && !whole.load(Ordering::SeqCst) {
            return Stand::nothing(head);
        }
        StandIn::answer("200 OK", "", format!(r#"{{"tags": [{labels}]}}"#).as_bytes())
    });
    let stand = Stand::with_clock("unidentified", &[], hub, Stand::sites(Vec::new()), clock.clone());
    let files = [("known", "Crane/acme/a.gguf"), ("copy", "Otter-GGUF/packer/a.gguf"), ("own", "Heron/lost/a.gguf")];
    let ask = || unidentified(&stand, &files);
    let nobody = json!({"participants": {}, "again": null});
    assert_eq!(ask(), json!({"participants": {"known": "reading", "copy": "reading", "own": "reading"}, "again": null}));
    speaks.store(true, Ordering::SeqCst);
    stand.quiet();
    let silent = json!({"participants": {"copy": "no_answer", "own": "no_answer"}, "again": (NOW + 600) as f64});
    assert_eq!(ask(), silent);
    clock.pass(599);
    assert_eq!(ask(), silent, "the answer is the same until then");
    speaks.store(false, Ordering::SeqCst);
    clock.pass(1);
    assert_eq!(ask(), json!({"participants": {"copy": "reading", "own": "reading"}, "again": null}), "asked for again");
    up.store(true, Ordering::SeqCst);
    speaks.store(true, Ordering::SeqCst);
    stand.quiet();
    assert_eq!(ask(), nobody, "their cards came");
}

#[test]
fn a_card_is_being_read_until_its_question_comes_back() {
    let speaks = Arc::new(AtomicBool::new(false));
    let hub = Stand::silent("", &speaks, Stand::nothing);
    let stand = Stand::with_clock("unidentified-out", &[], hub, Stand::sites(Vec::new()), HandClock::at(NOW));
    let own = [("own", "Heron/lost/a.gguf")];
    unidentified(&stand, &own);
    Stand::until("the hub has the question", || !stand.hub.targets().is_empty());
    let said = unidentified(&stand, &own);
    speaks.store(true, Ordering::SeqCst);
    stand.quiet();
    assert_eq!(said, json!({"participants": {"own": "reading"}, "again": null}));
}

/// The words over one card, by its last question and by whether a pass runs. A question may outlast its pass by far: the page is told then that
/// nobody answered, or it would wait for a word that nobody brings it.
#[test]
fn a_card_is_being_read_while_the_pass_asks_for_it_or_comes_to_it() {
    let now = NOW as f64;
    let (never, asked, long_ago) = (Attempt::Never, Attempt::Failed(now - 10.0), Attempt::Failed(now - 600.0));
    let measured = Measured { names: BTreeMap::new(), waiting: [("p", "lost/Heron".to_string())].into() };
    for (last, out, verifying, word, again) in [
        (never, false, true, "reading", None),
        (asked, true, true, "reading", None),
        (asked, false, true, "no_answer", Some(now + 590.0)),
        (long_ago, false, true, "reading", None),
        (asked, true, false, "no_answer", Some(now + 590.0)),
        (never, false, false, "no_answer", Some(now)),
    ] {
        let questions = [("lost/Heron".to_string(), Question { last, out })].into();
        let said = measured.unidentified(&questions, verifying, now);
        assert_eq!(said, json!({"participants": {"p": word}, "again": again}), "{last:?}, out: {out}, a pass runs: {verifying}");
    }
}

#[test]
fn the_time_named_is_that_of_the_one_asked_for_again_first() {
    let clock = HandClock::at(NOW);
    let speaks = Arc::new(AtomicBool::new(true));
    let hub = Stand::silent("", &speaks, Stand::nothing);
    let stand = Stand::with_clock("unidentified-two", &[], hub, Stand::sites(Vec::new()), clock.clone());
    let (first, second) = (("first", "Heron/lost/a.gguf"), ("second", "Otter/lost/a.gguf"));
    unidentified(&stand, &[first]);
    stand.quiet();
    clock.pass(100);
    speaks.store(false, Ordering::SeqCst);
    let during = unidentified(&stand, &[first, second]);
    speaks.store(true, Ordering::SeqCst);
    stand.quiet();
    let again = (NOW + 600) as f64;
    assert_eq!(during, json!({"participants": {"first": "no_answer", "second": "reading"}, "again": again}));
    let after = unidentified(&stand, &[first, second]);
    assert_eq!(after, json!({"participants": {"first": "no_answer", "second": "no_answer"}, "again": again}));
}
