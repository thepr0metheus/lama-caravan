//! The names opened. The password reads what the judges said and whose each number is; the book gets the scores, each beside its answer. The reasons, and what the
//! judges gave the spoiled answers, stay shut and are told to whoever says the password.

use super::dealing::Dealt;
use super::refused::Refused;
use super::round::{Round, Seat, State};
use super::verdicts::{Judge, Verdicts};
use super::{Book, Judging};
use crate::domain::author::Author;
use crate::nominations::answers::Unlocked;
use crate::nominations::{Answers, Change, Spoiled};
use rules::AppError;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// A round read with the password.
struct Read {
    round: u64,
    /// Whether what was said of its tasks before goes.
    anew: bool,
    questions: Vec<String>,
    /// Whose each answer of the deck is.
    people: Vec<Value>,
    /// What was said of each answer of the deck: `{agent, model, own?, score, why}` of every judge that was done.
    said: Vec<Vec<Value>>,
    /// The judges whose scores do not read: somebody changed the file. None of theirs counts.
    broken: Vec<String>,
}

impl Read {
    /// Opens the boxes of `round`. A box that is not of this very round, judge and number says nothing, and the judge it stands with is not counted: its scores
    /// are no longer all there.
    fn of(round: &Round<'_>, unlocked: &Unlocked<'_>) -> Option<Self> {
        let deal = unlocked.read(Judging::DEAL, round.0["deal"].as_str()?).filter(|deal| deal["word"] == round.word())?;
        let people = deal["people"].as_array()?.clone();
        let (mut said, mut broken) = (vec![Vec::new(); people.len()], Vec::new());
        for (at, seat) in round.seats().enumerate().filter(|(_, seat)| seat.done()) {
            let Some(scores) = Self::judge(round, at, &seat, unlocked) else {
                broken.push(seat.name().to_string());
                continue;
            };
            for (answer, line) in scores {
                if let Some(lines) = said.get_mut(answer) {
                    lines.push(line);
                }
            }
        }
        let anew = round.kind() == Some(super::dealing::Kind::Again);
        Some(Self { round: round.id(), anew, questions: round.questions().map(str::to_string).collect(), people, said, broken })
    }

    /// Every score of one judge, with the answer of the deck it is of.
    fn judge(round: &Round<'_>, at: usize, seat: &Seat<'_>, unlocked: &Unlocked<'_>) -> Option<Vec<(usize, Value)>> {
        let order = unlocked.read(Judging::NUMBERS, seat.said[Seat::ORDER].as_str()?)?;
        if order["word"] != round.word() || order["judge"] != at {
            return None;
        }
        let answers = order["order"].as_array()?.iter().enumerate();
        answers
            .map(|(before, answer)| {
                let no = json!(before + 1);
                let said = unlocked.read(Judging::SCORE, seat.said[Seat::SCORES][no.to_string()].as_str()?)?;
                if !Judging::is_of(&said, round.word(), at, &no) {
                    return None;
                }
                let mut line = json!({"agent": seat.name(), "model": seat.model(), "score": said["score"], "why": said["why"]});
                if seat.own() {
                    line["own"] = json!(true);
                }
                Some((answer.as_u64()? as usize, line))
            })
            .collect()
    }

    /// Its questions that `book` asks, each with the number it has there.
    fn asked<'read>(&'read self, book: &Value) -> impl Iterator<Item = (&'read str, &'read str)> {
        self.questions.iter().filter_map(move |question| Some((question.as_str(), Book::number(book, question)?)))
    }

    fn answers(&self) -> impl Iterator<Item = (&Value, &Vec<Value>)> {
        self.people.iter().zip(&self.said)
    }
}

/// What the judges said of the models' answers in one round, for the book (`Change::judged`).
pub(crate) struct Judged {
    pub(crate) nomination: String,
    pub(crate) round: u64,
    pub(crate) anew: bool,
    pub(crate) tasks: Vec<String>,
    pub(crate) answers: Vec<Scored>,
}

/// The scores of one answer.
pub(crate) struct Scored {
    pub(crate) person: String,
    pub(crate) task: String,
    /// The mark the answer had before its text was read. Another one is of another text: a model may be asked again at this very moment.
    pub(crate) mark: Value,
    pub(crate) said: Vec<Value>,
}

