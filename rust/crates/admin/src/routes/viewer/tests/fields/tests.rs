//! Which fields of an answer an account that may only read is told as they are (#772). The program hides what its table names (`ViewerSight::field`), so a
//! field nobody thought of is told whole. A list of the fields that are told stops one: every new field is a decision.

use super::Door;
use super::planted::Planted;
use crate::config::shown::viewer::ViewerSight;
use crate::store::base::Document;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The fields a viewer reads words in, each as «what it stands under.its name», the way the table names them.
#[derive(Default)]
struct ToldFields(BTreeSet<String>);

impl ToldFields {
    /// The list, one field a line and in the order of letters: two branches that add a field each do not meet in it.
    const LIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/tables/viewer_fields.txt");
    const WRITE: &str = "CARAVAN_VIEWER_FIELDS_WRITE";
    /// The answers of a whole caravan, as `scripts/test_rust_admin_conformance.py` keeps them: they have the fields the test's own controller has not.
    const KEPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tests/frozen/admin.jsonl");

    /// What a viewer reads of `planted`'s answers and of the kept ones.
    fn read(planted: &Planted) -> Self {
        let mut told = Self::default();
        let viewer = planted.door.sign_in("viewer");
        for target in planted.addresses() {
            let path = target.split('?').next().unwrap();
            if Self::reads("GET", path) {
                // Every address gets a decision, including those that have no answer on this machine.
                told.0.insert(format!("@{path}"));
                if path == "/openapi.json" {
                    continue;
                } // Its schemas are walked below.
                let (_, body) = planted.door.ask(&viewer, "GET", &target, "");
                let Ok(mut answer) = serde_json::from_str(&body) else { continue };
                Self::but_of_the_computer(&mut answer);
                told.walk("", &answer);
            }
        }
        for (path, asked) in planted.questions() {
            let (_, body) = planted.door.ask(&viewer, "POST", &path, &asked);
            told.0.insert(format!("@POST {path}"));
            told.walk("", &serde_json::from_str(&body).unwrap());
        }
        let mut board = planted.board_with_missing_model(&viewer);
        Self::but_of_the_computer(&mut board);
        told.walk("", &board);
        // A healthy store lacks the mount diagnostics. Include the unmounted case even on a healthy host.
        if Self::reads("GET", "/api/model-stores") {
            let missing = planted.door.folder.path.join("unmounted");
            told.walk("mount", &crate::models::stores::MountFacts::at(missing.to_str().unwrap()));
        }
        // Walk both forms on every host. An empty image says nothing of its OS and has no package rows.
        // The live read above still catches new fields on the OS that supplies them.
        if Self::reads("GET", "/api/packages") {
            told.walk("", &serde_json::json!({"os":null, "packages":[]}));
            told.walk(
                "",
                &serde_json::json!({
                    "os":{"name":"debian","version":"12","listed":true},
                    "packages":[{"ecosystem":"Debian:12","name":"a","version":"1.0"}]
                }),
            );
        }
        for row in std::fs::read_to_string(Self::KEPT).unwrap().lines() {
            let row: Value = serde_json::from_str(row).unwrap();
            let Some((_, target)) = row["key"].as_str().unwrap().split_once(" · GET ") else { continue };
            let path = target.split(['?', ' ']).next().unwrap();
            if Self::reads("GET", path) && path != "/openapi.json" {
                let answer = &row["said"]["json"];
                let seen = ViewerSight::of(path, &Document::new()).map(|sight| sight.seen(answer));
                told.walk("", seen.as_ref().unwrap_or(answer));
            }
        }
        // A field conditional on the state of a machine may be absent from both samples. Walk the declared
        // answers too, including optional fields of each referenced type, once per type.
        let api: Value = serde_json::from_str(include_str!("../../../openapi.json")).unwrap();
        let mut visited = BTreeSet::new();
        for (path, verbs) in api["paths"].as_object().unwrap() {
            for (verb, said) in verbs.as_object().unwrap() {
                if Self::reads(&verb.to_uppercase(), path)
                    && let Some(responses) = said["responses"].as_object()
                {
                    for response in responses.values() {
                        told.schema(&api, path, &response["content"]["application/json"]["schema"], &mut visited);
                    }
                }
            }
        }
        told
    }

    fn reads(method: &str, path: &str) -> bool {
        use crate::web::access::{Access, RouteAccess};
        RouteAccess::viewer_may(method, path) && RouteAccess::kind(method, path) != Access::Machine
    }

    fn schema(&mut self, api: &Value, holder: &str, schema: &Value, visited: &mut BTreeSet<String>) {
        let Some(row) = schema.as_object() else { return };
        if let Some(reference) = schema["$ref"].as_str().and_then(|word| word.strip_prefix('#'))
            && visited.insert(reference.to_string())
        {
            self.schema(api, reference.rsplit('/').next().unwrap(), api.pointer(reference).unwrap(), visited);
        }
        if let Some(fields) = schema["properties"].as_object() {
            for (name, field) in fields {
                self.0.insert(format!("#{holder}/{name}"));
                self.schema(api, name, field, visited);
            }
        }
        for (key, child) in row {
            match key.as_str() {
                "items" | "additionalProperties" => self.schema(api, holder, child, visited),
                "oneOf" | "allOf" | "anyOf" => {
                    for part in child.as_array().unwrap() {
                        self.schema(api, holder, part, visited);
                    }
                }
                _ => {}
            }
        }
    }

