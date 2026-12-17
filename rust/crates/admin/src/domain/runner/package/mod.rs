//! An engine described by a file (docs/engine-packages.md, issue #221): `engines/<id>/engine.toml` in this repository, and the same
//! format in an engine's own repository as `caravan-engine.toml` (#224). A package is held to the format's one table
//! (contract/engine_package.json), then to what only the program knows (`PackageChecks`), then read into the registry's row
//! (`RowReading`): the row a runner of the program used to write in Rust, field for field. What a package says beside its row — its own
//! words, its jobs, its licence, its plan — is read into owned data (`PackageFacts`), without the row's leak: a package added by link
//! (`LinkRules`) is read so, as often as it is asked about. The files its cells fetch (`[assets]`, #229) are read with the row: the
//! catalog's alone, compiled in with it (build.rs). Its start line (`[start]`, #397) is held to its rules (start_rules.rs) and read into
//! the row, where the line's one reader takes it (`StartLine`, runner/start_line.rs, #398). `MemoryPlan` reads what a start and a trial
//! take from the package's memory rule (#409).
//!
//! Strict on purpose: a field or a capability the format does not know is refused by name, never passed over, and a refusal names the
//! file and the place, `engines/whisper/engine.toml: server.heath: a field the format does not know`.

mod assets;
mod checks;
mod facts;
mod forever;
mod install;
mod kind;
mod linked;
mod row;
mod schema;
mod shelf;
mod start_rules;
mod start_text;
#[cfg(test)]
mod tests;

pub use assets::PackageAssets;
pub use facts::{NewerVersion, OwnWords, PackageFacts};
pub use linked::{GitAddress, LinkRules, LinkSeen};
pub use shelf::PackageShelf;
pub(crate) use shelf::TableAsset;
pub(super) use start_text::{CaravanHole, FieldWords, Hole, Piece, StartText};

use super::{MemoryPlan, RunnerRow};
use crate::common::model_jobs::ModelJobs;
use crate::config::fields::ConfigFields;
use assets::AssetsReading;
use checks::PackageChecks;
use install::InstallReading;
use row::RowReading;
use schema::{PackageSchema, Vocabularies};
use toml::{Table, Value as Toml};

/// Why a package does not read, as one word: the word the format's cases name, and the guard says the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The text is no TOML.
    Toml,
    /// A version of the format this caravan does not read.
    Format,
    /// A field or a section the format does not know.
    Unknown,
    /// A field the format makes a package say.
    Required,
    /// A value written as another kind: a word for a switch.
    Type,
    /// An empty word, list or table: nothing is said by leaving it out.
    Empty,
    /// A word twice in one list, or a config field for two meanings.
    Repeat,
    /// A word none of those the field takes.
    Choice,
    /// A text not of its kind's form: an id in capitals, a path with no `/`.
    Form,
    /// A number below the least the field takes.
    Range,
    /// Not exactly one of the fields of which one must stand.
    OneOf,
    /// A field said beside one that excludes it: a frozen package (`[frozen]`) that names a version to move to (`[[newer]]`).
    Excludes,
    /// A config field or a meaning the program does not have.
    Vocabulary,
    /// Help for a config field that the package does not name.
    FieldOwner,
    /// An id other than its folder's.
    Id,
    /// Voices of a way of talking the engine does not have.
    Voices,
    /// A pattern that does not compile.
    Pattern,
    /// A reserve where a launcher keeps no free memory, or none where it does.
    Ram,
    /// A figure where the memory rule is not fixed, or none where it is.
    Memory,
    /// An install step that asks for root.
    Install,
    /// A word of the caravan's dictionary in a package of the engine's own, which says its words itself (#224).
    Keys,
    /// An id the caravan has already: an engine of its own, of its catalog or added by another link (#224).
    Taken,
    /// A source other than the link the package was read from: another repository, tag or commit than the one looked at (#224).
    Link,
    /// A version that names no folder of `~/engines/<id>`.
    Folder,
    /// A file a scout fetches, said otherwise than a cell can have it: the package's description, a file of its folder no list names,
    /// one name of two packages.
    Asset,
    /// A version to come that is the one the source pins.
    Newer,
    /// The plan a scout reads refuses what the format took: the two readings part, the program's defect.
    Plan,
    /// A start line with a hole the caravan does not fill, without the caravan's port, or listening everywhere.
    Start,
    /// A package a runner of the program serves and the catalog lacks.
    Missing,
    /// A package nothing starts: no runner of the program takes it, it says no start line and its cells are not llama.cpp's.
    Untaken,
    /// A package two runners of the program take.
    Twice,
    /// The format's own table does not read: the program's defect.
    Table,
}

