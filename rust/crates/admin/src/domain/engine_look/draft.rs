//! A package the caravan writes from what it read of a repository that carries none of its own (#224): its id and name from the
//! repository's name, what it is from the README's first paragraph, its source at the tag looked at, its licence from the licence file,
//! the steps of its build from the build file at its root. What it cannot read is a gap, named by its place and said as a comment at the
//! head of the draft: the jobs the engine does, its start line (its flags come from its `--help`, #223), the caravan's parameters it carries.

use super::license::LicenseGuess;
use super::seen::RepoSeen;
use crate::common::model_jobs::ModelJobs;
use regex::Regex;
use serde_json::{Value, json};

/// One gap of a draft: its place and what fills it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    /// The place, as the format names it.
    pub at: String,
    /// What fills it, in words.
    pub says: String,
}

impl Gap {
    fn new(at: &str, says: impl Into<String>) -> Self {
        Self { at: at.to_string(), says: says.into() }
    }

    /// As a page reads it.
    pub fn json(&self) -> Value {
        json!({"at": self.at, "says": self.says})
    }
}

/// TOML as the draft writes it: tables, and values in basic strings.
#[derive(Default)]
struct TomlLines {
    lines: Vec<String>,
}

impl TomlLines {
    fn table(&mut self, header: &str) {
        if !self.lines.is_empty() {
            self.lines.push(String::new());
        }
        self.lines.push(header.to_string());
    }

    fn text(&mut self, key: &str, value: &str) {
        self.lines.push(format!("{key} = {}", Self::quoted(value)));
    }

    fn words(&mut self, key: &str, words: &[&str]) {
        let said: Vec<String> = words.iter().map(|word| Self::quoted(word)).collect();
        self.lines.push(format!("{key} = [{}]", said.join(", ")));
    }

    fn quoted(text: &str) -> String {
        TomlText::quoted(text)
    }
}

/// A text as TOML writes it in a basic string: the one writing of a value the caravan puts in a package (a draft, a source it pins).
pub(super) struct TomlText;

impl TomlText {
    /// A basic string of TOML: `"` and `\` escaped, a control letter by its number.
    pub(super) fn quoted(text: &str) -> String {
        let mut out = String::from("\"");
        for letter in text.chars() {
            match letter {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                letter if letter.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(letter))),
                letter => out.push(letter),
            }
        }
        out.push('"');
        out
    }
}

/// The build a repository's root says, by the file it is built by: its steps, each with what it does, and the tools it needs.
struct Build {
    file: &'static str,
    steps: &'static [(&'static str, &'static str)],
    tools: &'static [&'static str],
}

/// The draft.
pub struct PackageDraft {
    /// The engine's id it gives.
    pub id: String,
    /// Its text.
    pub text: String,
    /// What it could not fill.
    pub gaps: Vec<Gap>,
}

impl PackageDraft {
    /// The builds the caravan knows, in the order one is taken when a root has two.
    const BUILDS: [Build; 4] = [
        Build {
            file: "CMakeLists.txt",
            steps: &[
                ("cmake -B build -DCMAKE_BUILD_TYPE=Release", "configure the build"),
                ("cmake --build build --config Release -j", "build it"),
            ],
            tools: &["cmake", "c++"],
        },
        Build {
            file: "pyproject.toml",
            steps: &[("python3 -m venv venv", "a Python of the engine's own"), ("venv/bin/pip install .", "the engine into it")],
            tools: &["python3"],
        },
        Build {
            file: "setup.py",
            steps: &[("python3 -m venv venv", "a Python of the engine's own"), ("venv/bin/pip install .", "the engine into it")],
            tools: &["python3"],
        },
        Build { file: "Cargo.toml", steps: &[("cargo build --release", "build it")], tools: &["cargo"] },
    ];
    /// The longest description a draft takes from a README.
    const ABOUT: usize = 300;

    /// The draft of `seen`; `taken` says whether an id is an engine the caravan has of its own already.
    pub fn of(seen: &RepoSeen, taken: impl Fn(&str) -> bool) -> Self {
        let name = seen.name();
        let id = Self::id(&name);
        let mut gaps = Vec::new();
        if taken(&id) {
            gaps.push(Gap::new(
                "engine.id",
                format!("{id} is an engine of the caravan's own: give the package an id of its own"),
            ));
        }
        gaps.push(Gap::new("engine.jobs", format!("what the engine does, in the jobs' words: {}", ModelJobs::JOBS.join(", "))));
        let about = seen.readme.as_ref().and_then(|readme| Self::about(&readme.text));
        if about.is_none() {
            gaps.push(Gap::new("words.about.en", "what the engine is, in one line: the README says no first paragraph"));
        }
        let license = seen.license.as_ref().and_then(|license| LicenseGuess::of(&license.text));
        match (&seen.license, license) {
            (None, _) => {
                gaps.push(Gap::new("license.spdx", "its licence as SPDX: the repository has no licence file at its root"))
            }
            (Some(file), None) => {
                gaps.push(Gap::new("license.spdx", format!("its licence as SPDX: {} is none the caravan knows", file.file)))
            }
            (Some(file), Some(spdx)) if LicenseGuess::copyleft(spdx) => gaps.push(Gap::new(
                "license.spdx",
                format!(
                    "{} is {spdx}; whether later versions are allowed the project's own notices say, not the file",
                    file.file
                ),
            )),
            _ => {}
        }
        let build = Self::BUILDS.iter().find(|build| seen.files.iter().any(|file| file == build.file));
        gaps.push(Self::build_gap(build, seen));
        gaps.push(Gap::new(
            "start.command",
            "the line that starts its server, with {port}, {host}, {model} and {home}: its flags are in its --help after a test build (#223)",
        ));
        gaps.push(Gap::new("models.give", "how it takes a model: file or folder"));
        let text = Self::text(seen, &id, &name, about.as_deref(), license, build, &gaps);
        Self { id, text, gaps }
    }

