#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

use super::*;

fn plan_json() -> Value {
    json!({
        "engine": "sample", "version": "1.2.0", "job": "llm", "model": "m/a/q.gguf", "talkModel": null,
        "start": {
            "shellLine": "set -euo pipefail; export PORT={{PORT}}; export CARAVAN_ENGINE_HOME=\"{{ENGINE_HOME}}\"; exec run.sh",
            "command": "run.sh", "env": {"A": "1"}, "healthPath": "/health", "files": ["m/a/q.gguf"],
            "inPlace": {"m/a/q.gguf": {"path": "/lib/m/a/q.gguf", "size": 5}},
        },
        "needMiB": 2048, "gpuOnly": true, "healthSeconds": 600, "askSeconds": 300,
    })
}

#[test]
fn a_plan_reads_back_what_it_writes() {
    let plan = TrialPlan::read(&plan_json()).unwrap();
    assert_eq!(
        (plan.tag(), plan.job.as_str(), plan.need_mib, plan.devices),
        ("sample@1.2.0".to_string(), "llm", Some(2048), TrialDevices::CardOnly)
    );
    assert_eq!(plan.start.env.get("A").map(String::as_str), Some("1"));
    assert_eq!(TrialPlan::read(&plan.json()).unwrap(), plan, "what it writes is what it reads");
    let mut unweighed = plan_json();
    unweighed["needMiB"] = Value::Null;
    assert_eq!(TrialPlan::read(&unweighed).unwrap().need_mib, None, "a need nobody weighed is none, never 0");
    assert_eq!(plan.start.ram, None, "a runner that promises nothing sends no memory to weigh");
    let mut promised = plan_json();
    promised["start"]["ram"] = json!({"reserveMiB": 4096, "who": "Strata", "need": {"weightsMiB": 4096}});
    let kept = TrialPlan::read(&promised).unwrap();
    assert_eq!(kept.start.ram.as_ref().and_then(|ram| ram.get("reserveMiB")), Some(&json!(4096)), "the cell's promise, whole");
    assert_eq!(TrialPlan::read(&kept.json()).unwrap(), kept, "and what it writes with it is what it reads");
    assert_eq!(plan.choice, "", "a controller of before says no words of its model's choice");
    let mut chosen = plan_json();
    chosen["choice"] = json!("c0a1b2c3e runs it to chat; passed over: proton-GGUF");
    let said = TrialPlan::read(&chosen).unwrap();
    assert_eq!(said.choice, "c0a1b2c3e runs it to chat; passed over: proton-GGUF", "#315: the words of its model's choice");
    assert_eq!(TrialPlan::read(&said.json()).unwrap(), said);
}

/// Issue #414: where the engine computes, as a plan says it — a card only (`gpuOnly`), the processor only (`cpuOnly`), else a card with
/// room and then the processor. `cpuOnly` is said only where it is so, for a scout before 2.73.0 refuses a field it does not know, and a
/// plan that says both is refused by its place.
#[test]
fn a_plan_says_the_processor_alone_only_where_it_is_so() {
    let card_only = TrialPlan::read(&plan_json()).unwrap();
    assert_eq!(card_only.devices, TrialDevices::CardOnly);
    assert!(card_only.json().get("cpuOnly").is_none(), "no field a scout before 2.73.0 does not know");
    let read = |edit: &dyn Fn(&mut Value)| {
        let mut said = plan_json();
        edit(&mut said);
        TrialPlan::read(&said)
    };
    let either = read(&|said| said["gpuOnly"] = json!(false)).unwrap();
    assert_eq!((either.devices, either.json().get("cpuOnly")), (TrialDevices::CardOrCpu, None), "a package that says neither");
    let cpu = read(&|said| {
        said["gpuOnly"] = json!(false);
        said["cpuOnly"] = json!(true);
    })
    .unwrap();
    assert_eq!(cpu.devices, TrialDevices::CpuOnly);
    assert_eq!((cpu.json()["cpuOnly"].clone(), cpu.json()["gpuOnly"].clone()), (json!(true), json!(false)));
    assert_eq!(TrialPlan::read(&cpu.json()).unwrap(), cpu, "what it writes is what it reads");
    let not = read(&|said| said["cpuOnly"] = json!(false)).unwrap();
    assert_eq!(not.devices, TrialDevices::CardOnly, "said false is not the processor alone");
    assert_eq!(
        read(&|said| said["cpuOnly"] = json!(true)).unwrap_err(),
        "trial.cpuOnly: a card only and the processor only at once: an engine on the processor alone takes no card"
    );
    assert_eq!(read(&|said| said["cpuOnly"] = json!("yes")).unwrap_err(), "trial.cpuOnly: true or false");
}

