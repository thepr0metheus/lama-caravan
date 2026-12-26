//! The cells a scout was keeping when it was first heard: they go on the board as they are.

use super::*;

/// A scout's kept start requests, and the controller's records of the cells it lacks (1.3.504).
pub struct KeptCells<'app> {
    pub(super) app: &'app App,
}

impl<'app> KeptCells<'app> {
    /// The key a record this controller could not take waits under in its slot: its reason, when, and the request as its scout sent it.
    pub const REFUSED: &'static str = "adoptRefused";

    /// The adoption of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// A record made of each kept request the controller lacks; the cells' ids. A request is kept under its cell's id, or — by a
    /// scout of before the cells had names — under its port, which names the cell `c<port>` (`rules::CellId`). Each request is taken
    /// on its own (the reader's B on !1149): one this controller cannot take — an engine ID it does not know, a value of an alias it no
    /// longer has — waits in its cell's slot with the reason (`REFUSED`), and the requests after it are taken all the same. A record
    /// held is never written over; a waiting one is taken at a later report once it can be, and is not written again while its reason
    /// and its request stay the same. A record that waits is its own machine's (the review's finding 3 on !1149): another machine's report
    /// neither takes it nor writes over it.
    pub fn adopt(&self, host_id: &str, requests: Option<&Value>) -> Result<Vec<String>, AppError> {
        self.adopt_after(host_id, requests, None)
    }

    /// The same, `before` the machine's record before this report: another machine's record that waits, which a request of this report
    /// claims, is said in the journal by the report that makes the claim (`claim`), and not again by each report after it that says the
    /// same: a machine reports every minute. Nothing is taken while the settings are unread (`Store::unread`): the record of the cell is in them.
    pub fn adopt_after(&self, host_id: &str, requests: Option<&Value>, before: Option<&Value>) -> Result<Vec<String>, AppError> {
        let host_id = Coerce::strip(host_id);
        let Some(requests) = requests.and_then(Value::as_object) else {
            return Ok(Vec::new());
        };
        if host_id.is_empty() || HostIds::is_controller(host_id) || self.app.admin.store().unread().is_some() {
            return Ok(Vec::new());
        }
        let mut kept: Vec<(String, &Value)> = requests
            .iter()
            .filter_map(|(key, request)| CellId::read(&json!(key)).map(|id| (id, request)))
            .filter(|(_, request)| request.get("config").is_some_and(Value::is_object))
            .collect();
        kept.sort_by(|a, b| a.0.cmp(&b.0));
        let mut made = Vec::new();
        for (id, request) in kept {
            let held = self.app.admin.change(|doc| Topology::of(doc).find_slot(&id).cloned());
            if held.as_ref().is_some_and(|slot| !Self::waits(slot)) {
                continue;
            }
            // A record that waits is its own machine's (the review's finding 3 on !1149): another's report neither takes it nor writes over it.
            if let Some(owner) = held.as_ref().and_then(|slot| Self::other_owner(slot, host_id)) {
                if let Some(words) = Self::claim(before, &id, host_id, &owner) {
                    Log::line(&words);
                }
                continue;
            }
            match self.take(host_id, &id, request) {
                Ok(true) => made.push(id),
                Ok(false) => continue,
                Err(error) => self.wait(host_id, &id, request, &error),
            }
        }
        if !made.is_empty() {
            Log::line(&format!(
                "[cells] {host_id}: a record made of each cell its scout keeps and this controller lacked: {made:?}"
            ));
        }
        Ok(made)
    }

    /// The record of cell `id` made of the request its scout keeps, or why it cannot be.
    fn take(&self, host_id: &str, id: &str, request: &Value) -> Result<bool, AppError> {
        let model = request.get("modelPath").filter(|model| Coerce::truthy(Some(*model)));
        // A scout keeps a build with its engine ID and its values (`ScoutStart::payload`): they are its, as its fields are. A request
        // without values keeps its original fields and an explicit refusal. No engine ID is invented.
        let save = BuildSave {
            config: request.get("config"),
            values: request.get("values"),
            engine_id: request.get("engineId"),
            model: RecordModel::said(model),
            ..BuildSave::default()
        };
        self.app.admin.saving(|doc| {
            // An operator's save after the report was read wins, as does another machine's waiting record.
            let mut topology = Topology::of(doc);
            if topology.deleted(id)
                || topology.find_slot(id).is_some_and(|slot| !Self::waits(slot) || Self::other_owner(slot, host_id).is_some())
            {
                return Ok(false);
            }
            let mut slot = match ServerCells::of(self.app).saved_slot(doc, host_id, id, &save, None) {
                Ok(slot) => slot,
                Err(error) if error.said.as_ref().is_some_and(|said| said.key == "buildValuesRequired") => {
                    json!({"id":id, "hostId":host_id, "createdAt":self.app.now_whole(), "config":request["config"], "model":model,
                    "engineId":request.get("engineId"),"valuesRefused":["The saved scout request has no alias values."]})
                }
                Err(error) => return Err(error),
            };
            // The cell ran on its machine before this controller heard of it: what it did then is not known here (issue #158).
            AssemblyRuns::unheard(&mut slot);
            Coerce::put(&mut slot, "cacheModels", json!(Coerce::truthy(request.get("cacheModels"))));
            Coerce::put(&mut slot, "adoptedFrom", json!("scout"));
            Topology::of(doc).put_slot(id, slot);
            Ok(true)
        })
    }

