//! What a start asks its machine to hold, part by part: the figures themselves, and what a part that cannot be weighed leaves behind.
//!
//! The figures are the same ones `contract/llama_memory.json` pins the browser's copy to, so a change to one copy answers in both.

use super::{DraftPart, LlamaMemory, MemoryNeed};
use crate::{LlamaRoleFields, RoleWords};
use serde_json::{Value, json};

/// A llama.cpp build on fields, as the rules read its roles.
fn config(raw: Value) -> RoleWords {
    LlamaRoleFields::words(&raw.as_object().cloned().unwrap_or_default())
}

/// A dense model's header, in the words `ModelHeader::runtime_meta` gives: 80 blocks of 8192, 8 key-value heads of 128, trained
/// for 128 thousand tokens.
const DENSE: &str = r#"{
    "architecture": "llama", "blockCount": 80, "embeddingLength": 8192, "contextLength": 131072,
    "headCount": 64, "headCountKv": 8, "keyLength": 128, "valueLength": 128
}"#;

/// The same header as a value.
fn dense() -> Value {
    serde_json::from_str(DENSE).unwrap_or(Value::Null)
}

/// A part read to the whole MiB, which is how the start carries it.
fn mib(said: Option<f64>) -> Option<i64> {
    said.map(|figure| figure.trunc() as i64)
}

#[test]
fn the_cache_is_the_window_the_cell_asked_for() {
    let fields = config(json!({"CTX_SIZE": "4096", "CACHE_TYPE_K": "f16", "CACHE_TYPE_V": "f16"}));
    assert_eq!(
        mib(LlamaMemory::kv_cache_mib(&dense(), &fields)),
        Some(1280),
        "4096 cells of 80·8·128 elements, two of f16 a byte"
    );
    let quantized = config(json!({"CTX_SIZE": "4096", "CACHE_TYPE_K": "q8_0", "CACHE_TYPE_V": "q8_0"}));
    assert_eq!(mib(LlamaMemory::kv_cache_mib(&dense(), &quantized)), Some(680), "q8_0 is 34/32 bytes an element, not 2");
    assert_eq!(
        mib(LlamaMemory::kv_cache_mib(&dense(), &config(json!({"CTX_SIZE": "262144"})))),
        Some(81920),
        "defect-history (#189): a quarter of a million tokens is not a four thousand window — the cache grows with the ask, and \
         the ceiling has to grow with it"
    );
}

#[test]
fn an_asking_that_names_no_window_asks_the_models_own() {
    let asked = mib(LlamaMemory::kv_cache_mib(&dense(), &config(json!({}))));
    assert_eq!(asked, Some(40960), "CTX_SIZE empty is the window the model was trained for, 128 thousand tokens");
    assert_ne!(asked, Some(0), "and not a cell that keeps no cache at all");
    assert_eq!(
        mib(LlamaMemory::kv_cache_mib(&dense(), &config(json!({"CTX_SIZE": "0"})))),
        asked,
        "and «0» is the same asking: the engine takes the field as unset"
    );
}

#[test]
fn a_windowed_model_pays_for_its_window_and_its_recurrent_layers_for_nothing() {
    // The shape of a Gemma-4-like hybrid: 48 blocks, eight of them keeping the whole context with one head of 512, forty a window
    // of 1024 with eight heads of 256. Counting all forty-eight over the whole context is how a cell came to be drawn at a cache
    // ten times the size it holds.
    let meta = json!({
        "blockCount": 48, "embeddingLength": 5376, "contextLength": 262144, "headCount": 32, "headCountKv": 8,
        "slidingWindow": 1024, "slidingWindowLayers": [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
            1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0],
        "keyLengthSwa": 256, "valueLengthSwa": 256, "keyLength": 512, "valueLength": 512
    });
    let fields = config(json!({"CTX_SIZE": "180000", "BATCH_SIZE": "2048", "UBATCH_SIZE": "512"}));
    assert_eq!(
        mib(LlamaMemory::kv_cache_mib(&meta, &fields)),
        Some(23968),
        "the windowed layers pay their window, not the context"
    );
    let whole = mib(LlamaMemory::kv_cache_mib(
        &json!({"blockCount": 48, "embeddingLength": 5376, "contextLength": 262144,
                                                    "headCount": 32, "headCountKv": 8, "keyLength": 512, "valueLength": 512}),
        &fields,
    ));
    assert!(whole > Some(5 * 23968), "counting every layer over the whole context was the over-estimate: {whole:?}");

    // A Qwen3-Next-like hybrid: every fourth block attends, the rest keep a recurrent state and no cache of their own.
    let next = json!({"blockCount": 48, "embeddingLength": 2048, "contextLength": 262144, "headCount": 16, "headCountKv": 2,
                      "keyLength": 256, "valueLength": 256, "fullAttentionInterval": 4, "slidingWindow": 2048});
    let wide = config(json!({"CTX_SIZE": "262144"}));
    assert_eq!(mib(LlamaMemory::kv_cache_mib(&next, &wide)), Some(6144), "three quarters of the layers keep no cache");
    let mut header = next.as_object().cloned().unwrap_or_default();
    header.insert(
        "recurrentLayers".to_string(),
        json!((0..48).map(|index| if (index + 1) % 4 == 0 { 0 } else { 1 }).collect::<Vec<i64>>()),
    );
    assert_eq!(
        mib(LlamaMemory::kv_cache_mib(&Value::Object(header), &wide)),
        Some(6144),
        "and the same again where the file marks its recurrent layers itself"
    );
}

