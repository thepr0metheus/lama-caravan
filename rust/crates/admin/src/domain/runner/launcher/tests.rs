//! The catalog launchers' behavior through the registry.

use crate::domain::build_fields::BuildFields;
use crate::domain::runner::{RunnerDefaults, RunnerRegistry};
use serde_json::json;

const Q8: &str = "DeepSeek-V4.1-Flash-1017-GGUF/mrfakename/Q8_0/DeepSeek-V4.1-Flash-1017-Q8_0-00001-of-00010.gguf";

fn config(pairs: &[(&str, &str)]) -> BuildFields {
    pairs.iter().map(|(key, value)| ((*key).to_string(), json!(value))).collect()
}

fn registry() -> RunnerRegistry {
    RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".to_string(), home: "/home/u".to_string() }).unwrap()
}

#[test]
fn inferssd_reads_a_deepseek_gguf_beside_strata_from_the_fast_disk() {
    let registry = registry();
    let ids: Vec<&str> = registry.all().map(|runner| runner.row().id).collect();
    let at = |id: &str| ids.iter().position(|said| *said == id);
    assert_eq!(
        at("inferssd"),
        at("strata-ds").map(|place| place + 1),
        "it stands beside the other server of the same model: {ids:?}"
    );
    let (inferssd, strata) = (registry.get("inferssd").row(), registry.get("strata-ds").row());
    assert_eq!((inferssd.artifacts, inferssd.gguf_archs), (&["deepseek41-gguf"][..], &["deepseek41"][..]));
    assert_eq!(
        strata.artifacts.first(),
        inferssd.artifacts.first(),
        "one kind for both, named after the model: a DeepSeek-V4.1 GGUF opens both tabs"
    );
    assert!(
        !registry.get("llama-server").row().artifacts.contains(&"deepseek41-gguf"),
        "negative: llama.cpp's tab stays grey for it"
    );
    assert!(inferssd.work_folder && inferssd.one_card && inferssd.gpu_only, "the fast disk, one card, no CPU");
    assert!(
        !registry.get("personaplex").row().work_folder,
        "negative: the other launcher cells read their model where the cache keeps it"
    );
    let runner = registry.get("inferssd");
    assert_eq!(
        runner.model_file_values(&config(&[("MODEL_FILE", Q8)])),
        vec![("MODEL_FILE".to_string(), Q8.to_string())],
        "the part picked, which names the others"
    );
}

#[test]
fn the_voice_launcher_tabs_keep_their_places() {
    let registry = registry();
    let ids: Vec<&str> = registry.all().map(|runner| runner.row().id).collect();
    let voice = ["personaplex", "lfm-audio", "step-audio2", "qwen3-omni", "qwen3-tts", "voice-clone", "minicpm-omni"];
    assert!(ids.windows(voice.len()).any(|tabs| tabs == voice), "voice tabs in the editor's order: {ids:?}");
}

#[test]
fn inferssd_reserves_the_card_it_is_given_whole() {
    let registry = registry();
    let runner = registry.get("inferssd");
    let gpus = [json!({"index": 0}), json!({"index": 1})];
    let pinned = runner.vram_reservation(&config(&[("MODEL_FILE", Q8), ("ENV", "CUDA_VISIBLE_DEVICES=1")]), &gpus).unwrap();
    assert_eq!(
        (pinned["device"].clone(), pinned["reserveMiB"].clone(), pinned["who"].clone()),
        (json!(1), json!(31744), json!("InferSSD"))
    );
    assert_eq!(
        runner.vram_reservation(&config(&[("MODEL_FILE", Q8)]), &gpus).unwrap()["device"],
        json!(0),
        "unpinned: the first card"
    );
    assert_eq!(
        runner.vram_reservation(&config(&[("ENV", "CUDA_VISIBLE_DEVICES=2")]), &gpus),
        None,
        "negative: a card the machine lacks"
    );
    assert_eq!(runner.vram_plan(), json!({"fixedMiB": 31744}));
}

