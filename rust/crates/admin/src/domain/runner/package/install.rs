//! What a package says of its install (#222): `[source]`, `[[fetch]]` (#225), `[[install]]` and `[needs]`, read into its plan
//! (`rules::EnginePlan`), whose source says the version the package pins. A scout of 2.79.0 and older installed from such a plan; since
//! #715 nothing does, an agent installs by the words of the window «Поставить движок» (#714). A package that says no source has no plan.

use super::{PackageRefusal, Why};
use rules::{EngineFolder, EnginePlan, EngineSource};
use serde_json::{Map, Value, json};
use toml::{Table, Value as Toml};

/// The install part of one package.
pub(super) struct InstallReading;

impl InstallReading {
    /// The sections a plan is made of, by the names the package and the plan share.
    const SECTIONS: [&'static str; 4] = ["source", "fetch", "install", "needs"];

    /// What a step of `[[install]]` says to the package's guard and to a person, and not to the plan: the mark of a step that downloads
    /// through its engine's signed feed (`fetches`, #544). Such a step runs as any other, so the plan, whose reading knows a step's `run`
    /// and `say` alone, does not carry the mark.
    const STEP_MARKS: [&'static str; 1] = ["fetches"];

    /// The plan of the engine `id`'s package `doc`, already held to the format; none when it says no source. The refusals a package that
    /// passed its format meets here: files to fetch with no source to put them beside (`Why::Required`), one name for two of them
    /// (`Why::Repeat`), a version that names no folder (`Why::Folder`); any other is the two readings parting, the program's defect
    /// (`Why::Plan`).
    pub(super) fn of(doc: &Table, id: &str) -> Result<Option<EnginePlan>, PackageRefusal> {
        if !doc.contains_key("source") {
            if doc.contains_key("fetch") {
                return Err(PackageRefusal::at(
                    "source",
                    Why::Required,
                    "the files of [[fetch]] land in the version's folder, which the source names",
                ));
            }
            return Ok(None);
        }
        Self::names_once(doc)?;
        let mut plan = Map::new();
        plan.insert("engine".to_string(), json!(id));
        for section in Self::SECTIONS {
            if let Some(said) = doc.get(section) {
                plan.insert(section.to_string(), Self::json(said));
            }
        }
        let steps = plan.get_mut("install").and_then(Value::as_array_mut).into_iter().flatten();
        for step in steps.filter_map(Value::as_object_mut) {
            for mark in Self::STEP_MARKS {
                step.remove(mark);
            }
        }
        EnginePlan::read(&Value::Object(plan)).map(Some).map_err(|refused| {
            let why = if refused.folder { Why::Folder } else { Why::Plan };
            PackageRefusal::at(refused.at, why, refused.says)
        })
    }

    /// Each file of `[[fetch]]` under a name of its own: two cannot land under one name in the version's folder. The scout's reading
    /// refuses it too; here it is refused as the format's cases name it.
    fn names_once(doc: &Table) -> Result<(), PackageRefusal> {
        let files = doc.get("fetch").and_then(Toml::as_array).into_iter().flatten();
        let mut seen: Vec<&str> = Vec::new();
        for (at, file) in files.enumerate() {
            // The format makes each file say its name (schema.rs): one that does not was refused before this.
            let name = file.get("name").and_then(Toml::as_str);
            if let Some(twice) = name.filter(|name| seen.contains(name)) {
                return Err(PackageRefusal::at(format!("fetch[{}].name", at + 1), Why::Repeat, format!("{twice} twice")));
            }
            seen.extend(name);
        }
        Ok(())
    }

    /// A version to come (`[[newer]]`, what its authors published past the pinned one) is never the one the source pins: a package that
    /// says its own version again as one to come says nothing to come, and a page would offer an update to what is installed. It names
    /// the folder it installs into, as the source's version does (`Why::Folder`). An archive's names its archive and its SHA-256 together
    /// (#306), as `[source.archive]` does — an address with no sum would be installed unpinned —, and only an archive's does: a version
    /// of a package from git is a tag, of one from pip a pin (`Why::Excludes`).
    pub(super) fn newer(doc: &Table, plan: &EnginePlan) -> Result<(), PackageRefusal> {
        let said = doc.get("newer").and_then(Toml::as_array).into_iter().flatten();
        for (at, newer) in said.enumerate() {
            let place = |name: &str| format!("newer[{}].{name}", at + 1);
            let version = newer.get("version").and_then(Toml::as_str);
            if version == Some(plan.version()) {
                return Err(PackageRefusal::at(
                    place("version"),
                    Why::Newer,
                    format!("{} is the version the source pins", plan.version()),
                ));
            }
            if let Some(version) = version.filter(|version| !EngineFolder::holds(version)) {
                return Err(PackageRefusal::at(
                    place("version"),
                    Why::Folder,
                    format!("the version {version:?} names no folder"),
                ));
            }
            let (url, sha256) = (newer.get("url").is_some(), newer.get("sha256").is_some());
            if (url || sha256) && !matches!(plan.source, EngineSource::Archive { .. }) {
                return Err(PackageRefusal::at(
                    place(if url { "url" } else { "sha256" }),
                    Why::Excludes,
                    format!("a version of a package from {} names no archive: only an archive's does", plan.source.kind()),
                ));
            }
            if url != sha256 {
                return Err(PackageRefusal::at(
                    place(if url { "sha256" } else { "url" }),
                    Why::Required,
                    "an archive's version names its archive and its SHA-256 together",
                ));
            }
        }
        Ok(())
    }

    /// A TOML value as the JSON a plan is read from. Dates and numbers come over as they are: where a plan takes text, it refuses them
    /// by their place.
    fn json(said: &Toml) -> Value {
        match said {
            Toml::String(text) => json!(text),
            Toml::Integer(number) => json!(number),
            Toml::Float(number) => json!(number),
            Toml::Boolean(flag) => json!(flag),
            Toml::Datetime(moment) => json!(moment.to_string()),
            Toml::Array(items) => Value::Array(items.iter().map(Self::json).collect()),
            Toml::Table(table) => Value::Object(table.iter().map(|(name, inner)| (name.clone(), Self::json(inner))).collect()),
        }
    }
}
