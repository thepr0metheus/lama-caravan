//! A judge at work: it says who it is, reads the answers and sends its scores, each by the key its text holds. The owner who judges too sits at the same desk,
//! with a session and the password in the place of a key.
//!
//! A score that came stands in the file before the judge is told so. Until its last one a judge may send a score again, and the last that came stands: a
//! request whose answer was lost on the way is simply sent once more.

use super::key::JudgeKey;
use super::refused::Refused;
use super::round::{Round, Seat, State};
use super::verdicts::Verdicts;
use super::{Book, Judging};
use crate::app::App;
use crate::nominations::{Answers, Builds, Change};
use net::Base64Std;
use rules::AppError;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Where a judge sits, read before anything is counted or shut: the file may have changed by the time it is written, and every write looks again.
struct Place {
    round: u64,
    word: String,
    /// Which judge of the round it is.
    at: usize,
    name: String,
    named: bool,
    of: usize,
    /// The numbers it has scored.
    scored: BTreeSet<usize>,
    /// The line its way to the answers is shut in.
    pack: String,
    questions: Vec<String>,
}

impl Place {
    fn of(round: &Round<'_>, at: usize, seat: &Seat<'_>) -> Option<Self> {
        let scored = seat.said[Seat::SCORES].as_object().into_iter().flatten();
        Some(Self {
            round: round.id(),
            word: round.word().to_string(),
            at,
            name: seat.name().to_string(),
            named: seat.named(),
            of: round.of(),
            scored: scored.filter_map(|(no, _)| no.parse().ok()).collect(),
            pack: seat.pack()?.to_string(),
            questions: round.questions().map(str::to_string).collect(),
        })
    }

    /// The first judge at work in `rounds` whom `is` knows.
    fn find(rounds: &[Round<'_>], now: i64, is: impl Fn(&Round<'_>, &Seat<'_>) -> bool) -> Option<Self> {
        rounds.iter().filter(|round| round.state(now) == State::On).find_map(|round| {
            let (at, seat) = round.seats().enumerate().find(|(_, seat)| seat.pack().is_some() && is(round, seat))?;
            Self::of(round, at, &seat)
        })
    }

    /// The same place in the hands of a change: the judge's own part of the file. None where its time ended since.
    fn seat<'held>(&self, held: &'held mut super::Held, now: i64) -> Option<&'held mut Value> {
        let round =
            held.rounds.iter_mut().find(|round| Round(round).id() == self.round && Round(round).state(now) == State::On)?;
        round["judges"].get_mut(self.at).filter(|seat| seat.get(Seat::KEY).is_some())
    }
}

/// The answers of a round as one judge has them.
struct Hand {
    order: Vec<usize>,
    deck: Value,
}

impl Hand {
    /// The tasks in their order, each with its answers under this judge's numbers.
    fn tasks(&self) -> Vec<Value> {
        let tasks = self.deck["tasks"].as_array();
        let flat: Vec<&Value> = tasks.into_iter().flatten().filter_map(|task| task["answers"].as_array()).flatten().collect();
        let mut numbers = self.order.iter().enumerate();
        let dealt = |task: &Value| {
            // absent-ok: a task of a deck without its answers has none to read.
            let count = task["answers"].as_array().map_or(0, Vec::len);
            let answers = numbers.by_ref().take(count).filter_map(|(before, at)| {
                let mut answer = (*flat.get(*at)?).clone();
                answer["no"] = json!(before + 1);
                Some(answer)
            });
            json!({"task": task["text"], "rule": task["rule"], "answers": answers.collect::<Vec<_>>()})
        };
        tasks.into_iter().flatten().map(dealt).collect()
    }
}

/// One score as it was sent.
struct Score {
    no: usize,
    score: u64,
    why: Option<String>,
}

impl Score {
    /// The longest reason: one phrase.
    const WHY: usize = 300;
    /// Every box holds as many letters, whatever is in it: a longer one would tell that a judge had more to say.
    const BOX: usize = 1_600;

