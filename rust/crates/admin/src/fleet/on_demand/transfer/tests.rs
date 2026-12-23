//! Transfer admission (#734). Each case reads the same immutable document for the list and the confirmation.
use super::super::transfer::TransferRequest;
use super::*;
use std::collections::BTreeMap;

const FROM: &str = "g11111111";
const TO: &str = "g22222222";

struct Example {
    _folder: TestFolder,
    app: Arc<App>,
    confirmation: Arc<App>,
    doc: Document,
    swaps: BTreeMap<String, GroupSwap>,
}

impl Example {
    fn new(name: &str) -> Self {
        let (folder, app) = controller(name);
        sized(&app, json!([ran(LLAMA, 9000, true)]));
        let mut doc = app.admin.read(Clone::clone);
        let group = |card: u32, cells: Value| json!({"hostId":"hotel","cards":[card],"cellIds":cells,"on":true,"sliceMinutes":5,"waitSeconds":10});
        doc["topology"][OnDemandGroups::SECTION] = json!({FROM:group(1,json!([LLAMA,PINNED])),TO:group(0,json!([]))});
        let confirmation = TestApp::with_clock(&folder.path.join("quiet"), &[], HandClock::at(1000));
        Self { _folder: folder, app, confirmation, doc, swaps: BTreeMap::new() }
    }

    fn fields(&self) -> AssemblyFields<'_> {
        AssemblyFields::read(&self.app.runners).unwrap()
    }
    fn groups(&mut self) -> &mut Value {
        &mut self.doc["topology"][OnDemandGroups::SECTION]
    }
    fn host(&mut self) -> &mut Value {
        &mut self.doc["topology"]["hosts"]["hotel"]
    }
    fn slot(&mut self) -> &mut Value {
        &mut self.doc["topology"]["serverSlots"][LLAMA]
    }

    fn rejected(&self, body: &Value, error: &AppError) {
        self.confirmation.admin.change(|doc| *doc = self.doc.clone());
        *self.confirmation.on_demand.swaps() = self.swaps.clone();
        let count = self.confirmation.admin.store().replacements();
        assert_eq!(&OnDemandGroups::of(&self.confirmation).transfer(body).unwrap_err(), error);
        assert_eq!(self.confirmation.admin.store().replacements(), count);
        assert!(self.confirmation.admin.waiting());
        assert!(self.confirmation.admin.read(|doc| *doc == self.doc));
        assert_eq!(format!("{:?}", self.confirmation.on_demand.swaps()), format!("{:?}", self.swaps));
    }
    fn direct(&self, from: &str, to: &str) -> Result<super::super::transfer::TransferPlan, AppError> {
        let result = GroupRules::of(&self.app, &self.doc).transfer(from, to, LLAMA, &self.swaps, &self.fields());
        if let Err(error) = &result {
            self.rejected(&self.body(from, to), error);
        }
        result
    }

    fn body(&self, from: &str, to: &str) -> Value {
        json!({"fromGroupId":from,"toGroupId":to,"cellId":LLAMA,"expected":{
            "hostId":"hotel","from":{"cards":[1],"on":true,"cellIds":[LLAMA,PINNED]},
            "to":{"cards":[0],"on":true,"cellIds":[]},"runningCard":1,"revision":null
        }})
    }

    #[track_caller]
    fn check(&self, status: u16) -> Value {
        let rules = GroupRules::of(&self.app, &self.doc);
        let fields = self.fields();
        let direct = self.direct(FROM, TO);
        let actual = direct.as_ref().err().map_or(200, |e| e.status);
        assert_eq!(actual, status, "{:?}", direct.as_ref().err());
        let Ok(target) = rules.kept.group(TO) else { return Value::Null };
        let rows = rules.transfers(&target, &self.swaps, &fields);
        let row = rows.iter().find(|r| r["fromGroupId"] == FROM && r["cellId"] == LLAMA).unwrap();
        assert_eq!(row["may"], status == 200);
        // Even a confirmation made before a refusal must receive that same refusal on this document.
        let mut body = self.body(FROM, TO);
        if let Ok(plan) = &direct {
            body["expected"] = plan.expected();
        }
        let checked = TransferRequest::read(&body).unwrap().check(&rules, &self.swaps, &fields);
        match direct {
            Ok(plan) => {
                assert_eq!(row["expected"], plan.expected());
                assert_eq!(checked.unwrap().expected(), plan.expected());
                for key in ["key", "error", "params"] {
                    assert_eq!(row.get(key), Some(&Value::Null));
                }
            }
            Err(e) => {
                let refused = checked.err().unwrap();
                assert_eq!(refused.status, e.status);
                assert_eq!(refused.answer(), e.answer());
                assert_eq!(row.get("expected"), Some(&Value::Null));
                assert_eq!(row["error"], e.message);
                for key in ["key", "params"] {
                    assert_eq!(row[key], e.answer()[key]);
                }
            }
        }
        row.clone()
    }
}

