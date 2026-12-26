//! What a cell leaves in pools. Take the machine snapshot before the settings change and release it before editing pools.
use super::machine_cells::SlotModel;
use super::machine_models::MachineOutputs;
use super::machine_rows::MachineRows;
use super::server_cells::ServerCells;
use crate::app::App;
use crate::cloud::data::CloudData;
use crate::cloud::replacements::PoolChanges;
use crate::common::model_jobs::ModelJobs;
use crate::store::base::Document;
use crate::store::topology::Topology;
use plumbing::log::Log;
use rules::{Coerce, ModelName};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) struct MachineModel {
    pub host: String,
    pub name: String,
    pub cells: Vec<String>,
    pub job: Option<String>,
    pub reported: bool,
}

/// All copies, including a stopped assembly on a machine no longer reporting to the controller.
pub struct CellOutputs<'app> {
    pub(crate) app: &'app App,
    pub(crate) models: BTreeMap<String, MachineModel>,
}

impl<'app> CellOutputs<'app> {
    /// The assemblies and reports of the current document.
    pub fn of(app: &'app App) -> Self {
        app.admin.read(|doc| Self::in_doc(app, doc))
    }

    pub(super) fn in_doc(app: &'app App, doc: &Document) -> Self {
        let mut models = BTreeMap::new();
        let mut known = BTreeSet::new();
        for (host, record) in Topology::hosts_in(doc).into_iter().flatten() {
            let Some(listed) = MachineRows::listed(record) else { continue };
            for (name, cells) in listed {
                known.extend(cells.iter().cloned());
                let output = MachineOutputs::output_id(host, &name);
                models.insert(output, MachineModel { host: host.clone(), name, cells, reported: true, job: None });
            }
        }
        for (id, slot) in Topology::slots_in(doc).into_iter().flatten() {
            let host = Coerce::text(slot.get("hostId"));
            if known.contains(id) || host.is_empty() {
                continue;
            }
            let name = ModelName::of(slot.get("config"), &SlotModel::path(app, slot), id);
            let output = MachineOutputs::output_id(&host, &name);
            let model = models.entry(output).or_insert_with(|| MachineModel {
                host,
                name,
                cells: Vec::new(),
                reported: false,
                job: None,
            });
            model.cells.push(id.clone());
        }
        for model in models.values_mut() {
            model.job = model.cells.iter().find_map(|id| {
                let config = Topology::slots_in(doc)?.get(id)?.get("config")?;
                let runner = ModelJobs::cell_runner_id(Some(config));
                let jobs = ModelJobs::cell_jobs(&app.runners.package_jobs(&runner), None, Some(config));
                jobs.first().map(|word| word.to_string())
            });
        }
        Self { app, models }
    }

    /// A report can arrive after one of its assemblies was deleted or moved to another machine.
    pub(super) fn discard_late_copies(doc: &mut Document, id: &str, report: &mut Value) {
        Self::forget(report, |cell| {
            Topology::of(doc).deleted(cell)
                || Topology::slots_in(doc)
                    .and_then(|slots| slots.get(cell))
                    .and_then(|slot| slot.get("hostId")?.as_str())
                    .is_some_and(|host| host != id)
        });
    }

    /// A report already in flight may still name the assembly. Empty lists originally reported as such stay untouched.
    pub(super) fn forget(host: &mut Value, mut gone: impl FnMut(&str) -> bool) {
        let Some(models) = host.get_mut("entryModels").and_then(Value::as_array_mut) else { return };
        models.retain_mut(|model| {
            let Some(copies) = model.get_mut("copies").and_then(Value::as_array_mut) else { return true };
            let had = !copies.is_empty();
            copies.retain(|copy| ServerCells::node_cell(copy).is_none_or(|id| !gone(&id)));
            !had || !copies.is_empty()
        });
    }

