//! The rows the cell editor's picker is built from, over a folder of the test's own: what the list makes of a header, by the values each rule was once
//! caught on. A header is told to the memory of headers, so the list reads it as it would a file's, and no file here has to be a real GGUF.

use super::super::gguf_header::GgufHeader;
use super::*;
use crate::domain::trial_models::ModelKinds;
use crate::tests::{TestApp, TestFolder};
use rules::model_table::TableModel;
use std::sync::Arc;

const Q4: &str = "gemma4-12b-it-GGUF/unsloth/Q4_K_M/gemma4-12b-it-Q4_K_M.gguf";
const Q8: &str = "gemma4-12b-it-GGUF/unsloth/Q8_0/gemma4-12b-it-Q8_0.gguf";
const MMPROJ: &str = "gemma4-12b-it-GGUF/unsloth/Q4_K_M/mmproj-F16.gguf";
const DRAFT: &str = "gemma4-12b-it-GGUF/unsloth/default/mtp-gemma4-12b-it.gguf";
const EMBED: &str = "bge-small-embed/x/Q8_0/bge-small-embed-Q8_0.gguf";
const Q6: &str = "gemma4-12b-it-GGUF/unsloth/Q6_K/gemma4-12b-it-Q6_K.gguf";
const KEYS: &str = GgufHeader::KEYS;
const SIZES: &str = GgufHeader::PART_SIZES;

struct Stand {
    _folder: TestFolder,
    app: Arc<App>,
}

impl Stand {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(&format!("listing-{name}"));
        let app = TestApp::over(&folder.path, &[]);
        Self { _folder: folder, app }
    }

    /// A file of this size, its header saying `said` (nothing, when it is `{}`). Sparse: the size is what the list reads.
    fn put(&self, rel: &str, size: u64, said: &Value) {
        let path = self.app.models_dir().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::File::create(&path).unwrap().set_len(size).unwrap();
        let meta = std::fs::metadata(&path).unwrap();
        self.app.header_memory.remember(&path.to_string_lossy(), meta.mtime(), meta.size() as i64, &Coerce::fields(said));
    }

    fn rows(&self, libraries: &[Value]) -> Rows {
        let rows = ModelListing::of(&self.app).rows(&BuildFields::new(), &Locations::new(libraries, "/h"));
        Rows {
            order: rows.iter().map(|row| Coerce::text(row.get("path"))).collect(),
            by: rows.iter().map(|row| (Coerce::text(row.get("path")), row.clone())).collect(),
        }
    }

    fn told_of_a_library(&self, rel: &str, size: i64, meta: &Value) {
        self.app.library_meta.remember("lib-a", rel, size, &Coerce::fields(meta)).unwrap();
    }
}

/// The rows, as they came and by their path.
struct Rows {
    order: Vec<String>,
    by: BTreeMap<String, Value>,
}

impl Rows {
    fn of_kind(&self, kind: &str) -> Vec<&str> {
        self.order.iter().filter(|path| self.by[path.as_str()]["kind"] == json!(kind)).map(String::as_str).collect()
    }
}

fn library(files: Value) -> Value {
    json!({"id": "lib-a", "name": "NAS", "state": "ok", "path": "/mnt/lib", "files": files})
}

fn gemma(context: i64) -> Value {
    json!({"general.architecture": "gemma3", "gemma3.context_length": context, "gemma3.block_count": 48})
}

/// A header of the architecture Strata's runner claims, `qwen4exp`, at the width `width`, with its window: a Flash-Next pack's at 2560,
/// Unsloth's GGUF of Qwen4-35B-A3B at 2048 (#546).
fn qwen4exp(width: i64) -> Value {
    json!({"general.architecture": "qwen4exp", "qwen4exp.embedding_length": width, "qwen4exp.context_length": 262_144, KEYS: 30})
}

/// The picker's folder of the old table.
fn picker_folder(name: &str) -> Stand {
    let stand = Stand::new(name);
    stand.put(Q4, 4000, &gemma(131_072));
    stand.put(MMPROJ, 300, &json!({}));
    stand.put(Q8, 8000, &gemma(131_072));
    stand.put(DRAFT, 100, &json!({"general.architecture": "gemma3", "gemma3.block_size": 4}));
    stand.put(EMBED, 50, &json!({"general.architecture": "bert", "bert.context_length": 512, "bert.pooling_type": 1}));
    stand.put("vocabs/ggml-vocab-llama.gguf", 10, &json!({}));
    stand
}

#[test]
fn models_come_first_then_what_goes_with_them_and_a_vocabulary_is_no_row() {
    let got = picker_folder("order").rows(&[]);
    assert_eq!(got.order, [EMBED, Q4, Q8, MMPROJ, DRAFT]);
    assert_eq!(got.by[EMBED]["kind"], json!("model"));
    assert_eq!((&got.by[MMPROJ]["kind"], &got.by[DRAFT]["kind"]), (&json!("mmproj"), &json!("draft")));
}

#[test]
fn a_model_is_offered_its_folders_companions_then_defaults_then_its_sisters() {
    let got = picker_folder("companions").rows(&[]);
    let q4 = &got.by[Q4];
    assert_eq!((&q4["compatibleMmprojs"], &q4["suggestedMmproj"]), (&json!([MMPROJ]), &json!(MMPROJ)));
    assert_eq!(
        (&q4["compatibleDrafts"], &q4["suggestedDraft"]),
        (&json!([DRAFT]), &json!(DRAFT)),
        "from the default folder beside it"
    );
    assert_eq!(q4["capability"], json!("vision_likely"), "a projector means it sees");
    let q8 = &got.by[Q8];
    assert_eq!(
        (&q8["compatibleMmprojs"], &q8["suggestedDraft"]),
        (&json!([MMPROJ]), &json!(DRAFT)),
        "another quant takes them from its sister and default"
    );
    assert!(
        got.by[MMPROJ].get("compatibleDrafts").is_none() && got.by[DRAFT].get("compatibleDrafts").is_none(),
        "a companion has no list"
    );
}

#[test]
fn a_row_says_its_family_its_window_its_freshness_and_its_size() {
    let stand = picker_folder("facts");
    let local = stand.app.models_dir().join(Q4);
    let report = json!({"checkedAt": 1, "keys": "path", "repos": {"unsloth/gemma4-12b-it-GGUF": {"files": {Q4: {"state": "size", "localPath": local.to_string_lossy(), "remoteSize": 5, "remoteDate": "2030-01-01"}}}}});
    stand.app.admin.saving(|doc| doc.insert("modelFreshness".to_string(), report));
    let got = stand.rows(&[]);
    let q4 = &got.by[Q4];
    assert_eq!((&q4["detectedFamily"], &q4["hasMtpBuiltin"]), (&json!("gemma4"), &json!(false)));
    assert!(
        q4["advice"].as_array().unwrap().contains(&json!(["--cache-type-k", "q8_0"])),
        "the family's advice, in flags (#651): {}",
        q4["advice"]
    );
    assert_eq!(
        (&q4["fresh"], &q4["ggufMeta"]["contextLength"], &q4["ggufMeta"]["architecture"], &q4["size"]),
        (&json!("size"), &json!(131_072), &json!("gemma3"), &json!(4000))
    );
    assert_eq!(got.by[Q8]["fresh"], json!(""), "not in the report is not checked, and not matches");
    assert_eq!(got.by[MMPROJ]["fresh"], json!(""));
}

#[test]
fn an_embedding_model_is_known_by_its_name_or_its_pooling_and_a_speech_model_by_its_variant() {
    let got = picker_folder("embed").rows(&[]);
    assert_eq!(
        (&got.by[EMBED]["capability"], &got.by[EMBED]["detectedFamily"]),
        (&json!("embedding_likely"), &json!("embedding"))
    );
    assert_eq!(
        got.by[EMBED]["advice"],
        json!([["--embeddings"], ["--pooling", "mean"], ["--ctx-size", "512"]]),
        "the pooling its header says, the window it was trained for"
    );
    let stand = Stand::new("speech");
    stand.put("Named-embed/x/Q8/named.gguf", 1, &json!({}));
    stand.put("Pooled/x/Q8/p.gguf", 1, &json!({"general.architecture": "qwen3", "qwen3.pooling_type": 3}));
    stand.put(
        "Giga-GGUF/x/Q8_0/giga-Q8_0.gguf",
        7,
        &json!({"general.architecture": "gigaam", "stt.variant": "gigaam-v3-e2e-rnnt", KEYS: 20}),
    );
    stand.put("Plain/x/Q8/embedded-Q8.gguf", 1, &json!({"general.architecture": "llama", "llama.context_length": 8192}));
    let got = stand.rows(&[]);
    assert_eq!(got.by["Named-embed/x/Q8/named.gguf"]["capability"], json!("embedding_likely"));
    assert_eq!(
        (&got.by["Pooled/x/Q8/p.gguf"]["capability"], &got.by["Pooled/x/Q8/p.gguf"]["advice"][1]),
        (&json!("embedding_likely"), &json!(["--pooling", "last"]))
    );
    assert_eq!(
        (
            &got.by["Giga-GGUF/x/Q8_0/giga-Q8_0.gguf"]["capability"],
            &got.by["Giga-GGUF/x/Q8_0/giga-Q8_0.gguf"]["detectedFamily"],
            &got.by["Giga-GGUF/x/Q8_0/giga-Q8_0.gguf"]["advice"]
        ),
        (&json!("asr"), &json!("asr"), &json!([]))
    );
    assert_eq!(got.by["Plain/x/Q8/embedded-Q8.gguf"]["capability"], json!("text"), "a word that only begins like it is no hint");
}