impl Why {
    /// Its word and what it says. A `match`, so a reason added without its words does not compile.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Toml => ("toml", "the text is no TOML"),
            Self::Format => ("format", "a version of the format this caravan does not read"),
            Self::Unknown => ("unknown", "a field the format does not know"),
            Self::Required => ("required", "a field the format makes a package say"),
            Self::Type => ("type", "written as another kind"),
            Self::Empty => ("empty", "empty"),
            Self::Repeat => ("repeat", "said twice"),
            Self::Choice => ("choice", "none of the words the field takes"),
            Self::Form => ("form", "not of its kind's form"),
            Self::Range => ("range", "below the least the field takes"),
            Self::OneOf => ("one-of", "not exactly one of its fields"),
            Self::Excludes => ("excludes", "said beside a field that excludes it"),
            Self::Vocabulary => ("vocabulary", "a word the program does not have"),
            Self::FieldOwner => ("field-owner", "a config field the package does not name"),
            Self::Id => ("id", "an id other than its folder's"),
            Self::Voices => ("voices", "voices of a way of talking the engine does not have"),
            Self::Pattern => ("pattern", "a pattern that does not compile"),
            Self::Ram => ("ram", "the memory a launcher keeps, said otherwise than it keeps it"),
            Self::Memory => ("memory", "the memory rule's figure, said otherwise than the rule"),
            Self::Install => ("install", "an install step that asks for root"),
            Self::Keys => ("keys", "a word of the caravan's dictionary: a package of the engine's own says its words itself"),
            Self::Taken => ("taken", "an id the caravan has already"),
            Self::Link => ("link", "a source other than the link the package was read from"),
            Self::Folder => ("folder", "a version that names no folder: ~/engines/<id>/<version>"),
            Self::Asset => ("asset", "a file a scout fetches, said otherwise than a cell can have it"),
            Self::Newer => ("newer", "a version to come that is the one the source pins"),
            Self::Plan => ("plan", "the plan a scout reads refuses it"),
            Self::Start => ("start", "a start line the caravan cannot start"),
            Self::Missing => ("missing", "a package a runner of the program serves, not in the catalog"),
            Self::Untaken => ("untaken", "a package nothing starts"),
            Self::Twice => ("twice", "a package two runners take"),
            Self::Table => ("table", "the format's table does not read"),
        }
    }

    /// The word the format's cases name.
    pub fn word(self) -> &'static str {
        self.words().0
    }

    fn says(self) -> &'static str {
        self.words().1
    }
}

/// A package that does not read: its file, the place in it, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageRefusal {
    /// The file, as the repository names it: `engines/<id>/engine.toml`.
    pub file: String,
    /// The place in it, as the format's cases name it: `server.health`, `install[2].run`; empty for the whole file.
    pub at: String,
    /// Why, in one word.
    pub why: Why,
    /// What was found, in words.
    pub detail: String,
}

impl PackageRefusal {
    pub(super) const UPDATE_MEMORY: &'static str =
        "Update the engine package. Declare fields in [start] and their memory and placement rules in [memory] and [devices].";

    /// The report and the scout may see the category, never the parser's input, file or field path.
    pub(crate) fn assembly_message(&self) -> String {
        match self.why {
            Why::Unknown if self.at == "meanings" => {
                "The engine package uses the obsolete meanings section. Update the package.".into()
            }
            Why::Toml => "The engine package is not valid TOML.".into(),
            Why::Folder => "The engine package specifies an invalid version folder.".into(),
            why => format!("Cannot read the engine package ({}).", why.says()),
        }
    }

    /// A historical package cannot keep reservations without explicit bindings.
    pub(crate) fn update_memory(&self) -> Option<rules::AppError> {
        (self.detail == Self::UPDATE_MEMORY)
            .then(|| rules::AppError::new(Self::UPDATE_MEMORY).said("packageMemoryUpdate", [("field", self.at.clone())]))
    }

    /// A refusal at `at`, its file named later (`of`).
    pub(super) fn at(at: impl Into<String>, why: Why, detail: impl Into<String>) -> Self {
        Self { file: String::new(), at: at.into(), why, detail: detail.into() }
    }

    /// The same refusal, of `file`.
    pub(super) fn of(mut self, file: &str) -> Self {
        self.file = file.to_string();
        self
    }

