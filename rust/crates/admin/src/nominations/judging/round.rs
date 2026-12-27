//! One round of judging as the file holds it: who judges, until when, and how far each of them is. The scores, the reasons and whose answer a number is stand in
//! it too, and shut.

use super::Book;
use super::dealing::Kind;
use serde_json::{Value, json};

/// What a round has come to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum State {
    /// Judges are at work.
    On,
    /// Whoever was to be done is: the names may be opened.
    Ended,
    /// The time is over, and nobody was done.
    Void,
    /// The names are open, and the scores are in the book.
    Opened,
}

impl State {
    fn word(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Ended => "ended",
            Self::Void => "void",
            Self::Opened => "opened",
        }
    }
}

/// A round of the file.
#[derive(Clone, Copy)]
pub(super) struct Round<'file>(pub(super) &'file Value);

impl<'file> Round<'file> {
    /// How long a judge's key is good: a day.
    pub(super) const TERM: i64 = 24 * 60 * 60;

    /// Whether `said` is a round this program wrote, as far as anything below reads it.
    pub(super) fn whole(said: &Value) -> bool {
        let words = ["nomination", "lock", "word", "deal"].iter().all(|field| said[*field].is_string());
        let numbers = said["id"].is_u64() && said["of"].is_u64() && said["until"].is_i64();
        let seats = said["judges"]
            .as_array()
            .is_some_and(|seats| seats.iter().all(|seat| seat["name"].is_string() && seat["scores"].is_object()));
        words && numbers && seats && said["questions"].is_array() && Kind::read(&said["kind"]).is_some()
    }

    pub(super) fn id(&self) -> u64 {
        // absent-ok: `whole` lets no round without a number in, and no deck has the number 0.
        self.0["id"].as_u64().unwrap_or(0)
    }

    fn text(&self, field: &str) -> &'file str {
        // absent-ok: `whole` lets no round without these words in; the empty one is no category, no lock and in no box.
        self.0[field].as_str().unwrap_or("")
    }

    pub(super) fn nomination(&self) -> &'file str {
        self.text("nomination")
    }

    /// The word that stands in every box of the round. A box carried here from another round does not pass for one of this.
    pub(super) fn word(&self) -> &'file str {
        self.text("word")
    }

    pub(super) fn is_under(&self, lock: &str) -> bool {
        self.text("lock") == lock
    }

    /// How many answers each judge has.
    pub(super) fn of(&self) -> usize {
        // absent-ok: `whole` lets no round without the number in.
        self.0["of"].as_u64().unwrap_or(0) as usize
    }

    /// What it asks its judges about. A question is told from one of any other book, which a number alone is not (`Book::asked`).
    pub(super) fn questions(&self) -> impl Iterator<Item = &'file str> + use<'file> {
        self.0["questions"].as_array().into_iter().flatten().filter_map(Value::as_str)
    }

    /// Those of its questions `book` asks, by their numbers there. One deleted for good is none of them.
    pub(super) fn tasks<'book>(&self, book: &'book Value) -> impl Iterator<Item = &'file str> + use<'file, 'book> {
        self.questions().filter_map(|question| Book::number(book, question))
    }

    /// Whether it judges `nomination` of `book`. A lost book is begun anew and counts from one again: a round of the former one is of no category there. It
    /// stays in the file as it is, for with a copy of its book it is in its place again.
    pub(super) fn is_about(&self, book: &Value, nomination: &str) -> bool {
        self.nomination() == nomination && self.is_of(book)
    }

    pub(super) fn is_of(&self, book: &Value) -> bool {
        self.tasks(book).next().is_some()
    }

    pub(super) fn seats(&self) -> impl Iterator<Item = Seat<'file>> + use<'file> {
        let of = self.of();
        self.0["judges"].as_array().into_iter().flatten().map(move |said| Seat { said, of })
    }

    /// When its keys end. The page has this moment of the round it shows, and no two rounds of a category have the same one: an order to end a round names it by that.
    pub(super) fn until(&self) -> i64 {
        // absent-ok: `whole` lets no round without its end in.
        self.0["until"].as_i64().unwrap_or(0)
    }

    pub(super) fn state(&self, now: i64) -> State {
        if self.0["opened"].is_i64() {
            return State::Opened;
        }
        let done = self.seats().any(|seat| seat.done());
        let at_work = now < self.until() && self.seats().any(|seat| seat.at_work());
        match (at_work, done) {
            (true, _) => State::On,
            (false, true) => State::Ended,
            (false, false) => State::Void,
        }
    }

    /// Whether the names of its tasks were open and are closed again: a round that scores everything anew.
    pub(super) fn shuts(&self, now: i64) -> bool {
        self.kind() == Some(Kind::Again) && self.closed(now)
    }

    /// Whether what its judges said is still closed.
    pub(super) fn closed(&self, now: i64) -> bool {
        matches!(self.state(now), State::On | State::Ended)
    }

    pub(super) fn kind(&self) -> Option<Kind> {
        Kind::read(&self.0["kind"])
    }

    /// Whether the file holds something of the round that nobody may use any more (`tidy`).
    pub(super) fn stale(&self, now: i64) -> bool {
        self.state(now) != State::On && self.seats().any(|seat| seat.said.get(Seat::KEY).is_some())
    }

    /// Takes from the round what nobody may use any more. A judge that is done, or whose time is over, has no way to the answers: the fingerprint of its key
    /// goes, and what the key opened goes with it. A judge that was not done keeps its name alone, for the page to say who did not come to the end.
    pub(super) fn tidy(round: &mut Value, now: i64) {
        let (on, of) = (Round(round).state(now) == State::On, Round(round).of());
        for said in round["judges"].as_array_mut().into_iter().flatten() {
            let (done, at_work) = (Seat { said, of }.done(), Seat { said, of }.at_work());
            if on && at_work {
                continue;
            }
            if let Some(fields) = said.as_object_mut() {
                fields.shift_remove(Seat::KEY);
                if !done {
                    fields.shift_remove(Seat::ORDER);
                    fields.insert(Seat::OUT.to_string(), json!(true));
                    fields.insert(Seat::SCORES.to_string(), json!({}));
                }
            }
        }
    }

    /// What the page is told, and under which field: the owner sees every judge and how far it is, anybody else only how many of them are done. A round whose
    /// names are open is told as one: that there is something to open.
    pub(super) fn told(&self, whole: bool, now: i64) -> (&'static str, Value) {
        let state = self.state(now);
        if state == State::Opened {
            return ("opened", json!(true));
        }
        let done = self.seats().filter(Seat::done).count();
        let mut line =
            json!({"state": state.word(), "kind": self.kind().map(Kind::word), "judges": self.seats().count(), "done": done});
        if whole {
            line["until"] = json!(self.until());
            line["of"] = json!(self.of());
            line["judges"] = self.seats().map(|seat| seat.told()).collect();
        }
        ("round", line)
    }
}