#[test]
fn a_projector_goes_by_its_header_and_the_name_alone_where_no_header_says() {
    let stand = Stand::new("projector");
    let cpm = "MiniCPM-o-x/openbmb/";
    let (vision, projector) =
        (format!("{cpm}F16/MiniCPM-o-x-vision-F16.gguf"), format!("{cpm}default/MiniCPM-o-x-projector-F16.gguf"));
    let model = format!("{cpm}Q4_K_M/MiniCPM-o-x-Q4_K_M.gguf");
    stand.put(&model, 5000, &json!({"general.architecture": "llama"}));
    stand.put(&projector, 15, &json!({"general.architecture": "projector"}));
    stand.put(&vision, 1100, &json!({"general.architecture": "clip"}));
    stand.put(&format!("{cpm}F16/MiniCPM-o-x-audio-F16.gguf"), 660, &json!({"general.architecture": "whisper"}));
    stand.put("Llava/a/Q4/llava-Q4.gguf", 4000, &json!({"general.architecture": "llama"}));
    stand.put("Llava/a/Q4/llava-projector-f16.gguf", 600, &json!({"general.architecture": "clip"}));
    stand.told_of_a_library("Moved/a/Q4/seen-projector.gguf", 8, &json!({"architecture": "projector"}));
    let got = stand.rows(&[library(json!([
        {"path": "Moved/a/Q4/moved-Q4.gguf", "size": 70, "mtime": 5},
        {"path": "Moved/a/Q4/moved-projector.gguf", "size": 7, "mtime": 5},
        {"path": "Moved/a/Q4/seen-projector.gguf", "size": 8, "mtime": 5}
    ]))]);
    assert_eq!(got.by[&vision]["kind"], json!("mmproj"), "architecture clip is a projector though its name says nothing of it");
    assert!(!got.by.contains_key(&projector), "named a projector, architecture projector: no projector and no model");
    assert_eq!(
        (&got.by[&model]["compatibleMmprojs"], &got.by[&model]["suggestedMmproj"]),
        (&json!([vision]), &json!(vision)),
        "a cell that took the other died on it"
    );
    assert_eq!(
        got.by[&format!("{cpm}F16/MiniCPM-o-x-audio-F16.gguf")]["kind"],
        json!("model"),
        "a header not read through says nothing against it"
    );
    assert_eq!(
        (&got.by["Llava/a/Q4/llava-projector-f16.gguf"]["kind"], &got.by["Llava/a/Q4/llava-Q4.gguf"]["suggestedMmproj"]),
        (&json!("mmproj"), &json!("Llava/a/Q4/llava-projector-f16.gguf")),
        "a header that agrees with the name"
    );
    assert_eq!(
        got.by["Moved/a/Q4/moved-projector.gguf"]["kind"],
        json!("mmproj"),
        "a library's file with no header: the name is the whole answer"
    );
    assert!(!got.by.contains_key("Moved/a/Q4/seen-projector.gguf"), "a remembered header that is no clip: not in the list");
}

#[test]
fn drafts_are_offered_own_folder_then_default_then_sisters_and_the_first_suggested() {
    let stand = Stand::new("draft-order");
    for (rel, size) in [
        ("Gem/b/Q5_K_M/gem-Q5_K_M.gguf", 8000),
        ("Gem/b/Q5_K_M/mtp-own.gguf", 10),
        ("Gem/b/default/mtp-default.gguf", 10),
        ("Gem/b/Q8_0/gem-Q8_0.gguf", 12000),
        ("Gem/b/Q8_0/mtp-sibling.gguf", 10),
    ] {
        stand.put(rel, size, &json!({}));
    }
    let got = stand.rows(&[]);
    let q5 = &got.by["Gem/b/Q5_K_M/gem-Q5_K_M.gguf"];
    assert_eq!(
        q5["compatibleDrafts"],
        json!(["Gem/b/Q5_K_M/mtp-own.gguf", "Gem/b/default/mtp-default.gguf", "Gem/b/Q8_0/mtp-sibling.gguf"])
    );
    assert_eq!(q5["suggestedDraft"], json!("Gem/b/Q5_K_M/mtp-own.gguf"));
    assert_eq!(
        got.by["Gem/b/Q8_0/gem-Q8_0.gguf"]["compatibleDrafts"],
        json!(["Gem/b/Q8_0/mtp-sibling.gguf", "Gem/b/default/mtp-default.gguf", "Gem/b/Q5_K_M/mtp-own.gguf"]),
        "another quant: its own folder first"
    );
}

/// The folder and the library of the drafts made for an architecture.
fn drafts_by_architecture(name: &str) -> (Stand, Vec<Value>) {
    let stand = Stand::new(name);
    let exp = json!({"general.architecture": "qwen4exp"});
    let exp_mtp = json!({"general.architecture": "qwen4exp-mtp"});
    stand.put(ORIG, 10, &exp);
    stand.put(ORIG_MTP, 10, &exp_mtp);
    stand.put(CODER, 10, &exp);
    stand.put(SWIFT, 10, &exp);
    stand.put(SWIFT_MTP, 10, &exp_mtp);
    stand.put(GEM, 10, &json!({"general.architecture": "gemma3"}));
    stand.put(PI, 10, &json!({"general.architecture": "qwen35"}));
    stand.put(PI_MTP, 10, &json!({"general.architecture": "qwen35"}));
    for rel in more() {
        stand.put(&rel, 10, &exp_mtp);
    }
    stand.told_of_a_library(LIB, 70, &json!({"architecture": "qwen4exp"}));
    stand.told_of_a_library(LIB_MTP, 8, &json!({"architecture": "qwen4exp-mtp"}));
    stand.told_of_a_library(ODD, 8, &json!({"architecture": "-mtp"}));
    let libraries = vec![library(json!([
        {"path": LIB, "size": 70, "mtime": 5}, {"path": LIB_MTP, "size": 8, "mtime": 5}, {"path": LIB_BARE, "size": 9, "mtime": 5},
        {"path": ODD, "size": 8, "mtime": 5}, {"path": NOHDR, "size": 70, "mtime": 5}
    ]))];
    (stand, libraries)
}

const ORIG: &str = "Orig-GGUF/ista/IQ2_XS/orig-IQ2_XS-00001-of-00002.gguf";
const ORIG_MTP: &str = "Orig-GGUF/ista/IQ2_XS/mtp-q2_0.gguf";
const CODER: &str = "Coder-GGUF/ista/IQ1_M/coder-IQ1_M-00001-of-00002.gguf";
const SWIFT: &str = "Swift-GGUF/uki/IQ3_XXS/swift-IQ3_XXS-00001-of-00002.gguf";
const SWIFT_MTP: &str = "Swift-GGUF/uki/IQ3_XXS/mtp-swift-own.gguf";
const GEM: &str = "Gem/b/Q5_K_M/gem-Q5_K_M.gguf";
const PI: &str = "Pi/c/Q4/pi-Q4_0.gguf";
const PI_MTP: &str = "Pi/c/default/mtp-pi.gguf";
const LIB: &str = "Lib-GGUF/x/IQ3_S/lib-IQ3_S-00001-of-00002.gguf";
const LIB_MTP: &str = "Lib-GGUF/x/IQ3_S/mtp-lib.gguf";
const LIB_BARE: &str = "Bare-GGUF/y/default/mtp-unknown.gguf";
const ODD: &str = "Odd-GGUF/o/default/mtp-odd.gguf";
const NOHDR: &str = "Nohdr-GGUF/n/Q4/nohdr-Q4.gguf";