#[test]
fn a_plan_names_the_cards_of_a_group_switched_on_only_where_one_holds_some() {
    let plan = TrialPlan::read(&plan_json()).unwrap();
    assert!(plan.held_cards.is_empty(), "a plan that says none holds no card back: a controller of before held none");
    assert!(
        plan.json().get("heldCards").is_none(),
        "#345: no card held, no field — a scout before 2.70.0 refuses a field it does not know"
    );
    let mut held = plan_json();
    held["heldCards"] = json!([{"card": 1, "group": "g1a2b3c4d"}]);
    let read = TrialPlan::read(&held).unwrap();
    assert_eq!(read.held_cards, vec![TrialHeldCard { card: 1, group: "g1a2b3c4d".to_string() }]);
    assert_eq!(read.json()["heldCards"], json!([{"card": 1, "group": "g1a2b3c4d"}]), "said as it was read");
    assert_eq!(TrialPlan::read(&read.json()).unwrap(), read, "what it writes is what it reads");
    let refused = |cards: Value| {
        let mut said = plan_json();
        said["heldCards"] = cards;
        TrialPlan::read(&said).unwrap_err()
    };
    assert_eq!(refused(json!({"card": 1})), "trial.heldCards: a list");
    assert_eq!(refused(json!([{"card": 1, "group": "g", "x": 1}])), "trial.heldCards[0].x: a field the trial does not know");
    assert_eq!(refused(json!([{"card": -1, "group": "g"}])), "trial.heldCards[0].card: a count");
    assert_eq!(refused(json!([{"card": 1}])), "trial.heldCards[0].group: required");
}

#[test]
fn a_plan_is_refused_by_the_place_of_what_is_wrong() {
    let refused = |edit: &dyn Fn(&mut Value)| {
        let mut said = plan_json();
        edit(&mut said);
        TrialPlan::read(&said).unwrap_err()
    };
    assert_eq!(refused(&|said| said["stray"] = json!(1)), "trial.stray: a field the trial does not know");
    assert_eq!(refused(&|said| said["start"]["stray"] = json!(1)), "trial.start.stray: a field the trial does not know");
    assert_eq!(refused(&|said| said["job"] = json!("voice-chat")), "trial.job: no trial request is made for \"voice-chat\"");
    assert!(
        refused(&|said| said["version"] = json!("../x")).starts_with("trial.engine, trial.version"),
        "a version that names no folder"
    );
    assert_eq!(
        refused(&|said| said["start"]["shellLine"] = json!("exec run.sh 8000")),
        "trial.start.shellLine: no place for the port ({{PORT}})"
    );
    assert_eq!(refused(&|said| said["healthSeconds"] = json!(0)), "trial.healthSeconds: 1 to 3600 seconds");
    assert_eq!(refused(&|said| said["askSeconds"] = json!(3601)), "trial.askSeconds: 1 to 3600 seconds");
    assert_eq!(
        refused(&|said| said["start"]["healthPath"] = json!("health")),
        "trial.start.healthPath: a path from /, not \"health\""
    );
    assert_eq!(refused(&|said| said["needMiB"] = json!(-1)), "trial.needMiB: a count");
    assert_eq!(refused(&|said| said["model"] = json!("")), "trial.model: one line of words");
    assert_eq!(refused(&|said| said["start"]["ram"] = json!(4096)), "trial.start.ram: an object");
}

