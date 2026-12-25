//! A measurement handed to a stand-in scout and followed, what is kept of it by part, and the stream a scout's network gauge pulls.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

use super::*;
use crate::fleet::machine_hardware::MachineHardware;
use crate::tests::{HandClock, OneAnswer, StandIn, TestApp, TestFolder};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

fn with_machine(name: &str, agent_url: &str) -> (TestFolder, Arc<App>) {
    let folder = TestFolder::new(name);
    let app = TestApp::over(&folder.path, &[]);
    let host = json!({"id": "box", "agentUrl": agent_url});
    app.admin.change(|doc| {
        Topology::of(doc).hosts().insert("box".to_string(), host);
    });
    (folder, app)
}

fn json_answer(status: &str, body: &Value) -> Vec<u8> {
    StandIn::answer(status, "Content-Type: application/json\r\n", body.to_string().as_bytes())
}

#[test]
fn a_start_goes_to_the_scout_and_its_refusal_keeps_its_status_and_words() {
    let busy = json!({"ok": false, "error": "the machine is busy: a request is being answered. Measure it once it is quiet"});
    let scout = StandIn::scout("box", move |_| json_answer("409 Conflict", &busy));
    let (_folder, app) = with_machine("measure-start-refused", scout.address());
    let refused = MachineMeasure::of(&app).start(Some(&json!("box"))).unwrap_err();
    assert_eq!(refused.status, 409, "not now, in the scout's words — not a broken scout");
    assert!(refused.message.contains("the machine is busy: a request is being answered"), "{}", refused.message);
    assert!(scout.asked()[1].starts_with("POST /api/host/hardware/measure "), "{:?}", scout.asked());
    let running = json!({"ok": true, "state": "running", "startedAt": 100.0, "steps": [{"kind": "memory", "state": "waiting"}]});
    let scout = StandIn::scout("box", move |_| json_answer("200 OK", &running));
    let (_folder, app) = with_machine("measure-start", scout.address());
    let started = MachineMeasure::of(&app).start(Some(&json!("box"))).unwrap();
    assert_eq!((started["hostId"].clone(), started["measure"]["state"].clone()), (json!("box"), json!("running")));
    assert_eq!(MachineMeasure::of(&app).start(Some(&json!("ghost"))).unwrap_err().status, 404);
}

#[test]
fn a_measurement_that_ended_is_kept_by_part_and_a_skipped_step_leaves_the_figure_it_had() {
    let said = Arc::new(Mutex::new(json!({"ok": true, "state": "running", "startedAt": 990.0, "steps": []})));
    let answer = Arc::clone(&said);
    let scout = StandIn::scout("box", move |_| json_answer("200 OK", &answer.lock().unwrap()));
    let (_folder, app) = with_machine("measure-kept", scout.address());
    let measure = MachineMeasure::of(&app);
    assert_eq!(measure.follow("box").unwrap()["kept"], json!({}), "a measurement under way keeps nothing");
    *said.lock().unwrap() = json!({"ok": true, "state": "done", "startedAt": 990.0, "finishedAt": 1000.0, "steps": [
        {"kind": "disk", "target": "md127", "mount": "/mnt/fast", "fileBytes": 30, "seconds": 5.0, "state": "done", "bytes": 27_000_000_000_u64, "took": 5.0, "gbs": 5.4},
        {"kind": "disk", "target": "sdc", "mount": "/backup", "state": "skipped", "reason": "no model file of the scout's lies on it"},
        {"kind": "memory", "threads": 16, "seconds": 2.0, "state": "done", "bytes": 116_000_000_000_u64, "took": 2.0, "gbs": 58.0},
        {"kind": "card", "target": "0000:01:00.0", "name": "NVIDIA GeForce RTX 3090", "seconds": 2.0, "state": "done", "bytes": 13_421_772_800_u64, "took": 1.0, "gbs": 13.4, "fromCardGbs": 13.2},
        {"kind": "card", "target": "0000:03:00.0", "name": "NVIDIA GeForce RTX 5090", "state": "skipped", "reason": "a program computes on it (basalt): measured once it is free"},
        {"kind": "network", "seconds": 5.0, "state": "done", "bytes": 590_000_000, "took": 5.0, "gbs": 0.118, "interface": "eno1"}
    ]});
    let first = measure.follow("box").unwrap();
    assert_eq!(first["measure"]["state"], json!("done"));
    assert_eq!(
        first["kept"],
        json!({
            "disk:md127": {"kind": "disk", "target": "md127", "mount": "/mnt/fast", "bytes": 27_000_000_000_u64, "took": 5.0, "gbs": 5.4, "at": 1000.0},
            "memory": {"kind": "memory", "threads": 16, "bytes": 116_000_000_000_u64, "took": 2.0, "gbs": 58.0, "at": 1000.0},
            "card:0000:01:00.0": {"kind": "card", "target": "0000:01:00.0", "name": "NVIDIA GeForce RTX 3090", "bytes": 13_421_772_800_u64, "took": 1.0, "gbs": 13.4, "fromCardGbs": 13.2, "at": 1000.0},
            "network:eno1": {"kind": "network", "interface": "eno1", "bytes": 590_000_000, "took": 5.0, "gbs": 0.118, "at": 1000.0}
        }),
        "a skipped disk and a busy card keep no figure: a reason is no measurement; a card is kept by its address, with both its ways"
    );
    *said.lock().unwrap() = json!({"ok": true, "state": "done", "startedAt": 1990.0, "finishedAt": 2000.0, "steps": [
        {"kind": "disk", "target": "md127", "state": "skipped", "reason": "the machine got busy: a request is being answered"},
        {"kind": "memory", "threads": 16, "state": "done", "bytes": 120_000_000_000_u64, "took": 2.0, "gbs": 60.0}
    ]});
    let kept = measure.follow("box").unwrap()["kept"].clone();
    assert_eq!(kept["disk:md127"]["gbs"], json!(5.4), "the RAID's figure of the first measurement stays, with its time");
    assert_eq!(kept["disk:md127"]["at"], json!(1000.0));
    assert_eq!((kept["memory"]["gbs"].clone(), kept["memory"]["at"].clone()), (json!(60.0), json!(2000.0)));
    assert_eq!(
        MachineHardware::of(&app).reading("box").unwrap()["measures"],
        kept,
        "the hardware page reads them with the machine"
    );
}

