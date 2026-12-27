//! The edits of a pool from the board.
use super::data::CloudData;
use super::pools::PoolDesk;
use crate::common::cloud_file::{AccountModelJobs, AddedModels, ModelLevels, UsageLevels};
use crate::common::cloud_pools::CloudPools;
use crate::common::cloud_sources::CloudSources;
use crate::common::stale_copy::StaleCopy;
use crate::fleet::machine_rows::RowNames;
use crate::proxies::service::Services;
use rules::{AppError, ClientDeny, Coerce, EntryModels};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

mod accounts;

impl PoolDesk<'_> {
    /// How high a level goes.
    pub const MAX_PCT: i64 = 90;

    fn push_row(pool: &mut Value, row: Value) {
        if let Some(rows) = pool.get_mut("steps").and_then(Value::as_array_mut) {
            rows.push(row);
        }
    }

    fn keep_rows(pool: &mut Value, keep: impl Fn(&Value) -> bool) {
        if let Some(rows) = pool.get_mut("steps").and_then(Value::as_array_mut) {
            rows.retain(keep);
        }
    }

    /// A new pool.
    pub fn create(
        &self,
        name: Option<&Value>,
        account: Option<&Value>,
        model: Option<&Value>,
        target: Option<&Value>,
        name_after: Option<&Value>,
    ) -> Result<Value, AppError> {
        let names = RowNames::of(self.app);
        self.cloud().change(|data| {
            let said = target.filter(|target| !target.is_null() && *target != &json!("") && *target != &json!({}));
            let first = match said {
                Some(target) => Self::target_of(data, Some(target))?,
                None if Coerce::truthy(account) || Coerce::truthy(model) => {
                    Self::target_of(data, Some(&json!({"accountId": account, "model": model})))?
                }
                None => json!({}),
            };
            let typed = Self::name_of(name, "");
            let name = if typed.is_empty() {
                let after = Self::name_of(name_after, "");
                let wanted = if !after.is_empty() {
                    after
                } else if Coerce::truthy(first.get("model")) {
                    Coerce::text(first.get("model"))
                } else {
                    Self::NEW_NAME.to_string()
                };
                self.free_name(data, &wanted)?
            } else {
                self.unique(data, &typed, None)?
            };
            let mut pool = json!({"id": Self::slug(&name, &Self::ids_of(data)), "name": name, "steps": [], "contextAuto": true});
            if Coerce::truthy(first.get("accountId")) {
                let step = Self::new_step(data, &pool, &Coerce::text(first.get("accountId")), first.get("model"))?;
                Self::push_row(&mut pool, step);
            } else if Coerce::truthy(first.get("output")) {
                let mut row = json!({"id": CloudPools::row_id(&BTreeSet::new()), "enabled": true, "output": first.get("output")});
                names.fill(&mut row);
                Self::push_row(&mut pool, row);
            }
            Self::put(data, &pool)
        })
    }

    /// A pool with what this one has, its rows in their order and every setting of its own, right under it (the owner, 2026-10-29).
    pub fn copy(&self, pool_id: &str) -> Result<Value, AppError> {
        self.cloud().change(|data| {
            let source = Self::pool_of(data, pool_id)?;
            let source_id = Coerce::text(source.get("id"));
            let own_name = Coerce::text(source.get("name"));
            let base = if own_name.is_empty() { source_id.clone() } else { own_name };
            let wanted: String = format!("{base} copy").chars().take(Self::NAME_MAX).collect();
            let name = self.free_name(data, &wanted)?;
            let mut copy = source.clone();
            Coerce::put(&mut copy, "id", json!(Self::slug(&name, &Self::ids_of(data))));
            Coerce::put(&mut copy, "name", json!(name));
            let kept = Self::put(data, &copy)?;
            if let Some(pools) = data.get_mut("pools").and_then(Value::as_array_mut)
                && let Some(at) = pools.iter().position(|row| Coerce::text(row.get("id")) == source_id)
                && let Some(last) = pools.pop()
            {
                pools.insert(at + 1, last);
            }
            Ok(kept)
        })
    }

    /// One more row of the pool: cabled when `target` says to what. `at` ({row, before}) puts it beside the row the
    /// cable was carried to (issue #43); without it, or when the row is gone, at the end as before.
    pub fn add_row(
        &self,
        pool_id: &str,
        target: Option<&Value>,
        name_after: Option<&Value>,
        at: Option<&Value>,
    ) -> Result<Value, AppError> {
        let names = RowNames::of(self.app);
        self.cloud().change(|data| {
            let mut pool = Self::pool_of(data, pool_id)?;
            let cabled_before = Self::cabled(&pool);
            let mut row = json!({"id": CloudPools::row_id(&Self::row_ids(&pool)), "enabled": true});
            Coerce::extend(&mut row, &Self::target_of(data, target)?);
            names.fill(&mut row);
            Self::keep_model(data, &row);
            let has_cable = Coerce::truthy(row.get("accountId")) || Coerce::truthy(row.get("output"));
            Self::insert_row(&mut pool, row, at);
            if has_cable {
                self.named_after(data, &mut pool, name_after, cabled_before)?;
            }
            Self::put(data, &pool)
        })
    }

    /// A row beside the one named in `at` (before it, or after), else at the end — the same insert the reorder uses.
    fn insert_row(pool: &mut Value, row: Value, at: Option<&Value>) {
        let Some(rows) = pool.get_mut("steps").and_then(Value::as_array_mut) else { return };
        if let Some(at) = at {
            let id = Coerce::text(at.get("row"));
            if !id.is_empty()
                && let Some(pos) = rows.iter().position(|r| Coerce::text(r.get("id")) == id)
            {
                let before = Coerce::truthy(at.get("before"));
                rows.insert(if before { pos } else { pos + 1 }, row);
                return;
            }
        }
        rows.push(row);
    }

    /// The row's output cabled to `target`, or its cable taken away.
    pub fn connect_row(
        &self,
        pool_id: &str,
        row_id: &str,
        target: Option<&Value>,
        name_after: Option<&Value>,
        seen: Option<&Value>,
    ) -> Result<Value, AppError> {
        let names = RowNames::of(self.app);
        self.cloud().change(|data| {
            let mut pool = Self::pool_seen(data, pool_id, seen)?;
            if !Self::row_ids(&pool).contains(row_id) {
                return Err(AppError::with_status(format!("pool {pool_id} has no row {row_id}"), 404));
            }
            let cabled_before = Self::cabled(&pool);
            let cabled = Self::target_of(data, target)?;
            Self::keep_model(data, &cabled);
            let rows = pool.get_mut("steps").and_then(Value::as_array_mut).into_iter().flatten();
            for row in rows.filter(|row| Coerce::text(row.get("id")) == row_id) {
                for key in ["accountId", "model", "output", "kind", "outputName", "deletedAt"] {
                    Coerce::take(row, key);
                }
                for (key, said) in Coerce::fields(&cabled) {
                    Coerce::put(row, &key, said);
                }
                names.fill(row);
            }
            if Coerce::truthy(Some(&cabled)) {
                self.named_after(data, &mut pool, name_after, cabled_before)?;
            }
            Self::put(data, &pool)
        })
    }

    /// The pools in the order Routing's column shows them, from the board's drag. `was` is the order the card was carried from: a place
    /// between two cards means nothing in another one.
    pub fn order(&self, ids: Option<&Value>, was: Option<&Value>) -> Result<Vec<String>, AppError> {
        let wanted: Option<Vec<String>> =
            ids.and_then(Value::as_array).map(|ids| ids.iter().map(|id| Coerce::str_of(Some(id))).collect());
        let changed =
            AppError::with_status("the pools changed since the board was drawn — draw it again and move the card again", 409)
                .said("staleCopyNotSaved", std::iter::empty::<(&str, &str)>());
        let Some(wanted) = wanted else { return Err(changed) };
        self.cloud().change(|data| {
            let mut by_id: Map<String, Value> = Map::new();
            for pool in data.get("pools").and_then(Value::as_array).into_iter().flatten().filter(|row| row.is_object()) {
                by_id.insert(Coerce::str_of(pool.get("id")), pool.clone());
            }
            if was.is_some_and(|was| !was.is_null() && *was != json!(by_id.keys().collect::<Vec<_>>())) {
                return Err(StaleCopy::to_make_again("pools"));
            }
            let distinct: BTreeSet<&String> = wanted.iter().collect();
            let known: BTreeSet<&String> = by_id.keys().collect();
            if distinct.len() != wanted.len() || distinct != known {
                return Err(changed);
            }
            let ordered: Vec<Value> = wanted.iter().filter_map(|id| by_id.get(id).cloned()).collect();
            Coerce::put(data, "pools", Value::Array(ordered));
            Ok(wanted)
        })
    }

    /// "Arrange by cables" (the owner, 2026-10-12): each account's models in the order the pools reach them.
    pub fn arrange(&self) -> Result<Vec<String>, AppError> {
        self.cloud().change(|data| {
            let rows = data.get("pools").and_then(Value::as_array).into_iter().flatten().filter(|row| row.is_object());
            let order: Vec<String> = rows.map(|pool| Coerce::str_of(pool.get("id"))).collect();
            let reading = CloudPools::new(data, None);
            let mut named: Map<String, Value> = Map::new();
            for id in &order {
                for row in reading.get(id).and_then(|pool| pool.get("steps")).and_then(Value::as_array).into_iter().flatten() {
                    if row.get("kind").and_then(Value::as_str) == Some("account") {
                        let account = Coerce::text(row.get("accountId"));
                        if let Some(models) = named.entry(account).or_insert_with(|| json!([])).as_array_mut() {
                            models.push(row.get("model").cloned().unwrap_or(Value::Null));
                        }
                    }
                }
            }
            let mut added = AddedModels::new(data);
            for (account, models) in &named {
                let models: Vec<String> =
                    models.as_array().into_iter().flatten().map(|model| Coerce::text(Some(model))).collect();
                added.put_first(account, &models);
            }
            Coerce::put(data, "addedModels", added.stored());
            Ok(order)
        })
    }

    fn edited_rows(data: &mut Value, stored: &Value, raw: &[Value]) -> Result<Vec<Value>, AppError> {
        let known: Vec<&Value> = stored.get("steps").and_then(Value::as_array).into_iter().flatten().collect();
        let (mut seen, mut steps) = (BTreeSet::new(), Vec::new());
        let refused = || AppError::new("pool.steps: each step once, and only the pool's own");
        for item in raw {
            let id = item.get("id").filter(|_| item.is_object()).ok_or_else(refused)?;
            let row = known.iter().find(|row| row.get("id") == Some(id)).ok_or_else(refused)?;
            if !seen.insert(Coerce::str_of(Some(id))) {
                return Err(refused());
            }
            let said_on = item.get("enabled").or_else(|| row.get("enabled"));
            let automatic = item.get("automatic").is_none_or(|flag| Coerce::truthy(Some(flag)));
            let enabled = Coerce::truthy(said_on) && automatic;
            let mut out = (*row).clone();
            Coerce::put(&mut out, "enabled", json!(enabled));
            if row.get("kind").and_then(Value::as_str) == Some("account") {
                let account_id = item.get("accountId").or_else(|| row.get("accountId"));
                let account = Self::account_of(data, &Coerce::text(account_id))?;
                Coerce::put(&mut out, "accountId", account.get("id").cloned().unwrap_or(Value::Null));
                let model = Self::model_of(item.get("model").or_else(|| row.get("model")))?;
                Coerce::put(&mut out, "model", json!(model));
                Self::keep_model(data, &out);
            }
            steps.push(out);
        }
        if let Some(silent) = known.iter().find(|row| !seen.contains(&Coerce::str_of(row.get("id")))) {
            let row = Self::row_words(silent);
            return Err(AppError::new(format!(
                "pool.steps says nothing of the row {row}: a save keeps every row, and /api/pools/remove-step takes one away"
            )));
        }
        Ok(steps)
    }

    /// An edit of a pool as the board sends it whole.
    pub fn save_pool(&self, supplied: &Value, seen: Option<&Value>) -> Result<Value, AppError> {
        if !supplied.is_object() {
            return Err(AppError::new("pool must be an object"));
        }
        self.cloud().change(|data| {
            let stored = Self::pool_seen(data, &Coerce::str_of(Some(supplied.get("id").unwrap_or(&Value::Null))), seen)?;
            let raw = supplied.get("steps").or_else(|| stored.get("steps"));
            let raw = raw.and_then(Value::as_array).ok_or_else(|| AppError::new("pool.steps must be a list"))?;
            let steps = Self::edited_rows(data, &stored, raw)?;
            let window = supplied.get("contextLength").or_else(|| stored.get("contextLength")).cloned().unwrap_or(Value::Null);
            if !window.is_null() && window != json!("") && CloudPools::positive(Some(&window)).is_none() {
                return Err(AppError::new("contextLength must be a positive number or empty")
                    .said("poolWindowBad", [] as [(&str, &str); 0]));
            }
            let stored_id = Coerce::text(stored.get("id"));
            let name = Self::name_of(supplied.get("name").or_else(|| stored.get("name")), &Coerce::text(stored.get("name")));
            let name = self.unique(data, &name, Some(&stored_id))?;
            let mut pool = stored.clone();
            Coerce::put(&mut pool, "name", json!(name));
            Coerce::put(&mut pool, "steps", Value::Array(steps));
            Coerce::put(&mut pool, "contextLength", window);
            let auto = supplied.get("contextAuto").or_else(|| stored.get("contextAuto"));
            Coerce::put(&mut pool, "contextAuto", json!(Coerce::truthy(auto)));
            Self::put(data, &pool)
        })
    }

    /// One more step at the end of the pool.
    pub fn add_step(&self, pool_id: &str, account_id: &str, model: Option<&Value>) -> Result<Value, AppError> {
        self.cloud().change(|data| {
            let mut pool = Self::pool_of(data, pool_id)?;
            let step = Self::new_step(data, &pool, account_id, model)?;
            Self::push_row(&mut pool, step);
            Self::put(data, &pool)
        })
    }

    /// The step leaves the pool; the pool stays, even with none.
    pub fn remove_step(&self, pool_id: &str, step_id: &str, seen: Option<&Value>) -> Result<Value, AppError> {
        self.cloud().change(|data| {
            let mut pool = Self::pool_seen(data, pool_id, seen)?;
            if !Self::row_ids(&pool).contains(step_id) {
                return Err(AppError::with_status(format!("pool {pool_id} has no step {step_id}"), 404));
            }
            Self::keep_rows(&mut pool, |row| Coerce::text(row.get("id")) != step_id);
            Self::put(data, &pool)
        })
    }

    /// Clear client exclusions inside the pool change so a new pool with the same id starts free of them.
    pub fn delete(&self, pool_id: &str) -> Result<Value, AppError> {
        let done = self.cloud().change(|data| {
            let id = Coerce::text(Self::pool_of(data, pool_id)?.get("id"));
            let unclosed = self.let_go(&id)?;
            if let Some(pools) = data.get_mut("pools").and_then(Value::as_array_mut) {
                pools.retain(|row| row.is_object() && Coerce::text(row.get("id")) != id);
            }
            Ok(json!({"deleted": id, "unclosed": unclosed}))
        })?;
        // After the change: a machine's report waits for no program's start.
        Services::of(self.app).start_proxy();
        Ok(done)
    }

    fn let_go(&self, id: &str) -> Result<i64, AppError> {
        let config = self.proxies();
        config.change(|stored| {
            let payload = config.load_from(stored)?;
            let mut routes = payload.get("routes").cloned().unwrap_or_else(|| json!([]));
            let unclosed = Self::unclose(&mut routes, id);
            config.put_routes(stored, &routes, payload.get("routers").cloned())?;
            Ok(unclosed)
        })
    }

    /// The clients closed to the deleted pool lose that refusal; how many.
    fn unclose(routes: &mut Value, pool_id: &str) -> i64 {
        let key = EntryModels::pool_key(pool_id);
        let mut unclosed = 0;
        for route in routes.as_array_mut().into_iter().flatten() {
            if Coerce::text(route.get("kind")) != "consumer" {
                continue;
            }
            let Some(deny) = route.get_mut(ClientDeny::FIELD).and_then(Value::as_array_mut) else {
                continue;
            };
            let before = deny.len();
            deny.retain(|said| said.as_str() != Some(key.as_str()));
            if deny.len() != before {
                unclosed += 1;
            }
        }
        unclosed
    }

    /// The file's reading, for the helpers that take one.
    pub fn data(&self) -> Value {
        CloudData::of(self.app).load()
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
