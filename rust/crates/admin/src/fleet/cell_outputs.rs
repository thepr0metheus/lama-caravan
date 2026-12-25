//! A machine's cell, followed where the caravan names it: since 2026-11-07 (Papyrus `caravan-scout-port-lease`) a pool's row names a
//! machine's model (`mm:`), never a cell's port, so what follows a cell is its leaving — the cable of the model whose only copy it was.

use super::machine_rows::MachineRows;
use crate::app::App;
use crate::cloud::data::CloudData;
use crate::store::topology::Topology;
use plumbing::log::Log;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// The cables a cell takes with it when it leaves.
pub struct CellOutputs<'app> {
    app: &'app App,
}

/// What a row's output is called from now on: another output, the same one, or none, which takes the cable away.
type Rename<'name> = &'name dyn Fn(&str) -> Option<String>;

impl<'app> CellOutputs<'app> {
    /// The names of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Every pool's row cabled to a cell, named anew; the names of the pools that changed.
    fn rows(data: &mut Value, rename: Rename<'_>) -> Vec<String> {
        let mut changed = Vec::new();
        for pool in data.get_mut("pools").and_then(Value::as_array_mut).into_iter().flatten() {
            let shown = {
                let name = Coerce::text(pool.get("name"));
                if name.is_empty() { Coerce::text(pool.get("id")) } else { name }
            };
            let mut touched = false;
            for step in pool.get_mut("steps").and_then(Value::as_array_mut).into_iter().flatten() {
                if !step.is_object() || !Coerce::truthy(step.get("output")) {
                    continue;
                }
                let old = Coerce::str_of(step.get("output"));
                let named = rename(&old);
                if named.as_deref() == Some(old.as_str()) {
                    continue;
                }
                match named {
                    Some(new) => Coerce::put(step, "output", json!(new)),
                    None => {
                        for key in ["accountId", "model", "output", "kind"] {
                            Coerce::take(step, key);
                        }
                    }
                }
                touched = true;
            }
            if touched {
                changed.push(shown);
            }
        }
        changed
    }

    /// Each file followed on its own, one after the other and never one inside the other: a failure of one is said, and the other still
    /// follows.
    fn follow(&self, what: &str, routers: &dyn Fn() -> Result<bool, AppError>, rename: Rename<'_>) -> Value {
        let mut failures = Vec::new();
        let routers_moved = routers().unwrap_or_else(|error| {
            failures.push(format!("routers: {}", error.message));
            false
        });
        let pools = CloudData::of(self.app).change(|data| Ok(Self::rows(data, rename))).unwrap_or_else(|error| {
            failures.push(format!("pools: {}", error.message));
            Vec::new()
        });
        for failure in &failures {
            Log::line(&format!("[cell-outputs] {what}: did not follow — {failure}"));
        }
        json!({"routers": routers_moved, "pools": pools, "notFollowed": failures})
    }

    /// Cell `id` of machine `host_id` was deleted: with its model's only copy the model's cable goes from the pools.
    pub fn dropped(&self, id: &str, host_id: Option<&str>) -> Value {
        let mut gone = Vec::new();
        if let Some(host_id) = host_id.filter(|host_id| !host_id.is_empty()) {
            let host = self.app.admin.change(|doc| Topology::of(doc).hosts().get(host_id).cloned());
            if let Some(model) = MachineRows::sole_model(host.as_ref(), id) {
                gone.push(model);
            }
        }
        if gone.is_empty() {
            return json!({"routers": false, "pools": [], "notFollowed": []});
        }
        let rename = |output: &str| if gone.iter().any(|name| name == output) { None } else { Some(output.to_string()) };
        self.follow(&format!("{} deleted", gone.join(", ")), &|| Ok(false), &rename)
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::fleet::machine_models::MachineOutputs;
    use crate::tests::{TestApp, TestFolder, put_down};

    #[test]
    fn a_row_follows_its_cell_or_loses_its_cable() {
        let mut data = json!({"pools": [
            {"id": "p", "steps": [{"id": "a", "output": "mm:a", "enabled": true}, {"id": "b", "output": "mm:b"}, {"id": "c", "accountId": "x"}]},
            {"id": "q", "name": "Q", "steps": [{"id": "d", "output": "mm:c"}]},
        ]});
        let rename = |output: &str| match output {
            "mm:a" => Some("mm:z".to_string()),
            "mm:b" => None,
            other => Some(other.to_string()),
        };
        let changed = CellOutputs::rows(&mut data, &rename);
        assert_eq!(changed, ["p"]);
        assert_eq!(data["pools"][0]["steps"][0]["output"], "mm:z");
        assert_eq!(data["pools"][0]["steps"][1], json!({"id": "b"}));
        assert_eq!(data["pools"][1]["steps"][0]["output"], "mm:c");
    }

    #[test]
    fn a_deleted_cell_takes_the_cable_of_the_model_it_alone_served() {
        let folder = TestFolder::new("cell-outputs-dropped");
        let app = TestApp::over(&folder.path, &[]);
        let copy = |id: &str| json!({"id": id, "port": null});
        let models = json!([{"id": "one", "copies": [copy("c1")]}, {"id": "two", "copies": [copy("c2"), copy("c3")]}]);
        app.admin.change(|doc| {
            Topology::of(doc)
                .hosts()
                .insert("h".to_string(), json!({"id": "h", "agentUrl": "http://a:1", "entryModels": models}));
        });
        let mm = |name: &str| MachineOutputs::output_id("h", name);
        let row = |id: &str, name: &str| json!({"id": id, "output": mm(name), "enabled": true});
        // The hours the model was open in, as a release before #766 kept them: they go with nothing and stop nothing.
        let mut file =
            json!({"accounts": [], "pools": [{"id": "p", "name": "P", "steps": [row("r1", "one"), row("r2", "two")]}]});
        file["schedules"][format!("out:{}", mm("one"))] = json!({"enabled": true, "windows": []});
        put_down(&app.paths.cloud_providers_file, &file);
        let dropped = |id: &str| CellOutputs::of(&app).dropped(id, Some("h"));
        assert_eq!(
            dropped("c2"),
            json!({"routers": false, "pools": [], "notFollowed": []}),
            "another copy still serves the model"
        );
        assert_eq!(dropped("c1"), json!({"routers": false, "pools": ["P"], "notFollowed": []}));
        let steps = CloudData::of(&app).load()["pools"][0]["steps"].clone();
        assert_eq!(steps, json!([{"id": "r1", "enabled": true}, row("r2", "two")]));
    }
}