#[test]
fn a_scout_older_than_the_measurement_is_said_not_drawn_as_nothing_measured() {
    let scout = StandIn::scout("box", |_| StandIn::answer("404 Not Found", "", b"{}"));
    let (_folder, app) = with_machine("measure-old-scout", scout.address());
    let followed = MachineMeasure::of(&app).follow("box").unwrap();
    assert_eq!(followed["measure"]["ok"], json!(false));
    assert!(followed["measure"]["error"].as_str().is_some_and(|words| !words.is_empty()), "{followed}");
    assert_eq!(MachineMeasure::of(&app).start(Some(&json!("box"))).unwrap_err().status, 404, "the scout's own 404, kept");
}

/// The sizes of a chunked body's chunks, its last 0 among them.
fn chunks(body: &[u8]) -> Vec<usize> {
    let mut sizes = Vec::new();
    let mut at = 0;
    loop {
        let line_end = at + body[at..].windows(2).position(|two| two == b"\r\n").unwrap();
        let size = usize::from_str_radix(std::str::from_utf8(&body[at..line_end]).unwrap(), 16).unwrap();
        sizes.push(size);
        at = line_end + 2 + size + 2;
        if size == 0 {
            return sizes;
        }
    }
}

#[test]
fn the_speed_stream_sends_chunks_for_the_seconds_asked() {
    let clock = HandClock::at(100);
    clock.each_look_takes(1);
    let (status, head, body) =
        OneAnswer::of("/api/fleet/speed?seconds=3", &[], |h| SpeedStream::send(clock.as_ref(), h, "3").unwrap());
    assert_eq!(status, 200);
    assert!(head.contains("Transfer-Encoding: chunked") && head.contains("Cache-Control: no-store"), "{head}");
    // Each look at the clock takes a second: the start, then a look before each chunk — two chunks fit in three seconds.
    assert_eq!(chunks(&body), vec![1 << 20, 1 << 20, 0]);
}

#[test]
fn a_stream_is_asked_from_one_to_ten_seconds_and_its_bytes_cannot_be_squeezed() {
    assert_eq!(SpeedStream::seconds(" 7 ").unwrap(), 7.0);
    for wrong in ["0", "10.5", "x", "", "-3"] {
        assert_eq!(SpeedStream::seconds(wrong).unwrap_err().message, "seconds is how long to send: from 1 to 10", "{wrong:?}");
    }
    let block = SpeedStream::block();
    let words: HashSet<&[u8]> = block.chunks(8).collect();
    assert_eq!(
        (block.len(), words.len()),
        (1 << 20, (1 << 20) / 8),
        "no word of the block repeats: a compressor finds nothing to fold"
    );
}