    /// What an agent sent, all of it or nothing: a list with one bad line takes none, for a judge that reads "taken" does not look what was not.
    fn list(body: &Value, of: usize) -> Result<Vec<Self>, AppError> {
        let said = body["scores"].as_array().filter(|said| !said.is_empty() && said.len() <= of);
        let said =
            said.ok_or_else(|| AppError::new("Send {\"scores\": [{\"no\", \"score\", \"why\"}]}, a line for each answer"))?;
        let mut seen = BTreeSet::new();
        said.iter()
            .enumerate()
            .map(|(at, line)| {
                let wrong = |what| Refused::Score(at + 1, what).told();
                let no = line["no"].as_u64().map(|no| no as usize).filter(|no| (1..=of).contains(no));
                let no = no.ok_or_else(|| wrong("\"no\" is the number of no answer of yours"))?;
                if !seen.insert(no) {
                    return Err(wrong("this number stands in the list twice"));
                }
                let why = line["why"].as_str().map(Self::phrase).filter(|why| !why.is_empty());
                let why = why.ok_or_else(|| wrong("\"why\" is one short reason, in words"))?;
                if why.chars().count() > Self::WHY {
                    return Err(wrong("\"why\" is longer than 300 letters"));
                }
                Ok(Self {
                    no,
                    score: Self::points(line).ok_or_else(|| wrong("\"score\" is a whole number from 0 to 10"))?,
                    why: Some(why),
                })
            })
            .collect()
    }

    fn points(line: &Value) -> Option<u64> {
        line["score"].as_u64().filter(|score| *score <= Verdicts::MOST)
    }

    /// A reason in one line: it is somebody else's text, and a page shows it as one.
    fn phrase(said: &str) -> String {
        said.split(|letter: char| letter.is_whitespace() || letter.is_control())
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The box of the score: with the judge and the number it is of, so that a line of the file put in another place is no score there.
    fn boxed(&self, place: &Place) -> Value {
        let mut said =
            json!({"word": place.word, "judge": place.at, "no": self.no, "score": self.score, "why": self.why, "room": ""});
        said["room"] = json!(" ".repeat(Self::BOX.saturating_sub(said.to_string().len())));
        said
    }
}

impl Judging<'_> {
    /// What the scores are shut for.
    pub(super) const SCORE: &'static str = "judging-score";

    /// What the judge at `place` reads, `way` being what its key or the password opened.
    fn hand(&self, place: &Place, way: &Value) -> Option<Hand> {
        if way["word"] != place.word.as_str() {
            return None;
        }
        let order = way["order"].as_array()?.iter().map(|at| at.as_u64().map(|at| at as usize)).collect::<Option<_>>()?;
        let deck = self.file().decks.read(place.round, &Base64Std::decode(way["deck"].as_str()?)?)?;
        Some(Hand { order, deck })
    }

    /// Puts `scores` in and tells how many the judge has given. The boxes are shut before the file's turn: that takes the lock of the answers.
    fn put(&self, place: &Place, scores: &[Score], over: &Refused<'_>, now: i64) -> Result<Value, AppError> {
        let answers = Answers::of(self.app);
        let shut =
            |score: &Score| answers.shut(Self::SCORE, &score.boxed(place)).map(|sealed| (score.no.to_string(), json!(sealed)));
        // The password was forgotten a moment ago, and the round with it: the key is as dead as any other.
        let boxes = scores.iter().map(shut).collect::<Result<Vec<_>, _>>().map_err(|_| over.told())?;
        let scored = self.change(now, |held| {
            let seat = place.seat(held, now).ok_or_else(|| over.told())?;
            let own = seat[Seat::SCORES].as_object_mut().ok_or_else(|| over.told())?;
            own.extend(boxes);
            Ok(own.len())
        })?;
        Ok(json!({"ok": true, "scored": scored, "left": place.of.saturating_sub(scored)}))
    }

    /// The owner's own seat among the judges of `nomination`.
    fn own_place(&self, nomination: &str, user: &str, now: i64) -> Result<Place, AppError> {
        let book = Book::read(&self.app.nominations)?;
        let own = |round: &Round<'_>, seat: &Seat<'_>| round.is_about(&book, nomination) && seat.own() && seat.name() == user;
        self.look(|rounds| Place::find(rounds, now, own))?.ok_or_else(|| Refused::Seat.told())
    }

