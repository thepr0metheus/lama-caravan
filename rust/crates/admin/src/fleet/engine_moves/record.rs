//! What the caravan keeps of the moves of each engine's builds (`engineMoves` of `admin.json`, #760): where the last move put them and what each goes back
//! to, the removal of its versions, and the new version whose offer somebody hid. The key stands beside `engineIds` and not in it: a release before
//! this one does not know it and leaves it in the document as it is.

use crate::domain::engine_choices::EnginePins;
use crate::domain::engine_ids::EngineIdRow;
use crate::store::base::{Document, Store};
use rules::AppError;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// An engine ID as somebody saw it: its number, the key of its row — a number is given again to another row (#708) —, and the version it named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IdSeen {
    pub(super) number: String,
    pub(super) row_id: String,
    pub(super) version: String,
}

impl IdSeen {
    pub(super) fn read(raw: Option<&Value>) -> Option<Self> {
        let raw = raw?;
        Some(Self { number: Kept::word(raw, "number")?, row_id: Kept::word(raw, "rowId")?, version: Kept::word(raw, "version")? })
    }

    pub(super) fn json(&self) -> Value {
        json!({"number": self.number, "rowId": self.row_id, "version": self.version})
    }

    /// A scout's ready timestamp belongs to its own clock. Compare it to the last observation, never to controller time.
    pub(super) fn ready_since(&self, slot: &Value, before: &Value) -> bool {
        let Some(run) = slot.get("lastRun") else { return false };
        run.get("engine").and_then(Value::as_str) == Some(&self.number)
            && run.get("at").is_some_and(|at| !at.is_null() && at != before)
    }

    /// The row of `engine` among `rows` that this one is, and the version it names now. A row of one version is another place once it names another. One that
    /// goes by its package is the same row whatever the package pins: another release of the caravan may pin another version, and nobody moved a build.
    pub(super) fn among<'row>(
        &self,
        rows: &'row [EngineIdRow],
        pins: &'row EnginePins<'_>,
        engine: &str,
    ) -> Option<(&'row EngineIdRow, &'row str)> {
        let row = rows.iter().find(|row| row.row_id() == self.row_id && row.engine.as_deref() == Some(engine))?;
        let version = row.version.resolved(pins.pin(engine))?;
        (row.version.exact().is_none() || version == self.version).then_some((row, version))
    }
}

/// One build the last move put on another engine ID.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct MovedBuild {
    pub(super) cell: String,
    /// What it was called then: a refusal still names it once it is deleted.
    pub(super) name: Option<String>,
    pub(super) from: IdSeen,
    /// This controller's second it was moved at: a move is made in steps, and this one's may be before the last.
    pub(super) at: i64,
    /// The values the move took off it, by alias ID.
    pub(super) dropped: Map<String, Value>,
    /// The moment its last run got ready, as its slot kept it then (`lastRun.at`, its machine's clock); null for none.
    pub(super) ready: Value,
    /// When its settings were last saved before the move (`updatedAt`); null for a slot that does not say.
    pub(super) updated_at: Value,
}

impl MovedBuild {
    fn read(raw: &Value) -> Option<Self> {
        Some(Self {
            cell: Kept::word(raw, "cellId")?,
            name: Kept::word(raw, "name"),
            from: IdSeen::read(raw.get("from"))?,
            at: raw.get("at")?.as_i64()?,
            dropped: raw.get("dropped")?.as_object()?.clone(),
            ready: raw.get("ready")?.clone(),
            updated_at: raw.get("updatedAt")?.clone(),
        })
    }

    fn json(&self) -> Value {
        json!({"cellId": self.cell, "name": self.name, "from": self.from.json(), "at": self.at, "dropped": self.dropped,
               "ready": self.ready, "updatedAt": self.updated_at})
    }
}

/// The last move of an engine's builds: all that were put on one engine ID, in one step or in several, until builds are put on another one.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct LastMove {
    /// This controller's second of its last step.
    pub(super) at: i64,
    pub(super) to: IdSeen,
    /// The newest version whoever moved them knew: a newer one brings the strip's offer back. The page compares versions, the controller does not.
    pub(super) newest: String,
    /// Those that did not go back.
    pub(super) builds: Vec<MovedBuild>,
}

impl LastMove {
    fn read(raw: &Value) -> Option<Self> {
        Some(Self {
            at: raw.get("at")?.as_i64()?,
            to: IdSeen::read(raw.get("to"))?,
            newest: Kept::word(raw, "newest")?,
            builds: raw.get("builds")?.as_array()?.iter().map(MovedBuild::read).collect::<Option<_>>()?,
        })
    }