#[test]
fn inferssd_keeps_its_expert_cache_in_the_machine_s_memory() {
    let registry = registry();
    let keeps = |id: &str| (registry.get(id).keeps_ram(), registry.get(id).as_json()["keepsRam"].clone());
    assert_eq!(
        keeps("inferssd"),
        (true, json!(true)),
        "issue #138: it keeps the experts it uses most in RAM, so its processes' RSS is its own piece of the RAM the machine uses — \
         the page drew its 50.6 GB as the system's"
    );
    assert_eq!(keeps("basalt"), (true, json!(true)), "Basalt's resident experts, said by its row as well");
    assert_eq!(
        keeps("personaplex"),
        (false, json!(false)),
        "negative: a launcher whose script keeps nothing in RAM says so — the same family, its own row"
    );
    assert_eq!(
        keeps("llama-server"),
        (false, json!(false)),
        "negative: llama.cpp maps its model file: its RSS is no piece of the RAM"
    );
}

#[test]
fn inferssd_takes_the_free_ram_less_what_it_leaves_the_system() {
    let registry = registry();
    let plan = |id: &str| registry.get(id).as_json().get("ramPlan").cloned();
    assert_eq!(
        plan("inferssd"),
        Some(json!({"takesFree": true, "reserveMiB": 512, "floorMiB": 512})),
        "issue #144: its launcher takes the machine's free RAM at its start less 512 MiB and refuses when that leaves it no more than 512 — \
         the machine page lays its estimate by that rule, where it said «≈31.0 GB · fits on GPU 1» of an assembly that took 50 GB of RAM"
    );
    assert_eq!(plan("basalt"), None, "negative: Basalt keeps RAM too, but how much nothing here weighs: no rule to lay it by");
    assert_eq!(
        plan("personaplex"),
        None,
        "negative: a launcher that keeps no weights in RAM says no rule, and its row reads as before"
    );
    assert_eq!(plan("llama-server"), None, "negative: llama.cpp's RAM is its plan's, not a rule of its row");
}

#[test]
fn inferssd_passes_the_configured_prefill_batches() {
    let registry = registry();
    let runner = registry.get("inferssd");
    let command = runner.command(&config(&[("MODEL_FILE", Q8), ("BATCH_SIZE", "4096"), ("UBATCH_SIZE", "256")])).unwrap();
    assert!(command.contains("--batch 4096 --ubatch 256"), "{command}");
    let baseline = runner.command(&config(&[("MODEL_FILE", Q8)])).unwrap();
    assert!(baseline.contains("--batch 1024 --ubatch 1024"), "{baseline}");
}

/// Issue #139: an InferSSD assembly's overview had no Speed and no Context tile, while its Talk tab measured 4–6 t/s and its log
/// said `context 32768`. Its window is its line's, not a field's.
#[test]
fn inferssd_counts_its_work_in_tokens_and_its_window_is_its_line_s() {
    let registry = registry();
    let runner = registry.get("inferssd");
    assert!(runner.row().token_context, "a server of llama.cpp's that writes text: the board draws its speed and its window");
    assert_eq!(runner.as_json()["tokenContext"], json!(true), "the browser reads the same row");
    let line = runner.command(&config(&[("MODEL_FILE", Q8)])).unwrap();
    assert!(line.contains("--context 32768"), "{line}");
    assert_eq!(runner.asked_window(&config(&[("MODEL_FILE", Q8)]), Some(1_048_576)), Some(32768));
    assert_eq!(
        runner.asked_window(&config(&[("MODEL_FILE", Q8), ("CTX_SIZE", "4096")]), Some(1_048_576)),
        Some(32768),
        "negative: a CTX_SIZE its config carries is no field of its line"
    );
    assert_eq!(
        registry.get("llama-server").asked_window(&config(&[("CTX_SIZE", "")]), Some(1_048_576)),
        Some(1_048_576),
        "negative: llama.cpp's empty field still asks for the trained window (the owner's rule of 2026-10-26)"
    );
    assert_eq!(
        registry.get("personaplex").asked_window(&config(&[("MODEL_FILE", "p/a/b"), ("CTX_SIZE", "4096")]), Some(9)),
        None,
        "negative: a line that passes no window has none"
    );
    assert!(!registry.get("personaplex").row().token_context, "negative: a voice launcher counts no tokens");
}