#[test]
fn transfer_verdict_is_not_add() {
    let mut case = Example::new("transfer-list");
    // Recording a report schedules RouterOutputs::follow_soon. Use a quiet controller for the mutation check.
    let quiet = TestFolder::new("transfer-quiet");
    case.app = TestApp::with_clock(&quiet.path, &[], HandClock::at(1000));
    let scout = StandIn::table_whole(vec![]);
    case.host()["agentUrl"] = json!(scout.address());
    case.app.admin.change(|doc| *doc = case.doc.clone());
    case.app.admin.save().unwrap();
    let before = case.app.admin.read(Clone::clone);
    let rules = GroupRules::of(&case.app, &case.doc);
    let target = rules.kept.group(TO).unwrap();
    let add = rules.admits(&target, &case.fields()).into_iter().find(|r| r["cellId"] == LLAMA).unwrap();
    assert_eq!(add["key"], "onDemandJoinOtherGroup");
    let row = case.check(200);
    assert_eq!(
        row["expected"],
        json!({"hostId":"hotel","from":{"cards":[1],"on":true,"cellIds":[LLAMA,PINNED]},
        "to":{"cards":[0],"on":true,"cellIds":[]},"runningCard":1,"revision":null})
    );

    case.swaps.entry(FROM.into()).or_default().settled_at = 1000.;
    assert_eq!(case.check(409)["key"], "onDemandTransferBusy");
    assert!(case.app.admin.read(|doc| doc == &before));
    assert!(!case.app.admin.waiting());
    assert!(case.app.on_demand.swaps().is_empty());
    assert!(scout.asked().is_empty());
}

#[test]
fn transfer_checks_both_groups() {
    let mut case = Example::new("transfer-groups");
    let original = case.doc.clone();
    for id in [FROM, TO] {
        case.groups()[id]["cards"] = json!([5]);
        case.check(409);
        case.doc = original.clone();
        case.groups()[id].as_object_mut().unwrap().remove("on");
        case.check(409);
        case.doc = original.clone();
        case.swaps.entry(id.to_string()).or_default().settled_at = 1000.;
        case.check(409);
        case.swaps.clear();
    }
    case.groups()[FROM]["cellIds"] = json!([LLAMA, LLAMA]);
    case.check(409);
    case.doc = original.clone();
    case.groups()[TO]["cellIds"] = json!([LLAMA]);
    case.check(409);
    case.doc = original.clone();
    case.groups()["gbad"] = json!({"hostId":"hotel","cards":[2]});
    case.check(500);
    case.doc = original.clone();
    case.slot()["hostId"] = json!("india");
    case.check(409);
    *case.slot() = json!({"hostId":"hotel","adoptRefused":"waiting"});
    case.check(409);
    *case.slot() = Value::Null;
    case.check(404);
}

#[test]
fn transfer_uses_actual_card() {
    let mut case = Example::new("transfer-actual");
    case.slot()["config"]["DEVICE"] = json!("CUDA0");
    case.slot()["onDemandCard"] = json!(1);
    case.host()["computeApps"] = json!([{"pid":60,"gpuUuid":"GPU-1"}]);
    assert_eq!(case.check(200)["expected"]["runningCard"], 1);
    case.host()["engineTrial"] = json!({"tag":"test", "running":true});
    assert_eq!(case.check(409)["key"], "onDemandCardsTrial");
    case.host()["engineTrial"] = Value::Null;
    case.host()["computeApps"][0]["gpuUuid"] = json!("GPU-0");
    case.check(409);
    case.host()["computeApps"] = json!([]);
    case.slot()["onDemandCard"] = json!("1");
    case.check(409);
    case.slot()["onDemandCard"] = json!(9);
    case.check(409);
    case.slot()["onDemandCard"] = json!(1);
    case.host()["gpus"][0]["index"] = json!(3);
    case.groups()[TO]["cards"] = json!([3]);
    case.slot()["config"]["DEVICE"] = json!("CUDA1");
    assert_eq!(case.check(200)["expected"]["to"]["cards"], json!([3]));
}