fn more() -> Vec<String> {
    (1..=4).map(|number| format!("Z{number}-GGUF/z/q/mtp-z{number}.gguf")).collect()
}

#[test]
fn a_pack_with_no_draft_is_offered_those_made_for_its_architecture_at_most_five() {
    let (stand, libraries) = drafts_by_architecture("drafts-coder");
    let got = stand.rows(&libraries);
    let more = more();
    let coder = &got.by[CODER];
    assert_eq!(
        coder["compatibleDrafts"],
        json!([LIB_MTP, ORIG_MTP, SWIFT_MTP, more[0], more[1]]),
        "wherever they lie, in the list's order, five of the seven"
    );
    assert_eq!(coder["suggestedDraft"], json!(LIB_MTP));
}

#[test]
fn a_packs_own_folder_comes_first_and_none_is_offered_twice() {
    let (stand, libraries) = drafts_by_architecture("drafts-own");
    let got = stand.rows(&libraries);
    let more = more();
    assert_eq!(got.by[SWIFT]["compatibleDrafts"], json!([SWIFT_MTP, LIB_MTP, ORIG_MTP, more[0], more[1]]));
    assert_eq!(got.by[SWIFT]["suggestedDraft"], json!(SWIFT_MTP));
    assert_eq!(
        got.by[ORIG]["compatibleDrafts"],
        json!([ORIG_MTP, LIB_MTP, SWIFT_MTP, more[0], more[1]]),
        "the original's own stays its suggestion"
    );
    assert_eq!(
        got.by[LIB]["compatibleDrafts"],
        json!([LIB_MTP, ORIG_MTP, SWIFT_MTP, more[0], more[1]]),
        "a pack only a library holds, by its remembered header"
    );
}

#[test]
fn a_draft_pairs_with_no_model_of_another_architecture_or_of_none_at_all() {
    let (stand, libraries) = drafts_by_architecture("drafts-negative");
    let got = stand.rows(&libraries);
    assert_eq!(got.by[NOHDR]["compatibleDrafts"], json!([]), "a header never read takes no draft that names no architecture");
    assert_eq!(
        got.by[GEM]["compatibleDrafts"],
        json!([]),
        "a llama.cpp model of another architecture is offered none of Strata's"
    );
    assert_eq!(got.by[GEM]["suggestedDraft"], json!(""));
    let coder = got.by[CODER]["compatibleDrafts"].as_array().unwrap();
    assert!(
        !coder.contains(&json!(ODD)) && !coder.contains(&json!(LIB_BARE)) && !coder.contains(&json!(PI_MTP)),
        "`-mtp` alone, a header never read, llama.cpp's own kind: {coder:?}"
    );
    assert_eq!(got.by[PI]["compatibleDrafts"], json!([PI_MTP]), "that one stays its folder's");
    assert!(got.by[ORIG_MTP].get("compatibleDrafts").is_none());
    assert_eq!(
        got.by[ORIG_MTP]["ggufMeta"]["architecture"],
        json!("qwen4exp-mtp"),
        "the draft's own header is in its row: its depth comes from it"
    );
}

#[test]
fn strata_drafts_require_packed_tensors_and_the_models_architecture() {
    let stand = Stand::new("strata-draft-format");
    let model = "Qwen3.8-Flash-Next-GGUF/unsloth/Q4_K_XL/Flash-Next-Q4_K_XL.gguf";
    let own = "Qwen3.8-Flash-Next-GGUF/unsloth/Q4_K_XL/mtp-not-packed.gguf";
    let default = "Qwen3.8-Flash-Next-GGUF/unsloth/default/mtp-Qwen3.8-Flash-Next-Q4_K_M.gguf";
    let sibling = "Qwen3.8-Flash-Next-GGUF/unsloth/Q8_0/mtp-q2_0.gguf";
    let packed = "Original/ista/IQ2_XS/packed-layer.gguf";
    let exp = json!({"general.architecture": "qwen4exp"});
    let exp_mtp = json!({"general.architecture": "qwen4exp-mtp"});
    stand.put(model, 10, &exp);
    stand.put(own, 10, &exp_mtp);
    stand.put(default, 10, &json!({"general.architecture": "qwen35"}));
    stand.put(sibling, 10, &json!({"general.architecture": "other-mtp", "caravan.strata_packed_mtp": true}));
    stand.put(
        ORIG_MTP,
        10,
        &json!({"general.architecture": "qwen4exp-mtp", "caravan.strata_packed_mtp": true, "caravan.fits": false}),
    );
    stand.put(SWIFT_MTP, 10, &exp_mtp);
    let without = stand.rows(&[]);
    assert_eq!(without.by[model]["compatibleDrafts"], json!([own, default, sibling, ORIG_MTP, SWIFT_MTP]));
    assert!(without.by[model].get("compatibleStrataDrafts").is_none());

    stand.told_of_a_library(packed, 8, &json!({"architecture": "qwen4exp-mtp", "strataPackedMtp": true}));
    let with = stand.rows(&[library(json!([{"path": packed, "size": 8, "mtime": 5}]))]);
    assert_eq!(with.by[model]["compatibleStrataDrafts"], json!([packed]));
    assert_eq!(with.by[packed]["kind"], json!("draft"));
}

fn library_rows(name: &str, models_dir_there: bool) -> Rows {
    let stand = picker_folder(name);
    stand.told_of_a_library(Q6, 6000, &json!({"architecture": "gemma3", "contextLength": 131_072}));
    if !models_dir_there {
        std::fs::remove_dir_all(stand.app.models_dir()).unwrap();
    }
    let libraries = [
        library(json!([
            {"path": Q6, "size": 6000, "mtime": 1_700_000_000},
            {"path": "gemma4-12b-it-GGUF/unsloth/Q6_K/mmproj-BF16.gguf", "size": 600, "mtime": 1_700_000_000},
            {"path": Q4, "size": 4000, "mtime": 1},
            {"path": "vocabs/ggml-vocab-qwen.gguf", "size": 5, "mtime": 1},
            {"path": "Moved/a/Q4/moved-Q4.gguf", "size": 70, "mtime": 5}
        ])),
        json!({"id": "lib-b", "name": "Old", "state": "not-mounted", "path": "/mnt/old", "files": [{"path": "Gone/g/Q4/g.gguf", "size": 9, "mtime": 1}]}),
    ];
    stand.rows(&libraries)
}

#[test]
fn a_librarys_file_stands_among_its_neighbours_and_says_where_it_is() {
    let got = library_rows("library-rows", true);
    assert_eq!(got.of_kind("model"), ["Moved/a/Q4/moved-Q4.gguf", EMBED, Q4, Q6, Q8], "in its place, and not at the tail");
    let q6 = &got.by[Q6];
    assert_eq!(
        (&q6["kind"], &q6["libraryOnly"], &q6["store"], &q6["size"], &q6["mtime"]),
        (&json!("model"), &json!(true), &json!({"id": "lib-a", "name": "NAS"}), &json!(6000), &json!(1_700_000_000))
    );
    assert_eq!(
        q6["ggufMeta"],
        json!({"architecture": "gemma3", "contextLength": 131_072}),
        "remembered, not read over the network"
    );
    assert_eq!(
        (&q6["suggestedMmproj"], &q6["suggestedDraft"], &q6["detectedFamily"]),
        (&json!("gemma4-12b-it-GGUF/unsloth/Q6_K/mmproj-BF16.gguf"), &json!(DRAFT), &json!("gemma4")),
        "companions from the library and from this disk"
    );
    assert_eq!(
        got.by["gemma4-12b-it-GGUF/unsloth/Q6_K/mmproj-BF16.gguf"]["libraryOnly"],
        json!(true),
        "a companion from a library is marked too"
    );
    assert_eq!(
        (&got.by["Moved/a/Q4/moved-Q4.gguf"]["ggufMeta"], &got.by["Moved/a/Q4/moved-Q4.gguf"]["libraryOnly"]),
        (&json!({}), &json!(true)),
        "no facts for a file that came some other way, and none made up"
    );
}

#[test]
fn a_file_in_both_places_is_this_disks_row_and_a_library_not_there_holds_nothing() {
    let got = library_rows("library-both", true);
    let q4 = &got.by[Q4];
    assert!(q4.get("libraryOnly").is_none() && q4.get("store").is_none(), "{q4}");
    assert_eq!(q4["size"], json!(4000));
    assert!(!got.by.contains_key("vocabs/ggml-vocab-qwen.gguf"), "a library's vocabulary is no model");
    assert!(!got.by.contains_key("Gone/g/Q4/g.gguf"), "a library that is not mounted: its last list is a guess");
}