#[test]
fn each_job_of_the_table_has_its_request_and_no_other_job_has_one() {
    let path = |job: &str| TrialAsk::of(job, None).map(|ask| (ask.path, ask.expect));
    assert_eq!(path("llm"), Some(("/v1/chat/completions", TrialExpect::Chat)));
    assert_eq!(path("embed"), Some(("/v1/embeddings", TrialExpect::Vector)));
    assert_eq!(path("asr"), Some(("/v1/audio/transcriptions", TrialExpect::Heard)));
    assert_eq!(path("tts"), Some(("/v1/audio/speech", TrialExpect::Audio)));
    assert_eq!(path("translate"), Some(("/v1/translate", TrialExpect::Translated)));
    for job in ["voice-chat", "speech-translate", "robot-policy", ""] {
        assert_eq!(path(job), None, "negative: {job:?} has no trial request, and none is made up");
    }
    assert_eq!(TrialAsk::first_of(&["voice-chat", "llm"]), Some("llm"), "the first of the engine's jobs that has one");
    assert_eq!(TrialAsk::first_of(&["voice-chat"]), None);
    for job in TrialAsk::JOBS {
        assert!(TrialAsk::doing(job).is_some(), "{job}: a refusal says what a model of it does");
    }
    assert_eq!((TrialAsk::doing("llm"), TrialAsk::doing("voice-chat")), (Some("chat"), None));
    let chat: Value = serde_json::from_slice(&TrialAsk::of("llm", Some("pack")).unwrap().body).unwrap();
    assert_eq!(chat["model"], json!("pack"), "the model its runner names goes with it");
    let unnamed: Value = serde_json::from_slice(&TrialAsk::of("llm", None).unwrap().body).unwrap();
    assert!(unnamed.get("model").is_none(), "negative: a runner that names none sends none");
    let heard = TrialAsk::of("asr", Some("tiny")).unwrap();
    assert!(heard.content_type.starts_with("multipart/form-data; boundary="));
    let text = String::from_utf8_lossy(&heard.body);
    assert!(text.contains("name=\"model\"\r\n\r\ntiny") && text.contains("filename=\"trial.wav\""), "{text}");
}

