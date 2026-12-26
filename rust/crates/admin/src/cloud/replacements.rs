//! One inventory for the question, the answer and a later replacement. A preview never enters a deletion handler.
use super::data::CloudData;
use crate::app::App;
use crate::common::cloud_file::{AccountModelJobs, AddedModels};
use crate::common::cloud_pools::CloudPools;
use crate::common::cloud_sources::CloudSources;
use crate::common::stale_copy::StaleCopy;
use crate::fleet::cell_outputs::CellOutputs;
use crate::fleet::machine_models::MachineOutputs;
use rules::{AppError, Coerce};
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

struct Choice {
    target: Value,
    name: String,
    host: Option<String>,
    place: String,
    job: Option<String>,
}

impl Choice {
    /// Tokens such as quant sizes alone do not make two names related. Prefer longer shared family prefixes.
    fn similarity(left: &str, right: &str) -> usize {
        let parts = |s: &str| {
            s.to_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let a = parts(left);
        let b = parts(right);
        let shared = a.iter().zip(&b).take_while(|(x, y)| x == y).map(|(word, _)| word.chars().count()).sum::<usize>();
        if shared >= 3 && a.first().is_some_and(|word| word.chars().any(char::is_alphabetic)) { shared } else { 0 }
    }

    fn matches(&self, row: &Value) -> bool {
        if let Some(output) = self.target.get("output") {
            row.get("output") == Some(output)
        } else {
            row.get("accountId") == self.target.get("accountId") && row.get("model") == self.target.get("model")
        }
    }
}

/// A checked answer. No entry means the operator will decide later.
#[derive(Default)]
pub(crate) struct PoolChanges(BTreeMap<String, Option<Value>>);

impl PoolChanges {
    /// At most one copy of a replacement, in the upper position. An unrelated duplicate is left alone.
    pub(crate) fn apply(&self, pool: &mut Value, output: &str, name: &str, at: i64) -> bool {
        let Some(rows) = pool.get_mut("steps").and_then(Value::as_array_mut) else { return false };
        let old = |row: &Value| row.get("output").and_then(Value::as_str) == Some(output);
        if !rows.iter().any(old) {
            return false;
        }
        match self.0.get(output) {
            None => {
                for row in rows.iter_mut().filter(|r| old(r)) {
                    Coerce::put(row, "outputName", json!(name));
                    Coerce::put(row, "deletedAt", json!(at));
                }
            }
            Some(None) => rows.retain(|row| !old(row)),
            Some(Some(target)) => {
                let same = |row: &Value| {
                    old(row)
                        || (row.get("output") == target.get("output")
                            && row.get("accountId") == target.get("accountId")
                            && row.get("model") == target.get("model"))
                };
                let enabled = rows.iter().filter(|r| same(r)).any(|r| r.get("enabled").is_none_or(|v| Coerce::truthy(Some(v))));
                let mut first = true;
                rows.retain_mut(|row| {
                    if !same(row) {
                        return true;
                    }
                    if !first {
                        return false;
                    }
                    first = false;
                    *row = json!({"id":row.get("id"),"enabled":enabled});
                    Coerce::extend(row, target);
                    true
                });
            }
        }
        true
    }
}

pub(crate) struct Replacements<'app> {
    cells: CellOutputs<'app>,
    choices: Vec<Choice>,
    pools: Vec<Value>,
    unknown: bool,
}

impl<'app> Replacements<'app> {
    pub(crate) fn of(app: &'app App) -> Self {
        let read = app.cloud_file.look();
        let data = CloudData::parse(read.document.as_deref());
        Self::new(CellOutputs::of(app), &data, read.unread.is_some())
    }