    /// Every answer the owner judges, under the owner's numbers, with the scores given so far.
    pub(crate) fn mine(&self, nomination: &str, user: &str, password: &str, now: i64) -> Result<Value, AppError> {
        self.own_place(nomination, user, now)?;
        let unlocked = Answers::of(self.app).unlock(password).map_err(|refusal| refusal.told())?;
        // Looked for again: the count took its time.
        let place = self.own_place(nomination, user, now)?;
        let hand =
            unlocked.read(Self::SEAT, &place.pack).and_then(|way| self.hand(&place, &way)).ok_or_else(|| Refused::Deck.told())?;
        let boxes = self.look(|rounds| {
            let round = rounds.iter().find(|round| round.id() == place.round);
            round.and_then(|round| round.seats().nth(place.at)).map(|seat| seat.said[Seat::SCORES].clone())
        })?;
        let given = |no: &Value| {
            let line = boxes.as_ref()?.get(no.to_string())?.as_str()?;
            unlocked
                .read(Self::SCORE, line)
                .filter(|said| Self::is_of(said, &place.word, place.at, no))
                .map(|said| said["score"].clone())
        };
        let mut tasks = hand.tasks();
        for answer in tasks.iter_mut().filter_map(|task| task["answers"].as_array_mut()).flatten() {
            answer["score"] = json!(given(&answer["no"]));
        }
        Ok(json!({"ok": true, "of": place.of, "tasks": tasks}))
    }

    /// Whether a box is the score of number `no` by judge `at` of the round of `word`.
    pub(super) fn is_of(said: &Value, word: &str, at: usize, no: &Value) -> bool {
        said["word"] == word && said["judge"] == at && said["no"] == *no
    }

    /// One score of the owner's.
    pub(crate) fn score(&self, nomination: &str, user: &str, body: &Value, now: i64) -> Result<Value, AppError> {
        let place = self.own_place(nomination, user, now)?;
        let no = body["no"].as_u64().map(|no| no as usize).filter(|no| (1..=place.of).contains(no));
        let score = Score {
            no: no.ok_or_else(|| Change::bad("no"))?,
            score: Score::points(body).ok_or_else(|| Change::bad("score"))?,
            why: None,
        };
        self.put(&place, &[score], &Refused::Seat, now)
    }
}

/// An agent that judges, known by its key alone.
pub(crate) struct Desk<'app> {
    judging: Judging<'app>,
    key: String,
}

impl<'app> Desk<'app> {
    const MODEL: usize = 120;
    /// How many models a judge may name that are refused. With the last of them its key is over, as it is after a day.
    const TRIES: u64 = 5;

    /// The desk of whoever says `authorization`, the header of a request.
    pub(crate) fn of(app: &'app App, authorization: &str) -> Self {
        // absent-ok: a header without a key is the empty key, and no judge has it.
        let (scheme, key) = authorization.split_once(' ').unwrap_or_default();
        let key = if scheme.eq_ignore_ascii_case("Bearer") { key.trim().to_string() } else { String::new() };
        Self { judging: Judging::of(app), key }
    }

    fn book(&self) -> Result<Value, AppError> {
        Book::read(&self.judging.app.nominations).map_err(|_| Refused::Silent.told())
    }

    fn place(&self, now: i64) -> Result<Place, AppError> {
        let (book, mark) = (self.book()?, JudgeKey::of(&self.key).mark());
        let found =
            self.judging.look(|rounds| Place::find(rounds, now, |round, seat| round.is_of(&book) && seat.is_known_by(&mark)));
        found.map_err(|_| Refused::Silent.told())?.ok_or_else(|| Refused::Stranger.told())
    }

    /// Whether the key is a judge's who is at work: asked at the door, before anything of the request is read.
    pub(crate) fn admits(&self, now: i64) -> Result<(), AppError> {
        self.place(now).map(drop)
    }

