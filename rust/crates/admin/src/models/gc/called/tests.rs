//! What a page calls the assemblies that need a file (issue #772).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a helper of a test may stop where it found something wrong"
)]

use super::super::tests::{controller, put};
use super::*;

/// A person knows an assembly by the name a client asks for it by, and by the name its machine has on the board. The page of the models printed «box:c1».
#[test]
fn an_assembly_that_needs_a_file_is_called_by_its_name_and_its_machine() {
    let (_folder, app) = controller("called");
    put(&app, "M/a/Q4/x-00001-of-00002.gguf", b"1");
    let slot = |host: &str, config: Value| json!({"hostId": host, "config": config});
    let slots = json!({
        "c1": slot("box", json!({"MODEL_NAME": "day", "ALIAS": "not this", "MODEL_FILE": "M/a/Q4/x-00001-of-00002.gguf"})),
        "c2": slot("gpu", json!({"MODEL_FILE": "M/a/Q4/x-00001-of-00002.gguf"})),
        "c3": slot("box", json!({"ALIAS": "twin", "MODEL_FILE": "N/n.gguf"})),
        "c4": slot("box", json!({"ALIAS": "twin", "MODEL_FILE": "N/other.gguf"})),
        "c5": slot("gpu", json!({"ALIAS": "twin", "MODEL_FILE": "N/n.gguf"})),
        "c6": slot("", json!({"MODEL_FILE": "N/n.gguf"})),
        "c7": slot("gpu", json!({})),
    });
    app.admin.saving(|doc| {
        let machines =
            json!({"serverSlots": slots, "hosts": {"box": {"name": "box-1"}, "gpu": {}}, "clientAliases": {"box": "Studio"}});
        doc.insert("topology".to_string(), machines);
    });
    let list = ModelGc::of(&app).list_unused();
    let words = json!({
        "box:c1": "day (Studio)", "gpu:c2": "x (gpu)", "gpu:c5": "twin (gpu)", "?:c6": "n (?)", "gpu:c7": "cell-c7 (gpu)",
        "box:c3": "twin (Studio, c3)", "box:c4": "twin (Studio, c4)",
    });
    assert_eq!(list["assemblies"], words, "two of one name on one machine are told apart by their cells");
    assert_eq!(list["files"][0]["referencedBy"], json!(["box:c1", "gpu:c2"]), "a deletion takes the marks back as they came");
}

/// An answer about one repository says the words of those its rows name, and of nobody else; the controller's own launch config is no assembly.
#[test]
fn an_answer_says_the_words_of_the_assemblies_it_names() {
    let (_folder, app) = controller("called-among");
    app.admin.saving(|doc| {
        let one = |name: &str| json!({"hostId": "box", "config": {"MODEL_NAME": name}});
        doc.insert("topology".to_string(), json!({"serverSlots": {"c1": one("day"), "c2": one("night")}, "hosts": {}}));
    });
    let among = |rows: Value| Called::of(&app).among(rows.as_array().unwrap().iter()).said();
    let rows = json!([{"referencedBy": ["box:c2", References::OWN_CONFIG, "box:c9"]}, {"referencedBy": ["box:c2"]}, {"referencedBy": null}, {}]);
    assert_eq!(among(rows), json!({"box:c2": "night (box)"}), "an assembly gone meanwhile has no words either");
    assert_eq!(among(json!([])), json!({}));
    let marks = ["box:c2", "box:c9"].map(str::to_string);
    assert_eq!(Called::of(&app).say(&marks), "night (box), box:c9", "in a sentence it stays by its mark, and is not left out");
}
