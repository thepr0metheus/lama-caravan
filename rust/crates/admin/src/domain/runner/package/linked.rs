//! A package added by link (#224): the description an engine's own repository carries (`caravan-engine.toml`), or the one a person wrote
//! from a draft, kept in the controller's data and never in the catalog compiled in. It is held to the format and the program's rules as a
//! package of the catalog is (`EnginePackage::linked`, nothing leaked), then to what a package of the engine's own must say beside them:
//! where its server listens and no files of its own (#397), its words its own — the caravan's dictionary has no word of an engine it has
//! never seen —, its name, where it comes from, and the licence a person agrees to before an install.

use super::start_text::{CaravanHole, Hole, StartText};
use super::{EnginePackage, PackageFacts, PackageRefusal, PackageRules, Why};
use crate::domain::runner::RunnerRow;
use rules::EngineSource;
use toml::{Table, Value as Toml};

/// The repository a package was read from, and where it stood: the link a person gave, the tag looked at and its commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkSeen {
    /// The repository's address, as the person gave it.
    pub url: String,
    /// The tag looked at.
    pub tag: String,
    /// The commit the tag stood at.
    pub commit: String,
}

/// One repository's address in one form, so two ways of writing it are seen as one: the scheme, the user, a trailing `/` and `.git` left
/// out, the scp-like `git@host:path` read as `host/path`, letters small — the hosts the caravan meets (GitHub, GitLab, Forgejo) do not tell
/// an owner or a repository by the case of its letters.
pub struct GitAddress;

impl GitAddress {
    /// `host/path` of `url`.
    pub fn key(url: &str) -> String {
        let said = url.trim();
        let (rest, scp) = match said.split_once("://") {
            Some((_, rest)) => (rest, false),
            None => (said, true),
        };
        let rest = rest.rsplit_once('@').map_or(rest, |(_, after)| after);
        let rest = if scp { rest.replacen(':', "/", 1) } else { rest.to_string() };
        let rest = rest.trim_end_matches('/');
        rest.strip_suffix(".git").unwrap_or(rest).trim_end_matches('/').to_lowercase()
    }

    /// Whether `one` and `other` name the same repository.
    pub fn same(one: &str, other: &str) -> bool {
        let key = Self::key(one);
        !key.is_empty() && key == Self::key(other)
    }
}

/// What a package added by link is held to, beside the format.
pub struct LinkRules;

impl LinkRules {
    /// What a refusal of such a package calls its file: the format's name in an engine's own repository.
    pub const FILE: &'static str = "caravan-engine.toml";

    /// The package `text` of the engine `id`, added by link, or the first thing it says wrong, by its place. `seen` is the link it was read
    /// from, when it is being added: a package that installs another repository, tag or commit than the one looked at is refused, for the
    /// person agrees to what was shown. A package stored already is read again without it (`LinkedPackages`).
    pub fn hold(id: &str, text: &str, seen: Option<&LinkSeen>) -> Result<PackageFacts, PackageRefusal> {
        let rules = PackageRules::program()?;
        let facts = EnginePackage::linked(Self::FILE, id, text, &rules)?;
        Self::own(&facts).map_err(|refusal| refusal.of(Self::FILE))?;
        if let Some(seen) = seen {
            Self::from_link(&facts, seen).map_err(|refusal| refusal.of(Self::FILE))?;
        }
        Ok(facts)
    }

    /// The row of the package `text` of the engine `id`, added by link and read whole already (`hold`): what a runner of it is made of
    /// (#322). Its words are the program's own text from then on (forever.rs), as a row of the catalog's is: a row is made once per reading
    /// of the texts the controller's data holds, and those change when a person adds or takes away an engine.
    pub fn row(id: &str, text: &str) -> Result<RunnerRow, PackageRefusal> {
        let rules = PackageRules::program()?;
        Ok(EnginePackage::read(Self::FILE, id, text, &rules)?.row())
    }

    /// What a package of the engine's own says of its start, its table `doc` held to the format already. No files of its own (`[assets]`):
    /// the controller hands a scout the catalog's files alone, so its start runs what its install laid in its version's folder, `{home}`.
    /// And the address its server listens on, in the head of its line (`{host}`), which always stands: the caravan knows nothing of where
    /// an engine it has never seen listens by itself, and a cell listens on the loopback alone.
    pub(super) fn start(doc: &Table) -> Result<(), PackageRefusal> {
        if doc.contains_key("assets") {
            return Err(PackageRefusal::at(
                "assets",
                Why::Asset,
                "the controller holds no file of a package added by link: its start runs what its install laid in {home}",
            ));
        }
        let head = doc.get("start").and_then(Toml::as_table).and_then(|start| start.get("command")).and_then(Toml::as_str);
        let Some(head) = head else { return Ok(()) };
        let holes = StartText::shell(head).map_err(|why| PackageRefusal::at("start.command", Why::Start, why))?;
        if !holes.contains(&Hole::Caravan(CaravanHole::Host)) {
            return Err(PackageRefusal::at(
                "start.command",
                Why::Start,
                "a package of the engine's own says where its server listens, in the head of its line: {host}",
            ));
        }
        Ok(())
    }

    /// Its words its own, its name said, a source to install from and a licence to agree to.
    fn own(facts: &PackageFacts) -> Result<(), PackageRefusal> {
        if let Some(key) = facts.keys.first() {
            return Err(PackageRefusal::at(
                format!("words.{key}"),
                Why::Keys,
                "use the package's own words under [words], in at least English",
            ));
        }
        if !facts.name.said() {
            return Err(PackageRefusal::at(
                "words.name",
                Why::Required,
                "the engine's name in its own words: the caravan has none of it",
            ));
        }
        if facts.plan.is_none() {
            return Err(PackageRefusal::at(
                "source",
                Why::Required,
                "where the engine comes from: the caravan installs it from there",
            ));
        }
        if facts.license.is_none() {
            return Err(PackageRefusal::at(
                "license.spdx",
                Why::Required,
                "the licence is shown before an install and agreed to",
            ));
        }
        Ok(())
    }

    /// A repository's source is the link looked at, at its tag and its commit. An archive or pip packages are where the engine's own
    /// package says the engine comes from; the link is where that package was read.
    fn from_link(facts: &PackageFacts, seen: &LinkSeen) -> Result<(), PackageRefusal> {
        let Some(EngineSource::Git { url, tag, commit }) = facts.plan.as_ref().map(|plan| &plan.source) else {
            return Ok(());
        };
        if !GitAddress::same(url, &seen.url) {
            return Err(PackageRefusal::at(
                "source.git.url",
                Why::Link,
                format!("{url}, and the link looked at is {}", seen.url),
            ));
        }
        if *tag != seen.tag {
            return Err(PackageRefusal::at("source.git.tag", Why::Link, format!("{tag}, and the tag looked at is {}", seen.tag)));
        }
        if *commit != seen.commit {
            return Err(PackageRefusal::at(
                "source.git.commit",
                Why::Link,
                format!("{commit}, and {} stood at {}", seen.tag, seen.commit),
            ));
        }
        Ok(())
    }
}
