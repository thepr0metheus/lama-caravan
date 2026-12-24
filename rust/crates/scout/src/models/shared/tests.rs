//! A second cell joins a real copy while its first caller has stopped listening: no second download and no lost progress.

use super::{A, Rig};
use crate::models::shared::SharedCopy;
use crate::models::{Fetch, Progress, Wanted};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// One HTTP body paused after a progress step, released by the test, and always joined even when the test fails.
struct PausedController {
    address: String,
    release: mpsc::Sender<()>,
    worker: Option<JoinHandle<()>>,
}

impl PausedController {
    const STEP: usize = 32 << 20;
    const TAIL: usize = 1 << 20;
    const WAIT: Duration = Duration::from_secs(5);

    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (release, gate) = mpsc::channel();
        let worker = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_write_timeout(Some(Self::WAIT)).unwrap();
            stream.set_read_timeout(Some(Self::WAIT)).unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                stream.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", Self::STEP + Self::TAIL)
                .unwrap();
            stream.write_all(&vec![b'x'; Self::STEP]).unwrap();
            let _released_or_timed_out = gate.recv_timeout(Self::WAIT);
            stream.write_all(&vec![b'y'; Self::TAIL]).unwrap();
        });
        Self { address, release, worker: Some(worker) }
    }
}

impl Drop for PausedController {
    fn drop(&mut self) {
        let _already_finished = self.release.send(());
        if let Some(worker) = self.worker.take() {
            worker.join().unwrap();
        }
    }
}

#[test]
fn a_cell_restarted_during_a_shared_copy_gets_its_current_progress_before_it_can_start() {
    let controller = PausedController::new();
    let (old_tx, old_rx) = mpsc::channel();
    let (new_tx, new_rx) = mpsc::channel();
    let report: Progress = Arc::new(move |cell, fields| {
        if cell == "stopped" && fields.get("downloadedBytes") == Some(&json!(PausedController::STEP)) {
            old_tx.send(fields.clone()).unwrap();
        }
        if cell == "restarted" {
            new_tx.send(fields).unwrap();
        }
    });
    let rig = Rig::with_progress("shared-copy", || false, report);
    rig.config.set("controllerUrl", json!(controller.address));
    let request = |cell: &str| Fetch {
        report: true,
        cell: cell.to_string(),
        use_cache: true,
        label: "part (3/10)".to_string(),
        hint: None,
        plan: None,
        whole: None,
        wanted: Wanted::default(),
    };
    let (old, joined, first, second) = thread::scope(|scope| {
        let first = scope.spawn(|| rig.models.ensure(A, &request("stopped")));
        let old = old_rx.recv_timeout(PausedController::WAIT).unwrap();
        // The old cell's own record may now be gone; its copy must still be observable by the new caller.
        let second = scope.spawn(|| rig.models.ensure(A, &request("restarted")));
        let joined = new_rx.recv_timeout(Duration::from_secs(2));
        controller.release.send(()).unwrap();
        (old, joined, first.join().unwrap(), second.join().unwrap())
    });
    let joined = Value::Object(joined.expect("the new cell must see progress while the first copy is still paused"));
    assert_eq!(joined["phase"], "downloading");
    assert_eq!(joined["downloadedBytes"], old["downloadedBytes"]);
    assert_eq!(joined["totalBytes"], PausedController::STEP + PausedController::TAIL);
    assert_eq!(joined["downloadingFile"], "part (3/10)");
    assert_eq!(joined["downloadBytesPerSec"], Value::Null, "not measured is not a made-up speed");
    let (first, second) = (first.unwrap(), second.unwrap());
    assert_eq!(first, second, "one whole file, not two downloads");
    assert_eq!(first.metadata().unwrap().len(), (PausedController::STEP + PausedController::TAIL) as u64);
    let last = new_rx.try_iter().last().unwrap();
    assert_eq!(last["downloadedBytes"], PausedController::STEP + PausedController::TAIL);
}

#[test]
fn a_quiet_writer_still_reports_to_a_late_follower_and_finished_turns_leave_no_stale_progress() {
    let (tx, rx) = mpsc::channel();
    let copy = SharedCopy::new(Arc::new(move |cell, fields| {
        tx.send((cell.to_string(), fields)).unwrap();
    }));
    let writer = copy.join(&Fetch::default()).unwrap();
    copy.progress(json!({"phase": "downloading", "downloadingFile": "one", "totalBytes": 100}));
    copy.progress(json!({"downloadedBytes": 40, "downloadBytesPerSec": 10}));
    let (replayed, fresh) = thread::scope(|scope| {
        let next = scope.spawn(|| {
            let _turn = copy.join(&Fetch { report: true, cell: "next".to_string(), ..Fetch::default() }).unwrap();
        });
        let replayed = rx.recv_timeout(PausedController::WAIT).unwrap();
        copy.progress(json!({"downloadingFile": "one (retry)", "downloadBytesPerSec": null}));
        let fresh = rx.recv_timeout(PausedController::WAIT).unwrap();
        drop(writer);
        next.join().unwrap();
        (replayed, fresh)
    });
    assert_eq!(replayed.0, "next");
    assert_eq!(
        replayed.1,
        json!({"phase": "downloading", "downloadingFile": "one", "totalBytes": 100,
                                "downloadedBytes": 40, "downloadBytesPerSec": 10})
        .as_object()
        .unwrap()
        .clone()
    );
    assert_eq!(fresh.1["downloadingFile"], "one (retry)");
    assert_eq!(fresh.1["downloadBytesPerSec"], Value::Null);
    let _next_turn = copy.join(&Fetch { report: true, cell: "later".to_string(), ..Fetch::default() }).unwrap();
    assert!(rx.try_recv().is_err(), "a finished or refused turn must not replay old progress");
    copy.progress(json!({"phase": "downloading", "downloadingFile": "two", "downloadedBytes": 0}));
    let later = rx.recv_timeout(PausedController::WAIT).unwrap();
    assert_eq!(later.0, "later", "the earlier follower was removed before its turn was released");
    assert!(!later.1.contains_key("totalBytes"), "an unknown size is not the previous copy's size");
    assert!(rx.try_recv().is_err(), "no report to a subscriber whose turn ended");
}
