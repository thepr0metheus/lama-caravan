//! What a scout is told to install (issue #222), and the folder a version of an engine lands in: `~/engines/<id>/<version>`.
//!
//! An engine's package (docs/engine-packages.md) says where the engine comes from (`[source]`), the files it takes beside it (`[[fetch]]`),
//! the steps after them (`[[install]]`) and what the machine must have (`[needs]`). The controller writes those as an `EnginePlan` from the package it read, sends the plan to the
//! machine, and the scout reads it back before it runs a thing. Both read it here, under the package's own names, so the two programs
//! cannot read one package two ways — and the scout, the one that runs the steps, holds them to the same forms the package was held to.
//!
//! Strict as the package is: a field or a kind of source this reading does not know is refused by name. A controller newer than its scout
//! asks only a scout that can read what it sends.

mod fetch;
mod forms;
mod said;
#[cfg(test)]
mod tests;

pub use fetch::FetchFile;
pub use forms::{EngineFolder, PinForms, Release};

use serde_json::{Map, Value, json};

/// Where an engine comes from, each kind with its pin: a commit, a checksum, exact versions. The pin holds the bytes whatever carried them,
/// so of an address the scout asks only that it is one word and no option: its scheme is the package's business (`https://`, `ssh://`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineSource {
    /// A repository at a tag, the tag's commit pinned: a tag can move, a commit cannot.
    Git {
        /// The repository.
        url: String,
        /// The tag of the version; it names the version's folder.
        tag: String,
        /// The commit the tag must be at.
        commit: String,
    },
    /// A release archive, its checksum, and the version it is.
    Archive {
        /// Where the archive is.
        url: String,
        /// Its SHA-256.
        sha256: String,
        /// The version it is; it names the version's folder.
        version: String,
    },
    /// Python packages of exact versions, into a venv of the engine's own, `{home}/venv`. The first is the engine: its version names the
    /// version's folder.
    Pip {
        /// `name==version` each.
        packages: Vec<String>,
    },
}

impl EngineSource {
    /// The kinds, by the names a package and a plan write them with.
    pub const KINDS: [&'static str; 3] = ["git", "archive", "pip"];

    /// Its kind's name.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Git { .. } => "git",
            Self::Archive { .. } => "archive",
            Self::Pip { .. } => "pip",
        }
    }

    /// The version this source is: the tag, the archive's own word, the first package's version. Read before a plan is taken, so a source
    /// whose version names no folder is never a plan.
    pub fn version(&self) -> &str {
        match self {
            Self::Git { tag, .. } => tag,
            Self::Archive { version, .. } => version,
            // absent-ok: a plan holds at least one pin, each of which pins a version (`read`); an empty word is no folder anyway.
            Self::Pip { packages } => packages.first().and_then(|pin| PinForms::pinned(pin)).unwrap_or_default(),
        }
    }

    /// The field of a package that says the version, by its place: where a refusal of the version points.
    pub fn version_field(&self) -> &'static str {
        match self {
            Self::Git { .. } => "source.git.tag",
            Self::Archive { .. } => "source.archive.version",
            Self::Pip { .. } => "source.pip.packages[1]",
        }
    }

    /// As a plan writes it: `{"git": {...}}`.
    pub fn json(&self) -> Value {
        match self {
            Self::Git { url, tag, commit } => json!({"git": {"url": url, "tag": tag, "commit": commit}}),
            Self::Archive { url, sha256, version } => json!({"archive": {"url": url, "sha256": sha256, "version": version}}),
            Self::Pip { packages } => json!({"pip": {"packages": packages}}),
        }
    }

    fn read(fields: &PlanFields<'_>) -> Result<Self, PlanRefusal> {
        fields.only(&Self::KINDS)?;
        let kinds: Vec<&str> = Self::KINDS.iter().copied().filter(|kind| fields.has(kind)).collect();
        let [kind] = kinds.as_slice() else {
            return Err(PlanRefusal::at(&fields.at, format!("one of {}, not {}", Self::KINDS.join(", "), kinds.len())));
        };
        let inner = fields.table(kind)?;
        let source = match *kind {
            "git" => {
                inner.only(&["url", "tag", "commit"])?;
                Self::Git {
                    url: inner.address("url")?,
                    tag: inner.text("tag")?,
                    commit: inner.formed("commit", PinForms::commit)?,
                }
            }
            "archive" => {
                inner.only(&["url", "sha256", "version"])?;
                Self::Archive {
                    url: inner.address("url")?,
                    sha256: inner.formed("sha256", PinForms::sha256)?,
                    version: inner.text("version")?,
                }
            }
            _ => {
                inner.only(&["packages"])?;
                let packages = inner.words("packages")?;
                if packages.is_empty() {
                    return Err(PlanRefusal::at(&inner.place("packages"), "empty"));
                }
                if let Some(stray) = packages.iter().find(|pin| !PinForms::pin(pin)) {
                    return Err(PlanRefusal::at(&inner.place("packages"), format!("not a pin of one exact version: {stray}")));
                }
                Self::Pip { packages }
            }
        };
        if !EngineFolder::holds(source.version()) {
            return Err(PlanRefusal::folder(
                source.version_field(),
                format!("the version {:?} names no folder", source.version()),
            ));
        }
        Ok(source)
    }
}

