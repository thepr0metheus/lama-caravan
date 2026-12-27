//! The answers dealt to their judges. The owner's password opens them for as long as this takes. What the judges read stands from then on in a file of its own,
//! without a name; whose answer each number is stands under the password again.

use super::brief::Brief;
use super::chance::Chance;
use super::key::{JudgeKey, Shut};
use super::refused::Refused;
use super::round::{Round, Seat, State};
use super::unnamed::Unnamed;
use super::verdicts::Verdicts;
use super::{Book, Judging};
use crate::nominations::answers::Unlocked;
use crate::nominations::{Answers, Builds, Change, Spoiled};
use net::{Base64Std, Randomness, Sha256};
use rules::AppError;
use serde_json::{Value, json};

/// Which answers of a category a round is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Those that wait for judges.
    Waiting,
    /// All of them, by judges who begin anew: the names close, and what was said before goes when these judges are done.
    Again,
    /// Those the judges have scored: one more judge is added to them, and the names stay open.
    More,
}

impl Kind {
    pub(super) fn word(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Again => "again",
            Self::More => "more",
        }
    }

    pub(super) fn read(said: &Value) -> Option<Self> {
        [Self::Waiting, Self::Again, Self::More].into_iter().find(|kind| said == kind.word())
    }

    /// Whether judges can score the answers to `task`: it is of `category`, it is still asked, and it says what is worth a 10.
    pub(super) fn asks(task: &Value, category: &str) -> bool {
        task["nomination"] == category && task["removed"] != true && task["rule"].is_string()
    }

    /// Whether the answers of `person` are judged: a hidden participant is out of the page, and costs no judge anything.
    pub(super) fn shown(person: &Value) -> bool {
        person.is_object() && person["hidden"] != true
    }

    /// Whether an answer goes to the judges: `mark` as the book has it, `seen` as its readers have it.
    pub(super) fn takes(self, mark: &Value, seen: &Value) -> bool {
        mark["mark"] == Verdicts::PENDING
            && match self {
                Self::Waiting => Verdicts::waits(seen),
                Self::Again => true,
                Self::More => mark["said"].as_array().is_some_and(|said| !said.is_empty()),
            }
    }
}

/// What the owner orders: who judges what.
pub(crate) struct Order<'body> {
    nomination: &'body str,
    kind: Kind,
    /// The names of the agents. One name twice is one agent on two models: two judges.
    agents: Vec<&'body str>,
    /// The owner's own name, where the owner judges too.
    own: Option<&'body str>,
    /// The language the judges give their reasons in: the page's.
    language: &'static str,
}

impl<'body> Order<'body> {
    /// The most judges of one round. Every one of them reads every answer, at the owner's cost.
    const MOST: usize = 12;
    const NAME: usize = 60;
    const LANGUAGES: [(&'static str, &'static str); 6] =
        [("ar", "Arabic"), ("de", "German"), ("en", "English"), ("es", "Spanish"), ("ru", "Russian"), ("zh", "Chinese")];

    /// The order `body` gives, `user` the one who gives it.
    pub(crate) fn read(body: &'body Value, user: &'body str) -> Result<Self, AppError> {
        let kind = body.get("kind").map_or(Some(Kind::Waiting), Kind::read).ok_or_else(|| Change::bad("kind"))?;
        let mut agents = Vec::new();
        for said in body["judges"].as_array().ok_or_else(|| Change::bad("judges"))? {
            // A name goes into a text and into a request the judge writes: one line of it, with no letter that is not seen.
            let name = said.as_str().map(str::trim).filter(|name| !name.is_empty() && !name.chars().any(char::is_control));
            agents.push(name.filter(|name| name.chars().count() <= Self::NAME).ok_or_else(|| Change::bad("judges"))?);
        }
        let own = match body.get("own") {
            None | Some(Value::Bool(false)) => None,
            Some(Value::Bool(true)) => Some(user),
            Some(_) => return Err(Change::bad("own")),
        };
        if !(1..=Self::MOST).contains(&(agents.len() + usize::from(own.is_some()))) {
            return Err(Change::bad("judges"));
        }
        let language = Self::LANGUAGES.iter().find(|(code, _)| body["language"] == *code).map(|(_, name)| *name);
        let language = language.ok_or_else(|| Change::bad("language"))?;
        Ok(Self { nomination: Change::word(body, "nomination", 120)?, kind, agents, own, language })
    }

    fn seats(&self) -> usize {
        self.agents.len() + usize::from(self.own.is_some())
    }
}

/// The answers of a round without names, in an order of chance, and whose each of them is.
pub(super) struct Dealt {
    /// What the judges read: `{tasks: [{text, rule, answers: [{text, tail?, cut?}]}]}`.
    deck: Value,
    /// Whose each answer of the deck is, in its order.
    people: Vec<Value>,
    questions: Vec<String>,
    /// How many answers each task of the deck has.
    counts: Vec<usize>,
}

