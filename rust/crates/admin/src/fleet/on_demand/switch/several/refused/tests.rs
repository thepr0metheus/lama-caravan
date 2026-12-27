//! A start refused before a process of it runs (issue #787): the file of its model is gone, its engine's version is not there, its machine has no room for it. What the controller
//! sees of that by itself costs nobody the card. What the machine alone knows is tried again in ten minutes: it passes, and what fell on the card emptied for it does not.

use super::changed::BOTH;
use super::*;
use crate::fleet::on_demand::hands::{FilesSay, ScoutHands};
use crate::tests::PinsHeld;
use rules::OnDemandState;

const TEN_MINUTES: i64 = 600;

/// The file of NEXT was gone, and every half a minute ON and LONE left the card for a start that came to nothing. Where nobody knows what NEXT takes, they left it once, and never again
/// after the file was back.
#[test]
fn nobody_leaves_for_a_start_that_would_be_refused() {
    for known in [true, false] {
        let stand = Stand::crowded(&format!("refused-ahead-{known}"), 30_000, 2_048);
        if !known {
            stand.changes(NEXT, "131072");
        }
        stand.loses(NEXT, true);
        for minute in 0..3 {
            stand.goes_on(1, &[WAITS]);
            assert_eq!((stand.lane().phase, stand.hands.done()), (SwapPhase::Steady, Vec::new()), "{known}, look {minute}");
            assert_eq!(
                [ON, LONE].map(|cell| stand.mark(cell)),
                [OnDemandState::Open, OnDemandState::Open],
                "{known}: they serve on"
            );
            assert_eq!(stand.mark(NEXT), OnDemandState::Failed(NO_FILE.to_string()), "{known}: its requests hear why at once");
            let said = json!({"reason": "failed", "error": NO_FILE, "key": "engineRestartFile", "params": {"file": "m.gguf"},
                "retryAt": stand.app.now() as i64 + 30});
            assert_eq!(stand.waits(NEXT), said, "{known}");
            stand.pass(30);
            stand.holds(&BOTH);
        }
        stand.loses(NEXT, false);
        stand.goes_on(1, &[WAITS]);
        assert_eq!(stand.leavers(), [ON, LONE], "{known}: the file is back");
        stand.goes_on(4, &[WAITS]);
        assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("stop {LONE}"), format!("start {NEXT}")], "{known}");
    }
}

/// The first in line keeps the card from nobody: it is the next one's at the next look.
#[test]
fn one_that_would_be_refused_holds_up_nobody_behind_it() {
    let stand = Stand::crowded("refused-ahead-first", 30_000, 2_048).with_last(20_000);
    stand.loses(NEXT, true);
    stand.holds(&BOTH);
    let line = [WAITS, (LAST, Some(1_001.0), 0, None)];
    stand.goes_on(2, &line);
    assert_eq!(stand.leavers(), [ON]);
    stand.goes_on(4, &line);
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("start {LAST}")]);
}

/// A free card costs nobody anything. Its machine is asked as ever: it may know more than this controller.
#[test]
fn a_free_card_is_tried_whatever_the_controller_sees() {
    let stand = Stand::crowded("refused-ahead-free", 30_000, 2_048);
    stand.loses(NEXT, true);
    for _ in 0..2 {
        stand.beats(&[]);
        stand.goes_on(3, &[WAITS]);
    }
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
}

/// The file goes while LONE ends its answer: the look before the first stop finds it, and both serve on.
#[test]
fn a_file_that_goes_while_the_others_end_their_answers_stops_nobody() {
    let stand = Stand::crowded("refused-ahead-late", 30_000, 2_048);
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.leavers(), [ON, LONE]);
    stand.goes_on(3, &[WAITS, (LONE, None, 1, None)]);
    stand.loses(NEXT, true);
    stand.goes_on(1, &[WAITS]);
    assert_eq!((stand.lane().phase, stand.hands.done()), (SwapPhase::Steady, Vec::new()));
    assert_eq!([ON, LONE].map(|cell| stand.mark(cell)), [OnDemandState::Open, OnDemandState::Open]);
    assert_eq!(stand.mark(NEXT), OnDemandState::Failed(NO_FILE.to_string()));
}