#[test]
fn with_no_models_folder_a_librarys_models_are_still_listed_and_with_neither_there_is_no_list() {
    let got = library_rows("library-no-folder", false);
    assert_eq!(got.of_kind("model"), ["Moved/a/Q4/moved-Q4.gguf", Q4, Q6]);
    let stand = Stand::new("no-folder");
    std::fs::remove_dir_all(stand.app.models_dir()).unwrap();
    assert!(stand.rows(&[]).order.is_empty(), "no folder and no library: an empty list, and no error");
}

const GIB: u64 = 1 << 30;

fn split_stand(name: &str) -> (Stand, Vec<Value>) {
    let stand = Stand::new(name);
    for (rel, size) in [
        ("Big-GGUF/x/Q4_K_M/Big-Q4_K_M-00001-of-00003.gguf", 1 << 20),
        ("Big-GGUF/x/Q4_K_M/Big-Q4_K_M-00002-of-00003.gguf", 40 * GIB),
        ("Big-GGUF/x/Q4_K_M/Big-Q4_K_M-00003-of-00003.gguf", 40 * GIB),
        ("Half-GGUF/x/Q8_0/Half-Q8_0-00001-of-00002.gguf", 500),
        ("Other-GGUF/x/Q4_K_M/Big-Q4_K_M-00001-of-00003.gguf", 70),
        ("Whole-GGUF/x/Q4_K_M/Whole-Q4_K_M.gguf", 900),
        ("One-GGUF/x/Q8_0/One-Q8_0-00001-of-00001.gguf", 11),
        ("Mixed-GGUF/x/Q4/Mixed-Q4-00001-of-00003.gguf", 100),
        ("Mixed-GGUF/x/Q4/Mixed-Q4-00002-of-00003.gguf", 200),
    ] {
        stand.put(rel, size, &json!({}));
    }
    let libraries = vec![library(json!([{"path": "Mixed-GGUF/x/Q4/Mixed-Q4-00003-of-00003.gguf", "size": 2000, "mtime": 1}]))];
    (stand, libraries)
}

/// `(size, parts, partsFound)` of a row.
fn facts(got: &Rows, rel: &str) -> (Value, Option<Value>, Option<Value>) {
    let row = &got.by[rel];
    (row["size"].clone(), row.get("parts").cloned(), row.get("partsFound").cloned())
}

#[test]
fn a_split_models_first_part_is_the_row_of_the_whole_model() {
    let (stand, libraries) = split_stand("split-whole");
    let got = stand.rows(&libraries);
    let first = "Big-GGUF/x/Q4_K_M/Big-Q4_K_M-00001-of-00003.gguf";
    let whole = (1 << 20) + 80 * GIB;
    assert_eq!(
        facts(&got, first),
        (json!(whole), Some(json!(3)), Some(json!(3))),
        "a part of one header read as a model of 0.01 GB; two parts of one size are two"
    );
    assert_eq!(got.by[first]["sizeGb"], json!(80.0));
    for part in ["00002", "00003"] {
        let rel = format!("Big-GGUF/x/Q4_K_M/Big-Q4_K_M-{part}-of-00003.gguf");
        assert_eq!(facts(&got, &rel), (json!(40 * GIB), None, None), "the later parts: their own size and no word of parts");
        assert_eq!(got.by[&rel]["sizeGb"], json!(40.0));
    }
}

#[test]
fn a_part_that_has_not_come_is_named_and_a_model_short_of_one_is_not_drawn_whole() {
    let (stand, libraries) = split_stand("split-half");
    let got = stand.rows(&libraries);
    assert_eq!(facts(&got, "Half-GGUF/x/Q8_0/Half-Q8_0-00001-of-00002.gguf"), (json!(500), Some(json!(2)), Some(json!(1))));
}

#[test]
fn the_same_name_in_another_folder_is_another_model_and_a_whole_file_says_no_parts() {
    let (stand, libraries) = split_stand("split-other");
    let got = stand.rows(&libraries);
    assert_eq!(
        facts(&got, "Other-GGUF/x/Q4_K_M/Big-Q4_K_M-00001-of-00003.gguf"),
        (json!(70), Some(json!(3)), Some(json!(1))),
        "the parts of two folders do not add"
    );
    assert_eq!(facts(&got, "Whole-GGUF/x/Q4_K_M/Whole-Q4_K_M.gguf"), (json!(900), None, None));
    assert_eq!(
        facts(&got, "One-GGUF/x/Q8_0/One-Q8_0-00001-of-00001.gguf"),
        (json!(11), Some(json!(1)), Some(json!(1))),
        "part one of one"
    );
}

#[test]
fn a_part_in_a_library_counts_and_the_model_is_whole() {
    let (stand, libraries) = split_stand("split-library");
    let got = stand.rows(&libraries);
    assert_eq!(facts(&got, "Mixed-GGUF/x/Q4/Mixed-Q4-00001-of-00003.gguf"), (json!(2300), Some(json!(3)), Some(json!(3))));
}

/// The ISTA-DASLab set of the issue #213 measurement: its name says six parts, the library holds the five the runner brings.
fn runner_rule_stand(name: &str, parts: &[u32]) -> Stand {
    let stand = Stand::new(name);
    for index in parts {
        stand.put(
            &format!("DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ2_XS/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ2_XS-{index:05}-of-00006.gguf"),
            100,
            &json!({}),
        );
    }
    stand
}

const SIX_NAMED: &str =
    "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ2_XS/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ2_XS-00001-of-00006.gguf";

#[test]
fn a_set_is_whole_by_the_runners_rule_not_by_the_name_and_short_of_the_rule_is_short() {
    // Issue #213: five parts of a set named six is the WHOLE set — the sixth does not exist (the Engram, named apart), and the
    // runner knows it (`strata-ds` parts_brought, the rule a start reads). The listing counted the name alone and drew «?» on
    // the whole set forever; the count is the runner's answer now, not a table of the listing's own.
    let stand = runner_rule_stand("split-runner-whole", &[1, 2, 3, 4, 5]);
    let got = stand.rows(&[]);
    assert_eq!(stand.app.runners.get("strata-ds").parts_brought("MODEL_FILE", SIX_NAMED), Some(5), "the rule the listing asks");
    assert_eq!(facts(&got, SIX_NAMED), (json!(500), Some(json!(5)), Some(json!(5))), "whole by the rule: its size, five of five");
    let short = runner_rule_stand("split-runner-short", &[1, 2, 3, 4]).rows(&[]);
    assert_eq!(facts(&short, SIX_NAMED), (json!(400), Some(json!(5)), Some(json!(4))), "four of the five the rule brings: short");
    let hole = runner_rule_stand("split-runner-hole", &[1, 2, 3, 4, 6]).rows(&[]);
    assert_eq!(
        facts(&hole, SIX_NAMED),
        (json!(500), Some(json!(5)), Some(json!(4))),
        "a sister beyond the rule is no part of it: parts one to four and six lack the fifth the start brings"
    );
}

#[test]
fn a_set_no_runner_has_a_rule_for_is_counted_by_its_name_as_before() {
    let stand = Stand::new("split-no-rule");
    // The honest part of nine of the same measurement: strata-ds reads this file as the set's METADATA (one part, a companion),
    // but as a model of its own no runner's rule answers for it — the «?» of the undownloaded eight stays.
    let unsloth = "DeepSeek-V4.1-Flash-1017-GGUF/unsloth/Q8_K_XL/DeepSeek-V4.1-Flash-1017-UD-Q8_K_XL-00001-of-00009.gguf";
    stand.put(unsloth, 5_780_589, &json!({}));
    for index in 1..=4 {
        stand.put(
            &format!("DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ1_M/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-{index:05}-of-00004.gguf"),
            100,
            &json!({}),
        );
    }
    let got = stand.rows(&[]);
    assert_eq!(facts(&got, unsloth), (json!(5_780_589), Some(json!(9)), Some(json!(1))), "the honest part of nine stays short");
    assert_eq!(
        facts(
            &got,
            "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ1_M/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00001-of-00004.gguf"
        ),
        (json!(400), Some(json!(4)), Some(json!(4))),
        "the four-part layout brings every part: no rule, the name's count"
    );
}