/// One step after the source is in place: a line for the shell, run in the version's folder as the scout's own user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallStep {
    /// The line.
    pub run: String,
    /// What it does, for a person; none when the package does not say.
    pub say: Option<String>,
}

/// What the machine must have before the scout installs: its system part, which the owner of the machine installs and the scout only names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EngineNeeds {
    /// Programs the machine must have on its `PATH`.
    pub tools: Vec<String>,
    /// CUDA of this release or newer.
    pub cuda: Option<Release>,
    /// Python of this release or newer.
    pub python: Option<Release>,
    /// What else the system needs, for a person.
    pub notes: Option<String>,
}

/// What a scout installs: the engine, its source, the files beside it, the steps after them, what the machine must have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnginePlan {
    /// The engine's id.
    pub engine: String,
    /// Where it comes from.
    pub source: EngineSource,
    /// The files it takes beside its source, in order; none where the package says none.
    pub fetch: Vec<FetchFile>,
    /// The steps after them, in order.
    pub install: Vec<InstallStep>,
    /// What the machine must have.
    pub needs: EngineNeeds,
}

impl EnginePlan {
    /// The fields a plan has.
    const FIELDS: [&'static str; 5] = ["engine", "source", "fetch", "install", "needs"];

    /// The version it installs: the source's.
    pub fn version(&self) -> &str {
        self.source.version()
    }

    /// `engine@version`: the install's name in a job's record and in words.
    pub fn tag(&self) -> String {
        format!("{}@{}", self.engine, self.version())
    }

    /// As the controller sends it, under the package's names. No file beside the source is no `fetch` at all: a plan of before reads as
    /// it did.
    pub fn json(&self) -> Value {
        let steps: Vec<Value> = self
            .install
            .iter()
            .map(|step| match &step.say {
                Some(say) => json!({"run": step.run, "say": say}),
                None => json!({"run": step.run}),
            })
            .collect();
        let mut needs = Map::new();
        if !self.needs.tools.is_empty() {
            needs.insert("tools".to_string(), json!(self.needs.tools));
        }
        for (name, release) in [("cuda", &self.needs.cuda), ("python", &self.needs.python)] {
            if let Some(release) = release {
                needs.insert(name.to_string(), json!(release.text()));
            }
        }
        if let Some(notes) = &self.needs.notes {
            needs.insert("notes".to_string(), json!(notes));
        }
        let mut plan = json!({"engine": self.engine, "source": self.source.json(), "install": steps, "needs": needs});
        if !self.fetch.is_empty() {
            crate::Coerce::put(&mut plan, "fetch", Value::Array(self.fetch.iter().map(FetchFile::json).collect()));
        }
        plan
    }

    /// The plan `said` is, or why it is none: the first field that does not read, by its place.
    pub fn read(said: &Value) -> Result<Self, PlanRefusal> {
        let top = PlanFields::of("plan", said)?;
        top.only(&Self::FIELDS)?;
        let engine = top.text("engine")?;
        if !EngineFolder::holds(&engine) {
            return Err(PlanRefusal::at("engine", format!("{engine:?} names no folder")));
        }
        let source = EngineSource::read(&top.table("source")?)?;
        let fetch = FetchFile::read_all(&top)?;
        Ok(Self { engine, source, fetch, install: Self::steps(&top)?, needs: Self::needs(&top)? })
    }

    fn steps(top: &PlanFields<'_>) -> Result<Vec<InstallStep>, PlanRefusal> {
        let Some(steps) = top.map.get("install") else {
            return Ok(Vec::new());
        };
        let steps = steps.as_array().ok_or_else(|| PlanRefusal::at("install", "a list of steps"))?;
        let mut out = Vec::new();
        for (at, step) in steps.iter().enumerate() {
            let fields = PlanFields::of(&format!("install[{}]", at + 1), step)?;
            fields.only(&["run", "say"])?;
            let run = fields.text("run")?;
            if PinForms::asks_root(&run) {
                return Err(PlanRefusal::at(&fields.place("run"), "root: the system part is the owner's, in [needs]"));
            }
            out.push(InstallStep { run, say: fields.optional_text("say")? });
        }
        Ok(out)
    }

    fn needs(top: &PlanFields<'_>) -> Result<EngineNeeds, PlanRefusal> {
        if !top.has("needs") {
            return Ok(EngineNeeds::default());
        }
        let fields = top.table("needs")?;
        fields.only(&["tools", "cuda", "python", "notes"])?;
        let tools = if fields.has("tools") { fields.words("tools")? } else { Vec::new() };
        let release = |name: &str| -> Result<Option<Release>, PlanRefusal> {
            match fields.optional_text(name)? {
                Some(text) => Release::read(&text)
                    .map(Some)
                    .ok_or_else(|| PlanRefusal::at(&fields.place(name), format!("not a release: {text}"))),
                None => Ok(None),
            }
        };
        Ok(EngineNeeds { tools, cuda: release("cuda")?, python: release("python")?, notes: fields.optional_text("notes")? })
    }
}

/// Why a plan does not read: the place of the field, as the package names it, and what is wrong there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanRefusal {
    /// The place: `source.git.commit`, `install[2].run`.
    pub at: String,
    /// What is wrong there.
    pub says: String,
    /// Whether it is the version, which reads in every form and still names no folder: the one refusal of a plan that a package the
    /// format takes can meet, and the package's reader says it so (`runner::package`).
    pub folder: bool,
}