    /// `answer` without what the computer the test runs on says of itself: another has other fields. The kept answers have these of one computer.
    fn but_of_the_computer(answer: &mut Value) {
        match answer {
            Value::Object(row) => {
                row.retain(|name, _| !["cpu", "gpu", "memory", "disk", "net", "processes"].contains(&name.as_str()));
                row.values_mut().for_each(Self::but_of_the_computer);
            }
            Value::Array(rows) => rows.iter_mut().for_each(Self::but_of_the_computer),
            _ => {}
        }
    }

    /// The rows of a list stand under the list's name, as they do in the table.
    fn walk(&mut self, holder: &str, said: &Value) {
        match said {
            Value::Object(row) => {
                for (name, said) in row {
                    let name = Self::called(name);
                    // Review both fields remembered for a removed model together, including the numeric timestamp (#775).
                    if Self::has_words(said) || (holder, name) == ("steps", "deletedAt") {
                        self.0.insert(format!("{holder}.{name}"));
                    }
                    self.walk(name, said);
                }
            }
            Value::Array(rows) => rows.iter().for_each(|row| self.walk(holder, row)),
            _ => {}
        }
    }

    /// Whether words stand in `said`, or nothing does: what is empty here may hold words elsewhere. A value hidden whole has none.
    fn has_words(said: &Value) -> bool {
        match said {
            Value::Null => true,
            Value::String(word) => word != ViewerSight::MARK,
            Value::Array(rows) => rows.is_empty() || rows.iter().any(|row| !row.is_object() && Self::has_words(row)),
            Value::Object(row) => row.is_empty(),
            Value::Bool(_) | Value::Number(_) => false,
        }
    }

    /// The name of a field, or `*` for a key of a table by something else: a build, an engine ID, a setting, a client.
    fn called(name: &str) -> &str {
        let letters = name.starts_with(|letter: char| letter.is_ascii_lowercase())
            && name.chars().all(|letter| letter.is_ascii_alphanumeric());
        let build =
            name.len() == Planted::OWN.len() && name.starts_with('c') && name.chars().all(|letter| letter.is_ascii_hexdigit());
        if letters && !build { name } else { "*" }
    }
}

#[test]
fn a_viewer_reads_a_missing_model_and_its_date_but_cannot_ask_for_replacements() {
    let planted = Planted::new("viewer-pool-row");
    let door = &planted.door;
    let viewer = door.sign_in("viewer");
    let board = planted.board_with_missing_model(&viewer);
    let row = &board["pools"][0]["steps"][0];
    assert_eq!(row["outputName"], "Iris");
    assert_eq!(row["deletedAt"], Door::NOW - 60);
    let body = json!({"poolId":"garden-1", "rowId":"r1"}).to_string();
    let preview = |cookie: &str| door.ask(cookie, "POST", "/api/pools/replacements", &body);
    assert_eq!(Door::status(&preview(&viewer).0), 403);
    let (head, answer) = preview(&door.sign_in("admin"));
    assert_eq!(Door::status(&head), 200, "{answer}");
    assert_eq!(serde_json::from_str::<Value>(&answer).unwrap()["models"][0]["name"], "Iris");
}

#[test]
fn every_field_a_viewer_reads_words_in_was_decided_on() {
    let told = ToldFields::read(&Planted::new("viewer-told-fields")).0;
    assert!(told.contains("@/api/gpu-driver/machines"), "a read outside the filtered answers");
    assert!(told.contains("#DriverState/rebootPendingPackages"), "a field of a machine waiting for a reboot");
    if std::env::var_os(ToldFields::WRITE).is_some() {
        std::fs::write(ToldFields::LIST, told.iter().map(|field| format!("{field}\n")).collect::<String>()).unwrap();
    }
    let list = std::fs::read_to_string(ToldFields::LIST).unwrap();
    let decided: BTreeSet<String> = list.lines().map(str::to_string).collect();
    let (new, gone): (Vec<_>, Vec<_>) = (told.difference(&decided).collect(), decided.difference(&told).collect());
    let command = format!("{}=1 cargo test -p admin --lib viewer::tests::fields", ToldFields::WRITE);
    assert!(
        new.is_empty(),
        "a viewer reads {new:?} as they are, and nobody decided on that. A field that may hold words of an engine, of a machine, of another server or of a \
         person is hidden, or told without the keys in it, by a row of `ViewerSight::field`. One every account may read goes into the list: {command}"
    );
    assert!(gone.is_empty(), "no answer has {gone:?} any more, or a viewer is told them no more. Write the list anew: {command}");
}
