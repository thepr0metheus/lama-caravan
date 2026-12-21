//! Tests of the words for an agent that installs an engine (#714): built from the window's two fields and the program's own facts, a link
//! that is no GitHub project answered with no words at all, and every place of a launch line said.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::{GitHubProject, InstallBrief};
use crate::domain::engine_ids::EngineIdLaunch;
use crate::domain::installed_engines::InstalledEngines;
use crate::store::base::Document;
use serde_json::{Value, json};

const LINK: &str = "https://github.com/simplexai-labs/PolyStrata";
const CARAVAN: &str = "https://caravan.example";

/// A board with three machines: sierra-pc with its address, one whose address the caravan never heard, and a Mac whose scout runs no
/// assemblies.
fn board() -> Document {
    let doc = json!({"topology": {"hosts": {
        "sierra": {"name": "sierra-pc", "ip": "10.0.0.20", "scoutPlatform": "linux-x86_64"},
        "quiet": {"name": "quiet-box", "scoutPlatform": "linux-x86_64"},
        "mac": {"name": "mike-mini", "ip": "10.0.0.5", "scoutPlatform": "darwin-arm64"},
    }}});
    serde_json::from_value(doc).unwrap()
}

fn answer(host: &str, link: &str) -> Result<Value, (u16, String)> {
    InstallBrief::answer(&board(), &json!({"hostId": host, "link": link}), CARAVAN)
        .map_err(|refused| (refused.status, refused.message))
}

fn text(host: &str) -> String {
    answer(host, LINK).unwrap()["text"].as_str().unwrap().to_string()
}

#[test]
fn a_link_names_a_github_project_and_nothing_past_it() {
    for fits in [LINK, "https://github.com/simplexai-labs/PolyStrata/", "  https://github.com/simplexai-labs/PolyStrata\n"] {
        assert_eq!(GitHubProject::read(fits).map(|project| project.link()).as_deref(), Some(LINK), "{fits:?}");
    }
    for refused in [
        "",
        "github.com/simplexai-labs/PolyStrata",
        "http://github.com/simplexai-labs/PolyStrata",
        "https://user:secret@github.com/simplexai-labs/PolyStrata",
        "https://github.com:443/simplexai-labs/PolyStrata",
        "https://github.com/simplexai-labs/PolyStrata?tab=readme",
        "https://github.com/simplexai-labs/PolyStrata#readme",
        "https://github.com/simplexai-labs",
        "https://github.com/simplexai-labs/PolyStrata/tree/main",
        "https://github.com/simplexai-labs/PolyStrata.git/x",
        "https://github.com.example.org/simplexai-labs/PolyStrata",
        "https://www.github.com/simplexai-labs/PolyStrata",
        "https://gitlab.com/simplexai-labs/PolyStrata",
        "https://github.com/-simplexai/PolyStrata",
        "https://github.com/simplexai-labs/..",
        "https://github.com/simplexai-labs/Poly Strata",
    ] {
        assert!(GitHubProject::read(refused).is_none(), "negative: {refused:?} is no link of a project");
    }
}

#[test]
fn the_engine_s_word_is_the_repository_in_small_letters_when_it_names_one_folder() {
    assert_eq!(GitHubProject::read(LINK).unwrap().engine().as_deref(), Some("polystrata"));
    assert_eq!(GitHubProject::read("https://github.com/a/llama.cpp").unwrap().engine().as_deref(), Some("llama.cpp"));
    assert_eq!(
        GitHubProject::read("https://github.com/a/.github").unwrap().engine(),
        None,
        "negative: a hidden name is no folder"
    );
}

#[test]
fn the_words_name_the_link_the_machine_its_address_and_the_caravan() {
    let said = answer("sierra", LINK).unwrap();
    assert_eq!(said["linkFits"], json!(true), "{said}");
    let text = said["text"].as_str().unwrap();
    for part in [
        "https://github.com/simplexai-labs/PolyStrata",
        "The machine: sierra-pc (hostId sierra), address 10.0.0.20",
        "~/engines/polystrata/<version>/",
        ".caravan-engine.json",
        "POST https://caravan.example/api/agent/engine-ids/put",
        "Authorization: Bearer <your agent token>",
        "engine_ids.write",
        "params.read",
    ] {
        assert!(text.contains(part), "{part:?} is missing:\n{text}");
    }
    assert!(!text.contains("caravan-agent-"), "negative: no token is ever in the words");
}

