//! The draft the caravan writes of a repository with no package of its own: what it reads, what it leaves as a gap, and that what it
//! writes is a package the format reads.
#[cfg(test)]
mod cases {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

    use super::super::*;
    use crate::domain::engine_look::seen::SeenFile;
    use crate::domain::runner::{LinkRules, LinkSeen};

    const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

    fn seen(files: &[&str], license: Option<&str>, readme: Option<&str>) -> RepoSeen {
        RepoSeen {
            url: "https://example.org/forge/ik_llama.cpp".to_string(),
            tag: "b4012".to_string(),
            commit: COMMIT.to_string(),
            tags: Vec::new(),
            more_tags: 0,
            files: files.iter().map(|file| (*file).to_string()).collect(),
            package: None,
            license: license.map(|text| SeenFile { file: "LICENSE".to_string(), text: text.to_string() }),
            readme: readme.map(|text| SeenFile { file: "README.md".to_string(), text: text.to_string() }),
        }
    }

    fn link() -> LinkSeen {
        LinkSeen { url: "https://example.org/forge/ik_llama.cpp".into(), tag: "b4012".into(), commit: COMMIT.into() }
    }

    fn at(draft: &PackageDraft) -> Vec<&str> {
        draft.gaps.iter().map(|gap| gap.at.as_str()).collect()
    }

    const MIT: &str = "MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy";
    const README: &str = "# ik_llama.cpp\n\n[![CI](https://x/badge.svg)](https://x)\n\nThis repository is a fork of [llama.cpp](https://x/llama.cpp) \
                          with better CPU and hybrid **GPU/CPU** performance.\nSecond line of it.\n\n## Build\n";

    #[test]
    fn a_cmake_repository_under_mit_is_drafted_to_a_package_the_format_reads_its_gaps_named() {
        let draft = PackageDraft::of(&seen(&["CMakeLists.txt", "LICENSE", "README.md"], Some(MIT), Some(README)), |_| false);
        assert_eq!(draft.id, "ik-llama-cpp", "the repository's name, as an id takes it");
        let facts =
            LinkRules::hold(&draft.id, &draft.text, Some(&link())).unwrap_or_else(|refusal| panic!("{refusal}\n{}", draft.text));
        assert_eq!(facts.license.as_deref(), Some("MIT"));
        assert_eq!(facts.name.in_language("en"), Some("ik_llama.cpp"));
        assert_eq!(
            facts.about.in_language("en"),
            Some("This repository is a fork of llama.cpp with better CPU and hybrid GPU/CPU performance. Second line of it."),
            "the first paragraph of plain words: no heading, no badge, links by their words"
        );
        let plan = facts.plan.unwrap();
        assert_eq!(plan.version(), "b4012", "the tag looked at");
        let steps: Vec<&str> = plan.install.iter().map(|step| step.run.as_str()).collect();
        assert_eq!(steps, ["cmake -B build -DCMAKE_BUILD_TYPE=Release", "cmake --build build --config Release -j"]);
        assert_eq!(plan.needs.tools, ["cmake", "c++"]);
        assert_eq!(at(&draft), ["engine.jobs", "install", "start.command", "models.give"], "what it could not read");
        assert!(
            draft.text.starts_with("# The caravan's draft of https://example.org/forge/ik_llama.cpp at b4012"),
            "{}",
            draft.text
        );
        assert!(draft.text.contains("#   start.command: "), "the gaps stand as comments at its head");
    }

    #[test]
    fn a_tag_inside_the_first_paragraph_goes_and_its_words_stay() {
        // mw00/project-maya (#295): the paragraph was closed by `</p>` on the same line, and the tag rode into the card with the words.
        let readme = "# Project Maya\n\nA sampler between the card and the RAM,\nfast on a box with <3 cores.</p>\n\n## Build\n";
        let draft = PackageDraft::of(&seen(&["CMakeLists.txt", "LICENSE", "README.md"], Some(MIT), Some(readme)), |_| false);
        let facts =
            LinkRules::hold(&draft.id, &draft.text, Some(&link())).unwrap_or_else(|refusal| panic!("{refusal}\n{}", draft.text));
        assert_eq!(
            facts.about.in_language("en"),
            Some("A sampler between the card and the RAM, fast on a box with <3 cores."),
            "a tag shaped like a tag goes; a `<` of plain words stays"
        );
    }