impl PlanRefusal {
    fn at(at: &str, says: impl Into<String>) -> Self {
        Self { at: at.to_string(), says: says.into(), folder: false }
    }

    fn folder(at: &str, says: impl Into<String>) -> Self {
        Self { at: at.to_string(), says: says.into(), folder: true }
    }
}

impl std::fmt::Display for PlanRefusal {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{}: {}", self.at, self.says)
    }
}

impl std::error::Error for PlanRefusal {}

/// The fields of one object of a plan, with its place for the words of a refusal.
struct PlanFields<'a> {
    at: String,
    map: &'a Map<String, Value>,
}

impl<'a> PlanFields<'a> {
    fn of(at: &str, said: &'a Value) -> Result<Self, PlanRefusal> {
        let map = said.as_object().ok_or_else(|| PlanRefusal::at(at, "an object"))?;
        Ok(Self { at: at.to_string(), map })
    }

    fn place(&self, name: &str) -> String {
        if self.at == "plan" { name.to_string() } else { format!("{}.{name}", self.at) }
    }

    fn has(&self, name: &str) -> bool {
        self.map.contains_key(name)
    }

    /// Refuses a field not among `known`.
    fn only(&self, known: &[&str]) -> Result<(), PlanRefusal> {
        match self.map.keys().find(|name| !known.contains(&name.as_str())) {
            Some(stray) => Err(PlanRefusal::at(&self.place(stray), "a field the plan does not know")),
            None => Ok(()),
        }
    }

    fn table(&self, name: &str) -> Result<PlanFields<'a>, PlanRefusal> {
        let said = self.map.get(name).ok_or_else(|| PlanRefusal::at(&self.place(name), "required"))?;
        PlanFields::of(&self.place(name), said)
    }

    /// One line of words, required: not empty, no control letter.
    fn text(&self, name: &str) -> Result<String, PlanRefusal> {
        self.optional_text(name)?.ok_or_else(|| PlanRefusal::at(&self.place(name), "required"))
    }

    fn optional_text(&self, name: &str) -> Result<Option<String>, PlanRefusal> {
        let Some(said) = self.map.get(name) else {
            return Ok(None);
        };
        let text = said.as_str().ok_or_else(|| PlanRefusal::at(&self.place(name), "text"))?;
        if text.is_empty() || text.chars().any(char::is_control) {
            return Err(PlanRefusal::at(&self.place(name), "one line of words"));
        }
        Ok(Some(text.to_string()))
    }

    /// A word of `form`, required.
    fn formed(&self, name: &str, form: fn(&str) -> bool) -> Result<String, PlanRefusal> {
        let text = self.text(name)?;
        if !form(&text) {
            return Err(PlanRefusal::at(&self.place(name), format!("not of its form: {text}")));
        }
        Ok(text)
    }

    /// An address: one word, and no option of the tool that fetches it.
    fn address(&self, name: &str) -> Result<String, PlanRefusal> {
        self.formed(name, |text| !text.starts_with('-') && !text.chars().any(char::is_whitespace))
    }

    /// A list of words: none empty, none twice.
    fn words(&self, name: &str) -> Result<Vec<String>, PlanRefusal> {
        let list =
            self.map.get(name).and_then(Value::as_array).ok_or_else(|| PlanRefusal::at(&self.place(name), "a list of words"))?;
        let mut out: Vec<String> = Vec::new();
        for said in list {
            let word = said.as_str().filter(|word| !word.is_empty() && !word.chars().any(|letter| letter.is_whitespace()));
            let word = word.ok_or_else(|| PlanRefusal::at(&self.place(name), "a list of words"))?;
            if out.iter().any(|seen| seen == word) {
                return Err(PlanRefusal::at(&self.place(name), format!("{word} twice")));
            }
            out.push(word.to_string());
        }
        Ok(out)
    }
}
