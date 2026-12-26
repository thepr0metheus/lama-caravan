//! Which fields of an answer an account that may only read is told as they are (#772). The program hides what its table names (`ViewerSight::field`), so a
//! field nobody thought of is told whole. A list of the fields that are told stops one: every new field is a decision.

use super::planted::Planted;
use crate::config::shown::viewer::ViewerSight;
use crate::store::base::Document;
use serde_json::Value;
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
            if ViewerSight::of(target.split('?').next().unwrap(), &Document::new()).is_some() {
                // A refusal is walked too: it has words of its own, and a viewer reads them.
                let (_, mut answer) = planted.door.get(&viewer, &target);
                Self::but_of_the_computer(&mut answer);
                told.walk("", &answer);
            }
        }
        for row in std::fs::read_to_string(Self::KEPT).unwrap().lines() {
            let row: Value = serde_json::from_str(row).unwrap();
            let Some((_, target)) = row["key"].as_str().unwrap().split_once(" · GET ") else { continue };
            let path = target.split(['?', ' ']).next().unwrap();
            if let Some(sight) = ViewerSight::of(path, &Document::new()).filter(|_| row["said"]["status"] == 200) {
                told.walk("", &sight.seen(&row["said"]["json"]));
            }
        }
        told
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
                    if Self::has_words(said) {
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
fn every_field_a_viewer_reads_words_in_was_decided_on() {
    let told = ToldFields::read(&Planted::new("viewer-told-fields")).0;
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