    #[test]
    fn what_the_repository_does_not_say_is_a_gap_not_a_guess() {
        let draft =
            PackageDraft::of(&seen(&["Dockerfile", "LICENSE"], Some("All rights reserved."), None), |id| id == "engine-x");
        assert_eq!(at(&draft)[..4], ["engine.jobs", "words.about.en", "license.spdx", "install"]);
        assert!(draft.gaps[2].says.contains("LICENSE is none the caravan knows"), "{:?}", draft.gaps);
        assert!(draft.gaps[3].says.contains("Dockerfile"), "an image the caravan does not build: {:?}", draft.gaps);
        assert!(!draft.text.contains("[license]") && !draft.text.contains("[[install]]"), "nothing guessed:\n{}", draft.text);
        let refusal = LinkRules::hold(&draft.id, &draft.text, Some(&link())).unwrap_err();
        assert_eq!(refusal.at, "license.spdx", "a draft with no licence is not added before its licence is said: {refusal}");
        let bare = PackageDraft::of(&seen(&[], None, None), |_| false);
        assert!(bare.gaps.iter().any(|gap| gap.at == "license.spdx" && gap.says.contains("no licence file")), "{:?}", bare.gaps);
        assert!(bare.gaps.iter().any(|gap| gap.at == "install" && gap.says.contains("no build file")), "{:?}", bare.gaps);
    }

    #[test]
    fn an_id_the_caravan_has_and_a_gpl_are_named_and_python_and_rust_builds_are_known() {
        let gpl = "GNU GENERAL PUBLIC LICENSE\n Version 3, 29 June 2007";
        let mut taken = seen(&["pyproject.toml"], Some(gpl), None);
        taken.url = "https://example.org/forge/whisper".to_string();
        let draft = PackageDraft::of(&taken, |id| id == "whisper");
        assert_eq!(at(&draft)[0], "engine.id", "an id of the caravan's own: {:?}", draft.gaps);
        assert!(draft.gaps.iter().any(|gap| gap.at == "license.spdx" && gap.says.contains("later versions")), "{:?}", draft.gaps);
        assert!(draft.text.contains("run = \"venv/bin/pip install .\""), "{}", draft.text);
        let rust = PackageDraft::of(&seen(&["Cargo.toml"], Some(MIT), None), |_| false);
        assert!(
            rust.text.contains("run = \"cargo build --release\"") && rust.text.contains("tools = [\"cargo\"]"),
            "{}",
            rust.text
        );
    }

    #[test]
    fn a_name_with_quotes_and_a_long_readme_are_written_as_toml_reads_them() {
        let mut odd = seen(&[], Some(MIT), Some(&format!("{}\n", "word ".repeat(200))));
        odd.url = "https://example.org/forge/Say\"Hello\\.git".to_string();
        let draft = PackageDraft::of(&odd, |_| false);
        let doc: toml::Table = draft.text.parse().unwrap_or_else(|error| panic!("{error}\n{}", draft.text));
        assert_eq!(doc["words"]["name"]["en"].as_str(), Some("Say\"Hello\\"));
        let about = doc["words"]["about"]["en"].as_str().unwrap();
        assert!(about.ends_with('…') && about.chars().count() <= 301, "cut at a word, said cut: {about}");
        assert_eq!(draft.id, "say-hello");
    }

    #[test]
    fn separators_in_a_row_are_one_dash_of_the_id_and_none_at_its_ends() {
        let mut odd = seen(&[], Some(MIT), None);
        odd.url = "https://example.org/forge/--My__Engine..cpp--.git".to_string();
        assert_eq!(PackageDraft::of(&odd, |_| false).id, "my-engine-cpp");
        odd.url = "https://example.org/forge/...".to_string();
        assert_eq!(
            PackageDraft::of(&odd, |_| false).id,
            "engine",
            "negative: a name with no letter is no id: the word the draft says"
        );
    }
}
