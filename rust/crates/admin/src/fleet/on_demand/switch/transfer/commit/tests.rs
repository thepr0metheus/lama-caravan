//! Confirmation and replay on an isolated controller (#734).
use super::*;

#[test]
fn transfer_stopped() {
    let m = Move::new("stopped", &[], false, true);
    let app = &m.stand.app;
    app.admin.saving(|doc| {
        let groups = &mut doc["topology"][OnDemandGroups::SECTION];
        groups[A]["cellIds"] = json!([BIG, SMALL, VLLM]);
        groups[B]["cellIds"] = json!([WIDE]);
        doc["topology"]["serverSlots"][SMALL]["onDemandCard"] = json!(1);
        doc.insert("other".into(), json!("pending"));
    });
    let mut slot = app.admin.read(|doc| doc["topology"]["serverSlots"][SMALL].clone());
    app.on_demand.swaps().entry(A.into()).or_default().cell_failure_reset_at.insert(SMALL.into(), 900);
    let count = m.count();
    let answer = m.commit();
    let rev = answer["revision"].as_str().unwrap();
    assert!(rev.len() == 16 && rev.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(
        answer,
        json!({"ok":true,"committed":true,"cellId":SMALL,"revision":rev,"transition":"none",
        "from":{"groupId":A,"cellIds":[BIG,VLLM],"on":true},"to":{"groupId":B,"cellIds":[WIDE,SMALL],"on":true}})
    );
    assert_eq!(m.count(), count + 1);
    let disk = m.saved();
    assert_eq!(disk["other"], "pending");
    for (key, id) in [("from", A), ("to", B)] {
        assert_eq!(disk["topology"][OnDemandGroups::SECTION][id]["cellIds"], answer[key]["cellIds"]);
    }
    slot.as_object_mut().unwrap().remove("onDemandCard");
    slot["onDemandTransferRevision"] = json!(rev);
    assert_eq!(app.admin.read(|doc| doc["topology"]["serverSlots"][SMALL].clone()), slot);
    assert_eq!(disk["topology"]["serverSlots"][SMALL], slot);
    assert!(!app.on_demand.swap_of(A).cell_failure_reset_at.contains_key(SMALL));
    assert_eq!(app.on_demand.swap_of(B).cell_failure_reset_at[SMALL], 1000);
}

/// A move between two groups of one machine asks for no folder of its SSD cache, whatever the machine says of one: only a join does, and the
/// list says so of a join alone (#756). It is offered in the list, and it is done.
#[test]
fn transfer_asks_for_no_folder() {
    for cache in [json!({"keep":1,"work":{"dir":"/home/u/slow","chosen":false}}), json!({"keep":1})] {
        let m = Move::new("folder", &[], false, true);
        m.stand.app.admin.saving(|doc| doc["topology"]["hosts"]["hotel"]["modelCache"] = cache.clone());
        let answer = m.desk().transfer(&m.request(A, B)).unwrap();
        assert_eq!((&answer["committed"], &answer["to"]["cellIds"]), (&json!(true), &json!([SMALL])), "{cache}");
        assert!(m.scout.asked().is_empty());
    }
}

#[test]
fn transfer_refused_is_inert() {
    for running in [&[][..], &[SMALL][..]] {
        for file in [false, true] {
            let m = Move::new("refused", running, false, true);
            let s = &m.stand;
            let app = &s.app;
            if running.is_empty() {
                app.admin.change(|doc| doc["topology"][OnDemandGroups::SECTION][A]["on"] = json!(false));
            }
            let body = m.request(A, B);
            if file {
                m.block_write();
            } else {
                app.admin.saving(|doc| doc["topology"][OnDemandGroups::SECTION][B]["on"] = json!(false));
            }
            app.admin.saving(|doc| doc.insert("other".into(), json!("pending")));
            app.on_demand.swaps().entry(A.into()).or_default().cell_failure_reset_at.insert(SMALL.into(), 900);
            if running.is_empty() {
                s.proxy(&[]);
            } else {
                s.proxy(&[(SMALL, Some(900.), 1, None)]);
            }
            let before = app.admin.read(Clone::clone);
            let disk = m.saved();
            let queue = cards::said(s, A, SMALL)["queue"].clone();
            let swaps = format!("{:?}", app.on_demand.swaps());
            let count = m.count();
            let error = m.desk().transfer(&body).unwrap_err();
            assert_eq!(error.status, if file { 500 } else { 409 });
            if file {
                assert_eq!(error.answer()["key"], "onDemandTransferSave");
                assert_eq!(error.answer()["params"], json!({"cell":SMALL}));
                assert_eq!(error.message, "Could not save the groups. No transfer was made.");
            }
            assert_eq!(format!("{:?}", app.on_demand.swaps()), swaps);
            assert!(app.admin.read(|doc| *doc == before));
            assert!(app.admin.waiting());
            assert_eq!(m.count(), count);
            assert!(m.saved() == disk);
            assert_eq!(cards::said(s, A, SMALL)["queue"], queue);
            assert!(s.hands.0.done.lock().unwrap().is_empty());
            s.tick();
            s.tick();
            assert!(s.hands.done().is_empty());
            assert!(m.scout.asked().is_empty());
        }
    }
}

#[test]
fn transfer_race() {
    for other in [B, C] {
        let m = Move::new("race", &[SMALL], false, true);
        m.stand.proxy(&[]);
        m.third();
        let first = m.request(A, B);
        let second = m.request(A, other);
        let app = &m.stand.app;
        app.admin.saving(|doc| doc.insert("independent".into(), json!(true)));
        let count = m.count();
        let barrier = Barrier::new(3);
        let send = |body: &Value| {
            barrier.wait();
            m.desk().transfer(body)
        };
        let results = std::thread::scope(|scope| {
            let a = scope.spawn(|| send(&first));
            let b = scope.spawn(|| send(&second));
            barrier.wait();
            m.stand.tick();
            [a.join().unwrap(), b.join().unwrap()]
        });
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(results.into_iter().find_map(Result::err).unwrap().status, 409);
        assert_eq!(m.count(), count + 1);
        let disk = m.saved();
        assert_eq!(disk["independent"], true);
        assert_eq!(disk["topology"][OnDemandGroups::SECTION][A]["cellIds"], json!([]));
        assert!(m.stand.hands.done().is_empty());
        assert!(m.scout.asked().is_empty());
    }
}

#[test]
fn transfer_lost_answer_and_replay_after_return() {
    let mut m = Move::new("replay", &[], false, true);
    let first = m.request(A, B);
    drop(m.desk().transfer(&first).unwrap());
    m.restart(&[]);
    assert_eq!(m.desk().transfer(&first).unwrap_err().status, 409);
    let back = m.request(B, A);
    m.desk().transfer(&back).unwrap();
    assert_eq!(m.request(A, B)["expected"]["from"], first["expected"]["from"]);
    assert_eq!(m.desk().transfer(&first).unwrap_err().status, 409);
    let next = m.request(A, B);
    m.stand.app.admin.change(|doc| doc["topology"]["serverSlots"][SMALL]["config"]["DEVICE"] = json!("CUDA1,CUDA0"));
    assert_eq!(m.desk().transfer(&next).unwrap_err().status, 409);
    assert!(m.stand.hands.done().is_empty());
    assert!(m.scout.asked().is_empty());
}

#[test]
fn transfer_shared_snapshot_outlives_neither_group_edit() {
    let m = Move::new("shared", &[], false, true);
    m.stand.app.admin.change(|doc| doc["topology"][OnDemandGroups::SECTION][B]["cellIds"] = json!([WIDE]));
    let original = m.request(A, B);
    let mut opposite = m.request_for(B, A, WIDE);
    let count = m.count();
    let late = m.desk().transfer(&original).unwrap();
    assert_eq!(m.desk().transfer(&opposite).unwrap_err().answer()["key"], "onDemandTransferChanged");
    assert_eq!(m.count(), count + 1);
    opposite = m.request_for(B, A, WIDE);
    let current = m.desk().transfer(&opposite).unwrap();
    assert_eq!(current["from"]["cellIds"], json!([SMALL]));
    assert_eq!(late["to"]["cellIds"], json!([WIDE, SMALL]));
    assert_eq!(m.count(), count + 2);
    assert!(m.stand.hands.done().is_empty());
    assert!(m.scout.asked().is_empty());
}

impl Move {
    pub(super) fn block_write(&self) {
        let thread: String = format!("{:?}", std::thread::current().id()).chars().filter(char::is_ascii_digit).collect();
        let target = self.stand.app.admin.store().path();
        let name = target.file_name().unwrap().to_string_lossy();
        std::fs::create_dir(target.with_file_name(format!("{name}.{}.{thread}.tmp", std::process::id()))).unwrap();
    }
}