/// The cards of a pair are given up by a way of their own (`release_for_pair`): SMALL keeps its card from a pair that would be refused, and a pair its two from SMALL. The start is looked
/// at `on` the card it goes on, whichever of the two they stand on that leave: a pair on its first, SMALL on that of its last run.
#[test]
fn nobody_leaves_for_a_pair_that_would_be_refused_nor_a_pair_for_another() {
    for (stays, comes, on) in [(cards::SMALL, ON, 1), (ON, cards::SMALL, 1), (cards::SMALL, NEXT, 0), (NEXT, cards::SMALL, 1)] {
        let stand = train_queue(&format!("pair-refused-ahead-{stays}-{comes}"));
        let later = |seconds: u64, said: &[(&str, Option<f64>, usize, Option<f64>)]| {
            stand.pass(seconds);
            cards::report(&stand, &[stays], 10.);
            stand.proxy(said);
            stand.tick();
        };
        let leaves = || {
            let swap = stand.swap();
            swap.lanes
                .values()
                .any(|lane| matches!(&lane.phase, SwapPhase::Draining { from, to, .. } if *from == [stays] && to == comes))
        };
        let waits = [(comes, Some(901.), 0, None)];
        later(0, &[]);
        assert!(stand.swap().lane_of(stays).is_some(), "{stays} has the card");
        stand.loses(comes, true);
        for seconds in [60, 31] {
            later(seconds, &waits);
            assert!(!leaves(), "{stays}: {:?}", stand.swap().lanes);
            assert_eq!(stand.mark(comes), OnDemandState::Failed(NO_FILE.to_string()));
            assert_eq!(stand.mark(stays), OnDemandState::Open);
        }
        stand.loses(comes, false);
        later(31, &waits);
        assert!(leaves(), "{stays}: {:?}", stand.swap().lanes);
        // The last look is that before the stop.
        later(1, &waits);
        assert_eq!(stand.hands.done(), [format!("stop {stays}")]);
        assert_eq!(*stand.hands.0.looked.lock().unwrap(), vec![(comes.to_string(), on); 4], "{stays}");
    }
}

/// NEXT laid out by the cards of its page and set on GPU 1, which its group put it on last where `put` says so. That card is one of the group's, and is not in the report any more. The
/// controller looks by itself.
fn laid_out_on_a_card_that_went(name: &str, put: Option<u32>, layout: Value) -> Stand {
    let stand = Stand::crowded(name, 30_000, 2_048);
    let group = stand.group();
    stand.app.admin.saving(|doc| {
        doc["topology"][OnDemandGroups::SECTION][group.as_str()]["cards"] = json!([0, 1]);
        let config = &mut doc["topology"]["serverSlots"][NEXT]["config"];
        config["DEVICE"] = json!("CUDA1");
        config["SPEC_DRAFT_MODEL_FILE"] = json!("proton/draft.gguf");
        config["trainLayout"] = layout.clone();
    });
    stand.takes(NEXT, 30_000, 2_048);
    stand.holds(&BOTH);
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT][OnDemandGroups::PLACED] = json!(put));
    PinsHeld::on(&stand.app, "hotel");
    *stand.hands.0.sees.lock().unwrap() = Some(Arc::clone(&stand.app));
    stand
}

/// ON and LONE stand on GPU 0, and NEXT goes there: what its settings or its last start say of the card that went refuses nothing. The look writes nothing down.
#[test]
fn a_start_is_looked_at_on_the_card_it_goes_on() {
    for put in [Some(1), None] {
        let stand = laid_out_on_a_card_that_went(&format!("refused-ahead-went-{put:?}"), put, json!({}));
        stand.goes_on(1, &[WAITS]);
        assert_eq!(stand.leavers(), [ON, LONE], "{put:?}: {:?}", stand.mark(NEXT));
        assert_eq!(cards::placed(&stand, NEXT), json!(put));
        stand.goes_on(4, &[WAITS]);
        assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("stop {LONE}"), format!("start {NEXT}")], "{put:?}");
        // Before anybody is held, before the first stop, and before the start itself.
        assert_eq!(*stand.hands.0.looked.lock().unwrap(), vec![(NEXT.to_string(), 0); 3]);
        assert_eq!(cards::placed(&stand, NEXT), json!(0));
    }
}

const SILENT: &str = "the disk with the model files does not answer";

/// The machine reports ON and LONE again, and its engines with them: a start is refused where the last report names none.
fn both_are_heard(stand: &Stand) {
    stand.holds(&BOTH);
    PinsHeld::on(&stand.app, "hotel");
}