    fn new(cells: CellOutputs<'app>, data: &Value, unknown: bool) -> Self {
        let pools = CloudPools::new(data, None).all();
        let mut choices = Vec::new();
        for (id, m) in &cells.models {
            if m.reported {
                choices.push(Choice {
                    target: json!({"output":id}),
                    name: m.name.clone(),
                    place: m.host.clone(),
                    host: Some(m.host.clone()),
                    job: m.job.clone(),
                });
            }
        }
        let mut added = AddedModels::new(data);
        for pool in &pools {
            for row in pool.get("steps").and_then(Value::as_array).into_iter().flatten() {
                added.add(&Coerce::text(row.get("accountId")), &Coerce::text(row.get("model")));
            }
        }
        let jobs = AccountModelJobs::new(data);
        for (id, account) in CloudSources::new(data, None).accounts() {
            for name in added.of(id) {
                let job = CloudSources::fixed_jobs(account)
                    .and_then(|v| v.get(0)?.as_str().map(str::to_owned))
                    .or_else(|| jobs.of(id, &name).and_then(|words| words.first().map(|s| s.to_string())));
                choices.push(Choice {
                    target: json!({"accountId":id,"model":name}),
                    name,
                    host: None,
                    place: Coerce::text(account.get("name").or_else(|| account.get("id"))),
                    job,
                });
            }
        }
        Self { cells, choices, pools, unknown }
    }

    fn model(&self, output: &str, name: &str, absent: &BTreeSet<&str>) -> Option<Value> {
        let named = |row: &Value| row.get("output").and_then(Value::as_str) == Some(output);
        let mut pools = Vec::new();
        let mut affected = Vec::new();
        let mut count = 0;
        let mut empty = Vec::new();
        let mut enabled = Vec::new();
        let available: Vec<_> =
            self.choices.iter().filter(|c| !absent.contains(Coerce::text(c.target.get("output")).as_str())).collect();
        for pool in &self.pools {
            let rows = pool.get("steps").and_then(Value::as_array)?;
            let matches = rows.iter().filter(|row| named(row)).count();
            if matches == 0 {
                continue;
            }
            count += matches;
            affected.push(rows);
            let title = Coerce::text(pool.get("name"));
            if rows.iter().any(|row| named(row) && Coerce::truthy(row.get("enabled"))) {
                enabled.push(title.clone());
            }
            if !rows.iter().any(|row| Coerce::truthy(row.get("enabled")) && available.iter().any(|choice| choice.matches(row))) {
                empty.push(title.clone());
            }
            pools.push(title);
        }
        if pools.is_empty() {
            return None;
        }
        let job = self.cells.models.get(output).and_then(|m| m.job.as_ref());
        let mut choices = Vec::new();
        for choice in available {
            let group = match &choice.host {
                None => 2,
                Some(host) if MachineOutputs::output_id(host, name) == output => 0,
                _ => 1,
            };
            let score = Choice::similarity(name, &choice.name);
            let other = job.is_some() && job != choice.job.as_ref();
            let key = (group, other, Reverse(score), &choice.name, &choice.place);
            let already = affected.iter().filter(|rows| rows.iter().any(|row| choice.matches(row))).count();
            let option = json!({
                "already":already,
                "group":group, "target":choice.target, "name":choice.name, "place":choice.place, "similar":score > 0 && !other
            });
            choices.push((key, option));
        }
        choices.sort_by(|a, b| a.0.cmp(&b.0));
        let choices: Vec<_> = choices.into_iter().map(|(_, v)| v).collect();
        Some(
            json!({"output":output,"name":name,"pools":pools,"enabledPools":enabled,"rows":count,"empty":empty,"choices":choices}),
        )
    }

    pub(crate) fn question(&self, ids: &[String]) -> Value {
        // The page sends the files' owners in selection order. The first copy fixes each model's place.
        let absent = self.cells.leaving(ids).map(|(id, _)| id.as_str()).collect::<BTreeSet<_>>();
        let mut listed = self
            .cells
            .models
            .iter()
            .filter_map(|(id, m)| ids.iter().position(|cell| m.cells.contains(cell)).map(|at| (at, id, m)))
            .collect::<Vec<_>>();
        listed.sort_by_key(|(at, _, _)| *at);
        let mut models = Vec::new();
        for (_, id, m) in listed {
            if !self.unknown
                && absent.contains(id.as_str())
                && let Some(model) = self.model(id, &m.name, &absent)
            {
                models.push(model);
            }
        }
        json!({"ok":true,"models":models,"unknown":self.unknown})
    }

