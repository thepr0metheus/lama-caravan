//! An assembly taken out of a group switched on, while its machine still stops it (issue #763). The other groups go on, and this one waits as it
//! always did: its card is not free, and what was starting on it is no steady card yet.

use super::*;
use crate::tests::StandIn;
use std::sync::mpsc;
use std::time::Duration;

const LONG: Duration = Duration::from_secs(20);

impl Stand {
    /// The switch decides a start at one pass and asks for it at the next.
    fn two_ticks(&self) {
        self.tick();
        self.tick();
    }
}

#[test]
fn nobody_starts_on_the_card_of_an_assembly_that_leaves_before_it_stopped() {
    let stand = Stand::new("leaving");
    let (asked, stopping) = mpsc::channel();
    let (let_stop, stopped) = mpsc::channel::<()>();
    let (asked, stopped) = (Mutex::new(asked), Mutex::new(stopped));
    let scout = StandIn::serving_at_once(move |request| {
        if !request.starts_with("POST /api/llama-node/stop") {
            return StandIn::answer("404 Not Found", "", b"nothing here");
        }
        asked.lock().unwrap().send(()).unwrap();
        let _until = stopped.lock().unwrap().recv_timeout(LONG);
        StandIn::answer("200 OK", "Content-Type: application/json\r\n", br#"{"ok": true}"#)
    });
    // ON starts for a request: its machine names no run of it yet, and what it takes of the card nobody has measured.
    stand.report(&[], 10.0);
    stand.proxy(&[(ON, Some(995.0), 0, None)]);
    stand.two_ticks();
    assert_eq!(stand.hands.done(), [format!("start {ON}")]);
    let address = json!(scout.address());
    stand.app.admin.saving(|doc| crate::store::topology::Topology::of(doc).hosts()["hotel"]["agentUrl"] = address.clone());
    let id = stand.group();
    let (during, after) = std::thread::scope(|scope| {
        let removed = scope.spawn(|| OnDemandGroups::of(&stand.app).remove(&json!({"groupId": id, "cellId": ON})));
        let asked = stopping.recv_timeout(LONG);
        stand.proxy(&[(NEXT, Some(996.0), 0, None)]);
        stand.two_ticks();
        let during = stand.hands.done();
        let_stop.send(()).unwrap();
        removed.join().unwrap().unwrap();
        assert!(asked.is_ok(), "its machine was asked to stop it");
        stand.two_ticks();
        (during, stand.hands.done())
    });
    assert_eq!(during, [format!("start {ON}")], "the card is not free while the one that leaves it stops");
    assert_eq!(after, [format!("start {ON}"), format!("start {NEXT}")], "and once it stopped, the one that waits comes");
}

#[test]
fn nobody_starts_on_the_reserved_card_until_the_engine_restart_finishes() {
    let stand = Stand::new("leaving-restart");
    stand.report(&[], 10.0);
    stand.proxy(&[(NEXT, Some(995.0), 0, None)]);
    let group = stand.group();
    stand.app.admin.saving(|doc| {
        doc.insert(
            "engineMoves".into(),
            json!({"sample":{"restarts":[{
                "cellId":ON,"hostId":"hotel","output":"old","name":"Reading","place":{"group":{"id":group}},
                "to":{"number":"E1","rowId":"r-0000000000000001","version":"v1"},"tries":0,
                "after":null,"phase":"starting","silent":false
            }]}}),
        );
    });
    stand.two_ticks();
    assert!(stand.hands.done().is_empty());
    stand.app.admin.saving(|doc| {
        doc.remove("engineMoves");
    });
    stand.two_ticks();
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
}
