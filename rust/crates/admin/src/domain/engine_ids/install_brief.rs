//! The words a person gives an agent to install an engine for the caravan (#714, the window «Поставить движок» on /engines, the owner's
//! word of 2026-12-20): the machine, the link of the engine's project on GitHub, and what makes the engine one the caravan can start —
//! its folder and its mark as the scout reads them, its engine ID made through the agents' API, an adapter where one line is not enough,
//! and offers of the aliases' commands that a person takes on the page. The caravan asks GitHub nothing: the agent reads the project.
//!
//! The words are built here, from the program's own facts (the places of a launch line, the mark's name, the rule of a folder's word, the
//! limits of an adapter and of the offers), so they cannot name a place or a limit the program does not have; the calls they show are made
//! to the real routes by a test, with the bodies they show. English, the language agents read code in. They carry no secret: the agent
//! uses its own token. Since #715 these words are the one way an engine gets installed: the caravan installs none itself.

use super::{AdapterFile, AdapterRevision, CommandOffers, OnMachines};
use crate::domain::engine_choices::EngineChoices;
use crate::domain::host::HostRecord;
use crate::store::base::Document;
use crate::store::topology::Topology;
use rules::{AppError, Coerce, EngineFolder, EngineHome};
use serde_json::{Value, json};

/// A project on GitHub as a person pastes its link: `https://github.com/<owner>/<repository>`, a `/` after it at most. No password, no
/// port, no path past the repository, no query, no fragment: a link with more is not the link of a project, and no words are built on it.
pub struct GitHubProject {
    owner: String,
    repository: String,
}

impl GitHubProject {
    const HOME: &'static str = "https://github.com/";
    /// GitHub's own bounds of an account's name and of a repository's.
    const OWNER_MOST: usize = 39;
    const REPOSITORY_MOST: usize = 100;

    /// The project `link` names; none for a link that names no project.
    pub fn read(link: &str) -> Option<Self> {
        let path = link.trim().strip_prefix(Self::HOME)?;
        let path = path.strip_suffix('/').unwrap_or(path);
        let (owner, repository) = path.split_once('/')?;
        (Self::owner_fits(owner) && Self::repository_fits(repository))
            .then(|| Self { owner: owner.to_string(), repository: repository.to_string() })
    }

    /// An account's name: letters, digits and single `-` inside.
    fn owner_fits(owner: &str) -> bool {
        (1..=Self::OWNER_MOST).contains(&owner.len())
            && owner.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '-')
            && !owner.starts_with('-')
            && !owner.ends_with('-')
    }

    /// A repository's name: letters, digits, `.`, `_` and `-`, and never `.` or `..` alone.
    fn repository_fits(repository: &str) -> bool {
        (1..=Self::REPOSITORY_MOST).contains(&repository.len())
            && repository.chars().all(|letter| letter.is_ascii_alphanumeric() || "._-".contains(letter))
            && repository != "."
            && repository != ".."
    }

    /// Its link, as the words say it.
    pub fn link(&self) -> String {
        format!("{}{}/{}", Self::HOME, self.owner, self.repository)
    }

    /// The engine's word the words propose: the repository's name in small letters, when it names one folder (`EngineFolder`).
    pub fn engine(&self) -> Option<String> {
        let word = self.repository.to_ascii_lowercase();
        EngineFolder::holds(&word).then_some(word)
    }
}

/// The machine the words name: its name as the pages say it (`HostRecord::aliased`, the name a person gave it, review I2 of !1205), its
/// `hostId`, which `onMachines` names it by, and its address, when the caravan knows one.
struct BriefMachine {
    name: String,
    host_id: String,
    address: String,
}

impl BriefMachine {
    /// Machine `host_id` of the board, refused when it is not there or its scout runs no assemblies: no engine runs on it.
    fn of(doc: &Document, host_id: &str) -> Result<Self, AppError> {
        let (hosts, aliases) = Topology::hosts_and_aliases(doc);
        let record = hosts.get(host_id).filter(|record| OnMachines::runs_assemblies(record));
        let record =
            record.ok_or_else(|| AppError::with_status(format!("no machine {host_id} whose scout runs assemblies"), 404))?;
        let mut row = record.clone();
        Coerce::put(&mut row, "id", json!(host_id));
        let shown = HostRecord::aliased(row, &aliases);
        let name = EngineChoices::machine(&shown, host_id);
        Ok(Self { name, host_id: host_id.to_string(), address: Coerce::stripped(record.get("ip")) })
    }

    fn said(&self) -> String {
        let named = format!("{} (hostId {})", self.name, self.host_id);
        if self.address.is_empty() {
            format!("{named}; the caravan knows no address of it")
        } else {
            format!("{named}, address {}", self.address)
        }
    }
}

/// The words for one machine and one project, at the caravan's address.
pub struct InstallBrief {
    project: GitHubProject,
    machine: BriefMachine,
    caravan: String,
}