impl Dealt {
    /// Whose answer a line of `people` is: the participant's, with a digest of the text it gave. A model asked again gives another text, and the score of the
    /// old one is not the new one's (`opening`). None for an answer nobody can judge: there is no text, its box does not open, or the text is of a mark before
    /// this one, for the new one found no room (`Answers::current`).
    pub(super) fn of_participant(person: &str, question: &str, answer: &Value) -> Option<Value> {
        if !answer["text"].is_string() || answer["remarked"] == true {
            return None;
        }
        let said = json!([answer["text"], answer["tail"], answer["cut"]]).to_string();
        Some(json!({"person": person, "question": question, "digest": Sha256::of(said.as_bytes())}))
    }

    /// Collects the answers `order` is about. One nobody can judge goes to nobody, and a task without an answer brings no spoiled one.
    fn collect(
        order: &Order<'_>,
        (book, seen): (&Value, &Value),
        people: &Value,
        (lock, unlocked): (&str, &Unlocked<'_>),
    ) -> Result<Self, AppError> {
        let unnamed = Unnamed::of(Book::rows(people)).ok_or_else(Refused::chance)?;
        let mut dealt = Self { deck: json!({"tasks": []}), people: Vec::new(), questions: Vec::new(), counts: Vec::new() };
        for task in Book::rows(&book["tasks"]).filter(|task| Kind::asks(task, order.nomination)) {
            let Some(id) = task["id"].as_str() else { continue };
            let Some(question) = Book::asked(book, id) else { continue };
            let answers = unlocked.answers(id, None).map_err(|refusal| refusal.told())?;
            let mut rows = Vec::new();
            for (person, answer) in answers.as_object().into_iter().flatten() {
                let takes = order.kind.takes(&book["results"][person][id], &seen["results"][person][id]);
                if takes
                    && Kind::shown(&people[person])
                    && let Some(whose) = Self::of_participant(person, &question, answer)
                {
                    rows.push((whose, unnamed.answer(answer)));
                }
            }
            if rows.is_empty() {
                continue;
            }
            for (at, line) in Spoiled::boxes(task, Some(lock)).enumerate() {
                if let Some(answer) = unlocked.read(Change::SPOILED, line) {
                    rows.push((json!({"spoiled": at, "question": question}), unnamed.answer(&answer)));
                }
            }
            let mut answers = Vec::with_capacity(rows.len());
            for at in Chance::order(rows.len()).ok_or_else(Refused::chance)? {
                if let Some((whose, answer)) = rows.get(at) {
                    dealt.people.push(whose.clone());
                    answers.push(answer.clone());
                }
            }
            dealt.questions.push(question);
            dealt.counts.push(answers.len());
            if let Some(tasks) = dealt.deck["tasks"].as_array_mut() {
                tasks.push(json!({"text": task["text"], "rule": task["rule"], "answers": answers}));
            }
        }
        if dealt.people.is_empty() { Err(Refused::Nothing.told()) } else { Ok(dealt) }
    }

    /// For each of `seats` judges, which answer of the deck stands under each of its numbers. A judge goes task by task, so the numbers of one task are together.
    fn orders(&self, seats: usize) -> Option<Vec<Vec<usize>>> {
        let mut orders = vec![Vec::with_capacity(self.people.len()); seats];
        let mut before = 0;
        for count in &self.counts {
            for (order, own) in orders.iter_mut().zip(Chance::orders(seats, *count)?) {
                order.extend(own.into_iter().map(|at| before + at));
            }
            before += count;
        }
        Some(orders)
    }
}

/// A round made up and not given yet.
struct Made {
    round: Value,
    /// The key of the deck's file.
    deck_key: Vec<u8>,
    /// The key of each agent, in the order's order. It is said once, in the answer to the one who ordered the round.
    keys: Vec<String>,
}

impl Judging<'_> {
    /// What the way to the answers is shut for in the owner's own seat, which has no key.
    pub(super) const SEAT: &'static str = "judging-seat";
    pub(super) const DEAL: &'static str = "judging-deal";
    pub(super) const NUMBERS: &'static str = "judging-order";

