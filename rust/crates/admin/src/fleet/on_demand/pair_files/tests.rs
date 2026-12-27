use super::*;
use crate::tests::SilentFolder;

const PAIR: &str = "c0a1b2c3e";

/// What the list says of the pair's cards in its group: those that take it, and that none does.
fn cards_of(app: &App, group: &str) -> Value {
    let list = desk(app).list("hotel").unwrap();
    let group = list["groups"].as_array().unwrap().iter().find(|said| said["id"] == *group).unwrap().clone();
    group["cells"][0]["cardFit"]["takes"].clone()
}

/// Issue #793: the rule of the cards looked into the file of the pair's model with the groups and the document in its hand. It goes by the last look at that file.
/// While nobody has read it, nothing is refused for it.
#[test]
fn a_pair_goes_by_what_its_file_said_when_it_was_last_read() {
    let folder = TestFolder::new("on-demand-pair-files");
    let clock = HandClock::at(1_000);
    let app = TestApp::with_clock(&folder.path, &[], clock.clone());
    peer_machine(&app, "hotel");
    peer_model(&app, "x.basalt", "qwen4exp");
    peer_assembly(&app, "hotel", PAIR, "x.basalt");
    let pairs = &app.on_demand.disk.pairs;
    let disk = pairs.look.hangs("something else", app.now());
    let group = desk(&app).create(&json!({"hostId": "hotel", "cards": [0, 1], "cellIds": [PAIR]})).unwrap()["group"].clone();
    let group = group["id"].as_str().unwrap();
    let silent = SilentFolder::of(&app.models_dir());
    assert_eq!((pairs.arch("x.basalt"), cards_of(&app, group)), (None, json!([1, 0])), "nobody has read it");
    drop((disk, silent));
    // The file is of a model the engine does not run on two cards.
    peer_model(&app, "x.basalt", "llama");
    assert_eq!((cards_of(&app, group), pairs.arch("x.basalt")), (json!([]), Some("llama".to_string())));
    clock.pass(60);
    let silent = SilentFolder::of(&app.models_dir());
    let disk = pairs.look.hangs("x.basalt", app.now());
    assert_eq!(cards_of(&app, group), json!([]), "the disk hangs again, and the last word stands");
    drop((disk, silent));
    peer_model(&app, "x.basalt", "qwen4exp");
    assert_eq!(cards_of(&app, group), json!([1, 0]), "it was read again");
}

/// Many are asked of one look, and a word of a moment ago is not asked again.
#[test]
fn the_files_of_the_pairs_are_read_in_one_look_now_and_then() {
    let folder = TestFolder::new("on-demand-pair-looks");
    let clock = HandClock::at(1_000);
    let app = TestApp::with_clock(&folder.path, &[], clock.clone());
    peer_machine(&app, "hotel");
    let archs = || ["x.basalt", "y.basalt", "z.basalt"].map(|file| app.on_demand.disk.pairs.arch(file));
    let said = |arch: &str| Some(arch.to_string());
    desk(&app).read_pairs(None);
    assert_eq!(archs(), [None, None, None], "nobody keeps a pair");
    for file in ["x.basalt", "y.basalt"] {
        peer_model(&app, file, "qwen4exp");
    }
    peer_assembly(&app, "hotel", PAIR, "x.basalt");
    app.admin.saving(|doc| {
        let slots = &mut doc["topology"]["serverSlots"];
        let mut other = slots[PAIR].clone();
        other["config"]["MODEL_FILE"] = json!("y.basalt");
        slots["c0a1b2c3f"] = other;
    });
    desk(&app).read_pairs(None);
    assert_eq!(archs(), [said("qwen4exp"), said("qwen4exp"), None]);
    let silent = SilentFolder::of(&app.models_dir());
    clock.pass(5);
    desk(&app).read_pairs(None);
    drop(silent);
    peer_model(&app, "x.basalt", "llama");
    desk(&app).read_pairs(None);
    assert_eq!(archs(), [said("qwen4exp"), said("qwen4exp"), None], "five seconds ago is lately");
    // One whose settings are about to be saved is read with them, though the others were just read.
    let next = json!({"RUNNER": "basalt", "MODEL_FILE": "z.basalt", "trainLayout": {"cards": [1, 0], "mode": "peer"}});
    desk(&app).read_pairs(Some(&next));
    assert_eq!(archs(), [said("llama"), said("qwen4exp"), said("")], "it is not here, and that is a word too");
}