impl InstallBrief {
    /// The grants the agent's token needs: an ID and its offers are written under the first, the aliases read under the second.
    pub const GRANTS: [&'static str; 2] = ["engine_ids.write", "params.read"];
    /// Each place of a launch line (`EngineIdLaunch::PLACEHOLDERS`, in its order) and what the caravan puts there.
    pub const PLACES: [(&'static str, &'static str); 8] = [
        ("home", "the version's folder, ~/engines/<engine>/<version>"),
        ("adapter", "the folder of the ID's adapter files (step 6)"),
        ("model", "the path of the model the assembly runs"),
        ("host", "the address the server listens on"),
        ("port", "the port the server listens on"),
        ("name", "the model's name"),
        ("extra", "the operator's own words for the assembly, each a word of the line"),
        ("commands", "the commands of the aliases (step 7): without it no alias reaches the engine"),
    ];
    /// The line the words show: the engine's own server in the version's folder, with every place a start needs.
    const LINE: &'static str = "{home}/<server> --model {model} --host {host} --port {port} {commands}";
    const PUT: &'static str = "/api/agent/engine-ids/put";
    /// The example's health path and adapter file: each a value its field's default is not (`/health`; `executable` of a name in `.sh`), so
    /// a field the example lost would be read back as another value and the test of the words sees it (review I4 of !1205).
    const HEALTH: &'static str = "/readyz";
    const ADAPTER_FILE: &'static str = "run";

    /// The answer of `POST /api/engine-ids/install-brief` to `{hostId, link}` at the caravan's address `caravan`: the words, or
    /// `linkFits: false` and none for a link that names no project — the link is not said back. A machine that is not one to install on
    /// is refused.
    pub fn answer(doc: &Document, body: &Value, caravan: &str) -> Result<Value, AppError> {
        let host_id = body.get("hostId").and_then(Value::as_str).map(Coerce::strip).filter(|id| !id.is_empty());
        let machine = BriefMachine::of(doc, host_id.ok_or_else(|| AppError::new("hostId names the machine"))?)?;
        // absent-ok: no link yet is a link that names no project, and gets no words.
        let link = body.get("link").and_then(Value::as_str).unwrap_or_default();
        let Some(project) = GitHubProject::read(link) else {
            return Ok(json!({"ok": true, "linkFits": false, "text": null}));
        };
        let brief = Self { project, machine, caravan: caravan.to_string() };
        Ok(json!({"ok": true, "linkFits": true, "text": brief.text()}))
    }

    fn text(&self) -> String {
        let mut lines = self.head();
        lines.extend(self.install());
        lines.extend(self.engine_id());
        lines.extend(self.adapter());
        lines.extend(self.offers());
        lines.extend(self.end());
        lines.join("\n") + "\n"
    }

    fn engine(&self) -> String {
        self.project.engine().unwrap_or_else(|| "<engine>".to_string())
    }

    fn call(&self, method: &str, path: &str) -> String {
        format!("   {method} {}{path}", self.caravan)
    }

    fn head(&self) -> Vec<String> {
        vec![
            "Install an engine for LAMA CARAVAN, so that the caravan can start it. You install it and tell the caravan; the caravan starts it"
                .to_string(),
            "later, on a person's word.".to_string(),
            String::new(),
            format!("The engine's project: {}", self.project.link()),
            format!("The machine: {}", self.machine.said()),
            format!("The caravan: {}", self.caravan),
            String::new(),
            "1. Read the project on GitHub yourself: its README, its releases, how it is built and how its server starts. Install its"
                .to_string(),
            "   latest release; with no release, its newest tag.".to_string(),
        ]
    }

    fn install(&self) -> Vec<String> {
        let engine = self.engine();
        let mut lines = vec![
            "2. Install it on the machine as the machine's own user, never as root (no sudo: ask the person for what needs root),".to_string(),
            "   into one folder:".to_string(),
            format!("   ~/engines/{engine}/<version>/"),
            format!(
                "   {engine} is the engine's word, <version> the release's tag (v1.2.3). A word starts with an ASCII letter or digit, then"
            ),
            format!("   letters, digits and . _ + -, at most {} characters. Put nothing else under ~/engines.", EngineFolder::MOST),
        ];
        if self.project.engine().is_none() {
            lines.push("   The repository's name is no such word: choose one for <engine>.".to_string());
        }
        lines.extend([
            format!("3. When the install ends, write its mark into that folder, {}: one JSON object, whole", EngineHome::MARK),
            "   (write a .tmp file beside it, then mv it over). finishedAt is the end in Unix seconds:".to_string(),
            format!("   mark: {}", json!({"state": "installed", "commit": "<the release's commit, 40 hex digits>", "finishedAt": 1_766_250_000})),
            "   When the install fails, write that and why instead:".to_string(),
            format!("   mark: {}", json!({"state": "failed", "error": "<why, one line>"})),
            "   Never leave \"installing\": the scout reads it as an install that stopped halfway. A folder with no mark is no version to".to_string(),
            "   the caravan. The machine's scout looks at ~/engines again every few minutes.".to_string(),
            "4. Check that the server answers HTTP: start it once by hand, listening on 127.0.0.1 and a free port, ask".to_string(),
            "   curl -fsS http://127.0.0.1:<port>/health (or the path the project names), then stop it. If it cannot start without a".to_string(),
            "   model, run its --help instead and say so at the end.".to_string(),
        ]);
        lines
    }

    fn engine_id(&self) -> Vec<String> {
        let engine = self.engine();
        let put = json!({"engine": engine, "version": {"kind": "exact", "value": "<version>"}, "launch": {"command": Self::LINE, "health": Self::HEALTH}});
        let mut lines = vec![
            "5. Make the engine's ID in the caravan. Every call carries the header Authorization: Bearer <your agent token>; never write"
                .to_string(),
            format!("   the token into a file or a message. Your token needs the grants {}:", Self::GRANTS.join(" and ")),
            self.call("GET", "/api/agent/me"),
            "   Without them, stop and ask the person (System → Security → Agent accounts). Then:".to_string(),
            self.call("POST", Self::PUT),
            format!("   {put}"),
            "   Write the engine's real start line in \"command\", and in \"health\" the path its server answers 200 on once it is ready."
                .to_string(),
            "   The answer's engineId.number (as E34) and engineId.rowId are your ID: every later call names both. Make one ID; change"
                .to_string(),
            "   it by the same call with \"number\" and \"rowId\". The places of the line — the caravan fills each and quotes it, so never"
                .to_string(),
            "   put a place in quotes:".to_string(),
        ];
        lines.extend(Self::PLACES.iter().map(|(place, meaning)| format!("   {{{place}}} — {meaning}")));
        lines.extend([
            "   The folder's words are the ID's engine and version, letter for letter. Once the scout looked, your ID's onMachines"
                .to_string(),
            format!("   says installed for hostId {}:", self.machine.host_id),
            self.call("GET", "/api/agent/engine-ids"),
        ]);
        lines
    }

    fn adapter(&self) -> Vec<String> {
        let script = format!("#!/bin/sh\nexec \"${}/<server>\" \"$@\"\n", EngineHome::ENV);
        let file = json!({"name": Self::ADAPTER_FILE, "content": script, "executable": true});
        vec![
            "6. If one line is not enough (a wrapper script, a config file), save the files as the ID's adapter and start the line from"
                .to_string(),
            "   {adapter}:".to_string(),
            self.call("POST", "/api/agent/engine-ids/adapter/save"),
            format!("   {}", json!({"number": "<number>", "rowId": "<rowId>", "files": [file]})),
            format!(
                "   At most {} flat files of {} KiB each. The owner's rule: before its first start another agent reads the adapter; until",
                AdapterRevision::MAX_FILES,
                AdapterFile::MAX_BYTES / 1024
            ),
            "   then the caravan does not start it, and nobody marks their own.".to_string(),
        ]
    }

    fn offers(&self) -> Vec<String> {
        let mut body = json!({"number": "<number>", "rowId": "<rowId>"});
        let offers = json!([
            {"alias": "<alias id>", "command": {"words": ["--ctx-size", "{v}"]}},
            {"alias": "<alias id>", "none": "the engine has no such setting"},
        ]);
        Coerce::put(&mut body, CommandOffers::FIELD, offers);
        vec![
            "7. Offer the commands of the caravan's aliases. An alias is one setting of an assembly (its context window, its KV cache"
                .to_string(),
            "   type); each engine says it by its own flags. This lists them: id, name, template.type, and commands by engine ID number:"
                .to_string(),
            self.call("GET", "/api/agent/aliases/find"),
            "   For each alias whose commands have no <number> and that you did not offer yet, read the engine's --help and offer the"
                .to_string(),
            "   command, or say why there is none:".to_string(),
            self.call("POST", Self::PUT),
            format!("   {body}"),
            "   The command's form follows template.type: boolean {\"on\": [\"--flag\"], \"off\": []}; list {\"words\": [\"--flag\", \"{v}\"],"
                .to_string(),
            "   \"choices\": [\"a\", \"b\"]}; number, text and file {\"words\": [\"--flag\", \"{v}\"]}, where {v} is the value. The commands"
                .to_string(),
            format!(
                "   other IDs have for the alias show the form. \"none\" is 1–{} characters. Each call adds to your offers, at most {} on",
                CommandOffers::NONE_MOST,
                CommandOffers::MOST
            ),
            "   the ID. A person takes or declines them on the page: never write an alias yourself.".to_string(),
        ]
    }

    fn end(&self) -> Vec<String> {
        vec![
            "8. Do not start, stop or restart assemblies, and do not touch other IDs, other folders of ~/engines or the scout. A trial"
                .to_string(),
            "   start of the engine is the person's word.".to_string(),
            "9. At the end, write to the person: the folder, the version, the ID's number, its launch line, how many commands you"
                .to_string(),
            "   offered and how many \"none\", and what did not work.".to_string(),
        ]
    }
}

#[cfg(test)]
mod tests;
