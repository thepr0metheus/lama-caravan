//! Which actions the journal of actions keeps, and what a record of one says (issue #488).
//!
//! The dispatcher holds each request until its answer. A download consumes its record at acceptance, before launching
//! or waking a worker. The dispatcher records all other results, including refusals, after the response.
//!
//! A record names the thing the action was aimed at and nothing else of the body: of an engine's add it keeps the link, never the
//! package's text; of a token or a cookie it keeps nothing at all; of an address it keeps the scheme, the host and the path, and neither
//! the credentials nor query or fragment. A refusal carries a category or a known public message rebuilt from safe fields.

use super::exchange::{Exchange, Held};
use crate::app::App;
use crate::domain::author::Author;
use crate::models::downloads::Downloads;
use crate::store::journal::{Journal, Said};
use rules::{BaseUrl, Coerce};
use serde_json::{Value, json};

/// The POST routes the journal keeps: the two of a model's download, the ones of engines and of the moves of their builds. Nothing else is journalled — a
/// request the guard refuses changed nothing, and its refusal is the answer, not an action — and the list is held to the server's own
/// routes by `the_journal_table_holds_the_two_downloads_and_the_engine_routes` in `routes::journal`.
pub struct Journalled;

impl Journalled {
    /// A model this caravan did not have yet: the /hf page's own download, and its resume.
    const RESUME: &'static str = "/api/hf/download/resume";
    const MODELS: [&'static str; 2] = ["/api/hf/download", Self::RESUME];
    /// The engines: an engine added to the caravan and taken out of it, a version tried and uninstalled, a cell started and stopped and
    /// unloaded and deleted.
    const ENGINES: [&'static str; 8] = [
        "/api/engines/add",
        "/api/engines/delete",
        "/api/engines/remove",
        "/api/engines/start",
        "/api/engines/stop",
        "/api/engines/trial",
        "/api/engines/uninstall",
        "/api/engines/unload",
    ];

    /// The builds of an engine put on another version, put back, its versions taken away, a line of the strip put away with the way back it held
    /// (#760).
    const MOVES: [&'static str; 4] =
        ["/api/engine-moves/back", "/api/engine-moves/move", Self::REMOVAL, "/api/engine-moves/strip"];
    /// The removal of versions: its request leaves a record, and the end of each version another (`EngineMoves::remove`).
    pub(crate) const REMOVAL: &'static str = "/api/engine-moves/remove";

    /// The words a body names the thing an action was aimed at by. Only these: a body's token, its licence text, its command, a whole
    /// package are no target, and none of them reaches the journal.
    const AIMED: [&'static str; 9] = ["engine", "hostId", "id", "jobId", "name", "repo", "tag", "version", "destDir"];

    /// How long the words of a failure are in a record: enough to say what went wrong, too little for one line to be a file.
    pub(crate) const WORDS: usize = 500;

    /// Every path the journal keeps, for the guard of them (`routes::journal`).
    pub fn paths() -> Vec<&'static str> {
        Self::MODELS.into_iter().chain(Self::ENGINES).chain(Self::MOVES).collect()
    }

    /// Whether the journal keeps this route.
    pub fn keeps(path: &str) -> bool {
        Self::paths().contains(&path)
    }

    /// A successful start or resume. The worker is still parked or has not started. Consume this request only once.
    pub(crate) fn accepted(app: &App, exchange: &mut Exchange<'_>, id: &str, data: &Value, author: Value) {
        let Some(held) = exchange.take_held() else {
            return;
        };
        let mut target = held.target;
        if let (Some(fields), Value::Object(details)) = (target.as_object_mut(), Downloads::target_of_job(id, data)) {
            fields.extend(details);
        }
        let author = match author.get("user").and_then(Value::as_str) {
            Some(user) => Author::Operator(user).at(json!(held.at)),
            None => Value::Null,
        };
        Journal::of(app).record(&Said {
            at: held.at,
            kind: Journal::ROUTE,
            route: Some(&exchange.parsed.path),
            author,
            target,
            outcome: json!({"ok":true,"status":200}),
        });
    }

    /// All other responses, including refused downloads.
    pub fn wrote(app: &App, exchange: &mut Exchange<'_>) {
        let Some(held) = exchange.take_held() else {
            return;
        };
        let outcome = Self::outcome(&held);
        let mut target = held.target;
        if outcome.get("ok").and_then(Value::as_bool) == Some(true)
            && let Some(job) = held.answer.as_ref().and_then(|answer| answer.get("jobId")).and_then(Value::as_str)
        {
            Coerce::put(&mut target, "jobId", json!(Self::cleared_words(job)));
        }
        Journal::of(app).record(&Said {
            at: held.at,
            kind: Journal::ROUTE,
            route: Some(&exchange.parsed.path),
            author: Self::author(held.at, app, exchange),
            target,
            outcome,
        });
    }

    /// Who asked: the agent whose token the guard proved, the account of the session, or none. Never a name made up for an empty field.
    fn author(at: i64, app: &App, exchange: &Exchange<'_>) -> Value {
        let at = json!(at);
        if let Some(agent) = exchange.agent.as_ref() {
            return Author::Agent { id: &agent.id, name: &agent.name }.at(at);
        }
        match app.session_of(exchange) {
            Ok(Some(session)) => Author::Operator(&session.user).at(at),
            // Absence named: nobody was proved, and an account that stopped reading says none rather than the first one it thought of.
            Ok(None) | Err(_) => Value::Null,
        }
    }

    /// What the action was aimed at, out of the body the route was given.
    pub(crate) fn target(asked: &Value) -> Value {
        let mut target = json!({});
        // An address of the wrong type must never look like an omitted field after scalar selection.
        for key in ["url", "link"] {
            if let Some(value) = asked.get(key) {
                Coerce::put(&mut target, key, value.clone());
            }
        }
        for key in Self::AIMED {
            if let Some(said) = asked.get(key).filter(|v| v.is_string() || v.is_number()) {
                Coerce::put(&mut target, key, said.clone());
            }
        }
        if let Some(version) = asked.pointer("/to/version").filter(|version| version.is_string()) {
            Coerce::put(&mut target, "version", version.clone());
        }
        for (list, field, kept) in [("builds", "cellId", "cells"), ("versions", "version", "versions")] {
            if let Some(list) = asked.get(list).and_then(Value::as_array) {
                let names: Vec<&str> = list.iter().filter_map(|one| one.get(field).and_then(Value::as_str)).collect();
                Coerce::put(&mut target, kept, json!(names));
            }
        }
        if let Some(cells) = asked.get("cells").and_then(Value::as_array) {
            Coerce::put(&mut target, "cells", json!(cells.iter().filter_map(Value::as_str).collect::<Vec<_>>()));
        }
        if let Some(files) = asked.get("files").and_then(Value::as_array) {
            // A download names its files in its body: their names and their bytes are what it was aimed at, and a list of them is what
            // the record of its end says too.
            let mut names: Vec<String> =
                files.iter().filter_map(|file| file.get("name").and_then(Value::as_str).map(str::to_string)).collect();
            names.sort();
            let bytes: i64 = files.iter().map(|file| Coerce::i64_or_zero(file.get("size"))).sum();
            Coerce::put(&mut target, "fileNames", json!(names));
            Coerce::put(&mut target, "totalBytes", json!(bytes));
        }
        Self::cleared_for_the_record(&target)
    }

    /// Both route and job targets come through here. A link may carry other fields supplied by the caller.
    pub(crate) fn cleared_for_the_record(value: &Value) -> Value {
        match value {
            Value::String(words) => json!(Self::cleared_words(words)),
            Value::Object(fields) => {
                let mut kept = json!({});
                for (key, said) in fields {
                    let public = match key.as_str() {
                        "url" => json!(Self::url_field(said)),
                        "link" => {
                            let mut link = json!({});
                            if let Some(url) = said.get("url") {
                                Coerce::put(&mut link, "url", url.clone());
                            } else if !said.is_object() {
                                Coerce::put(&mut link, "url", Value::Null);
                            }
                            for name in ["tag", "commit"] {
                                if let Some(word) = said.get(name).and_then(Value::as_str) {
                                    Coerce::put(&mut link, name, json!(word));
                                }
                            }
                            Self::cleared_for_the_record(&link)
                        }
                        _ => Self::cleared_for_the_record(said),
                    };
                    Coerce::put(&mut kept, key, public);
                }
                kept
            }
            Value::Array(items) => Value::Array(items.iter().map(Self::cleared_for_the_record).collect()),
            said => said.clone(),
        }
    }

    const INVALID: &'static str = "[invalid URL]";

    fn url_field(value: &Value) -> String {
        value.as_str().map_or_else(|| Self::INVALID.into(), Self::public_url)
    }

    /// A URL field is never prose. On a parse failure keep no part of the original.
    fn public_url(input: &str) -> String {
        let input = input.trim();
        let Some((scheme, _)) = input.split_once("://") else {
            return Self::INVALID.into();
        };
        let Some(url) = BaseUrl::read(input) else {
            return Self::INVALID.into();
        };
        if scheme.is_empty()
            || !scheme.chars().all(Self::scheme_char)
            || input.contains(Self::boundary)
            || url.path.contains("://")
        {
            return Self::INVALID.into();
        }
        let host = url.netloc.rsplit_once('@').map_or(url.netloc.as_str(), |(_, host)| host);
        format!("{scheme}://{host}{}", url.path)
    }

    fn scheme_char(c: char) -> bool {
        c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-')
    }

    /// Punctuation, including brackets around IPv6, can belong to the URL itself.
    fn boundary(c: char) -> bool {
        c.is_whitespace() || matches!(c, '"' | '`' | '<' | '>')
    }

    /// Preserve the words around each address and bare scheme examples in a diagnostic.
    fn cleared_words(mut words: &str) -> String {
        let mut kept = String::with_capacity(words.len());
        while let Some((before, rest)) = words.split_once("://") {
            let prefix = before.trim_end_matches(Self::scheme_char);
            let (_, scheme) = before.split_at(prefix.len());
            let (address, after) = rest.split_at(rest.find(Self::boundary).unwrap_or(rest.len()));
            kept.push_str(prefix);
            if address.is_empty() {
                kept.push_str(scheme);
                kept.push_str("://");
            } else {
                kept.push_str(&Self::public_url(&format!("{scheme}://{address}")));
            }
            words = after;
        }
        kept.push_str(words);
        kept
    }

    /// Never copy a route diagnostic: a refusal is recorded in one word, `requestRefused`, or as the cleared address where the target's
    /// address did not read (`INVALID`). The words of a refused package by link went with its add (#715).
    pub(crate) fn refusal(target: &Value) -> Value {
        let addresses = [target.get("url"), target.pointer("/link/url")];
        if addresses.into_iter().flatten().any(|url| url == Self::INVALID) {
            return json!(Self::INVALID);
        }
        json!("requestRefused")
    }

    /// How the action ended: whether it went, and the words of it where it did not. What the controller answered is what the record
    /// says — these routes answer 200 with `ok: false` as often as not, so the status alone would call a refusal a success.
    pub(crate) fn outcome(held: &Held) -> Value {
        let said = held.answer.as_ref();
        let refused = said.and_then(|answer| answer.get("ok")).is_some_and(|ok| ok == &json!(false));
        let went = held.status == Some(200) && !refused;
        let mut outcome = json!({"ok": went, "status": held.status});
        if !went {
            let reason =
                said.and_then(|answer| answer.get("error")).cloned().unwrap_or_else(|| json!(Self::no_words(held.status)));
            Coerce::put(&mut outcome, "error", reason);
        }
        outcome
    }

    /// Clear a download diagnostic before shortening it, so an address is never cut in half before parsing.
    pub(crate) fn failure_words(error: &Value) -> Value {
        // Only a message is diagnostic text. Never persist an error object's other fields.
        let words = error.as_str().or_else(|| error.get("message").and_then(Value::as_str));
        let Some(text) = words else {
            return json!("[unreadable error]");
        };
        // The HTTP client can report a malformed address without a scheme.
        if let Some(address) = text.strip_prefix("unknown url type: ")
            && !address.contains("://")
            && address.contains(['@', '?', '#'])
        {
            return json!(format!("unknown url type: {}", Self::INVALID));
        }
        Self::cut(&json!(Self::cleared_words(text)))
    }

    /// The words of a refusal the answer does not carry: an answer of no JSON, or no answer at all.
    fn no_words(status: Option<u16>) -> String {
        match status {
            Some(code) => format!("http {code}"),
            None => "nothing said".to_string(),
        }
    }

    /// The words of a failure, cut short: the beginning says which file, which machine, which field; the end of a whole document does not.
    fn cut(error: &Value) -> Value {
        match error {
            Value::String(words) if words.chars().count() > Self::WORDS => {
                json!(format!("{}…", words.chars().take(Self::WORDS).collect::<String>()))
            }
            said => said.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #715: an add that still says a package (`toml`, `link`) is refused by the field's name, and the record keeps the refusal in one
    /// word — neither the package's text nor the route's words.
    #[test]
    fn a_refused_add_keeps_only_its_word() {
        use crate::domain::engine_adds::EngineAdds;
        use crate::domain::runner::{RunnerDefaults, RunnerRegistry};
        use crate::store::base::Document;
        let registry = RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap();
        let asked = json!({"toml":"[example", "link":{"url":"https://example.test/demo","tag":"v1","commit":"0".repeat(40)}});
        let error = EngineAdds::add(&mut Document::new(), &registry, &asked, "tester", 42).unwrap_err();
        assert_eq!(error.status, 400);
        let mut held = Held { at: 42, target: Journalled::target(&asked), status: Some(error.status), answer: None };
        held.capture(&error.answer());
        assert!(held.target.get("toml").is_none());
        assert!(held.answer == Some(json!({"error":"requestRefused"})), "{:?}", held.answer);
        let outcome = Journalled::outcome(&held);
        assert!(outcome == json!({"ok":false, "status":400, "error":"requestRefused"}), "{outcome}");
        let folder = crate::tests::TestFolder::new("journal-refused-add");
        let app = crate::tests::TestApp::over(&folder.path, &[]);
        Journal::of(&app).record(&Said {
            at: held.at,
            kind: Journal::ROUTE,
            route: Some("/api/engines/add"),
            author: Value::Null,
            target: held.target,
            outcome,
        });
        let bytes = std::fs::read_to_string(&app.paths.action_journal_file).unwrap();
        assert!(bytes.contains("requestRefused") && !bytes.contains("[example") && !bytes.contains("no field of an add"));
    }

    /// #760: a record of the strip over the engine IDs says the engine, the version builds went to, which builds, and which versions were taken away —
    /// not what each build lost, nor the keys of the rows.
    #[test]
    fn a_move_of_builds_is_recorded_by_its_version_and_its_builds() {
        let to = json!({"number": "E2", "rowId": "r-1", "version": "0.10.0"});
        let builds = json!([{"cellId": "c1", "rowId": "r-2", "lost": ["a"], "same": null}, {"cellId": "c2", "rowId": "r-2", "lost": [], "same": null}]);
        for (asked, wanted) in [
            (
                json!({"engine": "sierra", "to": to, "newest": "0.10.0", "builds": builds}),
                json!({"engine": "sierra", "version": "0.10.0", "cells": ["c1", "c2"]}),
            ),
            (json!({"engine": "sierra", "at": 5, "cells": ["c1"]}), json!({"engine": "sierra", "cells": ["c1"]})),
            (json!({"engine": "sierra", "at": 5}), json!({"engine": "sierra"})),
            (
                json!({"engine": "sierra", "versions": [{"version": "0.8.0", "rowIds": ["r-2"]}, {"version": "0.6.0", "rowIds": []}]}),
                json!({"engine": "sierra", "versions": ["0.8.0", "0.6.0"]}),
            ),
        ] {
            assert_eq!(Journalled::target(&asked), wanted);
        }
    }

    /// The words a record keeps: an address keeps its scheme, its host and its path; the `user:password` in front of the host goes, and
    /// so does whatever follows a `?` or a `#`, which is where a token rides. An `@` which is not in the authority is somebody's name and
    /// stays where it stands.
    #[test]
    fn an_address_keeps_its_host_and_loses_its_pair_and_its_query() {
        assert_eq!(Journalled::cleared_words("https://user:secret@host/x"), "https://host/x");
        assert_eq!(Journalled::cleared_words("http://operator:SECRET@host/maya?token=SECRET2"), "http://host/maya");
        assert_eq!(Journalled::cleared_words("https://host:8080/x?y=1#z"), "https://host:8080/x");
        assert_eq!(Journalled::cleared_words("https://host/a@b"), "https://host/a@b");
        assert_eq!(Journalled::cleared_words("https://a:b@host@host/x"), "https://host/x");
        assert_eq!(Journalled::cleared_words("host/x"), "host/x", "not an address, not touched");
        assert_eq!(
            Journalled::cleared_words("ask someone@host for the token"),
            "ask someone@host for the token",
            "and prose is not an address either"
        );
    }

    /// The words of a refusal are the same kind of text and hold the same thing: the caller's address comes back in them, quoted and
    /// whole, and every address of a line is cleared, not the first one the rule met.
    #[test]
    fn the_words_of_a_refusal_lose_every_address_they_carry() {
        assert_eq!(
            Journalled::cleared_words(
                "a repository's address is https:// or ssh://, one word: \"http://operator:SECRET@host/maya?token=SECRET2\""
            ),
            "a repository's address is https:// or ssh://, one word: \"http://host/maya\"",
            "a bare scheme is not an address, and the quote of a printed one is where its address stops"
        );
        assert_eq!(
            Journalled::cleared_words("https://one:pair@first.test/a is not ssh://user@second.test/b"),
            "https://first.test/a is not ssh://second.test/b"
        );

        let long = format!("http://operator:SECRET@host/maya?token=SECRET2 {}", "and so on ".repeat(100));
        assert!(
            long.chars().count() > Journalled::WORDS,
            "long enough that a cut alone would hide a pair: {}",
            long.chars().count()
        );
        let kept = Journalled::failure_words(&json!(long)).as_str().unwrap().to_string();
        assert!(!kept.contains("SECRET"), "cleared first, cut after: a pair cut in half is still a pair: {kept}");
    }

    #[test]
    fn journal_preserves_prose_and_restricts_link_fields() {
        let prose = "Ошибка чтения model.gguf (2,5 GiB), team@example.test";
        assert_eq!(Journalled::failure_words(&json!(prose)), prose);
        assert_eq!(Journalled::failure_words(&json!("unknown url type: missing?item=demo")), "unknown url type: [invalid URL]");
        let link = json!({"link":{"url":"unavailable","tag":"v2","token":"sample"}});
        assert!(Journalled::cleared_for_the_record(&link) == json!({"link":{"url":"[invalid URL]","tag":"v2"}}));
    }

    /// A value is copied whole, with every word of it cleared: a `link` of an engine's add is an object, and its `url` carried the pair.
    #[test]
    fn a_copied_value_loses_what_its_addresses_carry() {
        assert_eq!(
            Journalled::cleared_for_the_record(&json!({"url": "https://user:secret@host/x?token=SECRET", "tag": "v1"})),
            json!({"url": "https://host/x", "tag": "v1"})
        );
        assert_eq!(Journalled::cleared_for_the_record(&json!(7)), json!(7), "a figure is not an address");
        assert_eq!(
            Journalled::cleared_for_the_record(&json!(["https://user:pair@host/x"])),
            json!(["https://host/x"]),
            "and neither does a list hide one"
        );
    }
}
