use super::*;
use crate::domain::aliases::AliasTemplate;
use crate::models::store_probe::StoreProbe;
use crate::tests::HandClock;
use crate::tests::{TestApp, TestFolder, basalt_pack, gguf_file};
use rules::BasaltMemory;
use std::fs;

fn part(masks: Value) -> AliasPart {
    AliasPart::read(Some(&json!({"masks":masks})), &AliasTemplate::List).unwrap().unwrap()
}

#[cfg(not(feature = "half_two"))]
#[test]
fn part_index_weighs_gguf_once_across_masks_and_cards_and_keeps_the_old_sums() {
    let folder = TestFolder::new("part-gguf");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let path = app.models_dir().join("test.gguf");
    let table = "per_layer_token_embd.weight";
    let tensors = [
        ("blk.0.ffn_up_exps.weight", 64),
        ("blk.0.ffn_up_shexp.weight", 0),
        ("blk.1.ffn_down_exps", 128),
        ("blk.12.ffn_gate_up_chexps.weight", 224),
        (table, 320),
    ];
    gguf_file(&path, &[], &tensors, 1320);
    let scan = GgufHeader::read(&path);
    let scanned = ModelList::of(&app).rows();
    assert!(!json!(scanned.as_ref()).to_string().contains("blk.0.ffn_up_exps.weight"));
    let measure = |masks| PartIndex::measure(&app, "test.gguf", &part(masks)).unwrap();
    let experts = json!(["blk.*.ffn_*_exps*", "blk.0.ffn_up_exps.weight", "blk.*.ffn_*_chexps*"]);
    // Both card views must consult the same whole. A split assigns the remainder to the second card.
    let whole = measure(experts.clone());
    let total = whole["bytes"].as_u64().unwrap();
    let first = total * 3 / 5;
    let second = total - first;
    assert_eq!(first + second, scan[GgufHeader::PART_SIZES]["expert-layers-in-ram"].as_u64().unwrap());
    for amount in [&whole, &measure(experts.clone())] {
        assert_eq!(amount, &json!({"pieces":3,"bytes":256}));
        assert_eq!(amount["bytes"], scan[GgufHeader::PART_SIZES]["expert-layers-in-ram"]);
    }
    assert_eq!(measure(json!([table]))["bytes"], scan[GgufHeader::PART_SIZES]["lazy-mode"]);
    assert_eq!(measure(json!([table])), json!({"pieces":1,"bytes":1000}));
    assert_eq!(measure(json!(["none"])), json!({"pieces":0,"bytes":null}));
    assert_eq!(measure(json!(["*"])), json!({"pieces":5,"bytes":1320}));
    assert_eq!(measure(json!(["blk.*.ffn_*_exps*"])), json!({"pieces":2,"bytes":160}));
}

#[cfg(not(feature = "half_two"))]
#[test]
fn part_index_distinguishes_pack_experts_zero_and_no_match() {
    let folder = TestFolder::new("part-basalt");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let root = app.models_dir();
    fs::create_dir_all(&root).unwrap();
    let path = root.join("pack.basalt");
    let block = 2 << 20;
    Sample::pack(
        &path,
        &[("experts", block, 50_292_326_400), ("mtp/experts", 25_000 * block, 707_788_800), ("empty", 26_000 * block, 0)],
        26_001 * block,
    );
    let measure = |masks| PartIndex::measure(&app, "pack.basalt", &part(masks)).unwrap();
    let experts = measure(json!(["experts"]));
    assert_eq!(experts, json!({"pieces":1,"bytes":50_292_326_400_u64}));
    let table = json!(BasaltHeader::sections(&path).unwrap());
    assert_eq!(BasaltMemory::budgeted_experts_mib(Some(&table), f64::MAX), Some(experts["bytes"].as_f64().unwrap() / 1048576.));
    assert_eq!(measure(json!(["mtp/experts", "*experts"])), json!({"pieces":2,"bytes":51_000_115_200_u64}));
    assert_eq!(measure(json!(["empty"])), json!({"pieces":1,"bytes":0}));
    assert_eq!(measure(json!(["missing"])), json!({"pieces":0,"bytes":null}));
}

