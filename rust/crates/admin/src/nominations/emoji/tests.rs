#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a book of the test's own, and answers it compares itself")]

use super::super::{Book, Change};
use crate::domain::{author::Author, engine_icon::EngineIcon};
use rules::AppError;
use serde_json::{Value, json};

/// What the owner gave the first twelve (#792).
const FIRST: [(&str, &str); 12] = [
    ("all", "🧠"),
    ("count", "🧮"),
    ("logic", "🧩"),
    ("code", "💻"),
    ("front", "🎨"),
    ("back", "⚙️"),
    ("boss", "👔"),
    ("review", "🐞"),
    ("computer", "👆"),
    ("finish", "🏁"),
    ("honest", "😇"),
    ("research", "📚"),
];

/// A book and one person who changes it. Every change begins from the revision that is.
struct Desk {
    book: Value,
}

impl Desk {
    fn new() -> Self {
        Self { book: Book::initial() }
    }

    fn change(&mut self, op: &str, mut body: Value) -> Result<Value, AppError> {
        body["revision"] = self.book["revision"].clone();
        Change::apply(&mut self.book, &json!({}), op, &body, Author::Operator("tester"), 5)
    }

    fn put(&mut self, id: &str, emoji: impl Into<Value>) -> Result<Value, AppError> {
        self.change("save", json!({"id": id, "emoji": emoji.into()}))
    }

    /// Takes the change of this answer back, and an undo the same way.
    fn undo(&mut self, answer: &Value) -> Value {
        self.change("undo", json!({"change": answer["change"]["id"]})).unwrap()
    }

    fn shown(&self, id: &str) -> Value {
        let [person, agent] =
            [false, true].map(|agent| Book::page(&self.book, &json!({}), agent)["nominations"][id]["emoji"].take());
        assert_eq!(person, agent, "{id}: a person and an agent read one emoji");
        person
    }

    /// Whose emoji it is, as a refusal says it.
    fn taken(&mut self, id: &str, emoji: &str) -> Value {
        let before = self.book.clone();
        let mut answer = self.put(id, emoji).unwrap_err().answer();
        assert_eq!(self.book, before, "{emoji}");
        assert_eq!(answer["key"], "nominationEmojiTaken", "{emoji}: {answer}");
        answer["params"]["nomination"].take()
    }
}

#[test]
fn the_first_twelve_have_the_emoji_of_the_table_and_the_book_is_not_rewritten_for_it() {
    let mut desk = Desk::new();
    for (id, emoji) in FIRST {
        assert_eq!(desk.shown(id), emoji, "{id}");
        assert_eq!(EngineIcon::one(emoji), Some(emoji), "the table has it in the form a change is kept in");
    }
    assert_eq!(Book::rows(&desk.book["nominations"]).count(), FIRST.len());
    assert!(!desk.book.to_string().contains("emoji"), "a book of an earlier release stays as it is");
    let made = desk.change("save", json!({"name": "Sewing"})).unwrap();
    assert_eq!(
        desk.shown(made["change"]["categories"][0].as_str().unwrap()),
        "",
        "one of a person's own has none until it is given one"
    );
}

#[test]
fn an_emoji_is_changed_and_one_taken_away_does_not_come_back() {
    let mut desk = Desk::new();
    desk.put("code", "🚀").unwrap();
    assert_eq!(desk.shown("code"), "🚀");
    desk.put("all", "🏆").unwrap();
    assert_eq!(desk.shown("all"), "🏆", "the overall one is changed the same way");
    desk.put("code", "").unwrap();
    assert_eq!(desk.shown("code"), "");
    let again: Value = serde_json::from_str(&desk.book.to_string()).unwrap();
    assert_eq!(Desk { book: again }.shown("code"), "", "after a restart too");
    desk.change("save", json!({"id": "code", "name": "Programs", "hidden": true})).unwrap();
    assert_eq!(desk.shown("code"), "", "another change of the category leaves it");
    desk.put("code", "🚀").unwrap();
    desk.change("save", json!({"id": "code", "hidden": false})).unwrap();
    assert_eq!(desk.shown("code"), "🚀", "another change of the category leaves it");
}

#[test]
fn only_one_emoji_is_taken_for_one() {
    let mut desk = Desk::new();
    for words in ["rocket", "x", "1", " ", "🚀🚀", "🚀 🔥", "🚀!", "+"] {
        let answer = desk.put("code", words).unwrap_err().answer();
        assert_eq!(answer["key"], "nominationEmoji", "{words}: {answer}");
    }
    for other in [Value::Null, json!(5), json!(true), json!(["🚀"]), json!({"emoji": "🚀"})] {
        let answer = desk.put("code", other.clone()).unwrap_err().answer();
        assert_eq!((&answer["key"], &answer["params"]["field"]), (&json!("nominationInvalid"), &json!("emoji")), "{other}");
    }
    assert_eq!(desk.book, Book::initial(), "a refusal changes nothing");
    // A family, a flag and a hand of another colour are several signs and one emoji each.
    for emoji in ["👨‍👩‍👧", "🇪🇸", "👆🏽", "1️⃣"] {
        desk.put("code", emoji).unwrap();
        assert_eq!(desk.shown("code"), emoji);
    }
}

#[test]
fn an_emoji_written_another_way_is_the_same_one() {
    let mut desk = Desk::new();
    // The gear without the sign that asks for its picture: a keyboard may type it so.
    assert_eq!(desk.taken("code", "\u{2699}"), "back");
    desk.put("back", "").unwrap();
    desk.put("code", " \u{2699} ").unwrap();
    assert_eq!(desk.shown("code"), "\u{2699}\u{fe0f}", "it is kept in one form, whatever was typed");
    assert_eq!(desk.taken("back", "\u{2699}\u{fe0f}"), "code");
}