fn experts_stand(name: &str) -> (Stand, Vec<Value>) {
    let stand = Stand::new(name);
    let moe = |bytes: i64| json!({"general.architecture": "qwen3moe", "qwen3moe.expert_count": 128, SIZES: {"expert-layers-in-ram":bytes}});
    stand.put("Moe-GGUF/x/Q4/Moe-Q4-00001-of-00003.gguf", 10, &moe(100));
    stand.put("Moe-GGUF/x/Q4/Moe-Q4-00002-of-00003.gguf", 20, &json!({"split.no": 1, SIZES: {"expert-layers-in-ram":2000}}));
    stand.put("Moe-GGUF/x/Q4/Moe-Q4-00003-of-00003.gguf", 30, &json!({"split.no": 2, SIZES: {"expert-layers-in-ram":0}}));
    stand.put("Gap-GGUF/x/Q4/Gap-Q4-00001-of-00002.gguf", 10, &moe(100));
    stand.put("Blind-GGUF/x/Q4/Blind-Q4-00001-of-00002.gguf", 10, &moe(100));
    stand.put("Blind-GGUF/x/Q4/Blind-Q4-00002-of-00002.gguf", 20, &json!({}));
    stand.put("Lib-GGUF/x/Q4/Lib-Q4-00001-of-00002.gguf", 10, &moe(10));
    stand.put("Old-GGUF/x/Q4/Old-Q4-00001-of-00002.gguf", 10, &moe(10));
    stand.put("Solo-GGUF/x/Q4/Solo-Q4.gguf", 50, &moe(777));
    stand.told_of_a_library(
        "Lib-GGUF/x/Q4/Lib-Q4-00002-of-00002.gguf",
        20,
        &json!({"architecture": "", "partSizes":{"expert-layers-in-ram":990}}),
    );
    stand.told_of_a_library("Old-GGUF/x/Q4/Old-Q4-00002-of-00002.gguf", 20, &json!({"architecture": ""}));
    let libraries = vec![library(json!([
        {"path": "Lib-GGUF/x/Q4/Lib-Q4-00002-of-00002.gguf", "size": 20, "mtime": 1},
        {"path": "Old-GGUF/x/Q4/Old-Q4-00002-of-00002.gguf", "size": 20, "mtime": 1}
    ]))];
    (stand, libraries)
}

#[test]
fn the_first_part_says_the_experts_of_all_the_parts_a_part_that_holds_none_counting_as_none() {
    let (stand, libraries) = experts_stand("experts-sum");
    let got = stand.rows(&libraries);
    assert_eq!(
        got.by["Moe-GGUF/x/Q4/Moe-Q4-00001-of-00003.gguf"]["ggufMeta"]["partSizes"]["expert-layers-in-ram"],
        json!(2100),
        "100 + 2000 + 0"
    );
    assert_eq!(
        got.by["Lib-GGUF/x/Q4/Lib-Q4-00001-of-00002.gguf"]["ggufMeta"]["partSizes"]["expert-layers-in-ram"],
        json!(1000),
        "a part in a library by what is remembered: 10 here and 990 there"
    );
    assert_eq!(
        got.by["Solo-GGUF/x/Q4/Solo-Q4.gguf"]["ggufMeta"]["partSizes"]["expert-layers-in-ram"],
        json!(777),
        "a whole file says its own"
    );
}

#[test]
fn part_rows_say_which_file_holds_the_experts_and_the_ngram_table() {
    let stand = Stand::new("split-tensor-classes");
    let first = "Qwen-GGUF/x/Q4/Qwen-Q4-00001-of-00002.gguf";
    let second = "Qwen-GGUF/x/Q4/Qwen-Q4-00002-of-00002.gguf";
    let solo = "Solo-GGUF/x/Q4/Solo-Q4.gguf";
    stand.put(first, 1000, &json!({SIZES: {"expert-layers-in-ram":100}}));
    stand.put(second, 2000, &json!({SIZES: {"expert-layers-in-ram":0,"lazy-mode":500}}));
    stand.put(solo, 3000, &json!({SIZES: {"lazy-mode":700}}));

    let got = stand.rows(&[]);
    assert_eq!(
        got.by[first]["splitParts"],
        json!([
            {"index": 1, "bytes": 1000, "partSizes":{"expert-layers-in-ram":100,"lazy-mode":null}},
            {"index": 2, "bytes": 2000, "partSizes":{"expert-layers-in-ram":0,"lazy-mode":500}},
        ])
    );
    assert_eq!(got.by[solo]["ggufMeta"]["partSizes"]["lazy-mode"], 700);
    assert!(got.by[solo].get("splitParts").is_none());
}

#[test]
fn experts_are_unknown_unless_every_part_is_here_and_said_what_it_holds() {
    let (stand, libraries) = experts_stand("experts-unknown");
    let got = stand.rows(&libraries);
    let experts = |rel: &str| got.by[rel]["ggufMeta"]["partSizes"]["expert-layers-in-ram"].clone();
    assert_eq!(experts("Gap-GGUF/x/Q4/Gap-Q4-00001-of-00002.gguf"), Value::Null, "a part short: not the first part's weight");
    assert_eq!(experts("Blind-GGUF/x/Q4/Blind-Q4-00001-of-00002.gguf"), Value::Null, "the second part's header said nothing");
    assert_eq!(
        experts("Old-GGUF/x/Q4/Old-Q4-00001-of-00002.gguf"),
        Value::Null,
        "remembered before these bytes were: unknown, and not no experts"
    );
}

/// Issue #529: the PLE table of a Qwen4-35B-A3B build — a GGUF of one tensor and seven keys, the architecture `strata-ple` no package
/// claims, no window of its own, as the hub serves it at the revision `engines/strata/qwen4_files.json` pins — is a file its build reads
/// and no engine starts alone: no row of the listing, in its build's folder as anywhere.
#[test]
fn the_ple_table_of_a_qwen4_build_is_no_model_to_launch() {
    let stand = Stand::new("qwen4-ple");
    let ple = json!({"general.architecture": "strata-ple", "general.name": "Qwen4-35B-A3B PLE (IQ4_NL)", KEYS: 7});
    stand.put("Qwen4-35B-A3B-Strata/strata-engine/compact/Qwen4-35B-A3B-PLE-Q4.gguf", 4096, &ple);
    stand.put("Qwen4-PLE/x/Q4/Qwen4-35B-A3B-PLE-Q4.gguf", 4096, &ple);
    stand.put(Q4, 4000, &gemma(131_072));
    assert_eq!(stand.rows(&[]).order, [Q4], "negative: the PLE table is no row, wherever it lies");
}

/// A Qwen4-35B-A3B build of the table Strata's runner carries (`engines/strata/qwen4_files.json`, #529), laid out whole in the stand's
/// library as that table says it: each file of the row `word` in the row's folder, sparse, at the size the table gives it, and no
/// header told — as on a stand of holes, or in a library whose look read none. The table's files, not a list of this test's own (#554).
fn put_build(stand: &Stand, word: &str) -> &'static TableModel {
    let table = stand.app.runners.get("strata").library_table().expect("Strata's runner carries the table of its builds");
    let model = table.rows.iter().find(|model| model.word == word).unwrap_or_else(|| panic!("{word}: no build of the table"));
    for file in &model.place.files {
        let path = stand.app.models_dir().join(&model.place.folder).join(&file.name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::File::create(&path).unwrap().set_len(file.bytes.expect("the table gives each file's size")).unwrap();
    }
    model
}

/// Issue #554: the form did not pick a Qwen4-35B-A3B build. A Strata cell names its build by the build's `.strata` file (#546), an
/// ending no package declares: the walk of the library never found it, and the form's model field said «⚠ not found» of a saved
/// build. Its PLE table, a GGUF of the build's folder, stood in the list as a model of its own wherever its header was not read. The
/// build is one model of the listing, by the file its runner's field names, with its runner and its word, sized by its folder; no
/// projector or draft goes with it, since a start of a build refuses a draft layer. A trial still takes no build: a version of Strata
/// without the Qwen4 program would fail it, and the caravan would close that version for Flash-Next too (epic #527).
#[test]
fn a_whole_qwen4_build_is_one_model_of_the_listing_by_the_file_its_field_names() {
    let stand = Stand::new("qwen4-build");
    let compact = put_build(&stand, "compact");
    let file = format!("{}/Qwen4-35B-A3B-Compact.strata", compact.place.folder);
    let got = stand.rows(&[]);
    let inside = format!("{}/", compact.place.folder);
    let rows: Vec<&String> = got.order.iter().filter(|path| path.starts_with(&inside)).collect();
    assert_eq!(rows, [&file], "one row of the build's folder, its .strata file: the PLE table is no model of its own");
    let row = &got.by[&file];
    let bytes: u64 = compact.place.files.iter().filter_map(|file| file.bytes).sum();
    assert_eq!(
        (&row["kind"], &row["runner"], &row["word"], &row["format"], &row["size"]),
        (&json!("model"), &json!("strata"), &json!("compact"), &json!("strata"), &json!(bytes)),
        "the build of Strata's word, its own format, weighed whole: {row}"
    );
    assert_eq!(
        (&row["compatibleDrafts"], &row["suggestedDraft"], &row["compatibleMmprojs"], &row["suggestedMmproj"]),
        (&json!([]), &json!(""), &json!([]), &json!("")),
        "nothing goes with a build"
    );
    assert_eq!(row["capability"], json!("text"));
    assert_eq!(ModelKinds::of(&stand.app.runners).of_row(row), None, "negative: a trial takes no build");
}