    fn json(&self) -> Value {
        let builds: Vec<Value> = self.builds.iter().map(MovedBuild::json).collect();
        json!({"at": self.at, "to": self.to.json(), "newest": self.newest, "builds": builds})
    }
}

/// A version asked to go that has not gone.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct LeftVersion {
    pub(super) version: String,
    /// The bytes its folders held when it was asked to go: a removal taken up again after its folder went still says them.
    pub(super) bytes: i64,
    /// Why it did not, as an answer says it; null while its turn has not come, or while the program ended before it did.
    pub(super) why: Value,
}

/// The removal of an engine's versions: written as it begins, after each version and at its end, so that a restart of the program loses no word of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Removal {
    /// This controller's second it was asked at.
    pub(super) at: i64,
    /// The versions gone, each with the bytes its folders held.
    pub(super) done: Vec<(String, i64)>,
    pub(super) left: Vec<LeftVersion>,
}

impl Removal {
    fn read(raw: &Value) -> Option<Self> {
        let list = |key: &str| raw.get(key).and_then(Value::as_array);
        let done = list("done")?.iter().map(|one| Some((Kept::word(one, "version")?, one.get("bytes")?.as_i64()?)));
        let left = list("left")?.iter().map(|one| {
            Some(LeftVersion {
                version: Kept::word(one, "version")?,
                bytes: one.get("bytes")?.as_i64()?,
                why: one.get("why")?.clone(),
            })
        });
        Some(Self { at: raw.get("at")?.as_i64()?, done: done.collect::<Option<_>>()?, left: left.collect::<Option<_>>()? })
    }

    fn json(&self) -> Value {
        let done: Vec<Value> = self.done.iter().map(|(version, bytes)| json!({"version": version, "bytes": bytes})).collect();
        let left: Vec<Value> =
            self.left.iter().map(|one| json!({"version": one.version, "bytes": one.bytes, "why": one.why})).collect();
        json!({"at": self.at, "done": done, "left": left})
    }
}

/// What is kept of one engine.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Kept {
    pub(super) restarts: Vec<super::restart::Restart>,
    pub(super) last: Option<LastMove>,
    pub(super) removal: Option<Removal>,
    /// The newest version whose offer was hidden.
    pub(super) hidden: Option<String>,
}

impl Kept {
    /// The document's key.
    pub(super) const KEY: &'static str = "engineMoves";
    /// What is under way of an engine, and how the last of it ended: the restarts of its builds and the removal of its versions.
    const RESTARTS: &'static str = "restarts";
    const REMOVAL: &'static str = "removal";

    fn word(raw: &Value, key: &str) -> Option<String> {
        raw.get(key).and_then(Value::as_str).filter(|word| !word.is_empty()).map(str::to_string)
    }

    fn read(raw: &Value) -> Option<Self> {
        let said = |key: &str| raw.get(key).filter(|said| !said.is_null());
        Some(Self {
            restarts: match said(Self::RESTARTS) {
                None => Vec::new(),
                Some(rows) => rows.as_array()?.iter().map(super::restart::Restart::read).collect::<Option<_>>()?,
            },
            last: said("last").map(|said| LastMove::read(said).ok_or(())).transpose().ok()?,
            removal: said(Self::REMOVAL).map(|said| Removal::read(said).ok_or(())).transpose().ok()?,
            hidden: said("hidden").map(|_| Self::word(raw, "hidden").ok_or(())).transpose().ok()?,
        })
    }

    /// What `doc` keeps of `engine`: nothing where it says nothing. What does not read is refused in words, not taken for nothing: a move could no
    /// more be taken back.
    pub(super) fn of(doc: &Document, engine: &str) -> Result<Self, AppError> {
        let Some(raw) = doc.get(Self::KEY).and_then(|moves| moves.get(engine)) else {
            return Ok(Self::default());
        };
        Self::read(raw).ok_or_else(|| {
            AppError::with_status(format!("what is kept of the moves of {engine} does not read ({})", Self::KEY), 500)
        })
    }

    /// What the strip says now, as whoever closes it names it back: another move, or another removal, is another stamp.
    pub(super) fn stamp(&self) -> String {
        let at = |at: Option<i64>| at.map_or_else(|| "-".to_string(), |at| at.to_string());
        format!("{}/{}", at(self.last.as_ref().map(|last| last.at)), at(self.removal.as_ref().map(|removal| removal.at)))
    }