#[test]
fn transfer_rejects_unknown_or_different_groups() {
    let mut case = Example::new("transfer-gone");
    for (from, to, status) in [(FROM, FROM, 409), ("gone", TO, 404), (FROM, "gone", 404), (TO, FROM, 409)] {
        assert_eq!(case.direct(from, to).err().unwrap().status, status);
    }
    let original = case.doc.clone();
    case.groups()[TO]["hostId"] = json!("india");
    assert_eq!(case.direct(FROM, TO).err().unwrap().status, 409);
    let rules = GroupRules::of(&case.app, &case.doc);
    assert!(rules.transfers(&rules.kept.group(TO).unwrap(), &case.swaps, &case.fields()).is_empty());
    for id in [FROM, TO] {
        case.doc = original.clone();
        case.groups()[id]["cards"] = json!([0, 0]);
        case.check(500);
        case.doc = original.clone();
        case.groups()["gthird"] = case.groups()[id].clone();
        case.groups()["gthird"]["cellIds"] = json!([]);
        assert_eq!(case.check(409)["key"], "onDemandCardTaken");
    }
    case.doc = original.clone();
    case.groups()["gbad"] = json!({"hostId":"india","cellIds":[LLAMA]});
    assert_eq!(case.check(409)["key"], "onDemandTransferChanged");
    case.doc = original;
    case.doc["topology"]["hosts"].as_object_mut().unwrap().remove("hotel");
    case.check(404);
}

#[test]
fn transfer_needs_a_complete_fresh_report() {
    let mut case = Example::new("transfer-report");
    let original = case.doc.clone();
    for seen in [Value::Null, json!(1), json!(1001)] {
        case.host()["lastSeen"] = seen;
        assert_eq!(case.check(409)["key"], "onDemandTransferBusy");
    }
    case.doc = original;
    for nodes in [Value::Null, json!([{}]), json!([{"id":LLAMA}]), json!([running(LLAMA, 1), running(LLAMA, 2)])] {
        case.host()["llamaNodes"] = nodes;
        case.check(409);
    }
    for phase in ["resolving", "downloading", "loading", "stopping", "unknown", "running"] {
        case.host()["llamaNodes"] = json!([{"id":LLAMA,"running":false,"phase":phase}]);
        assert_eq!(case.check(409)["key"], "onDemandTransferBusy");
    }
    case.host()["llamaNodes"] = json!([ran(LLAMA, 9000, false)]);
    case.host()["computeApps"] = json!([{"gpuUuid":"GPU-1","pid":60}]);
    case.check(409);
    case.host()["computeApps"] = json!([]);
    case.host()["llamaNodes"] = json!([{"running":false,"phase":"idle","id":null,"port":null}]);
    assert_eq!(case.check(200)["expected"]["runningCard"], Value::Null);
    case.host()["llamaNodes"] = json!([]);
    case.host()["llamaNode"] = json!({});
    case.slot()["onDemandCard"] = json!(4);
    assert_eq!(case.check(200)["expected"]["runningCard"], Value::Null);
}

#[test]
fn transfer_respects_the_switch_and_reservations() {
    let mut case = Example::new("transfer-lanes");
    assert_eq!(case.direct(FROM, TO).unwrap().transition(), "pending");
    case.groups()[TO]["on"] = json!(false);
    assert_eq!(case.check(200)["expected"]["to"]["on"], false);
    assert_eq!(case.direct(FROM, TO).unwrap().transition(), "stopping");
    case.groups()[FROM]["on"] = json!(false);
    case.check(409);
    case.host()["llamaNodes"] = json!([ran(LLAMA, 9000, false)]);
    assert_eq!(case.check(200)["expected"]["from"]["on"], false);
    assert_eq!(case.direct(FROM, TO).unwrap().transition(), "none");
    case.swaps.entry(FROM.into()).or_default().lanes.entry(1).or_default().keep(LLAMA, 900.);
    case.check(409);
    case.host()["llamaNodes"] = json!([ran(LLAMA, 9000, true)]);
    case.groups()[FROM]["on"] = json!(true);
    case.check(200);
    for (id, card) in [(FROM, 0), (TO, 1), ("gone", 1)] {
        case.swaps.entry(id.into()).or_default().lanes.entry(card).or_default().keep(LLAMA, 900.);
        case.check(409);
        case.swaps.clear();
    }
    let lane = case.swaps.entry(FROM.into()).or_default().lanes.entry(1).or_default();
    lane.phase = SwapPhase::Leaving { from: LLAMA.into(), since: 900. };
    case.check(409);
    case.swaps.get_mut(FROM).unwrap().lanes.get_mut(&1).unwrap().phase = SwapPhase::Starting {
        to: LLAMA.into(),
        from: Vec::new(),
        since: 900.,
        tries: 0,
        waiting_vram: false,
        next_try: 901.,
        asked: true,
    };
    case.check(409);
}