/// Issue #554, the other side: the listing names a build only whole, and nothing else changes. A build a file short is no model (its
/// start would refuse it) and its PLE table is none either, on this disk or a library's; a `.strata` file of no build of the table —
/// Ultra, the MTP draft, the picture encoder — is none; a Flash-Next pack Strata reads, Unsloth's GGUF of Qwen4-35B-A3B and any other
/// GGUF stand as before, of no runner's table.
#[test]
fn a_build_not_whole_and_a_strata_file_of_no_build_are_no_model_and_the_ggufs_stay() {
    let stand = Stand::new("qwen4-build-short");
    let balanced = put_build(&stand, "balanced");
    let last = balanced.place.files.last().unwrap();
    std::fs::remove_file(stand.app.models_dir().join(&balanced.place.folder).join(&last.name)).unwrap();
    let apart = "Qwen4-35B-A3B-Strata/strata-engine/apart";
    for name in ["Qwen4-35B-A3B-Ultra.strata", "Qwen4-35B-A3B-MTP.strata", "Qwen4-35B-A3B-Vision.strata"] {
        stand.put(&format!("{apart}/{name}"), 64, &json!({}));
    }
    let flash = "Qwen3.8-Flash-Next-GGUF/x/IQ2_M/Qwen3.8-Flash-Next-IQ2_M.gguf";
    stand.put(flash, 70, &qwen4exp(2560));
    let unsloth = "Qwen4-35B-A3B-GGUF/unsloth/Q4_K_M/Qwen4-35B-A3B-Q4_K_M.gguf";
    stand.put(unsloth, 60, &qwen4exp(2048));
    stand.put(Q4, 4000, &gemma(131_072));
    let compact = "Qwen4-35B-A3B-Strata/strata-engine/compact/Qwen4-35B-A3B-PLE-Q4.gguf";
    let libraries = vec![library(json!([{"path": compact, "size": 11_520_226_288_i64, "mtime": 1}]))];
    let got = stand.rows(&libraries);
    assert_eq!(got.order, [flash, unsloth, Q4], "the GGUFs alone: no build a file short, no file of it, no .strata of no build");
    for path in &got.order {
        let row = &got.by[path];
        assert_eq!((&row["kind"], &row["format"]), (&json!("model"), &json!("gguf")), "{path}");
        assert!(row.get("runner").is_none() && row.get("word").is_none(), "negative: {path} is of no runner's table");
    }
}

fn loads_alone_stand(name: &str) -> (Stand, Vec<Value>) {
    let stand = Stand::new(name);
    let (lfm, cpm) = ("LFM-Audio-GGUF/x/Q8_0/", "MiniCPM-o-x/openbmb/");
    let window = json!({"general.architecture": "lfm2", "lfm2.context_length": 128_000, KEYS: 30});
    stand.put("Hermes-GGUF/x/default/Hermes.imatrix.gguf", 30, &json!({KEYS: 4}));
    stand.put(&format!("{lfm}lfm-Q8_0.gguf"), 40, &window);
    stand.put(
        &format!("{lfm}vocoder-lfm-Q8_0.gguf"),
        10,
        &json!({"general.architecture": "this model cannot be used as LLM, use it via --model-vocoder in TTS examples", KEYS: 3}),
    );
    stand.put(
        &format!("{lfm}tokenizer-lfm-Q8_0.gguf"),
        5,
        &json!({"general.architecture": "lfm2", "lfm2.context_length": 128_000, KEYS: 29}),
    );
    stand.put(&format!("{cpm}F16/MiniCPM-o-x-audio-F16.gguf"), 20, &json!({"general.architecture": "whisper", KEYS: 13}));
    stand.put(&format!("{cpm}default/flow_matching.gguf"), 9, &json!({"general.architecture": "flow_matching", KEYS: 3}));
    stand.put(&format!("{cpm}default/prompt_cache.gguf"), 3, &json!({KEYS: 7}));
    stand.put(
        "Big-GGUF/x/Q4/Big-Q4-00001-of-00002.gguf",
        50,
        &json!({"general.architecture": "qwen3", "qwen3.context_length": 262_144, KEYS: 40}),
    );
    stand.put("Big-GGUF/x/Q4/Big-Q4-00002-of-00002.gguf", 60, &json!({KEYS: 3}));
    stand.put(
        "Giga-GGUF/x/Q8_0/giga-Q8_0.gguf",
        7,
        &json!({"general.architecture": "gigaam", "stt.variant": "gigaam-v3-e2e-rnnt", KEYS: 20}),
    );
    stand.put("Strata-GGUF/x/IQ2/strata-IQ2.gguf", 70, &json!({"general.architecture": "qwen4exp", KEYS: 30}));
    stand.put("Broken-GGUF/x/Q4/broken-Q4.gguf", 8, &json!({}));
    stand.put("Old-GGUF/x/Q4/old-Q4.gguf", 8, &json!({"general.architecture": "llama"}));
    stand.told_of_a_library(
        "Lib-GGUF/x/default/lib.imatrix.gguf",
        6,
        &json!({"architecture": "", "contextLength": 0, "headerKeys": 4}),
    );
    stand.told_of_a_library(
        "Lib-GGUF/x/Q4/lib-Q4.gguf",
        60,
        &json!({"architecture": "llama", "contextLength": 8192, "headerKeys": 25}),
    );
    let libraries = vec![library(json!([
        {"path": "Lib-GGUF/x/default/lib.imatrix.gguf", "size": 6, "mtime": 1},
        {"path": "Lib-GGUF/x/Q4/lib-Q4.gguf", "size": 60, "mtime": 1},
        {"path": "Lib-GGUF/x/Q4/lib-unread-Q4.gguf", "size": 61, "mtime": 1},
        {"path": "Lib-GGUF/x/Q8_0/tokenizer-lib-Q8_0.gguf", "size": 5, "mtime": 1},
        {"path": "Lib-GGUF/x/Q8_0/vocoder-lib-Q8_0.gguf", "size": 9, "mtime": 1}
    ]))];
    (stand, libraries)
}

#[test]
fn a_file_whose_header_shows_it_is_no_model_of_its_own_is_not_offered() {
    let (stand, libraries) = loads_alone_stand("loads-refused");
    let got = stand.rows(&libraries);
    for rel in [
        "Hermes-GGUF/x/default/Hermes.imatrix.gguf",
        "LFM-Audio-GGUF/x/Q8_0/vocoder-lfm-Q8_0.gguf",
        "MiniCPM-o-x/openbmb/F16/MiniCPM-o-x-audio-F16.gguf",
        "MiniCPM-o-x/openbmb/default/flow_matching.gguf",
        "MiniCPM-o-x/openbmb/default/prompt_cache.gguf",
        "Lib-GGUF/x/default/lib.imatrix.gguf",
    ] {
        assert!(!got.by.contains_key(rel), "{rel}: read through, no window, no speech: the picker offered it as an LLM");
    }
}

#[test]
fn a_model_that_names_its_window_a_later_part_a_speech_model_and_a_claimed_architecture_stay() {
    let (stand, libraries) = loads_alone_stand("loads-stay");
    let got = stand.rows(&libraries);
    for rel in [
        "LFM-Audio-GGUF/x/Q8_0/lfm-Q8_0.gguf",
        "Big-GGUF/x/Q4/Big-Q4-00002-of-00002.gguf",
        "Giga-GGUF/x/Q8_0/giga-Q8_0.gguf",
        "Strata-GGUF/x/IQ2/strata-IQ2.gguf",
        "Lib-GGUF/x/Q4/lib-Q4.gguf",
    ] {
        assert_eq!(got.by[rel]["kind"], json!("model"), "{rel}");
    }
    assert_eq!(got.by["Big-GGUF/x/Q4/Big-Q4-00001-of-00002.gguf"]["parts"], json!(2), "the parts are counted");
}