#[test]
fn an_answer_is_read_by_its_job() {
    let ask = |job: &str| TrialAsk::of(job, None).unwrap();
    let json_body = |said: Value| said.to_string().into_bytes();
    let chat = ask("llm");
    let content = json_body(json!({"choices": [{"message": {"content": "  Paris.  "}}]}));
    assert_eq!(chat.read(200, "application/json", &content), Ok("Paris.".to_string()));
    let loud = json_body(json!({"choices": [{"message": {"content": "THE CAPITAL IS PARIS"}}]}));
    assert_eq!(chat.read(200, "application/json", &loud), Ok("THE CAPITAL IS PARIS".to_string()), "whatever its case");
    let thinking = json_body(
        json!({"choices": [{"message": {"content": "", "reasoning_content": "The user asks for France's capital: Paris"}}]}),
    );
    assert_eq!(
        chat.read(200, "application/json", &thinking),
        Ok("The user asks for France's capital: Paris".to_string()),
        "a short answer ends in its reasoning"
    );
    // Issue #315: an embedding model run as a chat answered words, and passed.
    let garbage = json_body(json!({"choices": [{"message": {"content": "user友友 user:user:user:"}}]}));
    assert_eq!(
        chat.read(200, "application/json", &garbage),
        Err("the chat did not answer the trial's question «What is the capital of France? Answer with one word.»: no «Paris» in its answer «user友友 user:user:user:»".to_string()),
        "negative: words that do not answer the question fail the trial, in the words they said"
    );
    let asked: Value = serde_json::from_slice(&chat.body).unwrap();
    assert_eq!(
        asked["messages"][0]["content"],
        json!(TrialAsk::QUESTION),
        "the chat is asked the question its answer is read for"
    );
    let empty = json_body(json!({"choices": [{"message": {"content": "   "}}]}));
    assert!(chat.read(200, "application/json", &empty).unwrap_err().starts_with("the chat answered no words"));
    assert_eq!(chat.read(500, "text/plain", b"out of memory"), Err("the engine answered 500: out of memory".to_string()));
    assert!(chat.read(200, "text/html", b"<html>").unwrap_err().starts_with("the engine answered no JSON"));
    let vector = json_body(json!({"data": [{"embedding": [0.1, 0.2, 0.3]}]}));
    assert_eq!(ask("embed").read(200, "application/json", &vector), Ok("a vector of 3 numbers".to_string()));
    let no_vector = json_body(json!({"data": [{"embedding": []}]}));
    assert!(ask("embed").read(200, "application/json", &no_vector).is_err(), "negative: an empty vector is none");
    let silent = json_body(json!({"text": ""}));
    assert_eq!(ask("asr").read(200, "application/json", &silent), Ok("(heard nothing in the tone)".to_string()));
    assert!(ask("asr").read(200, "application/json", &json_body(json!({"words": []}))).is_err(), "negative: no text field");
    assert!(ask("translate").read(200, "application/json", &silent).is_err(), "negative: a translator that says nothing");
    let translated = json_body(json!({"text": "Караван пробует движок."}));
    assert_eq!(ask("translate").read(200, "application/json", &translated), Ok("Караван пробует движок.".to_string()));
    let sound = TrialWav::tone();
    assert_eq!(ask("tts").read(200, "audio/wav", &sound), Ok("32 KiB of sound".to_string()));
    assert_eq!(ask("tts").read(200, "application/octet-stream", &sound), Ok("32 KiB of sound".to_string()), "a WAV by its bytes");
    assert!(ask("tts").read(200, "audio/wav", b"RIFF").is_err(), "negative: a header is no sound");
    assert!(ask("tts").read(200, "application/json", &vec![b'{'; 4096]).is_err(), "negative: words are no sound");
}

#[test]
fn the_tone_is_one_second_of_a_wav_a_recognizer_reads() {
    let tone = TrialWav::tone();
    assert_eq!(tone.len(), 44 + 32_000, "16 000 samples of two bytes, after the header");
    assert_eq!((&tone[0..4], &tone[8..16], &tone[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]));
    assert_eq!(u32::from_le_bytes([tone[24], tone[25], tone[26], tone[27]]), 16_000, "its rate");
    assert!(tone[44..].iter().any(|byte| *byte != 0), "a tone, not silence");
}

fn verdict_json() -> Value {
    json!({
        "engine": "sample", "version": "1.2.0", "job": "llm", "model": "m/a/q.gguf", "state": "failed",
        "why": "no health in 600 s", "startedAt": 100, "endedAt": 700, "on": {"card": 1, "name": "RTX 3090"},
        "figures": {"healthSeconds": null, "askSeconds": null, "vramMiB": [{"card": 1, "mib": 900}], "ramMiB": 1200},
        "caches": [
            {"folder": "~/.cache/huggingface", "grewBytes": 2_097_152, "download": true, "said": "a cache of models"},
            {"folder": "~/.cache/torch", "grewBytes": null, "download": false, "said": "not weighed: more than 500000 entries"},
            {"folder": "~/.cache/vllm", "grewBytes": 327_155_712, "download": false, "said": "compile cache, allowed"},
        ],
        "answer": "", "log": ["loading", "out of memory"],
    })
}