/// Issue #793: the disk with the model files hangs. A start was made with the groups in the hand, and the groups of every machine waited for that disk. Now its
/// own requests alone wait, and after half a minute they hear why. Those on the card serve on.
#[test]
fn a_disk_that_hangs_holds_up_nobody_but_the_start() {
    let stand = laid_out_on_a_card_that_went("refused-ahead-disk", None, json!({}));
    let marks = || [ON, LONE, NEXT].map(|cell| stand.mark(cell));
    let disk = stand.app.on_demand.disk.starts.hangs("another start", stand.app.now());
    for _ in 0..2 {
        stand.goes_on(14, &[WAITS]);
        both_are_heard(&stand);
        assert_eq!((stand.lane().phase, stand.hands.done()), (SwapPhase::Steady, Vec::new()));
        assert_eq!(marks(), [OnDemandState::Open, OnDemandState::Open, OnDemandState::Held]);
    }
    stand.goes_on(3, &[WAITS]);
    assert_eq!(marks(), [OnDemandState::Open, OnDemandState::Open, OnDemandState::Failed(SILENT.to_string())]);
    drop(disk);
    stand.pass(30);
    both_are_heard(&stand);
    stand.goes_on(6, &[WAITS]);
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("stop {LONE}"), format!("start {NEXT}")], "it answers again");
}

/// It hangs once those on the card were held: nobody of them is stopped, and they serve on as the words come. It hangs once they were stopped: the start is not asked
/// before it answers.
#[test]
fn a_disk_that_hangs_on_the_way_stops_nobody_and_starts_nobody() {
    let stand = laid_out_on_a_card_that_went("refused-ahead-disk-held", None, json!({}));
    let files = &stand.app.on_demand.disk.starts;
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.leavers(), [ON, LONE]);
    let disk = files.hangs("another start", stand.app.now());
    stand.goes_on(20, &[WAITS]);
    assert_eq!((stand.leavers(), stand.hands.done()), (vec![ON.to_string(), LONE.to_string()], Vec::new()));
    both_are_heard(&stand);
    stand.goes_on(12, &[WAITS]);
    assert_eq!((stand.lane().phase, stand.hands.done()), (SwapPhase::Steady, Vec::new()));
    assert_eq!([ON, LONE].map(|cell| stand.mark(cell)), [OnDemandState::Open, OnDemandState::Open]);
    drop(disk);
    stand.pass(30);
    both_are_heard(&stand);
    let stopped = [format!("stop {ON}"), format!("stop {LONE}")];
    while stand.hands.done().len() < stopped.len() {
        assert!(stand.app.now() < 1_300.0, "{:?}", stand.lane());
        stand.goes_on(1, &[WAITS]);
    }
    let disk = files.hangs("another start", stand.app.now());
    stand.goes_on(5, &[WAITS]);
    assert_eq!(stand.hands.done(), stopped, "{:?}", stand.lane());
    drop(disk);
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.hands.done()[2..], [format!("start {NEXT}")]);
}

/// Its draft stands on the card that went, wherever NEXT itself goes: nobody leaves for that.
#[test]
fn a_layout_that_cannot_stand_on_the_card_it_goes_on_moves_nobody() {
    let stand = laid_out_on_a_card_that_went("refused-ahead-draft", Some(1), json!({"draft": 1}));
    stand.goes_on(1, &[WAITS]);
    let words = "GPU 1 is unavailable on this machine";
    assert_eq!((stand.leavers(), stand.mark(NEXT)), (Vec::new(), OnDemandState::Failed(words.to_string())));
    assert_eq!(stand.mark(ON), OnDemandState::Open);
}

/// What the machine alone knows costs the others the card once. Its requests hear its words and till when, and the page promises nobody's card.
#[test]
fn a_start_its_machine_refused_is_tried_again_in_ten_minutes() {
    let stand = Stand::of_unknown_size("refused-there");
    stand.goes_on(1, &[WAITS]);
    let words = "the disk of the models is full";
    stand.answers(Readiness::Unmade(words.to_string()));
    stand.goes_on(1, &[WAITS]);
    let refused = stand.app.now() as i64;
    let heard = |till: i64| json!({"reason": "failed", "error": words, "retryAt": till});
    assert_eq!(stand.waits(NEXT), heard(refused + 30), "the card is free: nobody has to leave it");
    stand.answers(Readiness::NotYet);
    stand.both_are_back();
    stand.goes_on(1, &[WAITS]);
    assert_eq!((stand.leavers(), stand.waits(NEXT)), (Vec::new(), heard(refused + TEN_MINUTES)));
    assert_eq!(stand.mark(NEXT), OnDemandState::Failed(words.to_string()), "nothing is for a person to do");
    let mark = &OnDemandSwitch::of(&stand.app).marks()[&stand.output(NEXT)];
    assert_eq!(mark["retryAt"], refused + TEN_MINUTES);
    assert_eq!(stand.place(NEXT), Value::Null);
    // Other settings are another start, and no while is waited for.
    stand.changes(NEXT, "16384");
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.leavers(), [ON, LONE]);
}