    /// The judge says who it is and what it runs on. The page shows both beside its scores, and one judge says them once.
    pub(crate) fn start(&self, body: &Value, now: i64) -> Result<Value, AppError> {
        let place = self.place(now)?;
        let agent = body["agent"].as_str().map(str::trim).filter(|said| !said.is_empty());
        if agent.is_none_or(|said| said.to_lowercase() != place.name.to_lowercase()) {
            return Err(Refused::Other(&place.name).told());
        }
        let model = match body.get("model") {
            Some(Value::Null) => None,
            Some(Value::String(said)) if (1..=Self::MODEL).contains(&said.trim().chars().count()) => Some(Score::phrase(said)),
            _ => {
                return Err(AppError::new(
                    "Say in \"model\" which model you run on now. If you do not know it, say null and do not guess",
                ));
            }
        };
        // Asked for a judge that has not said who it is, and for no other: what comes out of it tells of those that answered.
        let own = match &model {
            Some(model) if !place.named => self.wrote(&place, model)?,
            _ => false,
        };
        let refused = self.judging.change(now, |held| {
            let round = held.rounds.iter().find(|round| Round(round).id() == place.round);
            let said = json!({"agent": place.name, "model": model});
            let as_said = |seat: &Seat<'_>| json!({"agent": seat.name(), "model": seat.model()});
            let twin = round.into_iter().flat_map(|round| Round(round).seats()).enumerate().any(|(at, seat)| {
                at != place.at && !seat.own() && seat.named() && Verdicts::judge(&as_said(&seat)) == Verdicts::judge(&said)
            });
            let seat = place.seat(held, now).ok_or_else(|| Refused::Stranger.told())?;
            if seat["named"].is_i64() {
                let before = seat["model"].as_str();
                return if before == model.as_deref() { Ok(None) } else { Err(Refused::Model(before).told()) };
            }
            if own || twin {
                // absent-ok: a judge nobody has refused yet has no count.
                let tries = seat[Seat::REFUSED].as_u64().unwrap_or(0) + 1;
                seat[Seat::REFUSED] = json!(tries);
                if tries >= Self::TRIES {
                    seat[Seat::OUT] = json!(true);
                }
                return Ok(Some(if own { Refused::Own } else { Refused::Twin }));
            }
            seat["named"] = json!(now);
            seat["model"] = json!(model);
            Ok(None)
        })?;
        if let Some(refused) = refused {
            return Err(refused.told());
        }
        Ok(json!({"ok": true, "agent": place.name, "model": model, "answers": place.of, "scored": place.scored.len()}))
    }

    /// Whether `model` is among those whose answers the round holds. The names alone tell it: one of them begins with the other, capitals and signs aside. A book
    /// that does not read says it of no model, and then nobody is let in by a guess.
    fn wrote(&self, place: &Place, model: &str) -> Result<bool, AppError> {
        const TELLING: usize = 5;
        let plain =
            |said: &str| said.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
        let book = self.book()?;
        let tasks: Vec<&str> = place.questions.iter().filter_map(|question| Book::number(&book, question)).collect();
        let people = Book::people(&book, &Builds::snapshot(self.judging.app));
        let said = plain(model);
        Ok(book["results"].as_object().into_iter().flatten().any(|(person, marks)| {
            let name = plain(people[person]["name"].as_str().unwrap_or(""));
            tasks.iter().any(|task| marks[task]["mark"] == Verdicts::PENDING)
                && name.chars().count().min(said.chars().count()) >= TELLING
                && (name.starts_with(&said) || said.starts_with(&name))
        }))
    }

    fn named(&self, now: i64) -> Result<Place, AppError> {
        let place = self.place(now)?;
        if place.named { Ok(place) } else { Err(Refused::Unsaid.told()) }
    }

    /// The first task the judge has not scored to the end, with every answer to it. One task at a time: a whole category does not go into one conversation.
    pub(crate) fn answers(&self, now: i64) -> Result<Value, AppError> {
        let place = self.named(now)?;
        let hand = JudgeKey::of(&self.key).read(&place.pack).and_then(|way| self.judging.hand(&place, &way));
        let mut tasks = hand.ok_or_else(|| Refused::Deck.told())?.tasks();
        let scored = |answer: &Value| answer["no"].as_u64().is_some_and(|no| place.scored.contains(&(no as usize)));
        let whole = |task: &Value| task["answers"].as_array().is_none_or(|answers| answers.iter().all(scored));
        let at = tasks.iter().position(|task| !whole(task)).ok_or_else(|| Refused::Stranger.told())?;
        let of_tasks = tasks.len();
        let mut told = tasks.swap_remove(at);
        for answer in told["answers"].as_array_mut().into_iter().flatten() {
            answer["scored"] = json!(scored(answer));
        }
        told["ok"] = json!(true);
        told["taskNo"] = json!(at + 1);
        told["tasks"] = json!(of_tasks);
        told["scored"] = json!(place.scored.len());
        told["left"] = json!(place.of.saturating_sub(place.scored.len()));
        Ok(told)
    }

    pub(crate) fn scores(&self, body: &Value, now: i64) -> Result<Value, AppError> {
        let place = self.named(now)?;
        self.judging.put(&place, &Score::list(body, place.of)?, &Refused::Stranger, now)
    }
}
