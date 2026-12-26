//! The pools' rows of a machine's cells, named by the machine's model rather than by a cell. A cell has a port only while it
//! runs (Papyrus `caravan-scout-port-lease`); what it serves stays, and a pool's row should follow. A row of before that named a
//! cell's port (`srv:<port>`) names the cell `c<port>` (`rules::CellId`), and goes to that cell's model.

use super::machine_models::MachineOutputs;
use super::server_cells::ServerCells;
use crate::app::App;
use crate::cloud::data::CloudData;
use files::Unread;
use os::LocalTime;
use plumbing::log::Log;
use rules::{AppError, CellId, Coerce, PyRepr};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The cells of each model a machine lists, by name: their ids.
pub type Listed = BTreeMap<String, Vec<String>>;

/// Model names learned outside the cloud file's writer. A missing report says nothing about a saved name.
pub struct RowNames(BTreeMap<String, String>);

impl RowNames {
    /// A new row can arrive between saving an assembly and its first report. Include the names already in the saved settings.
    pub fn of(app: &App) -> Self {
        let outputs = super::cell_outputs::CellOutputs::of(app);
        Self(outputs.models.into_iter().map(|(id, model)| (id, model.name)).collect())
    }

    fn reported(hosts: &[Value]) -> Self {
        let mut names = BTreeMap::new();
        for host in hosts {
            let id = Coerce::text(host.get("id"));
            if let Some(models) = MachineRows::listed(host) {
                for name in models.into_keys() {
                    names.insert(MachineOutputs::output_id(&id, &name), name);
                }
            }
        }
        Self(names)
    }

    /// A model seen again on its own machine is no longer deleted.
    pub fn fill(&self, row: &mut Value) -> bool {
        let Some(name) = self.0.get(&Coerce::text(row.get("output"))) else { return false };
        let returned = Coerce::take(row, "deletedAt").is_some();
        if row.get("outputName").and_then(Value::as_str) == Some(name) {
            return returned;
        }
        Coerce::put(row, "outputName", json!(name));
        true
    }
}

/// The rows of the pools that name a machine's cells, re-cabled to its models.
pub struct MachineRows<'app> {
    app: &'app App,
}

impl<'app> MachineRows<'app> {
    const BACKUP: &'static str = "bak-machine-rows";
    const BACKUPS_KEPT: usize = 10;

    /// The rows of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The models a host record lists; `None` for one that lists none, or has no entry to call them through.
    pub fn listed(host: &Value) -> Option<Listed> {
        if !host.is_object() || MachineOutputs::entry_address(host).is_none() {
            return None;
        }
        let models = host.get("entryModels")?.as_array()?;
        let mut out = Listed::new();
        for model in models.iter().filter(|model| model.is_object()) {
            let name = Coerce::text(model.get("id"));
            if name.is_empty() {
                continue;
            }
            let copies = model.get("copies").and_then(Value::as_array).into_iter().flatten();
            out.insert(name, copies.filter_map(ServerCells::node_cell).collect());
        }
        Some(out)
    }

    /// Each cell with the machines' models that hold it.
    fn owners(hosts: &[Value]) -> BTreeMap<String, BTreeSet<(String, String)>> {
        let mut found: BTreeMap<String, BTreeSet<(String, String)>> = BTreeMap::new();
        for host in hosts {
            let host_id = Coerce::text(host.get("id"));
            if host_id.is_empty() {
                continue;
            }
            // absent-ok: a report that lists no models changes no row.
            for (name, cells) in Self::listed(host).unwrap_or_default() {
                for cell in cells {
                    found.entry(cell).or_default().insert((host_id.clone(), name.clone()));
                }
            }
        }
        found
    }

