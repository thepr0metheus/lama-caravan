#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

use super::*;

#[test]
fn an_interrupted_move_leaves_a_file_the_board_can_show() {
    let rig = crate::models::tests::Rig::new("interrupted-move");
    let cache = rig.keeper.models.cache_dir();
    fs::create_dir_all(&cache).unwrap();
    let target = cache.join("model.gguf");
    let (left, mut file) = Made::temporary(&target).unwrap();
    file.write_all(b"part").unwrap();
    drop(file);
    assert_eq!(rig.keeper.foreign_files(), [(left.clone(), 4)]);
    assert_eq!(left, cache.join("model.gguf.caravan-move"));
    let (next, _) = Made::temporary(&target).unwrap();
    assert_eq!(next, cache.join("model.gguf.caravan-move-1"));
    assert_eq!(fs::read(left).unwrap(), b"part");
}

#[test]
fn a_move_neither_writes_through_nor_removes_somebody_elses_temporary_name() {
    for link in [false, true] {
        for fail in [false, true] {
            let root = crate::tests::TestFolder::new(&format!("occupied-move-{link}-{fail}"));
            let (from, to) = (root.path.join("from"), root.path.join("to"));
            fs::create_dir(&from).unwrap();
            fs::create_dir(&to).unwrap();
            fs::write(from.join("file.gguf"), [1; 2048]).unwrap();
            let part = to.join("file.gguf.caravan-move");
            let other = if link { root.path.join("other") } else { part.clone() };
            fs::write(&other, [2; 4096]).unwrap();
            if link {
                std::os::unix::fs::symlink(&other, &part).unwrap();
            }
            let mut names = vec!["file.gguf".to_string()];
            if fail {
                names.push("missing.gguf".to_string());
            }
            let moving = FileMove { from, to: to.clone(), names };
            assert_eq!(moving.copy(&|_| {}).is_err(), fail);
            assert_eq!(part.is_symlink(), link);
            assert_eq!(fs::read(&part).unwrap(), [2; 4096]);
            assert_eq!(fs::read(&other).unwrap(), [2; 4096]);
            assert_eq!(to.join("file.gguf").exists(), !fail);
            if !fail {
                assert_eq!(fs::read(to.join("file.gguf")).unwrap(), [1; 2048]);
            }
        }
    }
}

#[test]
fn a_move_takes_back_only_names_it_created() {
    let root = crate::tests::TestFolder::new("move-takes-back");
    let (from, to) = (root.path.join("from"), root.path.join("to"));
    fs::create_dir(&from).unwrap();
    fs::create_dir_all(to.join("empty")).unwrap();
    fs::write(from.join("one"), b"model").unwrap();
    let occupied = to.join("one.caravan-move");
    std::os::unix::fs::symlink("missing", &occupied).unwrap();
    let moving = FileMove { from, to: to.clone(), names: vec!["one".into(), "empty/two".into()] };
    let late = to.join("empty/two");
    moving.copy(&|_| fs::write(&late, b"theirs").unwrap()).unwrap_err();
    assert_eq!(fs::read(late).unwrap(), b"theirs");
    assert!(!to.join("one").exists());
    assert_eq!(fs::read_link(occupied).unwrap(), Path::new("missing"));
    assert!(!to.join("missing").exists());
}

#[test]
fn one_move_at_a_time_and_the_board_hears_how_far_and_why_the_last_failed() {
    let relocation = Relocation::default();
    assert!(relocation.refuse_while_moving().is_ok() && relocation.facts().is_empty());
    relocation.begin(&Shelf::WORK, Path::new("/mnt/hdd"), 100).unwrap();
    relocation.advance(40);
    assert_eq!(relocation.facts()["moving"], json!({"what": "work", "to": "/mnt/hdd", "doneBytes": 40, "totalBytes": 100}));
    let refused = relocation.begin(&Shelf::CACHE, Path::new("/x"), 1).unwrap_err();
    assert_eq!(refused.status, 409);
    assert!(refused.message.contains("the SSD cache is moving to /mnt/hdd"), "{}", refused.message);
    assert_eq!(relocation.under_way().as_deref(), Some("the SSD cache is moving to /mnt/hdd"), "what a restart would cut");
    relocation.end(Some("x: no space".to_string()));
    assert_eq!(relocation.under_way(), None, "negative: a move that ended is under way no more, a failed one too");
    assert_eq!(Value::Object(relocation.facts()), json!({"moveError": "x: no space"}));
    assert_eq!(relocation.ended(), 1);
    relocation.begin(&Shelf::CACHE, Path::new("/y"), 1).unwrap();
    assert!(relocation.facts().get("moveError").is_none(), "a new move forgets the last one's failure");
}