#[test]
fn a_link_that_names_no_project_gets_no_words_and_its_answer_does_not_repeat_it() {
    let link = "https://github.com/simplexai-labs/PolyStrata?token=secret-word";
    let said = answer("sierra", link).unwrap();
    assert_eq!(said, json!({"ok": true, "linkFits": false, "text": null}));
    assert!(!said.to_string().contains("secret-word"), "negative: the link is not said back");
}

#[test]
fn a_machine_whose_scout_runs_no_assemblies_or_that_is_not_there_is_refused() {
    assert_eq!(answer("mac", LINK).unwrap_err().0, 404, "a Mac's scout reports alone: no engine runs there");
    assert_eq!(answer("nowhere", LINK).unwrap_err().0, 404);
    let unnamed = InstallBrief::answer(&board(), &json!({"link": LINK}), CARAVAN).unwrap_err();
    assert_eq!(unnamed.status, 400, "a brief names its machine: {}", unnamed.message);
}

/// The board of `board()` where a person named two machines on the board (`topology.clientAliases`), as the list of machines shows them.
fn renamed() -> Document {
    let mut doc = board();
    doc["topology"]["clientAliases"] = json!({"sierra": "Студия", "quiet": "Тихая"});
    doc
}

fn renamed_text(host: &str) -> String {
    let said = InstallBrief::answer(&renamed(), &json!({"hostId": host, "link": LINK}), CARAVAN).unwrap();
    said["text"].as_str().unwrap().to_string()
}

#[test]
fn a_machine_a_person_renamed_is_said_by_that_name_with_its_host_id_and_address() {
    let words = renamed_text("sierra");
    assert!(words.contains("The machine: Студия (hostId sierra), address 10.0.0.20"), "the name the list shows:\n{words}");
    assert!(!words.contains("sierra-pc"), "negative: not the name the scout reports, which the person no longer sees:\n{words}");
    assert!(words.contains("onMachines\n   says installed for hostId sierra:"), "onMachines is matched by the hostId:\n{words}");
}

#[test]
fn a_renamed_machine_with_no_address_is_said_by_its_name_and_host_id() {
    let words = renamed_text("quiet");
    assert!(words.contains("The machine: Тихая (hostId quiet); the caravan knows no address of it"), "{words}");
    assert!(!words.contains("quiet-box"), "negative: the scout's name is not said:\n{words}");
}

#[test]
fn a_machine_whose_address_the_caravan_does_not_know_is_said_so() {
    let words = text("quiet");
    assert!(words.contains("The machine: quiet-box (hostId quiet); the caravan knows no address of it"), "{words}");
    assert!(!words.contains("quiet-box, address"), "negative: no address made up");
}

#[test]
fn every_place_of_a_launch_line_is_said_once_with_its_meaning() {
    let places: Vec<&str> = InstallBrief::PLACES.iter().map(|(place, _)| *place).collect();
    assert_eq!(places, EngineIdLaunch::PLACEHOLDERS, "the brief says the places the launch line takes, no more and no fewer");
    let words = text("sierra");
    for (place, meaning) in InstallBrief::PLACES {
        assert!(!meaning.is_empty());
        assert_eq!(words.matches(&format!("{{{place}}} — ")).count(), 1, "{{{place}}} is explained once:\n{words}");
    }
}

#[test]
fn the_mark_says_the_scout_s_own_words() {
    let words = text("sierra");
    let marks: Vec<Value> = words
        .lines()
        .filter_map(|line| line.trim().strip_prefix("mark: "))
        .map(|mark| serde_json::from_str(mark).unwrap())
        .collect();
    let states: Vec<&str> = marks.iter().map(|mark| mark["state"].as_str().unwrap()).collect();
    assert_eq!(states, ["installed", "failed"], "the end of an install, and its failure:\n{words}");
    assert!(states.iter().all(|state| InstalledEngines::STATES.contains(state)), "words the controller reads from a scout");
    assert!(marks.iter().all(|mark| {
        mark.as_object().unwrap().keys().all(|key| ["state", "commit", "finishedAt", "error"].contains(&key.as_str()))
    }));
}