    /// `{old name: new name}`: a model gone from the list whose cells all serve one other now.
    fn renames(before: Option<&Listed>, after: Option<&Listed>) -> BTreeMap<String, String> {
        let (Some(before), Some(after)) = (before, after) else {
            return BTreeMap::new();
        };
        let at: BTreeMap<&String, &String> =
            after.iter().flat_map(|(name, cells)| cells.iter().map(move |cell| (cell, name))).collect();
        let mut out = BTreeMap::new();
        for (name, cells) in before {
            if after.contains_key(name) || cells.is_empty() {
                continue;
            }
            let became: BTreeSet<Option<&&String>> = cells.iter().map(|cell| at.get(cell)).collect();
            if let [Some(new)] = became.into_iter().collect::<Vec<_>>().as_slice() {
                out.insert(name.clone(), (**new).clone());
            }
        }
        out
    }

    /// The rows of `pool` whose output `mapping` names, cabled to its new name. Two rows that come to name one output are one, on when either was.
    pub(super) fn recable(pool: &mut Value, mapping: &BTreeMap<String, String>) -> Vec<(String, String)> {
        let Some(steps) = pool.get("steps").and_then(Value::as_array).cloned() else {
            return Vec::new();
        };
        let targets: BTreeSet<&String> = steps.iter().filter_map(|step| mapping.get(&Coerce::text(step.get("output")))).collect();
        if targets.is_empty() {
            return Vec::new();
        }
        let mut kept: Vec<Value> = Vec::new();
        let mut first: BTreeMap<String, usize> = BTreeMap::new();
        let mut moved: Vec<(String, String)> = Vec::new();
        for mut step in steps.iter().cloned() {
            if !step.is_object() {
                kept.push(step);
                continue;
            }
            let old = Coerce::text(step.get("output"));
            if let Some(new) = mapping.get(&old) {
                Coerce::put(&mut step, "output", json!(new));
                moved.push((old, new.clone()));
            }
            let out = Coerce::text(step.get("output"));
            let on = |row: &Value| row.get("enabled").is_none_or(|flag| Coerce::truthy(Some(flag)));
            if targets.contains(&out)
                && let Some(row) = first.get(&out).and_then(|at| kept.get_mut(*at))
            {
                let enabled = on(row) || on(&step);
                Coerce::put(row, "enabled", json!(enabled));
                continue;
            }
            if targets.contains(&out) {
                first.insert(out, kept.len());
            }
            kept.push(step);
        }
        Coerce::put(pool, "steps", Value::Array(kept));
        moved
    }

    /// The cell a row of before names by its port (`srv:<port>`); none for any other output.
    fn is_cell_output(output: &str) -> Option<String> {
        let digits = output.strip_prefix("srv:")?;
        (!digits.is_empty() && digits.len() <= 5 && digits.chars().all(|digit| digit.is_ascii_digit()))
            .then(|| CellId::read(&json!(digits)))
            .flatten()
    }