#[cfg(not(feature = "half_two"))]
#[test]
fn part_index_rechecks_every_sister_replacement_move_and_incomplete_file() {
    let folder = TestFolder::new("part-split");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let root = app.models_dir();
    let first = "split-00001-of-00002.gguf";
    let second = "split-00002-of-00002.gguf";
    let path = root.join(second);
    let selected = part(json!(["a*"]));
    let read = |name| PartIndex::measure(&app, name, &selected).unwrap();
    let unknown = json!({"pieces":null,"bytes":null});
    gguf_file(&root.join(first), &[], &[("a1", 0)], 160);
    assert_eq!(read(first), unknown);
    gguf_file(&path, &[], &[("a2", 0), ("b1", 32)], 96);
    assert_eq!(read(first), json!({"pieces":2,"bytes":192}));
    let index = PartIndex::selected(&app, first).unwrap();
    assert!(Arc::ptr_eq(&index, &PartIndex::selected(&app, first).unwrap()));
    let previous = Source::at(&root, first).unwrap();
    let new = root.join("temp.gguf");
    gguf_file(&new, &[], &[("b2", 0), ("a3", 32)], 96);
    let old = path.metadata().unwrap();
    assert_eq!(new.metadata().unwrap().len(), old.len());
    fs::File::options().write(true).open(&new).unwrap().set_modified(old.modified().unwrap()).unwrap();
    fs::rename(new, &path).unwrap();
    assert!(previous.read().is_none());
    assert_eq!(read(first), json!({"pieces":2,"bytes":224}));
    fs::rename(&path, root.join("moved.gguf")).unwrap();
    assert_eq!(read(first), unknown);
    assert_eq!(read("moved.gguf"), json!({"pieces":1,"bytes":64}));
    gguf_file(&path, &[], &[("a2", 64)], 64);
    assert_eq!(read(first), unknown);
    gguf_file(&path, &[], &[("a2", 0), ("b2", 8)], 64);
    assert_eq!(read(first), unknown);
    fs::write(path, b"GGUF").unwrap();
    assert_eq!(read(first), unknown);
    for rel in ["split-00001-of-00000.gguf", "split-00001-of-01000.gguf", second, "only-on-old-scout.gguf"] {
        assert_eq!(read(rel), unknown);
    }
}

#[cfg(not(feature = "half_two"))]
#[test]
fn part_index_library_child_uses_only_current_bounded_private_entries() {
    let folder = TestFolder::new("part-library");
    let root = folder.path.to_str().unwrap();
    let probe = StoreProbe::new();
    let cache = PartCache::default();
    let pack = "one.basalt";
    Sample::pack(&folder.path.join(pack), &[("experts", 2 << 20, 48)], 4 << 20);
    let first = probe.part_index(root, pack, &[]);
    let hit = PartIndex::library(&cache, &[], &first).unwrap();
    assert_eq!(hit.size(&part(json!(["experts"]))), json!({"pieces":1,"bytes":48}));
    let stamp = first["stamp"].as_str().unwrap();
    let again = probe.part_index(root, pack, &[stamp]);
    assert!(again.get("pieces").is_none());
    assert!(Arc::ptr_eq(&hit, &PartIndex::library(&cache, &cache.snapshot(), &again).unwrap()));
    for bad in
        [json!({}), json!({"timeout":true}), json!({"version":0,"stamp":stamp}), json!({"version":1,"stamp":"old","pieces":[]})]
    {
        assert!(PartIndex::library(&cache, &cache.snapshot(), &bad).is_none());
    }
    fs::rename(folder.path.join(pack), folder.path.join("two.basalt")).unwrap();
    assert!(PartIndex::library(&cache, &cache.snapshot(), &probe.part_index(root, pack, &[stamp])).is_none());
    let moved = probe.part_index(root, "two.basalt", &[stamp]);
    let read = PartIndex::library(&cache, &cache.snapshot(), &moved).unwrap();
    assert_eq!(read.size(&part(json!(["experts"]))), json!({"pieces":1,"bytes":48}));
    Sample::pack(&folder.path.join("two.basalt"), &[("otherxx", 2 << 20, 48)], 4 << 20);
    let replaced = probe.part_index(root, "two.basalt", &[moved["stamp"].as_str().unwrap()]);
    let new = PartIndex::library(&cache, &cache.snapshot(), &replaced).unwrap();
    assert_eq!(new.size(&part(json!(["experts"]))), json!({"pieces":0,"bytes":null}));
    let mut too_many = PartIndex::default();
    for _ in 0..PartIndex::MAX_PIECES {
        too_many.push("a".into(), 1).unwrap();
    }
    assert!(too_many.push("b".into(), 1).is_none());
    let mut bad = PartIndex::default();
    assert!(bad.push("x".repeat(PartIndex::MAX_NAME + 1), 0).is_none());
    bad.names = PartIndex::MAX_NAMES;
    assert!(bad.push("x".into(), 1).is_none());
    for i in 0..9 {
        cache.remember(&i.to_string(), None);
    }
    assert_eq!(cache.snapshot().len(), 8);
    let mut overflow = PartIndex::default();
    overflow.push("one".into(), u64::MAX).unwrap();
    overflow.push("two".into(), 1).unwrap();
    assert_eq!(overflow.size(&part(json!(["*"]))), json!({"pieces":2,"bytes":null}));
}