    /// Cell `id` waiting with the reason `error` its request cannot be taken for, the request as its scout sent it: no field, ID or
    /// value of it read — the board's record of the cell, its start refused by the reason (`refusal`), so that its scout keeps the
    /// request and starts nothing in its place. Written where no record of the cell is held, or the one waiting says otherwise; said in
    /// the journal when written.
    fn wait(&self, host_id: &str, id: &str, request: &Value, error: &AppError) {
        let now = self.app.now_whole();
        let mut record = json!({"reason": error.message, "at": now, "request": request});
        let written = self.app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            if topology.deleted(id) {
                return false;
            }
            let held = topology.find_slot(id).cloned();
            let same = held.as_ref().and_then(|slot| slot.get(Self::REFUSED)).is_some_and(|waits| {
                waits.get("reason") == record.get("reason") && waits.get("request") == record.get("request")
            });
            if same && held.as_ref().and_then(Self::version).is_some()
                || held.as_ref().is_some_and(|slot| !Self::waits(slot) || Self::other_owner(slot, host_id).is_some())
            {
                return false;
            }
            let mut slot = held.unwrap_or_else(|| json!({"id": id, "hostId": HostIds::canonical(host_id), "createdAt": now}));
            Coerce::put(&mut slot, "updatedAt", json!(now));
            Coerce::put(&mut slot, "adoptedFrom", json!("scout"));
            Self::issue_version(&mut record);
            Coerce::put(&mut slot, Self::REFUSED, record);
            topology.put_slot(id, slot);
            true
        });
        if written {
            Log::line(&format!(
                "[cells] {host_id}: {id}: the record its scout keeps is not taken — {}; it waits with the reason ({}), and a start of \
                 it is refused",
                Self::WAITING,
                Self::REFUSED
            ));
        }
    }

    /// A generation belongs to one continuous wait. Even a return to the same request and reason starts another.
    /// Without randomness the request must still wait, but no conditional save may replace it.
    fn issue_version(record: &mut Value) {
        if let Some(version) = Randomness::token_urlsafe(16) {
            Coerce::put(record, "version", json!(version));
        } else {
            Log::line("[cells] no random bytes for a waiting record, recovery unavailable");
        }
    }

    /// The public part of the wait, absent on older records until startup upgrades them.
    pub fn version(slot: &Value) -> Option<&str> {
        if !Self::waits(slot) {
            return None;
        }
        slot.get(Self::REFUSED)?.get("version")?.as_str().filter(|word| !word.is_empty())
    }

    /// The waiting cell and machine seen when Settings opened, checked on the slot locked for saving.
    pub(super) fn matches(slot: &Value, host_id: &str, id: &str, recovery: &Value) -> bool {
        slot.get("id").and_then(Value::as_str) == Some(id)
            && slot.get("hostId").and_then(Value::as_str) == Some(host_id)
            && recovery.get("hostId").and_then(Value::as_str) == Some(host_id)
            && Self::version(slot).is_some_and(|version| Some(version) == recovery.get("version").and_then(Value::as_str))
    }

    /// Upgrade old waits before serving the board. Read and stamp the same record under the report's lock.
    pub fn version_waits(&self) {
        self.app.admin.saving(|doc| {
            for slot in Topology::of(doc).slots().values_mut() {
                if Self::request(slot).is_some_and(Value::is_object)
                    && Self::version(slot).is_none()
                    && let Some(record) = slot.get_mut(Self::REFUSED)
                {
                    Self::issue_version(record);
                }
            }
        });
    }

    /// Whether `slot` is a record that waits: the reason it was not taken (`REFUSED`), and no settings. Settings beside a reason were
    /// saved by the release before, which knows no `REFUSED` and leaves it there: they are the cell's record, as any settings saved.
    pub fn waits(slot: &Value) -> bool {
        slot.get(Self::REFUSED).is_some() && slot.get("config").is_none()
    }

    /// The journal's words of a claim of machine `host_id`, by a request of its report, on cell `id`, whose record waits for machine
    /// `owner` — both machines named —, where the report makes the claim: `before`, the machine's record before this report, did not
    /// list the cell among those its scout starts (`autostart`). None where it did: the report that made the claim said it, and a machine
    /// reports every minute.
    pub fn claim(before: Option<&Value>, id: &str, host_id: &str, owner: &str) -> Option<String> {
        let listed = before
            .and_then(|before| before.get("autostart"))
            .and_then(Value::as_array)
            .is_some_and(|ids| ids.iter().any(|said| said == id));
        (!listed).then(|| {
            format!(
                "[cells] {host_id}: {id}: the record its scout keeps is not taken — the cell's record waits for {owner}, whose scout \
                 keeps its request, and a record that waits is its own machine's"
            )
        })
    }

    /// The machine whose record `slot` is, where it is not `host_id`.
    fn other_owner(slot: &Value, host_id: &str) -> Option<String> {
        let owner = HostIds::canonical(&Coerce::text(slot.get("hostId")));
        (owner != HostIds::canonical(host_id)).then_some(owner)
    }

    /// Only explicit evidence of deletion or a different owner permits forgetting a pending boot (#680).
    pub fn forgotten(topology: &mut Topology<'_>, host: &str, requests: Option<&Value>) -> Vec<String> {
        let Some(sent) = requests.and_then(Value::as_object) else {
            return Vec::new();
        };
        sent.keys()
            .filter(|id| {
                topology.deleted(id)
                    || topology
                        .find_slot(id)
                        .and_then(|slot| Self::other_owner(slot, host))
                        .is_some_and(|owner| !owner.is_empty())
            })
            .cloned()
            .collect()
    }

    /// The refusal of a move of the cells of machine `source` while a record of it waits (`waits`), each named with its reason: a record
    /// that waits is its machine's, whose scout keeps its request, and goes to no other (the review's finding 3 on !1149). None where none
    /// waits.
    pub fn unmovable(slots: &Map<String, Value>, source: &str) -> Option<AppError> {
        let waiting: Vec<String> = slots
            .iter()
            .filter(|(_, slot)| slot.get("hostId").and_then(Value::as_str) == Some(source))
            .filter_map(|(id, slot)| Some(format!("{id}: {}", Self::refusal(slot)?.message)))
            .collect();
        (!waiting.is_empty()).then(|| {
            let words = format!(
                "a cell that waits stays on {source}, whose scout keeps its record — save its settings, or delete it, first: {}",
                waiting.join("; ")
            );
            AppError::with_status(words, 409)
        })
    }

    /// The request a record that waits (`waits`) keeps, as its scout sent it; none for any other slot.
    pub fn request(slot: &Value) -> Option<&Value> {
        Self::waits(slot).then(|| slot.get(Self::REFUSED)?.get("request")).flatten()
    }

    /// The slot the request of a record that waits (`waits`) would make: its machine, and what a start reads of a build — its fields, its model, its
    /// values and its engine ID, as `take` reads them; none for any other slot. Nothing of it is checked: the clean-up asks it which files the build
    /// needs (`ModelGc`, #768), and a request nobody could take names them all the same.
    pub fn as_saved(slot: &Value) -> Option<Value> {
        let request = Self::request(slot)?;
        let said = [("config", "config"), ("model", "modelPath"), ("values", "values"), ("engineId", "engineId")];
        let said = said.into_iter().map(|(key, asked)| (key, request.get(asked))).chain([("hostId", slot.get("hostId"))]);
        Some(said.filter_map(|(key, value)| Some((key.to_string(), value?.clone()))).collect::<Map<_, _>>().into())
    }

    // Old stored reasons can quote arbitrary words of the request. Only a fixed explanation leaves the controller.
    const WAITING: &'static str = "The controller could not restore the scout's saved configuration. Open Settings, select the engine ID and model, enter the alias values and click Apply.";

    /// A waiting record keeps its private request and reason on disk only.
    pub fn refusal(slot: &Value) -> Option<AppError> {
        Self::waits(slot).then(|| AppError::with_status(Self::WAITING, 409).said("buildAdoptRefused", [] as [(&str, &str); 0]))
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod waiting_tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::tests::{HandClock, TestApp, TestFolder};

    /// The review's finding 3 on !1149: a record that waits for one machine is not written over by another machine's request this
    /// controller cannot take either — the check inside the document's lock, for a report that read the slot before another made it.
    #[test]
    fn a_record_that_waits_is_not_written_over_by_another_machine_s_request() {
        let folder = TestFolder::new("kept-wait-owner");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let kept = KeptCells::of(&app);
        let theirs = json!({"config": {"MODEL_FILE": "m.gguf"}, "modelPath": "m.gguf", "engineId": "E999"});
        kept.wait("beta", "c00000003", &theirs, &AppError::new("no engine id E999"));
        let waits = app.admin.read(|doc| doc["topology"]["serverSlots"]["c00000003"].clone());
        assert_eq!((&waits["hostId"], &waits[KeptCells::REFUSED]["request"]), (&json!("beta"), &theirs), "{waits}");
        let other = json!({"config": {"MODEL_FILE": "n.gguf"}, "modelPath": "n.gguf", "engineId": "E998"});
        kept.wait("india", "c00000003", &other, &AppError::new("no engine id E998"));
        assert_eq!(app.admin.read(|doc| doc["topology"]["serverSlots"]["c00000003"].clone()), waits, "beta's, as it was");
        kept.wait("beta", "c00000003", &other, &AppError::new("no engine id E998"));
        let again = app.admin.read(|doc| doc["topology"]["serverSlots"]["c00000003"].clone());
        assert_eq!(again[KeptCells::REFUSED]["request"], other, "negative: its own machine's request says it anew: {again}");
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod adoption_tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed test inputs")]
    use super::*;
    use crate::fleet::cell_ops::CellOps;
    use crate::tests::{PinsHeld, TestApp, TestFolder};

    #[test]
    fn waiting_record_keeps_private_details_out_of_the_board_and_scout() {
        let slot = json!({"adoptRefused":{"at":123,"reason":"bad SECRET_REASON","request":{"config":{"API_KEY":"SECRET_KEY"}}}});
        let error = KeptCells::refusal(&slot).unwrap();
        let board = crate::fleet::start_refusal::StartRefusal::kept(Some(&slot));
        for answer in [error.answer(), board.clone()] {
            assert!(!answer.to_string().contains("SECRET"));
            assert_eq!(answer["key"], "buildAdoptRefused");
            assert!(answer["error"].as_str().unwrap().contains("Settings"));
        }
        assert_eq!(board["at"], 123);
        assert!(KeptCells::refusal(&json!({"config":{}, "adoptRefused":slot["adoptRefused"]})).is_none());
    }

    #[test]
    fn mixed_kept_requests_preserve_fields_until_an_explicit_save() {
        let folder = TestFolder::new("mixed-kept");
        let app = TestApp::over(&folder.path, &[]);
        PinsHeld::on(&app, "box");
        let old = "c00000001";
        let config = json!({"MODEL_FILE": "a.gguf", "CTX_SIZE": "8192", "PORT": "2020"});
        let batch = json!({old: {"config": config}, "c00000002": {"config": {"MODEL_FILE": "b.gguf"}, "values": {}},
            "c00000003": {"config": {"RUNNER": "seamless", "MODEL_FILE": "s"}}});
        let cells = KeptCells::of(&app);
        assert_eq!(cells.adopt("box", Some(&batch)).unwrap().len(), 3);
        let slot = |id| app.admin.change(|doc| Topology::of(doc).slot(id));
        assert_eq!(slot(old)["config"], config);
        assert!(slot(old).get("values").is_none());
        assert!(!slot(old)["valuesRefused"].as_array().unwrap().is_empty());
        assert_eq!(slot("c00000002")["values"], json!({}));
        assert!(slot("c00000003").get("valuesRefused").is_none());
        let ops = CellOps::of(&app);
        assert_eq!(ops.start_request("box", old)["refused"], true);
        let saved = ops.save_config(&json!({"cellId": old, "config": config, "values": {}}), "").unwrap();
        assert_eq!(saved["cellId"], old);
        assert!(cells.adopt("box", Some(&batch)).unwrap().is_empty());
        let after = slot(old);
        assert!(!cells.take("box", old, &batch[old]).unwrap());
        assert_eq!(slot(old), after, "a save between the report and adoption stands");
        assert_eq!(slot(old)["values"], json!({}));
        assert!(slot(old).get("valuesRefused").is_none());
        assert_eq!(ops.start_request("box", old)["ok"], true);
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