#[test]
fn the_buffers_follow_the_batches_the_cell_asks_for() {
    let fields = config(json!({"BATCH_SIZE": "2048", "UBATCH_SIZE": "512"}));
    assert_eq!(
        mib(LlamaMemory::buffers_mib(&dense(), &fields)),
        Some(1728),
        "the graph of the physical batch over every layer, and the scheduler's of the logical one"
    );
    assert_eq!(mib(LlamaMemory::buffers_mib(&dense(), &config(json!({"BATCH_SIZE": "1024"})))), Some(3264));
    assert_eq!(
        LlamaMemory::buffers_mib(&dense(), &config(json!({}))),
        None,
        "the batches left to the engine: nothing to size by"
    );
    assert_eq!(
        LlamaMemory::buffers_mib(&json!({"blockCount": 80}), &fields),
        None,
        "a header of no width says nothing, and nothing is drawn for it"
    );
}

#[test]
fn the_need_carries_its_parts_and_the_scout_reads_them_back() {
    let fields = config(json!({"CTX_SIZE": "262144", "BATCH_SIZE": "2048", "UBATCH_SIZE": "2048"}));
    let said = MemoryNeed::of_llama(27_545., &dense(), &fields, &None);
    assert!(said.measured(), "a header that speaks of its layers and its width weighs every part");
    assert_eq!((mib(said.kv_mib), mib(said.buffers_mib), said.draft_mib), (Some(81920), Some(6528), Some(0.)));
    assert_eq!(
        mib(said.total_mib()),
        Some(115_993 + 8192),
        "the parts, summed: the weights the machine keeps, the cache, the buffers"
    );
    assert_eq!(MemoryNeed::from_json(&said.to_json()), said, "the start carries the need, the scout reads the same one back");
    let old = MemoryNeed::from_json(&Value::Null);
    assert_eq!((old.weights_mib, old.measured()), (0., false), "a payload of a controller too old to send a need says nothing");
    assert!(!MemoryNeed::promised(1024.).measured(), "weights alone are a promise, not a measurement");

    // The one fallback a scout uses for a start or a record that carries no need — `starts/room.rs` and `cells/survivors.rs` both go through it.
    assert_eq!(
        MemoryNeed::carried(Some(&said.to_json()), 0.),
        said,
        "what the start says of its parts is what its cell ran under"
    );
    let half = MemoryNeed::carried(Some(&json!({"kvMiB": 1024})), 47_104.);
    assert_eq!(
        (half.weights_mib, half.kv_mib),
        (47_104., Some(1024.)),
        "and its weights come from the promise where the need names none"
    );
    let older = MemoryNeed::carried(None, 47_104.);
    assert_eq!((older.weights_mib, older.measured()), (47_104., false), "a start too old to send a need is sized by its promise");
    assert_eq!(MemoryNeed::carried(None, 0.), MemoryNeed::default(), "and a cell that promised nothing asks nothing");
}

/// Issue #618: the conversation cache is a part of the need for every engine — summed with the rest, said on the wire as `cacheMiB`,
/// and read back. A need written before the part was named carries no `cacheMiB` and was whole without it: read as a known nought, so a
/// scout sizes the cell it adopts as the controller that started it did. A null part is a cache nobody weighed, and leaves no sum.
#[test]
fn the_conversation_cache_is_a_part_every_need_carries() {
    let fields = config(json!({"CTX_SIZE": "262144", "BATCH_SIZE": "2048", "UBATCH_SIZE": "2048"}));
    let llama = MemoryNeed::of_llama(27_545., &dense(), &fields, &None);
    assert_eq!(llama.to_json()["cacheMiB"], json!(8192));
    let budget = |value: Value| {
        let mut raw = json!({"CTX_SIZE": "262144", "BATCH_SIZE": "2048", "UBATCH_SIZE": "2048"});
        raw["CACHE_RAM"] = value;
        MemoryNeed::of_llama(27_545., &dense(), &config(raw), &None)
    };
    let disabled = budget(json!(0));
    assert_eq!(disabled.cache_mib, Some(0.));
    assert_eq!(disabled.total_mib(), Some(115_993.));
    let unlimited = budget(json!("-1"));
    assert_eq!(unlimited.cache_mib, None);
    assert_eq!(unlimited.total_mib(), None);
    assert_eq!(unlimited.kv_mib, llama.kv_mib);
    let cached = budget(json!("6144"));
    assert_eq!(mib(cached.total_mib()), Some(115_993 + 6144), "summed with the other parts");
    assert_eq!(cached.to_json()["cacheMiB"], json!(6144));
    assert_eq!(cached.to_json()["weightsMiB"], llama.to_json()["weightsMiB"], "the cache is no weight");
    assert_eq!(MemoryNeed::from_json(&cached.to_json()), cached, "the scout reads back the need the start said");
    let mut before = disabled.to_json();
    before.as_object_mut().unwrap().remove("cacheMiB");
    assert_eq!(MemoryNeed::from_json(&before), disabled, "a need of before the part was named: whole without it");
    let unweighed =
        MemoryNeed::from_json(&json!({"weightsMiB": 1000, "kvMiB": 1, "buffersMiB": 1, "draftMiB": 0, "cacheMiB": null}));
    assert_eq!(unweighed.cache_mib, None, "negative: a null cache is one nobody weighed, not a nought");
    assert!(!unweighed.measured(), "and the need says no sum without it");
    assert_eq!(MemoryNeed::promised(1024.).cache_mib, None, "a runner outside the rules weighs no cache: absence, not nought");
}