#[cfg(not(feature = "half_two"))]
#[test]
fn part_index_never_opens_a_link_or_a_path_outside_the_model_root() {
    let folder = TestFolder::new("part-link");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let root = app.models_dir();
    fs::create_dir_all(&root).unwrap();
    let outside = folder.path.join("outside.gguf");
    gguf_file(&outside, &[], &[("secret", 0)], 32);
    std::os::unix::fs::symlink(&outside, root.join("link.gguf")).unwrap();
    std::os::unix::fs::symlink(&folder.path, root.join("elsewhere")).unwrap();
    let any = part(json!(["*"]));
    for rel in ["", "./a.gguf", "a/../outside.gguf", "a//b.gguf", "notes.txt", outside.to_str().unwrap()] {
        assert!(PartIndex::measure(&app, rel, &any).is_err(), "{rel}");
    }
    for rel in ["link.gguf", "elsewhere/outside.gguf"] {
        assert_eq!(PartIndex::measure(&app, rel, &any).unwrap(), json!({"pieces":null,"bytes":null}));
        assert!(PartIndex::probe(&root, rel, &[]).is_null());
    }
}

#[cfg(not(feature = "half_two"))]
#[test]
fn part_index_unsupported_and_incomplete_headers_never_report_a_known_empty_search() {
    let folder = TestFolder::new("part-unsupported");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let path = app.models_dir().join("x.gguf");
    let measure = || PartIndex::measure(&app, "x.gguf", &part(json!(["*"]))).unwrap();
    let unknown = json!({"pieces":null,"bytes":null});
    gguf_file(&path, &[], &[("x", 0)], 32);
    let mut data = fs::read(&path).unwrap();
    data[4..8].copy_from_slice(&4u32.to_le_bytes());
    fs::write(&path, &data).unwrap();
    assert_eq!(measure(), unknown);
    gguf_file(&path, &[], &[(&"x".repeat(PartIndex::MAX_NAME + 1), 0)], 32);
    assert_eq!(measure(), unknown);
    gguf_file(&path, &[], &[("x", 0), ("y", 0)], 32);
    assert_eq!(measure(), unknown);
    let mut pack = basalt_pack(&json!({}), &[("experts", 32)]);
    pack.pop();
    fs::write(&path, pack).unwrap();
    assert_eq!(measure(), unknown);
}

mod sample;
pub(crate) use sample::Sample;

#[cfg(not(feature = "half_two"))]
#[test]
fn review_part_alignment_and_truncation() {
    let folder = TestFolder::new("review-part-align");
    let file = folder.path.join("one.gguf");
    let unknown = json!({"pieces":null,"bytes":null});
    for alignment in [4096, 8, 24, 32, 64] {
        let pairs = [("general.alignment", 4, alignment)];
        Sample::gguf(&file, &pairs, &[32], 0, 0, alignment as usize, 128);
        assert_eq!(Sample::measure(&file), json!({"pieces":1,"bytes":128}), "{alignment}");
        Sample::gguf(&file, &pairs, &[32], 0, 0, alignment as usize, 1);
        assert_eq!(Sample::measure(&file), unknown);
    }
    for (kind, alignment) in [(4, 0), (4, 3), (4, 4), (4, u32::MAX - 7), (2, 32)] {
        Sample::gguf(&file, &[("general.alignment", kind, alignment)], &[32], 0, 0, 32, 256);
        assert_eq!(Sample::measure(&file), unknown);
    }
    Sample::gguf(&file, &[], &[32], 0, 16, 32, 160);
    assert_eq!(Sample::measure(&file), unknown);
    Sample::gguf(&file, &[], &[32], 0, 0, 32, 128);
    assert_eq!(Sample::measure(&file), json!({"pieces":1,"bytes":128}));
}

#[cfg(not(feature = "half_two"))]
#[test]
fn review_part_unverified_tensor_is_unknown() {
    let folder = TestFolder::new("review-part-type");
    let file = folder.path.join("one.gguf");
    for (dims, code, bytes) in [
        (vec![1 << 63], 0, 1),
        (vec![32], 100, 1),
        (vec![u64::MAX, 2], 0, 128),
        (vec![31], 2, 64),
        (vec![16, 2], 2, 64),
        (vec![0], 0, 32),
    ] {
        Sample::gguf(&file, &[], &dims, code, 0, 32, bytes);
        assert_eq!(Sample::measure(&file), json!({"pieces":null,"bytes":null}), "{dims:?} {code}");
    }
    Sample::gguf(&file, &[], &[32, 2], 2, 0, 32, 36);
    assert_eq!(Sample::measure(&file), json!({"pieces":1,"bytes":36}));
}