/// NEXT fell on the whole card, and was refused on a free one after: it would fall there again, however long ago that was. Other settings of it would not.
#[test]
fn a_refusal_makes_no_fall_good() {
    for changed in [false, true] {
        let stand = Stand::of_unknown_size(&format!("refused-after-a-fall-{changed}"));
        let ends = |said: Readiness| {
            stand.goes_on(1, &[WAITS]);
            stand.answers(said);
            stand.goes_on(1, &[WAITS]);
            stand.answers(Readiness::NotYet);
        };
        ends(Readiness::Failed("CUDA error: out of memory".to_string()));
        if changed {
            stand.changes(NEXT, "16384");
        }
        stand.pass(30);
        stand.beats(&[]);
        stand.goes_on(1, &[WAITS]);
        ends(Readiness::Unmade(NO_FILE.to_string()));
        assert_eq!(stand.count(&format!("start {NEXT}")), 2, "{changed}: {:?}", stand.hands.done());
        stand.pass(TEN_MINUTES as u64);
        stand.both_are_back();
        stand.goes_on(1, &[WAITS]);
        if changed {
            assert_eq!(stand.leavers(), [ON, LONE]);
            continue;
        }
        let words = format!(
            "{NO_FILE} — no other assembly leaves the card for it again with these settings: change them, or switch the group off and on"
        );
        assert_eq!((stand.leavers(), stand.mark(NEXT)), (Vec::new(), OnDemandState::Failed(words)));
    }
}

/// What the files of a start say of it to a running controller, whose disk answers.
fn files_say(hands: &ScoutHands<'_>, cell: &str, card: u32) -> Result<(), rules::AppError> {
    match hands.can_start(cell, card) {
        FilesSay::Seen(said) => said,
        silent => panic!("{cell} on {card}: {silent:?}"),
    }
}

/// The look of a running controller. That ON and LONE hold the card is what the group is about to change, and its own word on a start it does not ask for: neither refuses NEXT. Its model
/// does.
#[test]
fn a_running_controller_looks_for_the_model_and_not_for_the_card() {
    let stand = Stand::crowded("refused-ahead-look", 30_000, 2_048);
    PinsHeld::on(&stand.app, "hotel");
    let work =
        |doc: &mut crate::store::base::Document| doc["topology"]["hosts"]["hotel"]["modelCache"]["work"]["inventory"] = json!([]);
    let hands = ScoutHands { app: &stand.app };
    assert_eq!(files_say(&hands, NEXT, 0), Ok(()), "its machine says nothing of its copies");
    stand.app.admin.saving(work);
    let why = files_say(&hands, NEXT, 0).unwrap_err();
    assert_eq!((why.status, why.answer()["key"].clone()), (409, json!("engineRestartFile")), "{why}");
    for (cell, card) in [(NEXT, 1), ("c0000dead", 0)] {
        assert_eq!(files_say(&hands, cell, card), Ok(()), "{cell}: its group puts nothing on GPU {card}, and the start says so");
    }
    let model = stand.app.models_dir().join("proton/sierra-b.gguf");
    std::fs::create_dir_all(model.parent().unwrap()).unwrap();
    std::fs::write(&model, b"m").unwrap();
    assert_eq!(files_say(&hands, NEXT, 0), Ok(()));
    stand.switch(false).unwrap();
    let slot = stand.app.admin.read(|doc| doc["topology"]["serverSlots"][NEXT].clone());
    assert!(OnDemandGroups::of(&stand.app).lets_start(NEXT, &slot).is_err(), "a group switched off lets no start by");
    assert_eq!(files_say(&hands, NEXT, 0), Ok(()), "and is not asked");
}

/// A pair is looked at as it is laid out on both its cards, by the first of them.
#[test]
fn a_running_controller_looks_at_a_pair_on_both_its_cards() {
    let stand = train_queue("refused-ahead-pair-look");
    PinsHeld::on(&stand.app, "hotel");
    let hands = ScoutHands { app: &stand.app };
    assert_eq!(files_say(&hands, NEXT, 0), Ok(()));
    stand.app.admin.saving(|doc| doc["topology"]["hosts"]["hotel"]["modelCache"]["work"]["inventory"] = json!([]));
    assert_eq!(files_say(&hands, NEXT, 0).unwrap_err().answer()["key"], "engineRestartFile");
    assert_eq!(files_say(&hands, NEXT, 1), Ok(()), "no start of it goes by its second card");
}