#[test]
fn a_silent_header_weighs_nothing() {
    let fields = config(json!({"CTX_SIZE": "32768", "BATCH_SIZE": "2048"}));
    let said = MemoryNeed::of_llama(1024., &json!({"architecture": "qwen2"}), &fields, &None);
    assert_eq!(
        (said.kv_mib, said.buffers_mib),
        (None, None),
        "a header of no blocks and no width says nothing, and says nothing twice"
    );
    assert!(!said.measured());
    assert_eq!(said.total_mib(), None, "a need with a part unwweighed is no sum");
    assert_eq!(said.to_json()["totalMiB"], Value::Null, "and the sum it carries is null, not nought");
    assert!(MemoryNeed::promised(0.).is_empty(), "nothing promised and nothing known is no need at all");
    assert!(!said.is_empty(), "its weights are known whatever the header said");
}

#[test]
fn a_draft_weighs_what_the_machine_holds_of_it() {
    let draft = DraftPart {
        size_mib: Some(1234.),
        layers: 8.,
        expert_bytes: 0.,
        expert_count: 0.,
        gpu_layers: "all".to_string(),
        cpu_moe: false,
    };
    assert_eq!(LlamaMemory::draft_mib(&None), Some(0.), "no draft loaded: nothing asked, a known nought");
    assert_eq!(
        LlamaMemory::draft_mib(&Some(draft.clone())),
        Some(0.),
        "every layer on a card: nothing of it comes to the machine"
    );
    assert_eq!(
        LlamaMemory::draft_mib(&Some(DraftPart { gpu_layers: "0".to_string(), ..draft.clone() })),
        Some(1234.),
        "no layer on a card: the whole file lies in memory"
    );
    let experts = DraftPart {
        gpu_layers: String::new(),
        cpu_moe: true,
        expert_bytes: 1024. * 1024. * 512.,
        expert_count: 64.,
        ..draft.clone()
    };
    assert_eq!(LlamaMemory::draft_mib(&Some(experts)), Some(512.), "its experts stay in memory, the rest lies on the cards");
    assert_eq!(
        LlamaMemory::draft_mib(&Some(DraftPart { gpu_layers: "4".to_string(), ..draft.clone() })),
        None,
        "which of its layers the engine keeps on a card is the engine's own: not known, and never counted as nought"
    );
    assert_eq!(
        LlamaMemory::draft_mib(&Some(DraftPart { size_mib: None, ..draft })),
        None,
        "a draft the library has no row for is not weighed"
    );
}

#[test]
fn train_repeat_a_partial_need_keeps_known_costs_once_after_restart() {
    for cache in [Some(8192.), Some(0.), None] {
        let need = MemoryNeed {
            placed: true,
            weights_mib: 1.,
            draft_mib: Some(13312.),
            kv_mib: Some(256.),
            cache_mib: cache,
            ..Default::default()
        };
        for read in [need, MemoryNeed::carried(Some(&need.to_json()), 1.)] {
            assert_eq!(read.lower_bound_mib(), 13569. + cache.unwrap_or_default());
            assert_eq!(read.total_mib(), None);
        }
    }
}

#[test]
fn resident_experts_are_part_of_the_same_lower_bound_before_and_after_delivery() {
    let partial = MemoryNeed {
        weights_mib: 20480.,
        experts_mib: Some(24576.),
        cache_mib: Some(512.),
        buffers_mib: Some(1331.),
        ..MemoryNeed::default()
    };
    assert_eq!(partial.lower_bound_mib(), 45568.);
    assert_eq!(partial.total_mib(), None);
    let delivered = MemoryNeed::from_json(&partial.to_json());
    assert_eq!(delivered.lower_bound_mib(), partial.lower_bound_mib());
    assert_eq!(delivered.total_mib(), None);
}