    /// `{srv:<port>: its model's output}` and the words for each.
    fn cells_named(
        data: &Value,
        owners: &BTreeMap<String, BTreeSet<(String, String)>>,
    ) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
        let mut named: BTreeSet<String> = BTreeSet::new();
        for pool in data.get("pools").and_then(Value::as_array).into_iter().flatten().filter(|pool| pool.is_object()) {
            for step in pool.get("steps").and_then(Value::as_array).into_iter().flatten().filter(|step| step.is_object()) {
                named.insert(Coerce::text(step.get("output")));
            }
        }
        let (mut mapping, mut labels) = (BTreeMap::new(), BTreeMap::new());
        for output in named {
            let Some(found) = Self::is_cell_output(&output).and_then(|cell| owners.get(&cell)) else {
                continue;
            };
            if found.len() > 1 {
                Log::line(&format!(
                    "[machine-rows] {output}: {} machines list this cell — its rows stay as they are",
                    found.len()
                ));
                continue;
            }
            if let Some((host_id, name)) = found.iter().next() {
                let id = MachineOutputs::output_id(host_id, name);
                labels.insert(id.clone(), format!("{name} on {host_id}"));
                mapping.insert(output, id);
            }
        }
        (mapping, labels)
    }

    /// Each row `mapping` names, under its new name; what changed.
    fn apply(data: &mut Value, mapping: &BTreeMap<String, String>) -> Vec<(String, String, String)> {
        let mut changes = Vec::new();
        for pool in data.get_mut("pools").and_then(Value::as_array_mut).into_iter().flatten() {
            let shown = Self::shown(pool);
            for (old, new) in Self::recable(pool, mapping) {
                changes.push((shown.clone(), old, new));
            }
        }
        changes
    }

    /// One change of the file: what `follow` names, then every cell a machine lists a model of. The copy beside it is made only when a row
    /// moved: a report that brings nothing new writes nothing.
    pub fn run(
        &self,
        hosts: &[Value],
        follow: &BTreeMap<String, String>,
        why: &str,
    ) -> Result<Vec<(String, String, String)>, AppError> {
        let owners = Self::owners(hosts);
        let names = RowNames::reported(hosts);
        let (changes, labels) = CloudData::of(self.app).change(|data| {
            let mut changes = Self::apply(data, follow);
            let (mapping, labels) = Self::cells_named(data, &owners);
            changes.extend(Self::apply(data, &mapping));
            let mut changed = !changes.is_empty();
            for pool in data.get_mut("pools").and_then(Value::as_array_mut).into_iter().flatten() {
                for row in pool.get_mut("steps").and_then(Value::as_array_mut).into_iter().flatten() {
                    changed |= names.fill(row);
                }
            }
            if changed {
                self.backup();
            }
            Ok((changes, labels))
        })?;
        for (pool, old, new) in &changes {
            let label = labels.get(new).map_or_else(String::new, |label| format!(" ({label})"));
            Log::line(&format!("[machine-rows] {why}: pool {}: {old} → {new}{label}", PyRepr::of(pool)));
        }
        Ok(changes)
    }

    /// The pools in force with a row that names one of the models renamed by `follow`.
    fn pools_naming(&self, follow: &BTreeMap<String, String>) -> Vec<String> {
        let data = CloudData::of(self.app).load();
        let pools = data.get("pools").and_then(Value::as_array).into_iter().flatten();
        let names = |pool: &&Value| {
            let steps = pool.get("steps").and_then(Value::as_array).into_iter().flatten();
            steps.into_iter().any(|step| follow.contains_key(&Coerce::text(step.get("output"))))
        };
        pools.filter(names).map(Self::shown).collect()
    }

    /// A pool as the log names it.
    fn shown(pool: &Value) -> String {
        let name = Coerce::text(pool.get("name"));
        if name.is_empty() { Coerce::text(pool.get("id")) } else { name }
    }

    /// The line of a model renamed (`renamed`, in words) while the pools' file `unread` does not read: nothing is written over it, and its rows are the
    /// operator's to name anew. Not kept for later: the machine lists the new name from now on, and its next report says nothing of the former one.
    fn left_behind(&self, renamed: &str, follow: &BTreeMap<String, String>, unread: &Unread) -> String {
        let pools = self.pools_naming(follow);
        let rows = if self.app.cloud_file.look().unknown().is_some() {
            "which pools name it is not known".to_string()
        } else if pools.is_empty() {
            "no pool names it".to_string()
        } else {
            format!("the former name stays in the pools {}", pools.join(", "))
        };
        format!("[machine-rows] {renamed} — {} does not read ({}): {rows}", unread.file, unread.why)
    }

    /// A machine reported (`report` replaced `previous`): a model renamed takes its rows with it.
    pub fn heard(&self, previous: &Value, report: &Value, hosts: &[Value]) -> Result<Vec<(String, String, String)>, AppError> {
        let host_id = Coerce::text(report.get("id"));
        let renamed = if host_id.is_empty() {
            BTreeMap::new()
        } else {
            Self::renames(Self::listed(previous).as_ref(), Self::listed(report).as_ref())
        };
        let unread = self.app.cloud_file.look().unread;
        let mut follow = BTreeMap::new();
        for (old, new) in &renamed {
            let (was, is) = (MachineOutputs::output_id(&host_id, old), MachineOutputs::output_id(&host_id, new));
            let words = format!("{host_id}: model {} is now {}", PyRepr::of(old), PyRepr::of(new));
            match &unread {
                Some(unread) => Log::line(&self.left_behind(&words, &BTreeMap::from([(was, is)]), unread)),
                None => {
                    Log::line(&format!("[machine-rows] {words} — its rows follow"));
                    follow.insert(was, is);
                }
            }
        }
        // A machine reports every minute: that the file does not read was said when it stopped (`FollowedFile`), and nothing is written over it.
        if unread.is_some() { Ok(Vec::new()) } else { self.run(hosts, &follow, &format!("{host_id} reported")) }
    }

    /// A copy of the file as it is before the rewrite, the newest few kept.
    fn backup(&self) {
        let path = &self.app.paths.cloud_providers_file;
        if !path.exists() {
            return;
        }
        let now = self.app.now();
        let stamp = LocalTime::of(now as i64).map_or_else(String::new, |at| at.compact());
        let micros = (now.fract() * 1e6) as u64;
        let name = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let copied = std::fs::copy(path, path.with_file_name(format!("{name}.{}-{stamp}-{micros:06}", Self::BACKUP)));
        if let Err(error) = copied {
            Log::line(&format!("[machine-rows] no copy of {name} before the rewrite: {error}"));
            return;
        }
        let prefix = format!("{name}.{}-", Self::BACKUP);
        let Some(parent) = path.parent() else {
            return;
        };
        let Ok(names) = std::fs::read_dir(parent) else {
            return;
        };
        let mut copies: Vec<std::path::PathBuf> = names
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
            .map(|entry| entry.path())
            .collect();
        copies.sort();
        for old in copies.iter().take(copies.len().saturating_sub(Self::BACKUPS_KEPT)) {
            drop(std::fs::remove_file(old));
        }
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{TestApp, TestFolder, put_down};

    fn host() -> Value {
        json!({"id": "h", "agentUrl": "http://a:1", "entryModels": [
            {"id": "m", "copies": [{"id": "c5a", "port": 22005}, {"port": 22006}]},
            {"id": "n", "copies": [{"id": "c7b", "port": null}]},
        ]})
    }

    #[test]
    fn a_report_lists_its_models_and_their_cells() {
        let listed = MachineRows::listed(&host()).unwrap();
        assert_eq!(listed["m"], ["c5a", "c22006"], "a copy by its id, or by the port a scout of before names");
        assert_eq!(listed["n"], ["c7b"], "a stopped copy holds no port and is still its cell");
        assert!(MachineRows::listed(&json!({"id": "h"})).is_none());
    }

    #[test]
    fn a_model_is_renamed_when_all_its_cells_serve_one_other() {
        let cells = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<String>>();
        let before: Listed = [
            ("old".to_string(), cells(&["c5", "c6"])),
            ("gone".to_string(), cells(&["c9"])),
            ("same".to_string(), cells(&["c1"])),
        ]
        .into();
        let after: Listed = [("new".to_string(), cells(&["c5", "c6"])), ("same".to_string(), cells(&["c1"]))].into();
        let renamed = MachineRows::renames(Some(&before), Some(&after));
        assert_eq!(renamed, [("old".to_string(), "new".to_string())].into());
        assert!(MachineRows::renames(None, Some(&after)).is_empty());
    }

    #[test]
    fn two_rows_that_come_to_name_one_output_are_one() {
        let mut pool = json!({"steps": [
            {"id": "a", "output": "srv:5", "enabled": false},
            {"id": "b", "output": "mm:x", "enabled": true},
            {"id": "c", "output": "srv:6"},
        ]});
        let mapping: BTreeMap<String, String> = [("srv:5".to_string(), "mm:x".to_string())].into();
        let moved = MachineRows::recable(&mut pool, &mapping);
        assert_eq!(moved, [("srv:5".to_string(), "mm:x".to_string())]);
        assert_eq!(pool["steps"], json!([{"id": "a", "output": "mm:x", "enabled": true}, {"id": "c", "output": "srv:6"}]));
    }

    #[test]
    fn merging_preserves_a_first_row_that_was_enabled() {
        let mut pool = json!({"steps": [{"id":"a","output":"mm:x","enabled":true},{"id":"b","output":"srv:5","enabled":false}]});
        MachineRows::recable(&mut pool, &[("srv:5".into(), "mm:x".into())].into());
        assert_eq!(pool["steps"], json!([{"id":"a","output":"mm:x","enabled":true}]));
    }

    #[test]
    fn a_cell_listed_by_two_machines_has_no_single_owner() {
        let host = serving(&[("one", "c22001", 22001)]);
        let mut other = host.clone();
        other["id"] = json!("second");
        let rows = json!({"pools":[{"steps":[{"output":"srv:22001"}]}]});
        let owners = MachineRows::owners(&[host, other]);
        assert_eq!(owners["c22001"].len(), 2);
        assert!(MachineRows::cells_named(&rows, &owners).0.is_empty());
    }

    #[test]
    fn every_pool_follows_a_rename_and_a_port_in_the_same_report() {
        let folder = TestFolder::new("machine-rows-both");
        let app = TestApp::over(&folder.path, &[]);
        let mm = |name: &str| MachineOutputs::output_id("h", name);
        let steps = json!([{"id":"r1","output":mm("one")},{"id":"r2","output":"srv:22002"}]);
        put_down(&app.paths.cloud_providers_file, &json!({"pools":[{"id":"a","steps":steps},{"id":"b","steps":steps}]}));
        let before = serving(&[("one", "c22001", 22001)]);
        let after = serving(&[("uno", "c22001", 22001), ("two", "c22002", 22002)]);
        MachineRows::of(&app).heard(&before, &after, std::slice::from_ref(&after)).unwrap();
        let data = CloudData::of(&app).load();
        for pool in [0, 1] {
            assert_eq!(data["pools"][pool]["steps"][0]["output"], mm("uno"));
            assert_eq!(data["pools"][pool]["steps"][1]["output"], mm("two"));
        }
    }

    /// The machine `h` with these models, each of one cell at a port: name, cell, port.
    fn serving(models: &[(&str, &str, i64)]) -> Value {
        let listed: Vec<Value> =
            models.iter().map(|(name, cell, port)| json!({"id": name, "copies": [{"id": cell, "port": port}]})).collect();
        json!({"id": "h", "agentUrl": "http://a:1", "entryModels": listed})
    }

    /// The outputs of the rows of the only pool, as the file holds them.
    fn cabled(app: &App) -> Vec<Value> {
        let steps = CloudData::of(app).load()["pools"][0]["steps"].clone();
        steps.as_array().unwrap().iter().map(|step| step["output"].clone()).collect()
    }

    /// The copies kept beside the pools' file.
    fn copies(app: &App) -> usize {
        let folder = app.paths.cloud_providers_file.parent().unwrap();
        let names = std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned());
        names.filter(|name| name.contains(MachineRows::BACKUP)).count()
    }

    #[test]
    fn a_row_follows_its_cell_to_another_port_and_to_another_name() {
        let folder = TestFolder::new("machine-rows-follow");
        let app = TestApp::over(&folder.path, &[]);
        let mm = |name: &str| json!(MachineOutputs::output_id("h", name));
        let steps =
            json!([{"id": "r1", "output": mm("one"), "enabled": true}, {"id": "r2", "output": "srv:22001", "enabled": true}]);
        put_down(&app.paths.cloud_providers_file, &json!({"accounts": [], "pools": [{"id": "p", "steps": steps}]}));
        let heard = |was: &[(&str, &str, i64)], now: &[(&str, &str, i64)]| {
            let report = serving(now);
            MachineRows::of(&app).heard(&serving(was), &report, std::slice::from_ref(&report)).unwrap()
        };
        let (at_first, moved) =
            ([("one", "c5a", 22005), ("two", "c22001", 22001)], [("one", "c5a", 22009), ("two", "c22001", 22010)]);
        // Both cells hold other ports now: a row names the model, and one of before that named a port finds the cell it was.
        heard(&at_first, &moved);
        assert_eq!(cabled(&app), [mm("one"), mm("two")]);
        assert_eq!(copies(&app), 1);
        assert_eq!(heard(&moved, &at_first), [], "a port alone moves no row");
        assert_eq!((cabled(&app), copies(&app)), (vec![mm("one"), mm("two")], 1));
        heard(&at_first, &[("uno", "c5a", 22005), ("two", "c22001", 22001)]);
        assert_eq!(CloudData::of(&app).load()["pools"][0]["steps"][0]["outputName"], "uno");
        assert_eq!(cabled(&app), [mm("uno"), mm("two")], "a model under another name takes its row along");
    }

    #[test]
    fn a_model_renamed_while_the_pools_file_does_not_read_leaves_the_file_and_says_whose_rows_stay() {
        let folder = TestFolder::new("machine-rows-unread");
        let app = TestApp::over(&folder.path, &[]);
        let path = &app.paths.cloud_providers_file;
        let steps = json!([{"id": "r1", "output": MachineOutputs::output_id("h", "one"), "enabled": true}]);
        let pools = json!([{"id": "p", "name": "Fast", "steps": steps}, {"id": "q", "name": "Slow", "steps": []}]);
        put_down(path, &json!({"accounts": [], "pools": pools}));
        assert!(app.cloud_file.look().unread.is_none());
        std::fs::write(path, "{\"pools\": [").unwrap();
        let renamed = |app: &App, old: &str| {
            let (was, is) = (MachineOutputs::output_id("h", old), MachineOutputs::output_id("h", "uno"));
            let unread = app.cloud_file.look().unread.unwrap();
            MachineRows::of(app).left_behind("h: renamed", &BTreeMap::from([(was, is)]), &unread)
        };
        let of_one = renamed(&app, "one");
        assert!(of_one.starts_with("[machine-rows] h: renamed — cloud-providers.json does not read (EOF"), "{of_one}");
        assert!(of_one.ends_with("): the former name stays in the pools Fast"), "{of_one}");
        assert!(renamed(&app, "two").ends_with("): no pool names it"));
        let heard = |app: &App| {
            let (was, now) = (serving(&[("one", "c5a", 22005)]), serving(&[("uno", "c5a", 22005)]));
            MachineRows::of(app).heard(&was, &now, std::slice::from_ref(&now)).unwrap()
        };
        assert_eq!(heard(&app), [], "the report is taken");
        let again = TestApp::over(&folder.path, &[]);
        assert!(renamed(&again, "one").ends_with("): which pools name it is not known"), "a start read nothing of it");
        assert_eq!(heard(&again), []);
        assert_eq!(
            (std::fs::read_to_string(path).unwrap().as_str(), copies(&app)),
            ("{\"pools\": [", 0),
            "and the file is left alone"
        );
    }

    #[test]
    fn the_schedules_of_a_file_of_before_move_nothing_and_keep_no_copy() {
        let folder = TestFolder::new("machine-rows-file-of-before");
        let app = TestApp::over(&folder.path, &[]);
        let hours = json!({"enabled": true, "windows": []});
        // No row names the machine: only the hours of its models do, by the model and by a port.
        let mut schedules = serde_json::Map::new();
        for output in [MachineOutputs::output_id("h", "one"), "srv:22001".to_string()] {
            schedules.insert(format!("out:{output}"), hours.clone());
        }
        let file = json!({"accounts": [], "pools": [{"id": "p", "steps": [{"id": "r1"}]}], "schedules": schedules});
        put_down(&app.paths.cloud_providers_file, &file);
        let (was, now) = (
            serving(&[("one", "c5a", 22005), ("two", "c22001", 22001)]),
            serving(&[("uno", "c5a", 22005), ("two", "c22001", 22001)]),
        );
        assert_eq!(MachineRows::of(&app).heard(&was, &now, std::slice::from_ref(&now)).unwrap(), []);
        let stands = std::fs::read_to_string(&app.paths.cloud_providers_file).unwrap();
        assert_eq!(stands, file.to_string(), "the file stays to the byte");
        assert_eq!(copies(&app), 0);
    }
}