/// One judge of a round, and what the file holds of it.
#[derive(Clone, Copy)]
pub(super) struct Seat<'file> {
    pub(super) said: &'file Value,
    of: usize,
}

impl<'file> Seat<'file> {
    /// The fingerprint of its key and the way the key opens, `{mark, pack}`; the owner's own seat has the way alone, under the lock of the answers. It goes
    /// with the last score.
    pub(super) const KEY: &'static str = "key";
    /// Which answer each of its numbers is, shut.
    pub(super) const ORDER: &'static str = "order";
    /// Its scores by number, each shut.
    pub(super) const SCORES: &'static str = "scores";
    /// It was not done when the round ended, and does not count.
    pub(super) const OUT: &'static str = "out";
    /// How many models it named that were refused.
    pub(super) const REFUSED: &'static str = "refused";

    pub(super) fn name(&self) -> &'file str {
        // absent-ok: `Round::whole` lets no judge without a name in.
        self.said["name"].as_str().unwrap_or("")
    }

    /// Whether the owner sits here: a person, with no key and no model.
    pub(super) fn own(&self) -> bool {
        self.said["own"] == true
    }

    /// Whether it said who it is. The owner has no need to.
    pub(super) fn named(&self) -> bool {
        self.own() || self.said["named"].is_i64()
    }

    pub(super) fn model(&self) -> Option<&'file str> {
        self.said["model"].as_str()
    }

    pub(super) fn scored(&self) -> usize {
        // absent-ok: `Round::whole` lets no judge without its scores in.
        self.said[Self::SCORES].as_object().map_or(0, serde_json::Map::len)
    }

    /// Whether it scored every answer it has.
    pub(super) fn done(&self) -> bool {
        self.of > 0 && self.scored() >= self.of
    }

    fn at_work(&self) -> bool {
        !self.done() && self.said[Self::OUT] != true
    }

    /// Whether `mark` is the fingerprint of its key.
    pub(super) fn is_known_by(&self, mark: &str) -> bool {
        self.said[Self::KEY]["mark"].as_str().is_some_and(|held| net::Randomness::same(held.as_bytes(), mark.as_bytes()))
    }

    /// The line its way to the answers is shut in.
    pub(super) fn pack(&self) -> Option<&'file str> {
        self.said[Self::KEY]["pack"].as_str()
    }

    fn told(&self) -> Value {
        let mut line = json!({"name": self.name(), "scored": self.scored(), "done": self.done()});
        if self.own() {
            line["own"] = json!(true);
        } else if self.named() {
            line["model"] = json!(self.model());
        }
        if self.said[Self::OUT] == true {
            line[Self::OUT] = json!(true);
        }
        line
    }
}