#[test]
fn no_two_categories_have_one_emoji() {
    let mut desk = Desk::new();
    assert_eq!(desk.taken("code", "🧩"), "logic", "one of the table is taken like any other");
    assert_eq!(desk.taken("code", "🧠"), "all", "the overall one has its own too");
    desk.put("logic", "🚀").unwrap();
    assert_eq!(desk.taken("code", "🚀"), "logic");
    desk.change("save", json!({"id": "logic", "hidden": true})).unwrap();
    assert_eq!(desk.taken("code", "🚀"), "logic", "a hidden one keeps its own");
    desk.put("code", "💻").unwrap();
    assert_eq!(desk.shown("code"), "💻", "its own is nobody else's");
    desk.put("code", "🧩").unwrap();
    assert_eq!(desk.shown("code"), "🧩", "what the other gave up is free");
    desk.put("logic", "").unwrap();
    desk.put("code", "🚀").unwrap();
    assert_eq!(desk.shown("code"), "🚀", "what was taken away from the other is free");
    desk.change("delete", json!({"nomination": "count"})).unwrap();
    desk.put("code", "🧮").unwrap();
    assert_eq!(desk.shown("code"), "🧮", "a category deleted for good lets its own go");
}

#[test]
fn a_new_category_comes_with_its_emoji_or_does_not_come() {
    let mut desk = Desk::new();
    let refused = desk.change("save", json!({"name": "Sewing", "emoji": "💻"})).unwrap_err().answer();
    assert_eq!((&refused["key"], &refused["params"]["nomination"]), (&json!("nominationEmojiTaken"), &json!("code")));
    assert_eq!(desk.book, Book::initial());
    let made = desk.change("save", json!({"name": "Sewing", "emoji": "🪡"})).unwrap();
    assert_eq!(made["change"]["categories"], json!(["n1"]));
    assert_eq!(desk.shown("n1"), "🪡");
}

/// An undo brings a whole row back, its emoji too, and somebody may have taken that meanwhile.
#[test]
fn what_comes_back_leaves_its_emoji_to_whoever_took_it_later() {
    let mut desk = Desk::new();
    let changed = desk.put("code", "🚀").unwrap();
    desk.put("logic", "💻").unwrap();
    let undone = desk.undo(&changed);
    assert_eq!(
        (desk.shown("code"), desk.shown("logic")),
        (json!(""), json!("💻")),
        "that of the table, which the row does not say"
    );
    desk.undo(&undone);
    assert_eq!((desk.shown("code"), desk.shown("logic")), (json!("🚀"), json!("💻")), "nobody has the rocket");

    // Of two that were given one emoji the first of the page has it (`Emojis::of`), so here the row that comes back has to say that it has none.
    desk.put("all", "🏆").unwrap();
    let changed = desk.put("all", "🎯").unwrap();
    desk.put("logic", "🏆").unwrap();
    desk.undo(&changed);
    assert_eq!((desk.shown("all"), desk.shown("logic")), (json!(""), json!("🏆")), "it stands above the one that took it");

    let made = desk.change("save", json!({"name": "Sewing", "emoji": "🪡"})).unwrap();
    let id = made["change"]["categories"][0].as_str().unwrap().to_owned();
    let gone = desk.undo(&made);
    assert!(desk.book["nominations"].get(&id).is_none(), "an addition taken back leaves no row, and none with an emoji alone");
    desk.put("front", "🪡").unwrap();
    desk.undo(&gone);
    assert_eq!(desk.book["nominations"][&id]["name"], "Sewing");
    assert_eq!((desk.shown(&id), desk.shown("front")), (json!(""), json!("🪡")));
}

#[test]
fn an_undo_brings_an_emoji_back_that_nobody_took() {
    let mut desk = Desk::new();
    let changed = desk.put("code", "🚀").unwrap();
    let undone = desk.undo(&changed);
    assert_eq!(desk.shown("code"), "💻");
    assert!(desk.book["nominations"]["code"].get("emoji").is_none(), "the row is what it was");
    desk.undo(&undone);
    assert_eq!(desk.shown("code"), "🚀");
}

/// A release before #792 keeps the field and knows no rule of it: an undo there may leave two categories with one emoji.
#[test]
fn a_book_with_one_emoji_twice_shows_it_once() {
    let mut desk = Desk::new();
    desk.book["nominations"]["logic"]["emoji"] = json!("💻");
    assert_eq!((desk.shown("code"), desk.shown("logic")), (json!(""), json!("💻")), "the one that was given it has it");
    desk.book["nominations"]["boss"]["emoji"] = json!("🚀");
    desk.book["nominations"]["back"]["emoji"] = json!("🚀");
    assert_eq!(
        (desk.shown("back"), desk.shown("boss")),
        (json!("🚀"), json!("")),
        "of two that were given it the first of the page"
    );
    desk.book["nominations"]["back"]["order"] = json!(40);
    assert_eq!(
        (desk.shown("back"), desk.shown("boss")),
        (json!(""), json!("🚀")),
        "of two that were given it the first of the page"
    );
    assert_eq!(desk.taken("count", "🚀"), "boss");
    for strange in [json!("rocket"), json!(5), Value::Null] {
        desk.book["nominations"]["all"]["emoji"] = strange;
        assert_eq!(desk.shown("all"), "", "what is no emoji is none");
    }
}