    /// What is missing of the build: its flags, a build the caravan does not run, or none at all.
    fn build_gap(build: Option<&Build>, seen: &RepoSeen) -> Gap {
        match build {
            Some(build) => Gap::new(
                "install",
                format!("the steps of {} as the caravan guesses them: its own flags (CUDA…) are its README's", build.file),
            ),
            None if seen.files.iter().any(|file| file == "Dockerfile") => Gap::new(
                "install",
                "the repository builds an image (Dockerfile): the caravan installs no images yet — write its steps",
            ),
            None => Gap::new("install", "no build file the caravan knows at the root: write its steps"),
        }
    }

    /// The draft's text: a comment of its gaps, then what it could fill.
    fn text(
        seen: &RepoSeen,
        id: &str,
        name: &str,
        about: Option<&str>,
        license: Option<&str>,
        build: Option<&Build>,
        gaps: &[Gap],
    ) -> String {
        let mut toml = TomlLines::default();
        toml.lines
            .push(format!("# The caravan's draft of {} at {} (#224, docs/engine-packages.md). Its gaps:", seen.url, seen.tag));
        toml.lines.extend(gaps.iter().map(|gap| format!("#   {}: {}", gap.at, gap.says)));
        toml.lines.push("format = 1".to_string());
        toml.table("[engine]");
        toml.text("id", id);
        toml.table("[words.name]");
        toml.text("en", name);
        if let Some(about) = about {
            toml.table("[words.about]");
            toml.text("en", about);
        }
        toml.table("[source.git]");
        toml.text("url", &seen.url);
        toml.text("tag", &seen.tag);
        toml.text("commit", &seen.commit);
        if let Some(spdx) = license {
            toml.table("[license]");
            toml.text("spdx", spdx);
        }
        if let Some(build) = build {
            for (run, say) in build.steps {
                toml.table("[[install]]");
                toml.text("run", run);
                toml.text("say", say);
            }
            toml.table("[needs]");
            toml.words("tools", build.tools);
        }
        toml.lines.join("\n") + "\n"
    }

    /// An engine's id from its repository's name: small letters, digits and `-`, as the format takes it.
    fn id(name: &str) -> String {
        let mut id = String::new();
        for letter in name.to_lowercase().chars() {
            if letter.is_ascii_alphanumeric() {
                id.push(letter);
            } else if !id.ends_with('-') && !id.is_empty() {
                id.push('-');
            }
        }
        let id: String = id.trim_end_matches('-').chars().take(80).collect();
        let id = id.trim_end_matches('-');
        if id.is_empty() { "engine".to_string() } else { id.to_string() }
    }

    /// The README's first paragraph of plain words, in one line: no heading, picture, badge, quote, table, rule or tag; links by their
    /// words. None when there is no such paragraph.
    fn about(readme: &str) -> Option<String> {
        let markup =
            |line: &str| ["#", "!", "[!", "<", "---", "===", ">", "|", "```", "***"].iter().any(|start| line.starts_with(start));
        let mut paragraph: Vec<&str> = Vec::new();
        for line in readme.lines().map(str::trim) {
            let plain = !line.is_empty() && !markup(line);
            match (plain, paragraph.is_empty()) {
                (true, _) => paragraph.push(line),
                (false, true) => {}
                (false, false) => break,
            }
        }
        let joined = paragraph.join(" ");
        let links = Regex::new(r"\[([^\]]*)\]\([^)]*\)").ok()?;
        // A tag inside a line — `…words</p>` — a plain line by itself is not: it goes by its whole, as a heading line goes (issue #295:
        // `</p>` rode into the card's words). Only what is shaped as a tag goes: a `<` in plain words stays.
        let tags = Regex::new(r"</?[A-Za-z][^>]*>").ok()?;
        let linked = links.replace_all(&joined, "$1");
        let plain = tags.replace_all(&linked, "").replace("**", "").replace('`', "");
        let plain = plain.trim();
        if plain.is_empty() {
            return None;
        }
        if plain.chars().count() <= Self::ABOUT {
            return Some(plain.to_string());
        }
        let cut: String = plain.chars().take(Self::ABOUT).collect();
        let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);
        Some(format!("{cut}…"))
    }
}

#[cfg(test)]
#[path = "draft_tests.rs"]
mod tests;