    /// The engines `doc` keeps something of.
    pub(super) fn engines(doc: &Document) -> impl Iterator<Item = &String> {
        doc.get(Self::KEY).and_then(Value::as_object).into_iter().flat_map(Map::keys)
    }

    /// Writes it as what is kept of `engine`. An engine of which nothing is kept is not in the document.
    pub(super) fn put(&self, doc: &mut Document, engine: &str) {
        let mut fields = json!({});
        for (key, said) in [
            (
                Self::RESTARTS,
                (!self.restarts.is_empty())
                    .then(|| Value::Array(self.restarts.iter().map(super::restart::Restart::kept).collect())),
            ),
            ("last", self.last.as_ref().map(LastMove::json)),
            (Self::REMOVAL, self.removal.as_ref().map(Removal::json)),
            ("hidden", self.hidden.as_ref().map(|version| json!(version))),
        ] {
            if let Some(said) = said {
                rules::Coerce::put(&mut fields, key, said);
            }
        }
        let empty = fields.as_object().is_none_or(Map::is_empty);
        let Some(moves) = doc.entry(Self::KEY).or_insert_with(|| json!({})).as_object_mut() else {
            // What stood there is no object, and no engine was read from it.
            doc.insert(Self::KEY.to_string(), json!({engine: fields}));
            return;
        };
        if empty {
            moves.shift_remove(engine);
        } else {
            moves.insert(engine.to_string(), fields);
        }
        if moves.is_empty() {
            doc.shift_remove(Self::KEY);
        }
    }
}

impl super::EngineMoves<'_> {
    /// The document `brought` by a settings file with what is under way in `now` in the place of what was on the file's day (#772). A restart of that day
    /// would start a build that a person stopped since. One of now, forgotten, would leave a build stopped that the caravan itself stopped and owes a
    /// start. A removal goes on over the load, and what it wrote of itself with it. The last move and the hidden offer are the file's: they speak of the
    /// builds and the versions it was saved with.
    pub(crate) fn work_stays(brought: &mut Document, now: &Document) {
        const WORK: [&str; 2] = [Kept::RESTARTS, Kept::REMOVAL];
        let moves = Store::section(brought, Kept::KEY, &[]);
        for record in moves.values_mut().filter_map(Value::as_object_mut) {
            for key in WORK {
                record.shift_remove(key);
            }
        }
        for (engine, record) in now.get(Kept::KEY).and_then(Value::as_object).into_iter().flatten() {
            for (key, work) in WORK.iter().filter_map(|key| Some((*key, record.get(*key)?))) {
                Store::section(moves, engine, &[]).insert(key.to_string(), work.clone());
            }
        }
        moves.retain(|_, record| record.as_object().is_none_or(|fields| !fields.is_empty()));
        if moves.is_empty() {
            brought.shift_remove(Kept::KEY);
        }
    }

    /// The builds of `doc` whose restart goes on, each by its machine and its cell. What was last heard of each stays with it over the load of a settings file
    /// (`RunEngine::stay`), whether it stands or runs: by the file a build that waits for its turn would be one that stands, or one that runs on the new version
    /// already. Its restart would leave the queue, and the build would stay on the version of before.
    pub(crate) fn restarts_of(doc: &Document) -> BTreeSet<(String, String)> {
        let kept = doc.get(Kept::KEY).and_then(Value::as_object).into_iter().flat_map(Map::values);
        let jobs = kept.filter_map(|record| record.get(Kept::RESTARTS)?.as_array()).flatten();
        jobs.filter_map(|job| Kept::word(job, "hostId").zip(Kept::word(job, "cellId"))).collect()
    }

    /// Refuses the document `brought` by a settings file that says a last move, or a hidden offer, which does not read (#772). Loaded, it would stop the
    /// restarts of its engine: a record of the moves is read whole or not at all (`Kept::of`).
    pub(crate) fn reads(brought: &Document) -> Result<(), AppError> {
        for (engine, record) in brought.get(Kept::KEY).and_then(Value::as_object).into_iter().flatten() {
            for key in ["last", "hidden"] {
                if Kept::read(&json!({key: record.get(key)})).is_none() {
                    let place = format!("{}.{engine}.{key}", Kept::KEY);
                    return Err(AppError::new(format!("{place} in this settings file does not read"))
                        .said("settingsMovesUnread", [("place", place)]));
                }
            }
        }
        Ok(())
    }
}