#[cfg(not(feature = "half_two"))]
#[test]
fn review_part_split_metadata_and_physical_files() {
    let folder = TestFolder::new("review-part-split");
    let first = folder.path.join("pair-00001-of-00002.gguf");
    let next = folder.path.join("pair-00002-of-00002.gguf");
    let single = folder.path.join("renamed.gguf");
    let put = |path: &Path, no, count| {
        Sample::shard(path, if path == next { "expert1" } else { "expert0" }, &[("split.no", 2, no), ("split.count", 2, count)])
    };
    let unknown = json!({"pieces":null,"bytes":null});
    put(&single, 0, 2);
    assert_eq!(Sample::measure(&single), unknown);
    put(&single, 0, 1);
    assert_eq!(Sample::measure(&single), json!({"pieces":1,"bytes":128}));
    put(&first, 0, 2);
    for (no, count) in [(0, 2), (1, 3), (1, 0), (2, 2)] {
        put(&next, no, count);
        assert_eq!(Sample::measure(&first), unknown);
    }
    put(&next, 1, 2);
    assert_eq!(Sample::measure(&first), json!({"pieces":2,"bytes":256}));
    Sample::gguf(&first, &[], &[32], 0, 0, 32, 128);
    fs::remove_file(&next).unwrap();
    fs::hard_link(&first, &next).unwrap();
    assert_eq!(Sample::measure(&first), unknown);
    fs::remove_file(&next).unwrap();
    Sample::shard(&next, "expert1", &[]);
    assert_eq!(Sample::measure(&first), json!({"pieces":2,"bytes":256}));
}

#[cfg(not(feature = "half_two"))]
#[test]
fn review_part_pack_counts_the_union_locally_and_in_the_library() {
    let folder = TestFolder::new("review-part-basalt");
    let file = folder.path.join("one.basalt");
    let block = 2 << 20;
    for (second, total) in [(block, 2 * block), (2 * block, 3 * block), (3 * block, 4 * block)] {
        Sample::pack(
            &file,
            &[("expert2", second, 2 * block), ("expert", block, 2 * block), ("other", block, 4 * block)],
            6 * block,
        );
        let expected = json!({"pieces":2,"bytes":total});
        assert_eq!(Sample::measure(&file), expected);
        let answer = PartIndex::probe(&folder.path, "one.basalt", &[]);
        let index = PartIndex::library(&PartCache::default(), &[], &answer).unwrap();
        assert_eq!(index.size(&part(json!(["expert*"]))), expected);
        assert_eq!(index.size(&part(json!(["expert2"]))), json!({"pieces":1,"bytes":2*block}));
    }
    for start in [65536, 65568, 65600] {
        Sample::pack(&file, &[("expert", 65536, 64), ("expert2", start, 64)], 65664);
        assert_eq!(Sample::measure(&file), json!({"pieces":null,"bytes":null}));
    }
}

#[cfg(not(feature = "half_two"))]
#[test]
fn review_part_legacy_probe_with_current_stamp_is_refused() {
    let stamp = "a".repeat(64);
    let old = json!({"version":1,"stamp":stamp,"pieces":[["expert",123]]});
    let cache = PartCache::default();
    assert!(PartIndex::library(&cache, &[], &old).is_none());
    for pieces in [
        json!([["expert", 123]]),
        json!([["expert", 123, 65536]]),
        json!([["expert", u64::MAX, 2097152]]),
        json!([["expert", 123, null], ["expert2", 123, 2097152]]),
    ] {
        let bad = json!({"version":PartIndex::VERSION,"stamp":stamp,"pieces":pieces});
        assert!(PartIndex::library(&cache, &[], &bad).is_none());
    }
    assert!(cache.snapshot().is_empty());
}