#[test]
fn a_verdict_reads_back_what_it_writes_and_keeps_the_unweighed_unweighed() {
    let verdict = TrialVerdict::read(&verdict_json()).unwrap();
    assert_eq!(
        (verdict.state, verdict.on.clone()),
        (TrialState::Failed, Some(TrialOn::Card { index: 1, name: "RTX 3090".into() }))
    );
    assert_eq!(verdict.figures.vram_mib, Some(vec![(1, 900)]));
    assert_eq!(verdict.figures.health_seconds, None, "no health is not 0 s to health");
    assert_eq!(verdict.caches[1].grew_bytes, None, "a cache not weighed is not one that did not grow");
    let words: Vec<String> = verdict.caches.iter().map(TrialCache::words).collect();
    assert_eq!(
        words,
        [
            "~/.cache/huggingface grew by 2.0 MiB: a cache of models",
            "~/.cache/torch: not weighed: more than 500000 entries",
            "~/.cache/vllm grew by 312.0 MiB: compile cache, allowed",
        ]
    );
    assert_eq!(verdict.caches.iter().map(|cache| cache.download).collect::<Vec<_>>(), [true, false, false]);
    let mut undecided = verdict_json();
    undecided["caches"][2].as_object_mut().unwrap().remove("download");
    assert_eq!(
        TrialVerdict::read(&undecided).unwrap_err(),
        "verdict.caches[2].download: true or false",
        "negative: a cache that does not say whether it is a download is no record of one"
    );
    assert_eq!(TrialVerdict::read(&verdict.json()).unwrap(), verdict, "what it writes is what it reads");
    let mut cpu = verdict_json();
    cpu["on"] = json!({"cpu": true});
    cpu["figures"]["vramMiB"] = Value::Null;
    let on_cpu = TrialVerdict::read(&cpu).unwrap();
    assert_eq!((on_cpu.on, on_cpu.figures.vram_mib), (Some(TrialOn::Cpu), None), "no card read is none, not an empty card");
}

#[test]
fn a_verdict_says_why_exactly_when_it_did_not_pass() {
    let mut passed = verdict_json();
    passed["state"] = json!("passed");
    assert!(TrialVerdict::read(&passed).unwrap_err().starts_with("verdict.why"), "negative: a pass with a reason");
    passed["why"] = json!("");
    assert_eq!(TrialVerdict::read(&passed).unwrap().state, TrialState::Passed);
    let mut refused = verdict_json();
    refused["state"] = json!("refused");
    refused["why"] = json!(" ");
    assert!(TrialVerdict::read(&refused).is_err(), "negative: a refusal with no reason");
    refused["state"] = json!("maybe");
    assert_eq!(TrialVerdict::read(&refused).unwrap_err(), "verdict.state: passed, failed or refused, not \"maybe\"");
}

/// Issue #362: where the trial that runs now runs, as its scout's status says it, is read by the rule of the verdict's `on` — one shape,
/// so the controller reads the card of a running trial exactly as it reads the card of one that ended. What is neither a card nor the
/// processor is refused by its place, and the caller decides what an unread word holds.
#[test]
fn where_a_running_trial_runs_reads_by_the_rule_of_the_verdict_s_on() {
    for on in [TrialOn::Card { index: 1, name: "RTX 3090".into() }, TrialOn::Cpu] {
        assert_eq!(TrialOn::of(&on.json()).unwrap(), on, "what it writes is what it reads");
    }
    assert_eq!(TrialOn::of(&json!({"card": 0})).unwrap(), TrialOn::Card { index: 0, name: String::new() }, "a card of no name");
    assert_eq!(TrialOn::of(&Value::Null).unwrap_err(), "on: an object", "negative: no place is not read as one");
    assert_eq!(TrialOn::of(&json!({})).unwrap_err(), "on.cpu: true or false", "negative: an empty word");
    assert_eq!(TrialOn::of(&json!({"cpu": false})).unwrap_err(), "trial.on: a card or the processor", "negative: neither");
    assert!(
        TrialOn::of(&json!({"card": 0, "slot": 2})).unwrap_err().starts_with("on.slot"),
        "negative: a field it does not know"
    );
}
