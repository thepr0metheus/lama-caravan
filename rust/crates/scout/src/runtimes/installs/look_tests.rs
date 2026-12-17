//! A look at a repository on this machine's own `git`, with no network: a repository in a folder of the test, with tags of both kinds and
//! the files an engine's repository carries.
#[cfg(test)]
mod cases {
    #![allow(
        clippy::unwrap_used,
        clippy::indexing_slicing,
        clippy::panic,
        reason = "a test may stop where it found something wrong"
    )]

    use super::super::*;
    use crate::commands::SystemCommands;
    use crate::tests::{HandClock, TestFolder};
    use std::process::Command;

    const MIT: &str = "MIT License\n\nCopyright (c) 2026 Sample\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n";
    const PACKAGE: &str = "format = 1\n\n[engine]\nid = \"sample\"\n";

    /// What git runs with in a test: a home of the test's own, so that no `~/.gitconfig` of the machine's owner reaches it.
    fn home_of(test: &TestFolder) -> Vec<(String, String)> {
        vec![("HOME".to_string(), test.path.display().to_string()), ("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string())]
    }

    fn sh(folder: &Path, home: &[(String, String)], line: &str) -> String {
        let ran = Command::new("sh").args(["-c", line]).current_dir(folder).envs(home.iter().cloned()).output().unwrap();
        assert!(ran.status.success(), "{line}: {}", String::from_utf8_lossy(&ran.stderr));
        String::from_utf8_lossy(&ran.stdout).trim().to_string()
    }

    /// A repository an engine would keep: a licence, a README, a CMake build and its own package; `v1` a light tag, `v2` an annotated one on
    /// the next commit. Its address, and the two commits.
    fn repository(test: &TestFolder) -> (String, String, String) {
        let (at, home) = (test.path.join("repo"), home_of(test));
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join("LICENSE"), MIT).unwrap();
        std::fs::write(at.join("README.md"), "# Sample\n\nA fork that is faster between the card and the RAM.\n").unwrap();
        std::fs::write(at.join("CMakeLists.txt"), "project(sample)\n").unwrap();
        std::fs::create_dir_all(at.join("docs")).unwrap();
        std::fs::write(at.join("docs/notes.md"), "inside\n").unwrap();
        let commit = "git -c user.name=t -c user.email=t@example.org commit -q";
        sh(&at, &home, &format!("git init -q && git add . && {commit} -m one && git tag v1"));
        let first = sh(&at, &home, "git rev-parse HEAD");
        std::fs::write(at.join("caravan-engine.toml"), PACKAGE).unwrap();
        sh(
            &at,
            &home,
            &format!("git add . && {commit} -m two && git -c user.name=t -c user.email=t@example.org tag -a v2 -m two"),
        );
        let second = sh(&at, &home, "git rev-parse HEAD");
        (format!("file://{}", at.display()), first, second)
    }

    fn look(test: &TestFolder) -> RepoLook {
        look_on(test, Arc::new(SystemCommands))
    }

    fn look_on(test: &TestFolder, commands: Arc<dyn Commands>) -> RepoLook {
        let home = home_of(test);
        let pairs: Vec<(&str, &str)> = home.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
        RepoLook::new(test.path.join("engines/.caravan-look"), commands, HandClock::at(1_795_000_000), &pairs)
    }

    /// The machine's git, whose listing of the tags says commit `now` as `earlier`: a tag moved on to `now` after it was listed.
    struct MovedTag {
        now: String,
        earlier: String,
    }

    impl Commands for MovedTag {
        fn run(&self, argv: &[&str], timeout: Duration) -> Result<Ran, NoAnswer> {
            let mut ran = SystemCommands.run(argv, timeout)?;
            if argv.contains(&"ls-remote") {
                ran.stdout = ran.stdout.replace(&self.now, &self.earlier);
            }
            Ok(ran)
        }
    }

    fn asked(url: &str, tag: Option<&str>) -> Map<String, Value> {
        let mut body = Map::new();
        body.insert("url".to_string(), json!(url));
        if let Some(tag) = tag {
            body.insert("tag".to_string(), json!(tag));
        }
        body
    }

    #[test]
    fn the_tags_are_said_newest_first_each_at_the_commit_it_stands_at() {
        let one = "0123456789abcdef0123456789abcdef01234567";
        let tag_object = "89abcdef0123456789abcdef0123456789abcdef";
        let peeled = "fedcba9876543210fedcba9876543210fedcba98";
        let listing = format!(
            "{one}\trefs/tags/v0.2.9\n{tag_object}\trefs/tags/v0.2.17\n{peeled}\trefs/tags/v0.2.17^{{}}\n{one}\trefs/tags/v0.2.17-rc1\n\
             {one}\trefs/heads/main\nnot a line\n{one}\trefs/tags/b998\n{one}\trefs/tags/b4012\n"
        );
        let tags = TagListing::read(&listing);
        let names: Vec<&str> = tags.iter().map(|tag| tag.tag.as_str()).collect();
        assert_eq!(
            names,
            ["v0.2.17", "v0.2.17-rc1", "v0.2.9", "b4012", "b998"],
            "by the numbers, a pre-release before its release"
        );
        assert_eq!(tags[0].commit, peeled, "an annotated tag by the commit it peels to: the one an install pins");
        assert!(TagListing::read("").is_empty());
    }

    #[test]
    fn the_main_readme_is_read_and_not_a_translation_that_git_sorts_first() {
        let test = TestFolder::new("look-readme");
        let (url, _, _) = repository(&test);
        let at = test.path.join("repo");
        let home = home_of(&test);
        let commit = "git add -A && git -c user.name=t -c user.email=t@example.org commit -qm readme";
        fs::write(at.join("README.ja.md"), "# サンプル\n\nカードとRAMの間が速い。\n").unwrap();
        sh(&at, &home, &format!("{commit} && git tag v6"));
        // git lists `README.ja.md` before `README.md` — 'j' before 'm' — so "the first README" was the Japanese one (#295).
        let seen = look(&test).look(&asked(&url, Some("v6"))).unwrap();
        assert_eq!(seen["readme"]["file"], json!("README.md"), "the main README, not the translation that sorts first");

        fs::remove_file(at.join("README.md")).unwrap();
        sh(&at, &home, &format!("{commit} && git tag v7"));
        let only = look(&test).look(&asked(&url, Some("v7"))).unwrap();
        assert_eq!(
            only["readme"]["file"],
            json!("README.ja.md"),
            "a repository carrying only a translation: it is read, not named absent"
        );
    }

    #[test]
    fn a_package_icon_is_read_as_bytes_from_its_tag_and_only_as_a_regular_file() {
        let test = TestFolder::new("look-icon");
        let (url, _, _) = repository(&test);
        let at = test.path.join("repo");
        let home = home_of(&test);
        let picture = b"\x89PNG\r\n\x1a\nicon";
        fs::write(at.join("caravan-engine.toml"), format!("{PACKAGE}icon = \"logo.png\"\n")).unwrap();
        fs::write(at.join("logo.png"), picture).unwrap();
        let commit = "git add -A && git -c user.name=t -c user.email=t@example.org commit -qm icon";
        sh(&at, &home, &format!("{commit} && git tag v3"));
        let looks = look(&test);
        let seen = looks.look(&asked(&url, Some("v3"))).unwrap();
        assert_eq!(seen["iconFile"], json!({"name": "logo.png", "data": Base64Std::encode(picture)}));
        assert!(looks.look(&asked(&url, Some("v2"))).unwrap()["iconFile"].is_null());

        fs::write(at.join("logo.png"), vec![0; EngineIconFile::BYTES + 1]).unwrap();
        sh(&at, &home, &format!("{commit} && git tag v4"));
        assert!(looks.look(&asked(&url, Some("v4"))).unwrap()["iconFile"].is_null());

        sh(&at, &home, &format!("rm logo.png && ln -s LICENSE logo.png && {commit} && git tag v5"));
        assert!(looks.look(&asked(&url, Some("v5"))).unwrap()["iconFile"].is_null());
        assert_eq!(looks.look(&asked(&url, Some("v3"))).unwrap()["iconFile"], seen["iconFile"]);
    }

    #[test]
    fn a_repository_is_looked_at_its_newest_tag_without_running_or_keeping_anything() {
        let test = TestFolder::new("look-newest");
        let (url, first, second) = repository(&test);
        let looks = look(&test);
        let seen = looks.look(&asked(&url, None)).unwrap();
        assert_eq!((seen["tag"].clone(), seen["commit"].clone()), (json!("v2"), json!(second)), "the newest tag, at its commit");
        assert_eq!(seen["tags"], json!([{"tag": "v2", "commit": second}, {"tag": "v1", "commit": first}]));
        let files: Vec<&str> = seen["files"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert_eq!(
            files,
            ["CMakeLists.txt", "LICENSE", "README.md", "caravan-engine.toml"],
            "the root's files; a folder is none"
        );
        assert_eq!(seen["package"], json!({"file": "caravan-engine.toml", "text": PACKAGE, "whole": true}));
        assert_eq!(seen["license"]["text"], json!(MIT));
        assert!(seen["readme"]["text"].as_str().unwrap().contains("faster between the card"), "{seen}");
        let left: Vec<_> = std::fs::read_dir(test.path.join("engines/.caravan-look")).unwrap().flatten().collect();
        assert!(left.is_empty(), "the clone is gone once its files are read: {left:?}");
        let older = looks.look(&asked(&url, Some("v1"))).unwrap();
        assert_eq!(
            (older["commit"].clone(), older["package"].clone()),
            (json!(first), Value::Null),
            "v1 has no package of its own"
        );
    }

    #[test]
    fn a_look_is_refused_in_words_before_anything_is_cloned() {
        let test = TestFolder::new("look-refused");
        let (url, _, _) = repository(&test);
        let looks = look(&test);
        let refused = |body: Map<String, Value>| looks.look(&body).unwrap_err();
        assert_eq!(refused(Map::new()).status, 400);
        assert_eq!(refused(asked("--upload-pack=touch /tmp/x", None)).status, 400, "an option is no address");
        assert_eq!(refused(asked(&url, Some("--help"))).status, 400, "nor a tag");
        let missing = refused(asked(&url, Some("v9")));
        assert_eq!((missing.status, missing.message.ends_with("has no tag v9")), (404, true), "{}", missing.message);
        let nowhere = refused(asked(&format!("file://{}", test.path.join("nowhere").display()), None));
        assert_eq!(nowhere.status, 409, "git's own words: {}", nowhere.message);
        assert!(nowhere.message.starts_with("git could not list its tags: "), "{}", nowhere.message);
        let bare = test.path.join("bare");
        std::fs::create_dir_all(&bare).unwrap();
        sh(&bare, &home_of(&test), "git init -q");
        let untagged = refused(asked(&format!("file://{}", bare.display()), None));
        assert_eq!((untagged.status, untagged.message.contains("has no tag")), (409, true), "{}", untagged.message);
    }

    #[test]
    fn a_tag_that_moved_between_its_listing_and_its_clone_is_refused_and_its_clone_is_gone() {
        let test = TestFolder::new("look-moved");
        let (url, first, second) = repository(&test);
        let looks = look_on(&test, Arc::new(MovedTag { now: second.clone(), earlier: first.clone() }));
        let moved = looks.look(&asked(&url, Some("v2"))).unwrap_err();
        assert_eq!(moved.status, 409, "{}", moved.message);
        assert!(moved.message.ends_with(&format!("{first} a moment ago, {second} now")), "{}", moved.message);
        let left: Vec<_> = std::fs::read_dir(test.path.join("engines/.caravan-look")).unwrap().flatten().collect();
        assert!(left.is_empty(), "the clone is gone on this way out too: {left:?}");
        let still = looks.look(&asked(&url, Some("v1"))).unwrap();
        assert_eq!(still["commit"], json!(first), "negative: a tag that stood still is read");
    }
}