    pub(crate) fn leaving(&self, ids: &[String]) -> impl Iterator<Item = (&String, &MachineModel)> {
        self.models.iter().filter(move |(_, model)| !model.cells.is_empty() && model.cells.iter().all(|id| ids.contains(id)))
    }

    /// A move carries a model only when all its copies went.
    pub(super) fn moved(&self, ids: &[String], to: &str) {
        let mapping = self.leaving(ids).map(|(id, m)| (id.clone(), MachineOutputs::output_id(to, &m.name))).collect();
        let result = CloudData::of(self.app).change(|data| {
            for pool in data.get_mut("pools").and_then(Value::as_array_mut).into_iter().flatten() {
                MachineRows::recable(pool, &mapping);
                for row in pool.get_mut("steps").and_then(Value::as_array_mut).into_iter().flatten() {
                    for (_, model) in self.leaving(ids) {
                        if Coerce::text(row.get("output")) == MachineOutputs::output_id(to, &model.name) {
                            Coerce::put(row, "outputName", json!(model.name));
                            Coerce::take(row, "deletedAt");
                        }
                    }
                }
            }
            Ok(())
        });
        if let Err(error) = result {
            Log::line(&format!("[cell-outputs] moved to {to}: {}", error.message));
        }
    }

    /// The last copy leaves a dated, still addressed row.
    pub fn dropped(&self, id: &str, host: Option<&str>) -> Value {
        self.answered(id, host, &PoolChanges::default())
    }