    /// Gives the answers of a category to its judges: `{"texts": [{"name", "text"}], …}`, a text for each agent with a key of its own in it. The keys are told
    /// here and never again.
    pub(crate) fn give(&self, order: &Order<'_>, password: &str, address: &str, now: i64) -> Result<Value, AppError> {
        let asked = Book::read(&self.app.nominations)?;
        Book::described(&asked, order.nomination)?;
        // Asked before the password is counted, and once more in the change below: another window may give the same answers meanwhile.
        self.look(|rounds| Self::free(rounds.iter().copied(), &asked, order.nomination, now))??;
        let builds = Builds::snapshot(self.app);
        // Whose lock it is, before the count: a password forgotten meanwhile leaves a round of a lock that is gone, and no key of it opens anything.
        let lock = self.lock().ok_or_else(|| crate::nominations::Refusal::NoPassword.told())?;
        let unlocked = Answers::of(self.app).unlock(password).map_err(|refusal| refusal.told())?;
        // The count takes long, and the book is read after it. From here until the round stands in its file nobody takes an answer out of the book.
        let _turn = self.turn();
        let book = Book::read(&self.app.nominations)?;
        let category = Book::described(&book, order.nomination)?;
        let people = Book::people(&book, &builds);
        let seen = self.seen(book.clone(), false, now);
        let dealt = Dealt::collect(order, (&book, &seen), &people, (&lock, &unlocked))?;
        drop(unlocked);
        let Made { mut round, deck_key, keys } = self.made(order, &dealt, now)?;
        round["lock"] = json!(lock);
        // absent-ok: a book without a score speaks of no round.
        let spoken = Self::spoken(&book).last().copied().unwrap_or(0);
        let id = self.change(now, |held| {
            Self::free(held.rounds.iter().map(Round), &book, order.nomination, now)?;
            held.rounds.retain(|round| !Round(round).is_about(&book, order.nomination) || Round(round).state(now) != State::Void);
            // A file that was lost counts from one again, and the scores in the book are of rounds with those numbers.
            held.last = held.last.max(spoken);
            Ok(held.add(round))
        })?;
        // The round is in the file first: a deck of no round is one the next sweep takes away. Nobody has a key yet.
        if let Err(why) = self.file().decks.write(id, &deck_key, &dealt.deck) {
            self.change(now, |held| {
                held.rounds.retain(|round| Round(round).id() != id);
                Ok(())
            })?;
            return Err(Refused::Write(why).told());
        }
        let brief = Brief { category: &category, address, answers: dealt.people.len(), language: order.language };
        let texts = order.agents.iter().zip(&keys).map(|(name, key)| json!({"name": name, "text": brief.to(name, key)}));
        Ok(json!({"ok": true, "of": dealt.people.len(), "until": now + Round::TERM, "texts": texts.collect::<Vec<_>>()}))
    }

    /// Whose each answer behind `deal` is, in the order of the deck: a test looks there, and the program tells it to nobody.
    #[cfg(test)]
    pub(crate) fn dealt(&self, password: &str, deal: &str) -> Option<Value> {
        Some(Answers::of(self.app).unlock(password).ok()?.read(Self::DEAL, deal)?["people"].take())
    }

    /// One category has one round at a time: two of them would write their scores over each other.
    fn free<'file>(
        mut rounds: impl Iterator<Item = Round<'file>>,
        book: &Value,
        nomination: &str,
        now: i64,
    ) -> Result<(), AppError> {
        if rounds.any(|round| round.is_about(book, nomination) && round.closed(now)) { Err(Refused::On.told()) } else { Ok(()) }
    }

    /// Makes the round up. Whatever needs the lock of the answers or the system's chance is done here, with no lock of ours held.
    fn made(&self, order: &Order<'_>, dealt: &Dealt, now: i64) -> Result<Made, AppError> {
        let answers = Answers::of(self.app);
        let shut = |purpose, said: &Value| answers.shut(purpose, said).map_err(|refusal| refusal.told());
        let word = Randomness::token_urlsafe(12).ok_or_else(Refused::chance)?;
        let deck_key = Shut::key().ok_or_else(Refused::chance)?;
        let orders = dealt.orders(order.seats()).ok_or_else(Refused::chance)?;
        let (mut keys, mut seats) = (Vec::new(), Vec::new());
        for (at, numbers) in orders.iter().enumerate() {
            let way = json!({"word": word, "deck": Base64Std::encode(&deck_key), "order": numbers});
            let mut seat = json!({(Seat::SCORES): {}});
            if let Some(name) = order.agents.get(at) {
                let key = JudgeKey::made().ok_or_else(Refused::chance)?;
                let pack = JudgeKey::of(&key).shut(&way).ok_or_else(Refused::chance)?;
                seat["name"] = json!(name);
                seat[Seat::KEY] = json!({"mark": JudgeKey::of(&key).mark(), "pack": pack});
                keys.push(key);
            } else {
                seat["name"] = json!(order.own);
                seat["own"] = json!(true);
                seat[Seat::KEY] = json!({"pack": shut(Self::SEAT, &way)?});
            }
            seat[Seat::ORDER] = json!(shut(Self::NUMBERS, &json!({"word": word, "judge": at, "order": numbers}))?);
            seats.push(seat);
        }
        let round = json!({
            "nomination": order.nomination, "kind": order.kind.word(), "word": word,
            "at": now, "until": now + Round::TERM, "of": dealt.people.len(), "questions": dealt.questions,
            "deal": shut(Self::DEAL, &json!({"word": word, "people": dealt.people}))?, "judges": seats,
        });
        Ok(Made { round, deck_key, keys })
    }
}