#[test]
fn transfer_checks_fit_for_the_run_and_settings_even_when_stopped() {
    let mut case = Example::new("transfer-memory");
    let original = case.doc.clone();
    case.slot()["lastRun"]["vramMiB"][0]["mib"] = json!(31000);
    let big = case.check(409);
    assert_eq!(big["key"], "onDemandJoinCardFit");
    assert!(big["error"].as_str().unwrap().contains("30.3 GiB"));
    case.host()["llamaNodes"] = json!([ran(LLAMA, 31000, false)]);
    case.check(200);
    case.slot()["config"] = json!({"RUNNER":"vllm","VLLM_MODEL":"sierra/Cosmos/","ENV":"CUDA_VISIBLE_DEVICES=1"});
    assert_eq!(case.check(409)["key"], "onDemandJoinCard");
    case.host()["llamaNodes"] = json!([ran(LLAMA, 31000, true)]);
    assert_eq!(case.check(409)["key"], "onDemandJoinCard");
    case.doc = original.clone();
    case.slot().as_object_mut().unwrap().remove("lastRun");
    assert_eq!(case.check(409)["key"], "onDemandJoinCardFit");
    case.doc = original;
    case.slot()["config"]["MODEL_NAME"] = json!("mini-NVFP4");
    case.slot().as_object_mut().unwrap().remove("lastRun");
    let fields = AssemblyFields::read(&case.app.runners).unwrap();
    crate::fleet::server_cells::RunMeasure::follow(
        &mut Topology::of(&mut case.doc),
        &fields,
        "hotel",
        &json!({"llamaNodes":[ran(LLAMA,9000,true)]}),
    );
    let fp4 = case.check(409);
    assert_eq!(fp4["key"], "onDemandJoinCardFit");
    assert!(fp4["error"].as_str().unwrap().contains("NVFP4"), "{fp4}");
}

#[test]
fn transfer_keeps_names_and_foreign_holders_separate() {
    let mut case = Example::new("transfer-holders");
    let slots = &mut case.doc["topology"]["serverSlots"];
    slots[SECOND]["config"] = json!({"MODEL_FILE":"a/other.gguf","DEVICE":"CUDA0","MODEL_NAME":"other"});
    case.host()["llamaNodes"] = json!([ran(LLAMA, 9000, true), running(SECOND, 61)]);
    assert_eq!(case.check(409)["key"], "onDemandCardsHeld");
    case.groups()[TO]["cellIds"] = json!([SECOND]);
    case.swaps.entry(TO.into()).or_default().lanes.entry(0).or_default().keep(SECOND, 900.);
    case.check(200);
    case.slot()["config"]["MODEL_NAME"] = json!("other");
    assert_eq!(case.check(409)["key"], "onDemandJoinTwin");
    case.groups()[TO]["cellIds"] = json!([]);
    assert_eq!(case.check(409)["key"], "onDemandJoinMachineTwin");
}

#[test]
fn transfer_preserves_physical_zero_and_ordered_pairs() {
    let mut case = Example::new("transfer-pairs");
    let gpu = json!({"index":3,"uuid":"GPU-3","name":"NVIDIA GeForce RTX 5090","memoryTotalMiB":32607});
    case.host()["gpus"].as_array_mut().unwrap().insert(0, gpu);
    case.groups()[FROM]["cards"] = json!([0]);
    case.groups()[TO]["cards"] = json!([3, 1]);
    case.slot()["onDemandCard"] = json!(0);
    case.host()["computeApps"] = json!([{"gpuUuid":"GPU-0","pid":60}]);
    let row = case.check(200);
    assert_eq!(row["expected"]["to"]["cards"], json!([3, 1]));
    assert_eq!(row["expected"]["runningCard"], 0);
    case.swaps.entry(FROM.into()).or_default().lanes.entry(0).or_default().keep(LLAMA, 900.);
    case.check(200);
    case.swaps.entry(TO.into()).or_default().lanes.entry(1).or_default().keep(LLAMA, 900.);
    case.check(409);
    case.swaps.clear();
    case.groups()[FROM]["cards"] = json!([3, 1]);
    case.groups()[TO]["cards"] = json!([0]);
    case.slot()["config"]["DEVICE"] = json!("CUDA3,CUDA1");
    case.host()["computeApps"] = json!([{"gpuUuid":"GPU-1","pid":60},{"gpuUuid":"GPU-3","pid":60}]);
    let rules = GroupRules::of(&case.app, &case.doc);
    let view = GroupView::of(&rules, &case.fields(), rules.kept.group(FROM).unwrap());
    assert_eq!(view.cell(LLAMA).unwrap().card, Some(3));
    assert_eq!(case.check(409)["key"], "onDemandJoinCard");
    case.host()["llamaNodes"] = json!([ran(LLAMA, 9000, false)]);
    case.host()["computeApps"] = json!([]);
    assert_eq!(case.check(409)["key"], "onDemandJoinCard");
}

