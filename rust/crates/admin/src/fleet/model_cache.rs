//! Requests to a machine’s model shelves. Reports live in facts and group reservations in copies.
use super::{machine_models::MachineModels, scout::ScoutCall, start::ScoutVersion};
use crate::app::App;
use crate::domain::host::HostRecord;
use crate::store::topology::Topology;
use rules::{AppError, Coerce, StorePath};
use serde_json::{Map, Value, json};
use wire::Percent;

#[cfg(test)]
mod tests;

/// The scout's word on its model cache, and the shape the machine's record keeps of it.
mod copies;
mod facts;

/// Where the machines keep copies of the library's files and what their cells made there, read off the record (issue #252).
mod shelves;

pub use copies::ShelfNeed;
pub use facts::ModelCacheFacts;
pub use shelves::{MachineShelves, ShelfReader};

/// What the board asks of a machine's model cache.
pub struct ModelCache<'app> {
    app: &'app App,
}

impl<'app> ModelCache<'app> {
    /// The cache of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn whole(raw: Option<&Value>, name: &str) -> Result<i64, AppError> {
        raw.and_then(Value::as_i64).ok_or_else(|| AppError::new(format!("{name} is required: a whole number")))
    }

    /// A single cached quant, only after the board confirmed this exact file snapshot.
    pub fn delete_work_quant(&self, host_id: &str, asked: &Value) -> Result<Value, AppError> {
        self.asked(host_id, "/api/llama-node/cache/work/delete", asked, 120)
    }

    /// The Strata work copies of these library paths, deleted on every machine that keeps a folder for them (issue #2, the owner,
    /// 2026-11-12: deleting a quant from the library takes its cached copy on the machines with it, not only when the limit later
    /// evicts it). A copy a running cell holds, or one being written, stays — the scout refuses it — and is said so; a machine that
    /// cannot be reached is said so, not failed: the library deletion stands either way. Each outcome is `{hostId, name, ok,
    /// freedBytes}` for a copy taken, or `{hostId, name, ok: false, why}` for one kept, or `{hostId, ok: false, why}` for a machine
    /// that did not answer.
    pub fn delete_work_copies(&self, rels: &[String]) -> Value {
        let hosts = self
            .app
            .admin
            .read(|doc| doc.get("topology").and_then(|topology| topology.get("hosts")).cloned())
            .unwrap_or_else(|| json!({}));
        let mut done = Vec::new();
        for (host_id, host) in hosts.as_object().into_iter().flat_map(|hosts| hosts.iter()) {
            // Only a machine that keeps an SSD cache has copies to take; the rest are not even asked.
            let keeps_work = host
                .get("modelCache")
                .and_then(|cache| cache.get("work"))
                .and_then(|work| work.get("dir"))
                .and_then(Value::as_str)
                .is_some();
            if !keeps_work {
                continue;
            }
            let figures = self.refresh(host_id);
            if figures.is_null() {
                done.push(json!({"hostId": host_id, "ok": false, "why": "the scout did not answer"}));
                continue;
            }
            let inventory =
                // absent-ok: a machine that keeps a folder may hold no copies yet.
                figures.get("work").and_then(|work| work.get("inventory")).and_then(Value::as_array).cloned().unwrap_or_default();
            for row in inventory {
                let name = Coerce::stripped(row.get("name"));
                let files: Vec<&str> =
                    row.get("files").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
                // The work shelf keeps the library's own relative paths (`StorePath`): a copy is this quant's when one of its files is
                // the deleted path, or lies under the deleted folder. A sibling quant of the same model is never matched by this.
                let matches = files.iter().any(|file| rels.iter().any(|rel| StorePath::lies_in(file, rel)));
                if !matches {
                    continue;
                }
                if row.get("inUse") == Some(&json!(true)) || row.get("loading") == Some(&json!(true)) {
                    done.push(json!({"hostId": host_id, "name": name, "ok": false, "why": "in use"}));
                    continue;
                }
                let asked = json!({"name": name, "expectBytes": row.get("bytes"), "expectFiles": row.get("files")});
                match self.delete_work_quant(host_id, &asked) {
                    Ok(said) => {
                        // absent-ok: a scout that took the copy may not say how much it freed.
                        let freed =
                            said.get("result").and_then(|result| result.get("freedBytes")).cloned().unwrap_or_else(|| json!(0));
                        done.push(
                            json!({"hostId": host_id, "name": name, "ok": Coerce::truthy(said.get("ok")), "freedBytes": freed}),
                        );
                    }
                    Err(error) => done.push(json!({"hostId": host_id, "name": name, "ok": false, "why": error.message})),
                }
            }
        }
        json!(done)
    }

    /// The scout that renames its copies when a path inside a store changes (issue #216).
    pub const RENAMES_COPIES: [u32; 3] = [2, 55, 0];

    /// The machines whose record says it keeps a model cache — the ones a store's file can have a copy among, so the ones a rename has to ask
    /// and a question about copies has to answer from. A machine that reports no cache keeps no copy of a store's file, and is left out rather
    /// than said as holding none: nothing was asked of it. Read off the record, which the machine's reports fill; no scout is asked here. In
    /// the board's order of machines (`HostRecord::board_order`), as the picture the pages read sorted them: a list that changed its order
    /// because the answer began to come from the record rather than the picture would be a change nobody asked for.
    pub(crate) fn keepers(&self) -> Vec<(String, Value)> {
        let mut keepers: Vec<(String, Value)> = self.app.admin.read(|doc| {
            doc.get("topology")
                .and_then(|topology| topology.get("hosts"))
                .and_then(Value::as_object)
                .map(|hosts| {
                    hosts
                        .iter()
                        .filter(|(_, host)| host.get("modelCache").is_some_and(Value::is_object))
                        .map(|(host_id, host)| (host_id.clone(), host.clone()))
                        .collect()
                })
                // absent-ok: no topology in the document, no keepers — nothing was reported to keep a copy of a store's file.
                .unwrap_or_default()
        });
        keepers.sort_by_key(|(_, host)| HostRecord::board_order(host));
        keepers
    }

    /// What the machines say of their copies of `place`, a path inside a store: which of them report one and how many (issue #240, found on
    /// #238). The rename's window asks this before it sends, and asked the board's whole picture to answer it — a read of the picture says a
    /// board is watched (`BoardWatch`), and while one is the tick pulls every scout every five seconds, so a dialog three lines tall set the
    /// whole fleet to reporting for half a minute. This reads the record the scouts fill and asks nothing, of no machine.
    ///
    /// One row per machine that keeps a cache, in the four words the bar's list of machines uses (`HostRecord::brief`: `id`, `name`,
    /// `online`, `waiting`) with `held` added: how many of the copies its report names lie at or under `place`, by the one rule of what a copy
    /// belongs to (`rules::StorePath::lies_in`), or `null` when the machine keeps a cache and does not say all it holds — a scout that names no
    /// copies, or a list cut short (`more`). Absence said rather than drawn as a zero: the page has one word for a machine that holds no copy
    /// and another for a machine that does not say.
    pub fn copies_at(&self, place: &str) -> Value {
        let now = self.app.now_whole();
        json!(
            self.keepers()
                .into_iter()
                .map(|(host_id, mut host)| {
                    // The id the board keys the machine by is the one it is answered with, whatever the record's own field says.
                    Coerce::put(&mut host, "id", json!(host_id));
                    let cache = host.get("modelCache").cloned().unwrap_or(Value::Null);
                    let (names, cut) = match cache.get("copies").and_then(Value::as_object) {
                        Some(copies) => (copies.get("files").and_then(Value::as_array), Coerce::truthy(copies.get("more"))),
                        None => (None, true),
                    };
                    // A list cut short that named a copy here is still a holder: what it named is a floor, not a maybe.
                    let held = match names {
                        Some(names) => {
                            let held = names
                                .iter()
                                .filter(|name| name.as_str().is_some_and(|name| StorePath::lies_in(name, place)))
                                .count();
                            if held == 0 && cut { Value::Null } else { json!(held) }
                        }
                        None => Value::Null,
                    };
                    // Whether the machine answers is the record's moment of its last report, as the board reads it and not as it was stored:
                    // a machine that does not answer holds its copy by the old path whatever its record says.
                    let (state, _) = HostRecord::liveness(&host, now, self.app.paths.host_report_ttl);
                    Coerce::put(&mut host, "state", json!(state));
                    let mut row = HostRecord::brief(&host);
                    Coerce::put(&mut row, "held", held);
                    row
                })
                .collect::<Vec<Value>>()
        )
    }

    /// The copies every machine keeps of what lay at `from` in a store, moved to `to` (issue #216). A machine's model cache and SSD cache keep
    /// a store's file under the file's path from the store's root (`rules::StorePath`): a rename that left them would orphan them, and the
    /// next start would copy the model again while the old copy took the fast disk's room. Every machine whose record carries a cache is
    /// asked; a scout too old to rename, one that refuses and one that does not answer are said so — its copies keep the old path, and the
    /// rename stands either way. Each outcome is `{hostId, ok: true, renamed}` (the copies it moved), or `{hostId, ok: false, code, why}`.
    /// The `code` is what the page names the outcome by, in the operator's own language; `why` keeps this program's English words, for the
    /// log and for a page that has no words for a code added tomorrow (issue #240, found on #238: with only `why` a Russian board repeated an
    /// English sentence about a machine it could describe in its own words).
    pub fn rename_copies(&self, from: &str, to: &str) -> Value {
        let mut done = Vec::new();
        for (host_id, host) in self.keepers() {
            let host_id = host_id.as_str();
            let have = Coerce::str_of(host.get("scoutVersion"));
            if ScoutVersion::older(&have, &Self::RENAMES_COPIES) {
                let [major, minor, patch] = Self::RENAMES_COPIES;
                let needs = format!("{major}.{minor}.{patch}");
                done.push(json!({"hostId": host_id, "ok": false, "code": "scout-old", "version": have, "needs": needs,
                    "why": format!("the scout {have} does not rename its copies (it takes {needs}): they keep the old path")}));
                continue;
            }
            let asked = ScoutCall::of_host(self.app, host_id)
                .and_then(|scout| scout.post("/api/llama-node/cache/rename", &json!({"from": from, "to": to}), 120));
            done.push(match asked {
                Ok(said) => Self::renamed_on(host_id, &said),
                Err(error) => json!({"hostId": host_id, "ok": false, "code": "not-reached", "why": error.message}),
            });
        }
        json!(done)
    }

    /// One machine's answer to a rename, as the move keeps it: how many copies its shelves moved, or what each shelf that did not said. The
    /// shelves that refused are named twice on purpose: `shelves` for a page to say over them in its own words, `why` for the log, where the
    /// shelf's own sentence belongs.
    fn renamed_on(host_id: &str, said: &Value) -> Value {
        let shelves: Vec<&Value> = said.get("shelves").and_then(Value::as_array).into_iter().flatten().collect();
        // absent-ok: a shelf that refused names no list, and moved nothing.
        let renamed: usize = shelves.iter().map(|shelf| shelf.get("renamed").and_then(Value::as_array).map_or(0, Vec::len)).sum();
        let refused: Vec<&Value> = shelves.iter().filter(|shelf| shelf.get("error").is_some()).copied().collect();
        if Coerce::truthy(said.get("ok")) && refused.is_empty() && !shelves.is_empty() {
            json!({"hostId": host_id, "ok": true, "renamed": renamed})
        } else if refused.is_empty() {
            json!({"hostId": host_id, "ok": false, "code": "no-answer", "why": "the scout's answer says nothing of its copies"})
        } else {
            let words: Vec<String> = refused
                .iter()
                .map(|shelf| format!("{}: {}", Coerce::text(shelf.get("shelf")), Coerce::text(shelf.get("error"))))
                .collect();
            json!({"hostId": host_id, "ok": false, "code": "shelf-refused", "renamed": renamed,
                "shelves": refused.iter().map(|shelf| Coerce::text(shelf.get("shelf"))).collect::<Vec<_>>(),
                "why": words.join("; ")})
        }
    }

    fn asked(&self, host_id: &str, path: &str, payload: &Value, timeout: u64) -> Result<Value, AppError> {
        let host_id = Coerce::strip(host_id);
        let result = ScoutCall::of_host(self.app, host_id)?.post(path, payload, timeout)?;
        Ok(
            json!({"ok": Coerce::truthy(result.get("ok")), "hostId": host_id, "result": result, "modelCache": self.refresh(host_id)}),
        )
    }

    /// How many of the last started models the machine's cache keeps.
    pub fn keep(&self, host_id: &str, keep: Option<&Value>) -> Result<Value, AppError> {
        let keep = Self::whole(keep, "keep")?;
        self.asked(host_id, "/api/llama-node/cache/keep", &json!({"keep": keep}), 60)
    }

    /// How much the models in the machine's cache may take in all, in bytes; none takes it off, and the last `keep` models rule again.
    pub fn budget(&self, host_id: &str, budget_bytes: Option<&Value>) -> Result<Value, AppError> {
        let budget = match budget_bytes.filter(|said| !said.is_null()) {
            Some(said) => json!(Self::whole(Some(said), "budgetBytes")?),
            None => Value::Null,
        };
        self.asked(host_id, "/api/llama-node/cache/budget", &json!({"budgetBytes": budget}), 60)
    }

    /// The machine's cache moved to the folder `path` names (the owner, 2026-10-26), or back to the folder it lies in by itself when `path` names none; `how`: its files go with it ("move"),
    /// or they are deleted ("delete") — the owner's choice of 2026-11-03.
    pub fn move_to(&self, host_id: &str, path: Option<&Value>, how: Option<&Value>) -> Result<Value, AppError> {
        let how = Self::carry(how)?;
        self.asked(host_id, "/api/llama-node/cache/dir", &json!({"path": Coerce::stripped(path), "how": how}), 300)
    }

    /// What a move does with the files of the folder it leaves: "move" or "delete". A board from before the choice says nothing, and the move it means deletes them, as every move did then.
    fn carry(how: Option<&Value>) -> Result<&'static str, AppError> {
        match how.filter(|said| !said.is_null()).map(Value::as_str) {
            None => Ok("delete"),
            Some(Some("move")) => Ok("move"),
            Some(Some("delete")) => Ok("delete"),
            Some(_) => Err(AppError::new("how must be \"move\" or \"delete\"")),
        }
    }

    /// A preview must never fall through to the old default of deleting the folder.
    pub fn work_request(&self, body: &Value) -> Result<Value, AppError> {
        let host = Coerce::text(body.get("hostId"));
        let estimating = ["needBytes", "shelf", "files"].iter().any(|key| body.get(*key).is_some());
        match body.get("how").and_then(Value::as_str) {
            Some("preview") => self.preview(&host, body),
            _ if estimating => Err(AppError::new("preview required")),
            _ => self.work(&host, body.get("path"), body.get("how")),
        }
    }

    fn can_choose_disk(scout: &ScoutCall<'_>) -> Result<bool, AppError> {
        let facts = scout.read_if_known("/api/llama-node/cache", 10)?.unwrap_or(Value::Null);
        Ok(facts.get("ok") == Some(&Value::Bool(true)) && facts.get("reserveBytes").and_then(Value::as_u64).is_some())
    }

    /// A read-only estimate. Do not call asked or refresh: both persist a new machine record.
    fn preview(&self, host: &str, body: &Value) -> Result<Value, AppError> {
        let scout = ScoutCall::of_host(self.app, host)?;
        if !Self::can_choose_disk(&scout)? {
            return Err(AppError::with_status("model disk preview unavailable", 409));
        }
        let request = json!({"how":"preview", "path":body.get("path"), "shelf":body.get("shelf"),
            "needBytes":body.get("needBytes"), "files":body.get("files")});
        scout.post_as_said("/api/llama-node/cache/work", &request, 120)
    }

    /// A joint disk selection or the legacy folder operation.
    pub fn work(&self, host_id: &str, path: Option<&Value>, how: Option<&Value>) -> Result<Value, AppError> {
        let how = if how.and_then(Value::as_str) == Some("disk") {
            if !Self::can_choose_disk(&ScoutCall::of_host(self.app, host_id)?)? {
                return Err(AppError::with_status("update the scout before choosing a model disk", 409));
            }
            "disk"
        } else {
            Self::carry(how)?
        };
        self.asked(host_id, "/api/llama-node/cache/work", &json!({"path": Coerce::stripped(path), "how": how}), 120)
    }

    /// The engine's own data folders on the machine (issue #258): the list `dirs` names, or an empty list to forget them. The scout only weighs what lies in them —
    /// nothing is made, moved or deleted; the folders are the engine's own.
    pub fn engine_data(&self, host_id: &str, dirs: Option<&Value>) -> Result<Value, AppError> {
        let dirs = dirs.filter(|said| said.is_array()).cloned().unwrap_or_else(|| json!([]));
        self.asked(host_id, "/api/llama-node/engine-data", &json!({"dirs": dirs}), 60)
    }

    /// How much the models in the machine's SSD cache may take in all, in bytes; none gives the folder its own limit back (300 GB). The owner, 2026-11-03: "and so that I can
    /// change it".
    pub fn work_budget(&self, host_id: &str, budget_bytes: Option<&Value>) -> Result<Value, AppError> {
        let budget = match budget_bytes.filter(|said| !said.is_null()) {
            Some(said) => json!(Self::whole(Some(said), "budgetBytes")?),
            None => Value::Null,
        };
        self.asked(host_id, "/api/llama-node/cache/work/budget", &json!({"budgetBytes": budget}), 60)
    }

    /// The machine's cache turned off or on (the owner, 2026-11-02): off, it keeps no copies and its models come through this controller, or, with a folder named, from there.
    /// `from_folder` is said to the scout only where the way is chosen with no folder to name (#245): a scout that is not asked it reads no folder as the long way, as it always did.
    pub fn off(
        &self,
        host_id: &str,
        off: Option<&Value>,
        library: Option<&Value>,
        from_folder: Option<bool>,
    ) -> Result<Value, AppError> {
        let Some(off) = off.and_then(Value::as_bool) else {
            return Err(AppError::new("off must be true or false"));
        };
        // The body is made of its fields rather than indexed into: indexing a `Value` panics, and clippy is right to refuse it here.
        let mut asked =
            Map::from_iter([("off".to_string(), json!(off)), ("library".to_string(), json!(Coerce::stripped(library)))]);
        if let Some(said) = from_folder {
            asked.insert("fromFolder".to_string(), json!(said));
        }
        self.asked(host_id, "/api/llama-node/cache/off", &Value::Object(asked), 300)
    }

    /// A folder of the machine looked at by its scout before the operator names it the library (issue #119): `{ok, hostId, look}`, `look`
    /// as the scout said it, or null from a scout older than the look — a folder nobody looked at, not one that is not there. The scout
    /// reads no package: it is told the formats of one weight file the packages declare (#435), and counts by them.
    pub fn look_at_library(&self, host_id: &str, path: &str) -> Result<Value, AppError> {
        let scout = ScoutCall::of_host(self.app, host_id)?;
        let path = Coerce::strip(path);
        if path.is_empty() {
            return Err(AppError::new("path is required: the folder to look at"));
        }
        let formats = self.app.runners.weight_formats().declared().join(",");
        let asked = format!("/api/llama-node/cache/library?path={}&formats={}", Percent::encode(path), Percent::encode(&formats));
        // The scout gives up on a folder after 5 s, a share that does not answer: what is over that is the way to it.
        let look = scout.read_if_known(&asked, 15)?;
        Ok(json!({"ok": true, "hostId": scout.host_id(), "look": look}))
    }

    /// The copies in the machine's cache deleted, but for what a running cell holds, and its figures as they are then.
    pub fn clear(&self, host_id: &str) -> Result<Value, AppError> {
        self.asked(host_id, "/api/llama-node/purge-cache", &json!({}), 300)
    }

    /// Whether the machine reports its cache off, so that its models come over the network.
    pub fn reads_over_network(host: &Value) -> bool {
        host.get("modelCache").and_then(|cache| cache.get("off")).and_then(Value::as_bool) == Some(true)
    }

    /// The files of the machine's cache folder its scout did not download deleted, only when their size is still the size the operator was shown.
    pub fn delete_foreign(&self, host_id: &str, expect_bytes: Option<&Value>) -> Result<Value, AppError> {
        let expect = Self::whole(expect_bytes, "expectBytes")?;
        self.asked(host_id, "/api/llama-node/cache/delete-foreign", &json!({"expectBytes": expect}), 120)
    }

    /// The machine's cache figures as its scout says them now, stored in its record.
    pub fn refresh(&self, host_id: &str) -> Value {
        let Ok(scout) = ScoutCall::of_host(self.app, host_id) else {
            return Value::Null;
        };
        let facts = ModelCacheFacts::read(&scout);
        if let Some(facts) = &facts {
            self.app.admin.saving(|doc| {
                if let Some(host) = Topology::of(doc).hosts().get_mut(host_id) {
                    Coerce::put(host, "modelCache", facts.clone());
                }
            });
        }
        facts.unwrap_or(Value::Null)
    }
}