#[cfg(not(feature = "half_two"))]
#[test]
fn split_inventory_checks_every_declaration_against_all_names_before_filtering() {
    let folder = TestFolder::new("split-inventory");
    let first = folder.path.join("pair-00001-of-00002.gguf");
    let next = folder.path.join("pair-00002-of-00002.gguf");
    let put = |path: &Path, no, name: &str, count: Option<u32>| {
        let mut fields = vec![("split.no", 2, no), ("split.count", 2, 2)];
        if let Some(n) = count {
            fields.push(("split.tensors.count", 5, n));
        }
        Sample::shard(path, name, &fields);
    };
    let known = json!({"pieces":2,"bytes":256});
    let unknown = json!({"pieces":null,"bytes":null});
    for (a, b) in [(Some(2), Some(2)), (Some(2), None), (None, Some(2)), (None, None)] {
        put(&first, 0, "expert0", a);
        put(&next, 1, "expert1", b);
        assert_eq!(Sample::measure(&first), known);
    }
    for (a, b) in [(Some(3), Some(3)), (Some(3), Some(2)), (Some(2), Some(3)), (Some(1), None), (None, Some(1))] {
        put(&first, 0, "expert0", a);
        put(&next, 1, "expert1", b);
        assert_eq!(Sample::measure(&first), unknown, "{a:?} {b:?}");
    }
    put(&first, 0, "expert0", Some(3));
    gguf_file(&next, &[], &[("other", 0), ("other2", 32)], 64);
    assert_eq!(Sample::measure(&first), json!({"pieces":1,"bytes":128}));
    put(&first, 0, "expert0", Some(1));
    assert_eq!(Sample::measure(&first), unknown);
    let answer = PartIndex::probe(&folder.path, first.file_name().unwrap().to_str().unwrap(), &[]);
    assert!(answer["pieces"].is_null());
    assert!(PartIndex::library(&PartCache::default(), &[], &answer).is_none());
}

#[cfg(not(feature = "half_two"))]
#[test]
fn split_inventory_rejects_invalid_count_type_sign_and_duplicate_key() {
    let folder = TestFolder::new("split-bad-count");
    let first = folder.path.join("pair-00001-of-00002.gguf");
    let next = folder.path.join("pair-00002-of-00002.gguf");
    let key = "split.tensors.count";
    Sample::shard(&next, "expert1", &[]);
    for fields in
        [vec![(key, 4, 2)], vec![(key, 2, 2)], vec![(key, 5, u32::MAX)], vec![(key, 5, 0)], vec![(key, 5, 2), (key, 5, 2)]]
    {
        Sample::shard(&first, "expert0", &fields);
        assert_eq!(Sample::measure(&first), json!({"pieces":null,"bytes":null}), "{fields:?}");
    }
}

#[cfg(not(feature = "half_two"))]
#[test]
fn split_inventory_rejects_duplicate_names_including_unmatched_tensors() {
    let folder = TestFolder::new("split-duplicate");
    let first = folder.path.join("pair-00001-of-00002.gguf");
    let next = folder.path.join("pair-00002-of-00002.gguf");
    let unknown = json!({"pieces":null,"bytes":null});
    let declared = [("split.tensors.count", 5, 2)];
    Sample::shard(&first, "expert0", &declared);
    Sample::shard(&next, "expert0", &declared);
    assert_eq!(Sample::measure(&first), unknown);
    Sample::shard(&next, "Expert0", &declared);
    assert_eq!(Sample::measure(&first), json!({"pieces":1,"bytes":128}));
    gguf_file(&first, &[], &[("expert0", 0), ("other", 32)], 64);
    gguf_file(&next, &[], &[("other", 0)], 32);
    assert_eq!(Sample::measure(&first), unknown);
    gguf_file(&next, &[], &[("hidden", 0), ("hidden", 32)], 64);
    assert_eq!(Sample::measure(&first), unknown);
}

#[cfg(not(feature = "half_two"))]
#[test]
fn split_inventory_refuses_version_two_even_on_a_cache_hit() {
    let cache = PartCache::default();
    let stamp = "a".repeat(64);
    let old = json!({"version":2,"stamp":stamp,"pieces":[["expert0",128,null]]});
    cache.remember(&stamp, Some(PartIndex::default()));
    assert!(PartIndex::library(&cache, &cache.snapshot(), &old).is_none());
    assert!(PartIndex::library(&cache, &[], &old).is_none());
}

#[cfg(not(feature = "half_two"))]
#[test]
fn split_inventory_numbered_single_does_not_reuse_a_plain_file_stamp() {
    let folder = TestFolder::new("split-single");
    let plain = folder.path.join("plain.gguf");
    let numbered = folder.path.join("pair-00001-of-00001.gguf");
    gguf_file(&plain, &[], &[("expert", 0), ("expert", 32)], 64);
    fs::hard_link(&plain, &numbered).unwrap();
    let old = PartIndex::probe(&folder.path, "plain.gguf", &[]);
    let answer = PartIndex::probe(&folder.path, "pair-00001-of-00001.gguf", &[old["stamp"].as_str().unwrap()]);
    assert_ne!(old["stamp"], answer["stamp"]);
    assert_eq!(answer.get("pieces"), Some(&Value::Null));
}