#[test]
fn transfer_request_requires_a_complete_snapshot_and_a_cell_name() {
    let case = Example::new("transfer-input");
    let row = case.check(200);
    let body = json!({"fromGroupId":FROM,"toGroupId":TO,"cellId":LLAMA,"expected":row["expected"]});
    let bad = |body: &Value| {
        let error = TransferRequest::read(body).err().unwrap();
        assert_eq!(error.status, 400, "{body}");
        case.rejected(body, &error);
    };
    for (path, wrong) in [
        ("/cellId", json!(22000)),
        ("/cellId", json!("22000")),
        ("/cellId", json!("")),
        ("/fromGroupId", json!(" ")),
        ("/toGroupId", json!(1)),
        ("/expected", json!([])),
        ("/expected/hostId", Value::Null),
        ("/expected/revision", json!(true)),
        ("/expected/revision", json!("")),
        ("/expected/from/on", json!(1)),
        ("/expected/to/cellIds", json!([1])),
        ("/expected/from/cards", json!([0, 0])),
        ("/expected/to/cards", json!([])),
        ("/expected/to/cards", json!([1, 2, 3])),
        ("/expected/from/cards", json!(["1"])),
        ("/expected/runningCard", json!(-1)),
        ("/expected/runningCard", json!(4294967296u64)),
    ] {
        let mut changed = body.clone();
        *changed.pointer_mut(path).unwrap() = wrong;
        bad(&changed);
    }
    for path in ["", "/expected", "/expected/from", "/expected/to"] {
        for key in body.pointer(path).unwrap().as_object().unwrap().keys() {
            let mut short = body.clone();
            short.pointer_mut(path).unwrap().as_object_mut().unwrap().remove(key);
            bad(&short);
        }
        for key in ["switchOn", "stopCellId"] {
            let mut extra = body.clone();
            extra.pointer_mut(path).unwrap()[key] = json!(true);
            bad(&extra);
        }
    }
}

#[test]
fn transfer_confirmation_checks_each_field_including_revision_and_order() {
    let mut case = Example::new("transfer-expected");
    case.slot()["onDemandTransferRevision"] = json!("previous");
    let row = case.check(200);
    assert_eq!(row["expected"]["revision"], "previous");
    let body = json!({"fromGroupId":FROM,"toGroupId":TO,"cellId":LLAMA,"expected":row["expected"]});
    let rules = GroupRules::of(&case.app, &case.doc);
    let fields = case.fields();
    for (path, wrong) in [
        ("/hostId", json!("india")),
        ("/runningCard", Value::Null),
        ("/revision", Value::Null),
        ("/from/cards", json!([1, 3])),
        ("/to/cards", json!([3, 0])),
        ("/from/on", json!(false)),
        ("/to/on", json!(false)),
        ("/from/cellIds", json!([PINNED, LLAMA])),
        ("/to/cellIds", json!([SECOND])),
    ] {
        let mut changed = body.clone();
        *changed["expected"].pointer_mut(path).unwrap() = wrong;
        let err = TransferRequest::read(&changed).unwrap().check(&rules, &case.swaps, &fields).err().unwrap();
        assert_eq!(err.status, 409);
        case.rejected(&changed, &err);
        assert_eq!(said(&err), ("onDemandTransferChanged".into(), json!({"cell":LLAMA})));
    }
    let request = TransferRequest::read(&body).unwrap();
    case.slot()["onDemandTransferRevision"] = json!("after-return");
    let rules = GroupRules::of(&case.app, &case.doc);
    let refusal = request.check(&rules, &case.swaps, &case.fields()).err().unwrap();
    assert_eq!(said(&refusal).0, "onDemandTransferChanged");
    case.slot()["onDemandTransferRevision"] = json!(12);
    case.check(500);
}

#[test]
fn transfer_distinguishes_a_quiet_scout_row_from_a_pending_stop() {
    let mut case = Example::new("transfer-quiet-row");
    case.host()["llamaNodes"] = json!([{"id":LLAMA,"phase":"","running":false,"pid":null,"pids":[]}]);
    assert_eq!(case.check(200)["expected"]["runningCard"], Value::Null);
    case.swaps
        .entry(FROM.into())
        .or_default()
        .evicting
        .insert(LLAMA.into(), super::super::evict::Eviction { seen: 900., asked: Some(990.) });
    case.check(409);
}