    /// Resolve the missing model by the row the person actually pressed. A returned copy closes the offer.
    fn missing(&self, body: &Value) -> Result<Value, AppError> {
        let id = Coerce::text(body.get("poolId"));
        let conflict = || StaleCopy::to_make_again("pool models");
        let pool = self.pools.iter().find(|p| Coerce::text(p.get("id")) == id).ok_or_else(conflict)?;
        if StaleCopy::is_other(Some(&super::pools::PoolDesk::editable(pool)), body.get("revision")) {
            return Err(conflict());
        }
        let row = pool
            .get("steps")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|r| r.get("id") == body.get("rowId"))
            .ok_or_else(conflict)?;
        let output = row.get("output").and_then(Value::as_str).ok_or_else(conflict)?;
        if self.cells.models.get(output).is_some_and(|model| model.reported) {
            return Err(conflict());
        }
        let model = self.model(output, &Coerce::text(row.get("outputName")), &BTreeSet::new()).ok_or_else(conflict)?;
        Ok(json!({"ok":true,"models":[model]}))
    }

    pub(crate) fn preview(&self, body: &Value) -> Result<Value, AppError> {
        if body.get("poolId").is_some() {
            if self.unknown {
                return Ok(json!({"ok":true,"unknown":true,"models":[]}));
            }
            return self.missing(body);
        }
        let ids = body.get("cellIds").and_then(Value::as_array).ok_or_else(|| AppError::new("cellIds must be a list"))?;
        let mut ids = ids.iter().filter_map(rules::CellId::read).collect::<Vec<_>>();
        if body.get("files").is_some() {
            let gone = crate::models::gc::ModelGc::of(self.cells.app).deleted_with(body)?;
            ids.retain(|id| gone.contains(id));
        }
        Ok(self.question(&ids))
    }

    /// Re-read the row and the available targets in the writer's turn. No controller lock is taken in this closure.
    pub(crate) fn replace(app: &'app App, body: &Value) -> Result<(), AppError> {
        let cells = CellOutputs::of(app);
        CloudData::of(app).change(|data| {
            let preview = Self::new(cells, data, false).missing(body)?;
            let output = Coerce::text(body.get("output"));
            let choices = json!([{"output":output,"target":body.get("target"),"action":"replace"}]);
            let answer = Self::checked(&preview, &choices)?;
            for pool in data.get_mut("pools").and_then(Value::as_array_mut).into_iter().flatten() {
                if body.get("allPools") == Some(&Value::Bool(true)) || pool.get("id") == body.get("poolId") {
                    answer.apply(pool, &output, "", app.now_whole());
                }
            }
            Ok(())
        })
    }

    /// Both deletions check the complete choice before touching a file or an assembly. No choice keeps the rows.
    pub(crate) fn for_deletion(app: &'app App, ids: &[String], body: &Value) -> Result<PoolChanges, AppError> {
        let Some(said) = body.get("poolChoices") else { return Ok(PoolChanges::default()) };
        Self::checked(&Self::of(app).question(ids), said)
    }

    fn checked(preview: &Value, said: &Value) -> Result<PoolChanges, AppError> {
        let stale = || StaleCopy::nothing_deleted("pool models", "the model or its replacement is no longer available");
        let mut out = PoolChanges::default();
        for choice in said.as_array().ok_or_else(|| AppError::new("poolChoices must be a list"))? {
            let action = Coerce::text(choice.get("action"));
            if action == "later" {
                continue;
            }
            let model = preview
                .get("models")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .find(|m| m.get("output") == choice.get("output"))
                .ok_or_else(stale)?;
            let target = match action.as_str() {
                "remove" => None,
                "replace" => {
                    let picked = model
                        .get("choices")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .find(|c| c.get("target") == choice.get("target"))
                        .ok_or_else(stale)?;
                    let mut target = picked.get("target").cloned().ok_or_else(stale)?;
                    if target.get("output").is_some() {
                        Coerce::put(&mut target, "outputName", json!(picked.get("name")));
                    }
                    Some(target)
                }
                _ => return Err(AppError::new("unknown pool choice")),
            };
            if out.0.insert(Coerce::text(model.get("output")), target).is_some() {
                return Err(AppError::new("duplicate pool choice"));
            }
        }
        Ok(out)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_unread_file_cannot_offer_replacements_from_a_previous_reading() {
        use crate::store::topology::Topology;
        use crate::tests::{TestApp, TestFolder};
        let folder = TestFolder::new("unread-replacements");
        let app = TestApp::over(&folder.path, &[]);
        app.admin.change(|doc| {
            Topology::of(doc).put_slot("c1", json!({"hostId":"h","config":{"MODEL_NAME":"iris","MODEL_FILE":"iris.gguf"}}));
        });
        let output = MachineOutputs::output_id("h", "iris");
        let data = json!({"pools":[{"id":"p","steps":[{"id":"r","output":output}]}]});
        let ask = |unknown| Replacements::new(CellOutputs::of(&app), &data, unknown).question(&["c1".into()]);
        assert_eq!(ask(false)["models"][0]["output"], output);
        assert_eq!(ask(true), json!({"ok":true,"unknown":true,"models":[]}));
    }

    #[test]
    fn similar_names_share_the_family_not_just_the_size() {
        for (a, b, score) in [
            ("Iris_3b", "iris-7b", 4),
            ("Iris-3b-Q4", "iris-3B-Q5", 6),
            ("iris-3b", "rose-3b", 0),
            ("2-4", "2-4", 0),
            ("A", "A", 0),
        ] {
            assert_eq!(Choice::similarity(a, b), score);
        }
    }

    #[test]
    fn replace_or_remove_only_matching_rows_and_keep_the_upper_one() {
        let mut pool = json!({"steps":[{"id":"a","output":"mm:old","enabled":false},{"id":"b","accountId":"garden","model":"new"},{"id":"c"}]});
        let mut changes = PoolChanges::default();
        changes.0.insert("mm:old".into(), Some(json!({"accountId":"garden","model":"new"})));
        let mut cut = pool.clone();
        assert!(changes.apply(&mut pool, "mm:old", "old", 13));
        assert_eq!(pool["steps"], json!([{"id":"a","enabled":true,"accountId":"garden","model":"new"},{"id":"c"}]));
        changes.0.insert("mm:old".into(), None);
        assert!(changes.apply(&mut cut, "mm:old", "old", 13));
        assert_eq!(cut["steps"], json!([{"id":"b","accountId":"garden","model":"new"},{"id":"c"}]));
    }

    #[test]
    fn a_later_choice_applies_once_or_everywhere_but_never_to_a_changed_row() {
        use crate::tests::{TestApp, TestFolder, put_down};
        let folder = TestFolder::new("missing-output");
        let app = TestApp::over(&folder.path, &[]);
        let row = json!({"id":"r","output":"mm:old","outputName":"Rose","deletedAt":12});
        let data = json!({"accounts":[{"id":"sun","name":"Sun"}],"addedModels":{"sun":["rose-7"]},
            "pools":[{"id":"a","steps":[row]}, {"id":"b","steps":[row]}, {"id":"c","steps":[{"id":"d","output":"mm:different"}]}]});
        let body = json!({"poolId":"a","rowId":"r","output":"mm:old","target":{"accountId":"sun","model":"rose-7"}});
        for all in [false, true] {
            put_down(&app.paths.cloud_providers_file, &data);
            let mut ask = body.clone();
            let mut stale = body.clone();
            Coerce::put(&mut stale, "revision", json!("older"));
            assert_eq!(Replacements::replace(&app, &stale).unwrap_err().status, 409);
            Coerce::put(&mut ask, "allPools", json!(all));
            Replacements::replace(&app, &ask).unwrap();
            let pools = CloudData::of(&app).load()["pools"].clone();
            assert_eq!(pools[0]["steps"][0]["model"], "rose-7");
            assert_eq!(pools[1]["steps"][0].get("model").is_some(), all);
            assert_eq!(pools[2], data["pools"][2]);
            assert_eq!(Replacements::replace(&app, &ask).unwrap_err().status, 409);
        }
    }
}