impl Judging<'_> {
    /// Opens the names of a category whose judges are done, writes their scores into the book, and tells whoever said the password what stands behind them: the
    /// reasons, the answers themselves and what the judges gave the spoiled ones. Said again, it tells the same: a request that was cut off half way is simply
    /// sent once more.
    pub(crate) fn names(&self, nomination: &str, password: &str, by: Author<'_>, now: i64) -> Result<Value, AppError> {
        // Asked before the password is counted: while the judges are at work even the right one opens nothing.
        let book = Book::read(&self.app.nominations)?;
        self.openable(&book, nomination, now)?;
        let unlocked = Answers::of(self.app).unlock(password).map_err(|refusal| refusal.told())?;
        let ended = |round: &Round<'_>| round.is_about(&book, nomination) && round.state(now) == State::Ended;
        if self.look(|rounds| rounds.iter().any(ended))? {
            let read = self.read(&unlocked, ended)?.pop();
            // A round whose own box does not open says of no answer whose it is, and one none of whose judges reads says nothing at all: put into the book, it
            // would only take the scores that stood there before. It is said, and the file stays for whoever repairs it.
            let read = read.filter(|read| read.said.iter().any(|said| !said.is_empty()));
            let read = read.ok_or_else(|| Refused::Unread("a round of it does not open".to_string()).told())?;
            let judged = self.judged(&book, nomination, &read, &unlocked)?;
            Book::edit(&self.app.nominations, |book| Change::judged(book, &judged, by, now))?;
            self.opened(read.round, now)?;
        }
        self.told(nomination, &unlocked, now)
    }

    fn openable(&self, book: &Value, nomination: &str, now: i64) -> Result<(), AppError> {
        let (states, shut) = self.look(|rounds| {
            let own = || rounds.iter().filter(|round| round.is_about(book, nomination));
            (own().map(|round| round.state(now)).collect::<Vec<_>>(), own().any(|round| round.shuts(now)))
        })?;
        let any = |state| states.contains(&state);
        // Names a round has closed again stay so until its judges are done, whatever was opened before it.
        if any(State::Ended) || (any(State::Opened) && !shut) {
            return Ok(());
        }
        Err(if any(State::On) { Refused::On.told() } else { Refused::Closed.told() })
    }

    /// The rounds `which` takes, opened. They are copied out of the file first: a box takes its time, and the file is not held for it.
    fn read(&self, unlocked: &Unlocked<'_>, which: impl Fn(&Round<'_>) -> bool) -> Result<Vec<Read>, AppError> {
        let rounds: Vec<Value> =
            self.look(|rounds| rounds.iter().filter(|round| which(round)).map(|round| round.0.clone()).collect())?;
        Ok(rounds.iter().filter_map(|round| Read::of(&Round(round), unlocked)).collect())
    }

    /// The scores that still are of an answer there is. A model asked again meanwhile has given another text, and nobody has judged that one.
    fn judged(&self, book: &Value, nomination: &str, read: &Read, unlocked: &Unlocked<'_>) -> Result<Judged, AppError> {
        let mut now = BTreeMap::new();
        for (question, task) in read.asked(book) {
            now.insert(question, (task, unlocked.answers(task, None).map_err(|refusal| refusal.told())?));
        }
        let mut answers = Vec::new();
        for (whose, said) in read.answers() {
            let (Some(person), Some(question)) = (whose["person"].as_str(), whose["question"].as_str()) else { continue };
            let Some((task, now)) = now.get(question) else { continue };
            if Dealt::of_participant(person, question, &now[person]).as_ref() == Some(whose) && !said.is_empty() {
                let lines = said.iter().map(|line| {
                    let mut line = line.clone();
                    if let Some(fields) = line.as_object_mut() {
                        fields.shift_remove("why");
                    }
                    line["round"] = json!(read.round);
                    line
                });
                let mark = book["results"][person][*task].clone();
                answers.push(Scored { person: person.to_string(), task: task.to_string(), mark, said: lines.collect() });
            }
        }
        let tasks = read.asked(book).map(|(_, task)| task.to_string()).collect();
        Ok(Judged { nomination: nomination.to_string(), round: read.round, anew: read.anew, tasks, answers })
    }

    /// Marks the round as opened, and lets go of those whose every score another round has replaced.
    fn opened(&self, id: u64, now: i64) -> Result<(), AppError> {
        let book = Book::read(&self.app.nominations)?;
        let spoken = Self::spoken(&book);
        self.change(now, |held| {
            if let Some(round) = held.rounds.iter_mut().find(|round| Round(round).id() == id) {
                round["opened"] = json!(now);
            }
            held.rounds.retain(|round| {
                let round = Round(round);
                round.id() == id || round.state(now) != State::Opened || !round.is_of(&book) || spoken.contains(&round.id())
            });
            Ok(())
        })
    }

    /// The rounds the book has a score of.
    pub(super) fn spoken(book: &Value) -> BTreeSet<u64> {
        let marks = Book::rows(&book["results"]).flat_map(Book::rows);
        marks.filter_map(|mark| mark["said"].as_array()).flatten().filter_map(|line| line["round"].as_u64()).collect()
    }

    /// Lets go of the rounds whose every question was deleted for good, by the word of the book: one it merely does not know may stand in a copy of it. After
    /// every change of the book.
    pub(crate) fn follow(&self, now: i64) -> Result<(), AppError> {
        let ids = |rounds: &[Round<'_>]| {
            rounds.iter().map(|round| (round.id(), round.questions().map(str::to_string).collect::<Vec<_>>())).collect::<Vec<_>>()
        };
        let rounds = self.look(ids)?;
        if rounds.is_empty() {
            return Ok(());
        }
        let erased = Book::erased(&Book::read(&self.app.nominations)?);
        let gone = rounds.into_iter().filter(|(_, questions)| questions.iter().all(|question| erased.contains(question)));
        let gone: BTreeSet<u64> = gone.map(|(id, _)| id).collect();
        if gone.is_empty() {
            return Ok(());
        }
        self.change(now, |held| {
            held.rounds.retain(|round| !gone.contains(&Round(round).id()));
            Ok(())
        })
    }

    /// What stands behind the open scores of a category: by task, each answer with its text and what every judge said of it, and the spoiled ones beside them.
    fn told(&self, nomination: &str, unlocked: &Unlocked<'_>, now: i64) -> Result<Value, AppError> {
        let book = self.seen(Book::read(&self.app.nominations)?, false, now);
        let read = self.read(unlocked, |round| round.is_about(&book, nomination) && round.state(now) == State::Opened)?;
        let mut why = BTreeMap::new();
        for read in &read {
            for (whose, said) in read.answers() {
                let answer = (read.round, whose["person"].as_str(), whose["question"].as_str());
                why.extend(said.iter().map(|line| ((answer, Verdicts::judge(line)), &line["why"])));
            }
        }
        let asked: BTreeSet<(&str, &str)> = read.iter().flat_map(|read| read.asked(&book)).collect();
        let mut told = Map::new();
        for (question, task) in asked {
            let texts = unlocked.answers(task, None).map_err(|refusal| refusal.told())?;
            let mut answers = Map::new();
            for (person, marks) in book["results"].as_object().into_iter().flatten() {
                let mark = &marks[task];
                let Some(said) = mark["said"].as_array() else { continue };
                let whys = said.iter().map(|line| {
                    let answer = |round| (round, Some(person.as_str()), Some(question));
                    let reason = line["round"].as_u64().and_then(|round| why.get(&(answer(round), Verdicts::judge(line))));
                    let mut line = line.clone();
                    line["why"] = json!(reason);
                    line
                });
                answers.insert(person.clone(), json!({"answer": texts[person], "said": whys.collect::<Vec<_>>()}));
            }
            let spoiled = self.spoiled(&book, &read, (question, task), unlocked);
            told.insert(task.to_string(), json!({"answers": answers, "spoiled": spoiled}));
        }
        let broken: BTreeSet<&String> = read.iter().flat_map(|read| &read.broken).collect();
        Ok(json!({"ok": true, "tasks": told, "broken": broken}))
    }

    /// The judges of a task as the rows of its answers have them, those of the answers that were judged first before any other. A row keeps the order its judges were
    /// heard in, and a round over a new participant may have asked the same ones in another.
    fn jury(book: &Value, task: &str) -> Vec<Judge> {
        let mut rows: Vec<_> = Book::rows(&book["results"]).filter_map(|marks| marks[task]["said"].as_array()).collect();
        rows.sort_by_key(|said| said.iter().filter_map(|line| line["round"].as_u64()).min());
        let mut jury = Vec::new();
        for judge in rows.into_iter().flatten().map(Verdicts::judge) {
            if !jury.contains(&judge) {
                jury.push(judge);
            }
        }
        jury
    }

    /// The spoiled answers to a question, `asked` with its number in the book, and what each judge gave them, the judges as in the rows over them (`jury`). A judge
    /// who scored them in two rounds is heard in the last.
    fn spoiled(&self, book: &Value, read: &[Read], asked: (&str, &str), unlocked: &Unlocked<'_>) -> Value {
        let (question, task) = asked;
        let mut said: BTreeMap<u64, BTreeMap<_, Value>> = BTreeMap::new();
        let current = Self::spoken(book);
        for one in read.iter().filter(|one| current.contains(&one.round)) {
            for (whose, lines) in one.answers().filter(|(whose, _)| whose["question"] == question) {
                if let Some(at) = whose[Change::SPOILED].as_u64() {
                    said.entry(at).or_default().extend(lines.iter().map(|line| (Verdicts::judge(line), line.clone())));
                }
            }
        }
        let boxes: Vec<&str> = Spoiled::boxes(&book["tasks"][task], self.lock().as_deref()).collect();
        let jury = Self::jury(book, task);
        let place = |judge: &Judge| jury.iter().position(|one| one == judge).unwrap_or(jury.len());
        let rows = said.into_iter().map(|(at, lines)| {
            let mut lines: Vec<_> = lines.into_iter().collect();
            lines.sort_by_key(|(judge, _)| place(judge));
            let lines: Vec<Value> = lines.into_iter().map(|(_, line)| line).collect();
            let scores: Vec<u64> = lines.iter().filter_map(|line| line["score"].as_u64()).collect();
            let answer = boxes.get(at as usize).and_then(|line| unlocked.read(Change::SPOILED, line));
            let mut row = Verdicts::sum(&scores);
            row.insert("answer".to_string(), json!(answer));
            row.insert("said".to_string(), json!(lines));
            Value::Object(row)
        });
        rows.collect()
    }

    /// Where the round of a category stands among `rounds` whose names are not open: there is one at the most. `until` is the end of the one the owner was asked
    /// about. The question may have stood open for hours, and an answer to it ends no round given since.
    fn asked_about(rounds: &[Value], book: &Value, nomination: &str, until: i64, now: i64) -> Result<usize, AppError> {
        let mut own = rounds.iter().map(Round).enumerate().filter(|(_, round)| round.is_about(book, nomination));
        let (at, round) = own.find(|(_, round)| round.state(now) != State::Opened).ok_or_else(|| Refused::Seat.told())?;
        if round.until() == until { Ok(at) } else { Err(Refused::Anew.told()) }
    }

    /// «Finish without the rest»: the judges who are done are those who count. One at least has to be. `told` is how many were when the owner was asked: with more of them by
    /// now nobody is left out, and the owner is asked again. `until` names the round (`asked_about`).
    pub(crate) fn finish(&self, nomination: &str, told: u64, until: i64, now: i64) -> Result<(), AppError> {
        let book = Book::read(&self.app.nominations)?;
        self.change(now, |held| {
            let at = Self::asked_about(&held.rounds, &book, nomination, until, now)?;
            let on = held.rounds.get_mut(at).filter(|round| Round(round).state(now) == State::On);
            let round = on.ok_or_else(|| Refused::Seat.told())?;
            let done: Vec<bool> = Round(round).seats().map(|seat| seat.done()).collect();
            let count = done.iter().filter(|done| **done).count();
            if count == 0 {
                return Err(Refused::Closed.told());
            }
            Refused::since(count, told)?;
            for (seat, _) in round["judges"].as_array_mut().into_iter().flatten().zip(done).filter(|(_, done)| !done) {
                seat[Seat::OUT] = json!(true);
            }
            Ok(())
        })
    }

    /// Takes the keys back: the round is as if it had never been given, and whatever its judges said goes with it. Names it had closed are open again. `told` is
    /// how many judges were done when the owner was asked. With more of them by now their scores stay, and the owner is asked again. `until` names the round
    /// (`asked_about`).
    pub(crate) fn revoke(&self, nomination: &str, told: u64, until: i64, now: i64) -> Result<(), AppError> {
        let book = Book::read(&self.app.nominations)?;
        self.change(now, |held| {
            let round = held.rounds.remove(Self::asked_about(&held.rounds, &book, nomination, until, now)?);
            // Refused here, the change is not written, and the round stays.
            Refused::since(Round(&round).seats().filter(Seat::done).count(), told)
        })
    }
}