#[test]
fn a_tokenizer_and_a_vocoder_load_beside_a_model_and_are_never_offered_as_one() {
    // Issue #146: LFM2.5-Audio's tokenizer names lfm2 and a window in its header, as its model does, and was offered as a second Q8_0 to
    // launch; its vocoder was refused only once its header was read. By their names, neither is a row, read or not.
    let (stand, libraries) = loads_alone_stand("loads-beside");
    let got = stand.rows(&libraries);
    for rel in [
        "LFM-Audio-GGUF/x/Q8_0/tokenizer-lfm-Q8_0.gguf",
        "LFM-Audio-GGUF/x/Q8_0/vocoder-lfm-Q8_0.gguf",
        "Lib-GGUF/x/Q8_0/tokenizer-lib-Q8_0.gguf",
        "Lib-GGUF/x/Q8_0/vocoder-lib-Q8_0.gguf",
    ] {
        assert!(!got.by.contains_key(rel), "{rel}: it loads beside a model, and was offered as a model to launch");
    }
    assert_eq!(got.by["LFM-Audio-GGUF/x/Q8_0/lfm-Q8_0.gguf"]["kind"], json!("model"), "negative: the model beside them stays");
    assert_eq!(
        got.by["Lib-GGUF/x/Q4/lib-unread-Q4.gguf"]["kind"],
        json!("model"),
        "negative: an unread file of another name stays"
    );
}

#[test]
fn a_header_nobody_read_through_leaves_the_name_the_whole_answer() {
    let (stand, libraries) = loads_alone_stand("loads-unread");
    let got = stand.rows(&libraries);
    for rel in ["Broken-GGUF/x/Q4/broken-Q4.gguf", "Old-GGUF/x/Q4/old-Q4.gguf", "Lib-GGUF/x/Q4/lib-unread-Q4.gguf"] {
        assert_eq!(got.by[rel]["kind"], json!("model"), "{rel}: nothing is known of it");
    }
    assert_eq!(
        got.by["LFM-Audio-GGUF/x/Q8_0/lfm-Q8_0.gguf"]["ggufMeta"]["headerKeys"],
        json!(30),
        "a row says how many keys its header holds"
    );
    assert_eq!(
        got.by["Broken-GGUF/x/Q4/broken-Q4.gguf"]["ggufMeta"]["headerKeys"],
        Value::Null,
        "none, and not 0, for a header nobody read through"
    );
}

#[test]
fn a_vocabularys_header_is_not_read_for_its_name_said_enough() {
    let stand = Stand::new("vocab-unread");
    let path = stand.app.models_dir().join("x/ggml-vocab-llama.gguf");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"x").unwrap();
    assert!(stand.rows(&[]).order.is_empty());
    let meta = std::fs::metadata(&path).unwrap();
    assert_eq!(
        stand.app.header_memory.recall(&path.to_string_lossy(), meta.mtime(), meta.size() as i64),
        None,
        "a file read is a file remembered"
    );
}

#[test]
fn a_folder_or_a_dead_link_named_like_a_model_is_no_row_and_a_link_to_a_file_is_the_file() {
    let stand = Stand::new("not-there");
    stand.put("Real/x/q/real.gguf", 9, &json!({}));
    let quant = stand.app.models_dir().join("Real/x/q");
    std::fs::create_dir(quant.join("dir.gguf")).unwrap();
    std::fs::write(quant.join("dir.gguf/inner.gguf"), b"x").unwrap();
    std::os::unix::fs::symlink("nowhere.gguf", quant.join("dead.gguf")).unwrap();
    std::os::unix::fs::symlink("real.gguf", quant.join("link.gguf")).unwrap();
    std::fs::write(quant.join("real.gguf.part"), b"x").unwrap();
    let got = stand.rows(&[]);
    assert_eq!(
        got.order,
        ["Real/x/q/dir.gguf/inner.gguf", "Real/x/q/link.gguf", "Real/x/q/real.gguf"],
        "no folder, no dead link, no half-fetched file: a cell would fail on each"
    );
    assert_eq!(got.by["Real/x/q/link.gguf"]["size"], json!(9), "a link weighs what it leads to: a move plants them");
}

#[test]
fn an_mtp_built_in_goes_by_the_top_folders_word_and_not_by_a_word_inside_another() {
    let stand = Stand::new("mtp-builtin");
    for rel in
        ["a-MTP-GGUF/x/q/a.gguf", "b_mtp/x/q/b.gguf", "c-MTP.v2/x/q/c.gguf", "d-MTPX-GGUF/x/q/d.gguf", "e/x-MTP-GGUF/q/e.gguf"]
    {
        stand.put(rel, 1, &json!({}));
    }
    let got = stand.rows(&[]);
    let built_in = |rel: &str| got.by[rel]["hasMtpBuiltin"].clone();
    assert_eq!(
        (built_in("a-MTP-GGUF/x/q/a.gguf"), built_in("b_mtp/x/q/b.gguf"), built_in("c-MTP.v2/x/q/c.gguf")),
        (json!(true), json!(true), json!(true))
    );
    assert_eq!((built_in("d-MTPX-GGUF/x/q/d.gguf"), built_in("e/x-MTP-GGUF/q/e.gguf")), (json!(false), json!(false)));
}

#[test]
fn a_family_is_read_from_the_top_folder() {
    assert_eq!(ModelListing::detect_family("Qwen3.6-27B/x/y.gguf"), "qwen3.6");
    assert_eq!(ModelListing::detect_family("gemma-4-E4B/x.gguf"), "gemma4");
    assert_eq!(ModelListing::detect_family("mistral/x.gguf"), "mistral");
    assert_eq!(ModelListing::detect_family("3dmodel/x.gguf"), "");
    assert_eq!(ModelListing::detect_family(""), "");
}

#[test]
fn a_file_says_its_role() {
    // The words are the page's too: /hf answers with these (#169), and only the library picks from them the ones it lists (`ROWS`).
    assert_eq!(ModelListing::gguf_kind("a/ggml-vocab.gguf", ""), Some("vocab"));
    assert_eq!(ModelListing::gguf_kind("vocabs/a.gguf", ""), Some("vocab"));
    assert_eq!(ModelListing::gguf_kind("a/mtp-q.gguf", ""), Some("draft"));
    assert_eq!(ModelListing::gguf_kind("a/mmproj-x.gguf", ""), Some("mmproj"));
    assert_eq!(ModelListing::gguf_kind("a/x.gguf", "clip"), Some("mmproj"));
    assert_eq!(ModelListing::gguf_kind("a/projector.gguf", ""), Some("mmproj"));
    assert_eq!(ModelListing::gguf_kind("a/projector.gguf", "other"), None);
    assert_eq!(ModelListing::gguf_kind("a/x.gguf", ""), Some("model"));
    // Issue #146: a file that only loads beside a model is no model to launch, whatever its header names — and it is named by its own word.
    for (rel, architecture, word) in [
        ("LFM2.5-Audio-1.5B-GGUF/LiquidAI/Q8_0/tokenizer-LFM2.5-Audio-1.5B-Q8_0.gguf", "lfm2", "tokenizer"),
        ("LFM2.5-Audio-1.5B-GGUF/LiquidAI/Q8_0/tokenizer-LFM2.5-Audio-1.5B-Q8_0.gguf", "", "tokenizer"),
        ("LFM2.5-Audio-1.5B-GGUF/LiquidAI/Q8_0/vocoder-LFM2.5-Audio-1.5B-Q8_0.gguf", "", "vocoder"),
        ("OuteTTS-GGUF/x/F16/WavTokenizer-Large-75-F16.gguf", "wavtokenizer-dec", "tokenizer"),
    ] {
        assert_eq!(ModelListing::gguf_kind(rel, architecture), Some(word), "{rel} ({architecture}): it loads beside a model");
    }
    assert_eq!(
        ModelListing::gguf_kind("LFM2.5-Audio-1.5B-GGUF/LiquidAI/Q8_0/LFM2.5-Audio-1.5B-Q8_0.gguf", "lfm2"),
        Some("model"),
        "negative: the model beside them is a model"
    );
    // Issue #272: the n-gram table Strata reads beside a set is named with «-Engram-» between the model's name and its quant — its own
    // word, never a quant of the set. The library hides it (not in ROWS); /hf shows it by what it is.
    for (rel, architecture, word) in [
        ("DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ4_NL/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf", "", "engram"),
        (
            "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ4_NL/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf",
            "deepseek41",
            "engram",
        ),
        ("x/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf", "", "engram"),
    ] {
        assert_eq!(ModelListing::gguf_kind(rel, architecture), Some(word), "{rel} ({architecture}): the table is no quant");
    }
    assert_eq!(
        ModelListing::gguf_kind("Engram-7B-GGUF/x/Q4_K_M/Engram-7B-Q4_K_M.gguf", ""),
        Some("model"),
        "negative: a model named Engram itself (the word first, no leading dash) is a model, as the MTP rule keeps"
    );
    assert_eq!(
        ModelListing::gguf_kind("Token-7B-GGUF/x/Q4/token-7b-Q4_K_M.gguf", ""),
        Some("model"),
        "negative: a token is no tokenizer"
    );
}