    /// A package of `file` whose id `id` is an engine the caravan has of its own already (#224): a link to that engine adds it, and its
    /// id is no new package's.
    pub fn taken(id: &str, file: &str) -> Self {
        Self::at("engine.id", Why::Taken, format!("{id} is an engine of the caravan's own: give the package an id of its own"))
            .of(file)
    }
}

impl std::fmt::Display for PackageRefusal {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let place = if self.at.is_empty() { String::new() } else { format!("{}: ", self.at) };
        let detail = if self.detail.is_empty() { String::new() } else { format!(" ({})", self.detail) };
        write!(out, "{}: {place}{}{detail}", self.file, self.why.says())
    }
}

impl std::error::Error for PackageRefusal {}

/// What a package is held to: the format's table, and the program's lists of config fields and meanings.
pub(super) struct PackageRules {
    schema: PackageSchema,
    words: Vocabularies,
}

impl PackageRules {
    /// The program's own.
    pub(super) fn program() -> Result<Self, PackageRefusal> {
        Ok(Self {
            schema: PackageSchema::program()?,
            words: Vocabularies { config_fields: &ConfigFields::ALL, jobs: &ModelJobs::JOBS },
        })
    }
}

/// One package, read: its row, what it says beside it, and the files a scout fetches before a cell of it starts.
pub(super) struct EnginePackage {
    row: RunnerRow,
    facts: PackageFacts,
    assets: Vec<&'static str>,
}

impl EnginePackage {
    /// The package `text`, of the engine `id` (its folder's name): held to the format, then to what only the program knows, then read into
    /// its row. `file` names it in a refusal.
    pub(super) fn read(file: &str, id: &str, text: &str, rules: &PackageRules) -> Result<Self, PackageRefusal> {
        let (doc, plan) = Self::held(file, id, text, rules)?;
        let refuse = |refusal: PackageRefusal| refusal.of(file);
        let assets = AssetsReading::of(&doc).map_err(refuse)?;
        let memory = MemoryPlan::of(&doc);
        let row = RowReading::of(&doc, memory).map_err(refuse)?;
        let facts = PackageFacts::of(&doc, id, plan, memory.rule());
        Ok(Self { row, facts, assets })
    }

    /// What the package `text` of the engine `id`, added by link (#224), says beside its row: held as `read` holds it, then to what a
    /// package of the engine's own says of its start (`LinkRules::start`), without reading the row: nothing of it is leaked (forever.rs).
    /// `file` names it in a refusal.
    pub(super) fn linked(file: &str, id: &str, text: &str, rules: &PackageRules) -> Result<PackageFacts, PackageRefusal> {
        let (doc, plan) = Self::held(file, id, text, rules)?;
        LinkRules::start(&doc).map_err(|refusal| refusal.of(file))?;
        Ok(PackageFacts::of(&doc, id, plan, MemoryPlan::of(&doc).rule()))
    }

    /// The package held to the format, its id, the program's rules and its plan: its table and install plan.
    fn held(
        file: &str,
        id: &str,
        text: &str,
        rules: &PackageRules,
    ) -> Result<(Table, Option<rules::EnginePlan>), PackageRefusal> {
        let refuse = |refusal: PackageRefusal| refusal.of(file);
        let doc: Table =
            text.parse().map_err(|error: toml::de::Error| refuse(PackageRefusal::at("", Why::Toml, error.to_string())))?;
        rules.schema.check(&doc, &rules.words).map_err(refuse)?;
        let said = doc.get("engine").and_then(Toml::as_table).and_then(|engine| engine.get("id")).and_then(Toml::as_str);
        if said != Some(id) {
            return Err(refuse(PackageRefusal::at("engine.id", Why::Id, format!("{} in the folder {id}", said.unwrap_or("")))));
        }
        PackageChecks { doc: &doc }.run().map_err(refuse)?;
        let plan = InstallReading::of(&doc, id).map_err(refuse)?;
        if let Some(plan) = &plan {
            InstallReading::newer(&doc, plan).map_err(refuse)?;
        }
        Ok((doc, plan))
    }

    /// Its row.
    pub(super) fn row(&self) -> RunnerRow {
        self.row
    }

    /// The files a scout fetches before a cell of it starts, in the package's order.
    pub(super) fn assets(&self) -> Vec<&'static str> {
        self.assets.clone()
    }

    /// What it says beside its row, given away: the shelf keeps it.
    pub(super) fn into_facts(self) -> PackageFacts {
        self.facts
    }
}