    pub(super) fn answered(&self, id: &str, host: Option<&str>, answers: &PoolChanges) -> Value {
        let ids = [id.to_string()];
        let gone: BTreeMap<_, _> = self.leaving(&ids).filter(|(_, m)| Some(m.host.as_str()) == host).collect();
        let mut failures = Vec::new();
        let mut changed = Vec::new();
        if !gone.is_empty() {
            let at = self.app.now_whole();
            let result = CloudData::of(self.app).change(|data| {
                for pool in data.get_mut("pools").and_then(Value::as_array_mut).into_iter().flatten() {
                    if gone.iter().any(|(output, m)| answers.apply(pool, output, &m.name, at)) {
                        changed.push(Coerce::text(pool.get("name").or_else(|| pool.get("id"))));
                    }
                }
                Ok(())
            });
            if let Err(error) = result {
                Log::line(&format!("[cell-outputs] {id} deleted: {}", error.message));
                failures.push(error.message);
                changed.clear();
            }
        }
        json!({"routers":false,"pools":changed,"notFollowed":failures})
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{TestApp, TestFolder, put_down};

    #[test]
    fn an_unreadable_pools_file_is_named_among_the_rows_that_did_not_follow() {
        let folder = TestFolder::new("cell-outputs-unread");
        let app = TestApp::over(&folder.path, &[]);
        let path = &app.paths.cloud_providers_file;
        let output = MachineOutputs::output_id("h", "rose-4");
        two_assemblies(&app, json!([{"id":"a","output":output,"enabled":true}]));
        assert!(app.cloud_file.look().unread.is_none());
        std::fs::write(path, "{").unwrap();
        let refusal = app.cloud_file.look().unread.unwrap().refusal();
        let result = CellOutputs::of(&app).dropped("c1", Some("h"));
        assert_eq!(result, json!({"routers": false, "pools": [], "notFollowed": [refusal.message]}));
        assert_eq!(std::fs::read_to_string(path).unwrap(), "{");
    }

    #[test]
    fn a_deleted_cell_dates_only_the_model_it_alone_served() {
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
        assert_eq!(steps[0]["output"], mm("one"));
        assert_eq!(steps[0]["outputName"], "one");
        assert!(steps[0]["deletedAt"].as_i64().is_some_and(|at| at > 0));
        assert_eq!(steps[1], row("r2", "two"));
        let saved = crate::common::cloud_pools::CloudPools::step(&steps[0]).unwrap();
        assert_eq!(saved["outputName"], "one");
        assert_eq!(saved["deletedAt"], steps[0]["deletedAt"]);
    }

    #[test]
    fn a_move_follows_only_last_copies_and_keeps_the_upper_row() {
        let folder = TestFolder::new("rows-move");
        let app = TestApp::over(&folder.path, &[]);
        let mm = |host: &str, name: &str| MachineOutputs::output_id(host, name);
        let steps = json!([{"id":"top","output":mm("a","rose")}, {"id":"middle","output":mm("a","lily")}, {"id":"bottom","output":mm("b","rose")}]);
        put_down(&app.paths.cloud_providers_file, &json!({"pools":[{"id":"p","steps":steps}]}));
        app.admin.change(|doc| {
            let mut t = Topology::of(doc);
            t.hosts().insert(
                "a".into(),
                json!({"id":"a","agentUrl":"http://a:1","entryModels":[
                    {"id":"rose","copies":[{"id":"c1"}]}, {"id":"lily","copies":[{"id":"c2"},{"id":"c3"}]}
                ]}),
            );
            for id in ["c1", "c2"] {
                t.put_slot(id, json!({"hostId":"a"}));
            }
        });
        ServerCells::of(&app).move_host_cells(&json!({"from":"a","to":"b"})).unwrap();
        let rows = CloudData::of(&app).load()["pools"][0]["steps"].clone();
        assert_eq!(rows.as_array().unwrap().len(), 2);
        assert_eq!(rows[0]["id"], "top");
        assert_eq!(rows[0]["output"], mm("b", "rose"));
        assert_eq!(rows[0]["outputName"], "rose");
        assert_eq!(rows[1], steps[1]);
    }

    #[test]
    fn a_new_row_knows_the_saved_model_before_the_first_report() {
        use crate::cloud::pools::PoolDesk;
        let folder = TestFolder::new("rows-before-report");
        let app = TestApp::over(&folder.path, &[]);
        let desk = PoolDesk::of(&app);
        app.admin.change(|doc| {
            Topology::of(doc).put_slot("c1", json!({"hostId":"h","config":{"MODEL_NAME":"rose"}}));
        });
        let target = json!({"output":MachineOutputs::output_id("h","rose")});
        let pool = desk.create(Some(&json!("Garden")), None, None, Some(&target), None).unwrap();
        assert_eq!(pool["steps"][0]["outputName"], "rose");
    }

    #[test]
    fn reconnecting_clears_the_old_name_and_date_and_a_report_does_not_steal_an_edit() {
        use crate::cloud::pools::PoolDesk;
        let folder = TestFolder::new("rows-connect");
        let app = TestApp::over(&folder.path, &[]);
        let desk = PoolDesk::of(&app);
        let target = json!({"output":MachineOutputs::output_id("h","one")});
        let pool = desk.create(Some(&json!("Garden")), None, None, Some(&target), None).unwrap();
        let id = pool["id"].as_str().unwrap();
        let seen = desk.state().unwrap()[0]["revision"].clone();
        let host = json!({"id":"h","agentUrl":"http://a:1","entryModels":[{"id":"one","copies":[{"id":"c1"}]}]});
        app.admin.change(|doc| {
            Topology::of(doc).hosts().insert("h".into(), host.clone());
        });
        let refresh = || MachineRows::of(&app).run(std::slice::from_ref(&host), &BTreeMap::new(), "start").unwrap();
        refresh();
        let row = || desk.state().unwrap()[0]["steps"][0].clone();
        assert_eq!(row()["outputName"], "one");
        CellOutputs::of(&app).dropped("c1", Some("h"));
        assert!(row()["deletedAt"].is_number());
        refresh();
        assert!(row().get("deletedAt").is_none());
        CellOutputs::of(&app).dropped("c1", Some("h"));
        desk.connect_row(id, "r1", None, None, Some(&seen)).unwrap();
        assert!(row().get("deletedAt").is_none() && row().get("outputName").is_none());
        desk.connect_row(id, "r1", Some(&target), None, None).unwrap();
        assert_eq!(row()["outputName"], "one");
        CellOutputs::of(&app).dropped("c1", Some("h"));
        assert!(row()["deletedAt"].is_number());
        let other = json!({"output":MachineOutputs::output_id("b","two")});
        desk.connect_row(id, "r1", Some(&other), None, None).unwrap();
        assert!(row().get("deletedAt").is_none());
        let added = desk.add_row(id, Some(&target), None, None).unwrap();
        assert_eq!(added["steps"][1]["outputName"], "one");
    }

    /// Two assemblies on `h`, one pool with the first of them and an engine's model.
    fn two_assemblies(app: &App, rows: Value) {
        put_down(&app.paths.cloud_providers_file, &json!({"pools":[{"id":"p","name":"One","steps":rows}]}));
        app.admin.change(|doc| {
            let mut t = Topology::of(doc);
            t.hosts().insert("h".into(), json!({"id":"h","agentUrl":"http://127.0.0.1:1","entryModels":[
                {"id":"rose-4","copies":[{"id":"c1"}]}, {"id":"rose-8","copies":[{"id":"c2"}]}]}));
            for (id, name) in [("c1", "rose-4"), ("c2", "rose-8")] {
                t.put_slot(id, json!({"hostId":"h","config":{"RUNNER":"llama-server","MODEL_FILE":format!("{name}.gguf"),"MODEL_NAME":name}}));
            }
        });
    }

    #[test]
    fn a_late_report_does_not_bring_the_deleted_model_back() {
        use crate::fleet::reports::FleetReads;
        let folder = TestFolder::new("pool-late");
        let app = TestApp::over(&folder.path, &[]);
        let old = MachineOutputs::output_id("h", "rose-4");
        two_assemblies(&app, json!([{"id":"a","output":old,"enabled":true}]));
        assert!(ServerCells::of(&app).delete_slot("c1"));
        let dated = || CloudData::of(&app).load()["pools"][0]["steps"][0]["deletedAt"].is_number();
        assert!(dated());
        let models = |ids: &[(&str, &str)]| -> Value {
            ids.iter().map(|(name, id)| json!({"id":name,"caravan":{"state":"running","copies":[{"id":id,"port":25001,"state":"running"}]}})).collect()
        };
        let said = |host: &str, ids: &[(&str, &str)]| json!({"host":{"id":host,"name":host},"agentUrl":"http://127.0.0.1:1","llamaNodes":[],"entryModels":models(ids)});
        FleetReads::of(&app).record(&said("z", &[]), false).unwrap().unwrap();
        assert!(dated(), "another machine's report");
        let taken = FleetReads::of(&app).record(&said("h", &[("rose-4", "c1"), ("rose-8", "c2")]), false).unwrap().unwrap();
        let listed: Vec<&Value> = taken["entryModels"].as_array().unwrap().iter().map(|model| &model["id"]).collect();
        assert!(listed.contains(&&json!("rose-8")), "the condition: the report is taken: {taken}");
        assert!(dated(), "a report already on its way: {listed:?}");
    }

    #[test]
    fn a_moved_assembly_deleted_on_its_new_machine_dates_its_row() {
        let folder = TestFolder::new("pool-moved");
        let app = TestApp::over(&folder.path, &[]);
        let at = |host: &str| MachineOutputs::output_id(host, "rose-4");
        two_assemblies(&app, json!([{"id":"a","output":at("h"),"enabled":true,"deletedAt":5}]));
        ServerCells::of(&app).move_host_cells(&json!({"from":"h","to":"b"})).unwrap();
        let row = || CloudData::of(&app).load()["pools"][0]["steps"][0].clone();
        assert_eq!(row()["output"], at("b"), "the condition: the row went along");
        assert!(row().get("deletedAt").is_none());
        assert!(ServerCells::of(&app).delete_slot("c1"));
        assert!(row()["deletedAt"].is_number(), "{}", row());
    }

    #[test]
    fn a_model_back_on_its_machine_is_not_replaced() {
        use crate::cloud::replacements::Replacements;
        let folder = TestFolder::new("pool-returned");
        let app = TestApp::over(&folder.path, &[]);
        let (old, next) = (MachineOutputs::output_id("h", "rose-4"), MachineOutputs::output_id("h", "rose-8"));
        two_assemblies(&app, json!([{"id":"a","output":old,"outputName":"rose-4","deletedAt":5,"enabled":true}]));
        let body = json!({"poolId":"p","rowId":"a","output":old,"target":{"output":next},"allPools":true});
        assert_eq!(Replacements::replace(&app, &body).unwrap_err().status, 409, "rose-4 serves again: nothing to replace");
    }

    #[test]
    fn a_question_counts_disabled_rows_and_refuses_a_lost_replacement_before_deletion() {
        use crate::fleet::cell_ops::CellOps;
        let folder = TestFolder::new("rows-question");
        let app = TestApp::over(&folder.path, &[]);
        let mm = |name: &str| MachineOutputs::output_id("h", name);
        let old = mm("rose-4");
        let next = mm("rose-8");
        let row = |id: &str, who: &str, on: bool| json!({"id":id,"output":who,"enabled":on});
        let path = &app.paths.cloud_providers_file;
        put_down(
            path,
            &json!({"pools":[
                {"id":"p","name":"One","steps":[row("first",&old,true),row("other",&next,true)]},
                {"id":"q","name":"Two","steps":[row("last",&old,false),row("off",&next,false),{"id":"empty"}]}
            ]}),
        );
        app.admin.change(|doc| {
            let mut t = Topology::of(doc);
            t.hosts().insert(
                "h".into(),
                json!({"id":"h","agentUrl":"http://127.0.0.1:1","entryModels":[
                {"id":"rose-4","copies":[{"id":"c1"}]}, {"id":"rose-8","copies":[{"id":"c2"}]}]}),
            );
            for id in ["c1", "c2"] {
                t.put_slot(id, json!({"hostId":"h"}));
            }
        });
        let before = std::fs::read(path).unwrap();
        let ask = || crate::cloud::replacements::Replacements::of(&app).question(&["c1".into()]);
        let preview = ask();
        let model = &preview["models"][0];
        assert_eq!(model["pools"], json!(["One", "Two"]));
        assert_eq!(model["enabledPools"], json!(["One"]));
        assert_eq!(model["empty"], json!(["Two"]));
        assert_eq!(model["choices"][0]["target"]["output"], next);
        assert_eq!(model["choices"][0]["already"], 2, "including a disabled copy, once per pool");
        assert_eq!(model["rows"], 2);
        let both = |a: &str, b: &str| crate::cloud::replacements::Replacements::of(&app).question(&[a.into(), b.into()]);
        for (a, b, first) in [("c1", "c2", &old), ("c2", "c1", &next)] {
            let two = both(a, b);
            assert_eq!(two["models"][0]["output"], *first, "the order of files, not output ids");
            assert!(two.get("names").is_none(), "the file list already names the assemblies");
        }
        assert_eq!(std::fs::read(path).unwrap(), before);
        let body = json!({"cellId":"c1","poolChoices":[{"output":old,"action":"replace","target":{"output":next}}]});
        assert!(ServerCells::of(&app).delete_slot("c2"));
        assert_eq!(CellOps::of(&app).slot_delete(&body).unwrap_err().status, 409);
        assert!(app.admin.change(|doc| Topology::of(doc).has_slot("c1")));
        std::fs::write(path, "{").unwrap();
        let unread = ask();
        assert_eq!(unread["unknown"], true);
        assert_eq!(unread["models"], json!([]), "no choice based on a stale file");
        assert!(CellOps::of(&app).slot_delete(&body).is_err());
        assert!(ServerCells::of(&app).delete_slot("c1"));
        assert_eq!(std::fs::read(path).unwrap(), b"{");
    }
}