/// Issue #435: the ending of a weight file is a package's word. A format a package added by link declares is walked for, here and in a
/// library, listed as a model and said as the row's format; before the package came, the same files were no models of the library. Every
/// row says its format, a GGUF's and a projector's too.
#[test]
fn a_file_of_a_format_a_package_declares_is_a_model_and_every_row_says_its_format() {
    let stand = picker_folder("declared-format");
    let (here, there) = ("Tile-Model/owner/Q4/model.tile", "Tile-Model/owner/Q8/model.tile");
    stand.put(here, 70, &json!({"general.architecture": "llama", "llama.context_length": 4096}));
    let libraries = [library(json!([{"path": there, "size": 90, "mtime": 1_780_000_000}]))];
    let before = stand.rows(&libraries);
    assert!(!before.by.contains_key(here) && !before.by.contains_key(there), "negative: no package declares the ending yet");
    let fork = crate::domain::runner::LINKED_FORK.replace("formats = [\"gguf\"]", "formats = [\"gguf\", \"tile\"]");
    stand.app.runners.linked(vec![("sierra-fork".to_string(), fork)]);
    let rows = stand.rows(&libraries);
    for rel in [here, there] {
        assert_eq!((&rows.by[rel]["kind"], &rows.by[rel]["format"]), (&json!("model"), &json!("tile")), "{rel}");
    }
    assert_eq!(rows.by[here]["ggufMeta"]["contextLength"], json!(4096), "the facts of its header come with it");
    assert_eq!(
        (&rows.by[Q4]["format"], &rows.by[MMPROJ]["format"]),
        (&json!("gguf"), &json!("gguf")),
        "a GGUF's row says it too"
    );
    stand.app.runners.linked(Vec::new());
}

/// Issue #722: an ending the operator added makes a file a weight the same way a package's word does — a row of kind `model` here, and one
/// in a library the child walked — and the words of a table's folder still stand together: a Qwen4 build does not come apart into its
/// `.strata` file and its PLE table. No word is the rule of before, when a `.strata` of no build was nobody's model.
#[test]
fn an_ending_the_operator_added_makes_a_strata_file_a_model_here_and_in_a_library_and_keeps_a_build_whole() {
    let stand = Stand::new("spoken-ending");
    let here = "Hy4-Flash-Strata/strata-engine/Hy4-Flash-SQ-64.strata";
    let there = "Hy4-Flash-Strata/strata-engine/Hy4-Flash-Vision.strata";
    stand.put(here, 62_030_467_072, &json!({}));
    let build = put_build(&stand, "compact");
    let libraries = [library(json!([{"path": there, "size": 934_092_800, "mtime": 1_780_000_000}]))];
    let before = stand.rows(&libraries);
    assert!(
        !before.by.contains_key(here) && !before.by.contains_key(there),
        "negative: no word yet, and the files are nobody's models"
    );
    stand.app.runners.spoken(vec!["strata".to_string()]);
    let rows = stand.rows(&libraries);
    for rel in [here, there] {
        assert_eq!((&rows.by[rel]["kind"], &rows.by[rel]["format"]), (&json!("model"), &json!("strata")), "{rel}");
    }
    assert_eq!(rows.by[here]["size"], json!(62_030_467_072_i64), "a file of 62 GB is weighed as it is");
    assert_eq!(rows.by[there]["libraryOnly"], json!(true), "the library's file came over the child's walk of the same endings");
    let inside = format!("{}/", build.place.folder);
    let of_build: Vec<&String> = rows.order.iter().filter(|path| path.starts_with(&inside)).collect();
    assert_eq!(of_build.len(), 1, "negative: the word splits no build — one row of its folder, as before");
    stand.app.runners.spoken(Vec::new());
    let back = stand.rows(&libraries);
    assert!(
        !back.by.contains_key(here) && !back.by.contains_key(there),
        "negative: the word back takes both files out of the list"
    );
}

#[test]
fn basalt_packs_are_library_models_even_when_their_metadata_has_no_gguf_runner() {
    let stand = Stand::new("basalt");
    let rel = "Qwen3.8/owner/IQ1_S/model.basalt";
    stand.put(rel, 50, &json!({"general.architecture":"qwen4exp","qwen4exp.context_length":262144}));
    let rows = stand.rows(&[]);
    assert_eq!(rows.by[rel]["format"], json!("basalt"));
    assert_eq!(rows.by[rel]["kind"], json!("model"));
    assert_eq!(rows.by[rel]["ggufMeta"]["contextLength"], json!(262144));
    assert!(!rows.by.contains_key("model.basalt.part"));
}

/// Issue #504: a pack's row names its sections with their bytes, as the pack's own table says them, so the machine page lists an
/// assembly's parts by them; a GGUF's row and a pack whose table does not read name none — never an empty table drawn as known.
#[test]
fn a_packs_row_names_its_sections_and_a_file_that_is_no_pack_names_none() {
    let stand = Stand::new("basalt-sections");
    let rel = "Qwen3.8/owner/IQ1_S/model.basalt";
    let kv = json!({"general.architecture": "qwen4exp", "qwen4exp.block_count": 48});
    let path = stand.app.models_dir().join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, crate::tests::basalt_pack(&kv, &[("gguf", 4000), ("experts", 2000), ("dense", 100)])).unwrap();
    stand.put(Q4, 147, &json!({}));
    let rows = stand.rows(&[]);
    let sections = &rows.by[rel]["sections"];
    assert_eq!(sections["experts"], json!(2000));
    assert_eq!(sections["gguf"], json!(4000));
    assert_eq!(sections["dense"], json!(100));
    assert!(sections.get("meta").is_some(), "the table's metadata entry is a section like any other");
    assert!(rows.by[Q4].get("sections").is_none(), "negative: a GGUF is no pack");
    std::fs::write(&path, b"not a pack at all").unwrap();
    assert!(stand.rows(&[]).by[rel].get("sections").is_none(), "negative: a table that does not read says nothing");
}

/// Issue #719 step 4: a file whose extension is declared by an engine ID (e.g. `.myext` or `.strata`) becomes a normal model row
/// (`kind = "model"`) and is NEVER parsed as a Basalt pack (`BasaltHeader::sections` is skipped even if the bytes start with BASALTMF).
#[test]
fn an_engine_id_declared_format_lists_as_model_without_basalt_pack_parsing() {
    let stand = Stand::new("engine-id-weight-format");
    let plain_rel = "PolyStrata-Demo/org/Q4/fake-model.myext";
    let spoof_rel = "PolyStrata-Demo/org/Q8/spoofed-basalt.myext";
    let plain_path = stand.app.models_dir().join(plain_rel);
    let spoof_path = stand.app.models_dir().join(spoof_rel);
    std::fs::create_dir_all(plain_path.parent().unwrap()).unwrap();
    std::fs::create_dir_all(spoof_path.parent().unwrap()).unwrap();
    std::fs::write(&plain_path, b"arbitrary non-basalt weights payload").unwrap();
    let kv = json!({"general.architecture": "qwen4exp", "qwen4exp.block_count": 48});
    std::fs::write(&spoof_path, crate::tests::basalt_pack(&kv, &[("dense", 128), ("experts", 256)])).unwrap();

    // Before any engine ID declares `.myext`, neither file appears in the model listing.
    let before = stand.rows(&[]);
    assert!(!before.by.contains_key(plain_rel));
    assert!(!before.by.contains_key(spoof_rel));

    // Engine ID declares `.myext` -> both appear as ordinary `model` rows with format `myext` and NO Basalt `sections`.
    stand.app.runners.id_formats(vec!["myext".to_string()]);
    let after = stand.rows(&[]);
    for rel in [plain_rel, spoof_rel] {
        let row = &after.by[rel];
        assert_eq!((&row["kind"], &row["format"]), (&json!("model"), &json!("myext")), "{rel}: {row}");
        assert!(row.get("sections").is_none(), "negative: {rel} must never be parsed through BasaltHeader::sections");
    }

    // Clearing engine ID formats removes them from the listing again.
    stand.app.runners.id_formats(Vec::new());
    let gone = stand.rows(&[]);
    assert!(!gone.by.contains_key(plain_rel));
    assert!(!gone.by.contains_key(spoof_rel));
}
