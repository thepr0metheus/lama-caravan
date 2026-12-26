//! The settings as the proxy reads them: `config/agent-proxies.json`, `config/cloud-providers.json`, and of the credentials and the
//! catalogue only what says which models can be called and how large they are; read again only when a file changes. A file that stops
//! reading takes nothing from the clients: what it said last stays in force until it is repaired (`FollowedFile`, issue #769).

use crate::followed::{FollowedFile, Look};
use crate::one_look::OneLook;
use rules::{ClientName, Coerce, Credentials, EntryModels, EntrySocket, ModelCatalogue, Policy, Route};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The documents one reading is made of.
#[derive(Debug, Default)]
pub struct Documents<'a> {
    /// The proxies' file; `None` for none, and for one that has not read since the start: there is no route, and nothing can be said of a key.
    pub proxies: Option<&'a Value>,
    /// The cloud file; `None` for one that has not read since the start.
    pub cloud: Option<&'a Value>,
    /// Who has a credential.
    pub credentials: Credentials,
    /// What the providers named as their models' windows.
    pub catalogue: ModelCatalogue,
    /// The journal of a subscription's resets.
    pub resets: Option<&'a Value>,
}

/// One reading of the files. Shared by every request that came during it, and never changed.
#[derive(Debug, Default)]
pub struct Settings {
    /// The proxies' file has not read since the start: no key can be judged, and a client hears that, not that its key is wrong.
    pub unread: bool,
    /// The proxies' file does not read now. What it said last is in force, and no mark in it changes until it is repaired.
    pub stale: bool,
    /// The entry is closed: a person closed it, and its port follows.
    pub closed: bool,
    /// The routes that read, in the file's order; one that does not is no route.
    pub routes: Vec<Route>,
    /// The proxy's settings.
    pub policy: Policy,
    /// What the entry's clients call.
    pub models: EntryModels,
    /// The requests the board asked to stop: id to the reason it gave.
    pub stops: BTreeMap<String, String>,
    /// When each account's limits were last reset by hand: `SubscriptionResetJournal`, read by the row that judges it.
    pub resets: BTreeMap<String, f64>,
    /// The one name every client goes to the providers under, when the operator has set one.
    pub client_name: ClientName,
}

impl Settings {
    /// The last stops the file's reader keeps.
    const STOPS: usize = 100;

    /// The reading of `documents`.
    pub fn read(documents: Documents<'_>) -> Self {
        let Documents { proxies, cloud, credentials, catalogue, resets } = documents;
        let Some(proxies) = proxies else {
            return Self { unread: true, ..Self::default() };
        };
        let raw_routes = proxies.get("routes").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        Self {
            unread: false,
            stale: false,
            closed: EntrySocket::port_said(proxies.get("entry")).is_none(),
            routes: raw_routes.iter().filter_map(Route::normalize).collect(),
            policy: Policy::read(proxies.get("policy")),
            models: EntryModels::read(proxies.get("routers"), cloud, &credentials, catalogue),
            stops: Self::stops(proxies.get("stopRequests")),
            resets: Self::resets(resets),
            client_name: ClientName::read(proxies.get("policy")),
        }
    }

    fn resets(raw: Option<&Value>) -> BTreeMap<String, f64> {
        let said = raw.and_then(|document| document.get("resets")).and_then(Value::as_object);
        said.into_iter().flatten().filter_map(|(account, at)| Some((account.clone(), at.as_f64()?))).collect()
    }

    fn stops(raw: Option<&Value>) -> BTreeMap<String, String> {
        let rows = raw.and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let last = rows.len().saturating_sub(Self::STOPS);
        rows.iter()
            .skip(last)
            .map(|row| (Coerce::text(row.get("id")), Coerce::text(row.get("reason"))))
            .filter(|(id, _)| !id.is_empty())
            .collect()
    }
}

/// The reading in hand, and the looks at the files it was made of, by their numbers.
#[derive(Clone, Default)]
struct Kept {
    made_of: Option<[u64; 5]>,
    settings: Arc<Settings>,
}

/// The files the settings are in.
pub struct SettingsSources {
    /// `config/agent-proxies.json`.
    pub proxies: FollowedFile,
    /// `config/cloud-providers.json`.
    pub cloud: FollowedFile,
    /// `secrets/provider-secrets.json`: read for who has a credential, and nothing of a credential is in the settings. The vault opens the providers by
    /// the same file.
    pub secrets: Arc<FollowedFile>,
    /// `state/model-catalog.json`.
    pub catalogue: FollowedFile,
    /// `state/subscription-resets.json`.
    pub resets: FollowedFile,
}

/// The files, with their last reading. A request asks for the current settings, and a file is read only when it changed: five `stat` calls
/// instead of a parse.
pub struct SettingsFiles {
    sources: SettingsSources,
    looks: OneLook<Kept>,
}

impl SettingsFiles {
    /// The settings in these files.
    pub fn new(sources: SettingsSources) -> Self {
        Self { sources, looks: OneLook::default() }
    }

    /// The settings as the files say them now; as they said them last while a disk does not answer the one who looks (#772).
    pub fn current(&self) -> Arc<Settings> {
        self.looks.soon(|last| self.seen(last)).settings
    }

    /// The files are looked at in turn: of two requests at once the later look is the one kept.
    fn seen(&self, last: Option<Kept>) -> Kept {
        // absent-ok: before the first look nothing is known of the settings.
        let mut kept = last.unwrap_or_default();
        let of = &self.sources;
        // The vault looks at the file of the credentials too: its look is not waited for either.
        let looks = [of.proxies.look(), of.cloud.look(), of.secrets.look_soon(), of.catalogue.look(), of.resets.look()];
        let made_of = looks.each_ref().map(|look| look.number);
        if kept.made_of != Some(made_of) {
            let [proxies, cloud, secrets, catalogue, resets] = &looks;
            // No cloud file yet is an empty caravan, with nothing to doubt.
            let empty = Value::Object(Map::new());
            let settings = Settings::read(Documents {
                proxies: proxies.document.as_deref(),
                cloud: cloud.document.as_deref().or_else(|| cloud.unread.is_none().then_some(&empty)),
                credentials: Self::credentials(secrets),
                catalogue: ModelCatalogue::read(catalogue.document.as_deref()),
                resets: resets.document.as_deref(),
            });
            kept.settings = Arc::new(Settings { stale: proxies.unread.is_some(), ..settings });
            kept.made_of = Some(made_of);
        }
        kept
    }

    /// Who has a credential: no document yet is nobody, with nothing to doubt, and one that has not read since the start is a doubt.
    fn credentials(secrets: &Look) -> Credentials {
        if secrets.document.is_none() && secrets.unread.is_none() {
            return Credentials::default();
        }
        Credentials::read(secrets.document.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credential_vault::CredentialVault;
    use rules::{ClientDeny, CloudAccounts, Pick};
    use serde_json::json;
    use std::fs;
    use std::io::Write;
    use std::path::PathBuf;
    use std::time::Duration;

    const CHAT: &str = "/v1/chat/completions";

    /// The settings' files in a folder of their own.
    struct Place {
        folder: PathBuf,
        files: SettingsFiles,
    }

    impl Place {
        /// A start with the files `texts` holds, each a name and what is in it.
        fn new(name: &str, texts: &[(&str, &str)]) -> Self {
            let folder = std::env::temp_dir().join(format!("caravan-settings-{name}-{}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            let file = |name: &str| FollowedFile::new(folder.join(name), Box::new(|_| {}));
            let sources = SettingsSources {
                proxies: file("agent-proxies.json"),
                cloud: file("cloud-providers.json"),
                secrets: Arc::new(file("provider-secrets.json")),
                catalogue: file("model-catalog.json"),
                resets: file("subscription-resets.json"),
            };
            let place = Self { files: SettingsFiles::new(sources), folder };
            texts.iter().for_each(|(name, text)| place.put(name, text));
            place
        }

        fn put(&self, name: &str, text: &str) {
            fs::write(self.folder.join(name), text).unwrap();
        }

        /// What a client's request for the model `m` meets.
        fn pick(&self) -> Pick {
            self.files.current().models.for_request(&ClientDeny::default(), "m", CHAT)
        }

        fn clients(&self) -> Option<usize> {
            let settings = self.files.current();
            (!settings.unread).then_some(settings.routes.len())
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.folder).unwrap();
        }
    }

    /// The texts of a file that is there and is no document: a comma too many, half a file, no byte at all, and a list.
    const BROKEN: [&str; 4] = [r#"{"routes": [], "pools": [],}"#, r#"{"routes": [{"id": "c1"#, "", "[]"];

    #[test]
    fn a_reading_says_what_the_file_says() {
        let proxies = json!({
            "routes": [{"label": "a", "id": "client-a", "apiKey": "k"}, {"label": "broken"}, {"id": "c1", "kind": "service"}],
            "policy": {"maxSlots": 2},
            "entry": {"port": 23999},
            "routers": [{"outputs": [{"id": "mm:a", "upstreamType": "machine", "upstreamModel": "m", "upstreamHost": "h", "upstreamPort": 1, "copyPorts": [2]}]}],
            "stopRequests": [{"id": "r1", "reason": "preempted"}, {"reason": "no id"}, {"id": "r2"}],
        });
        let cloud = json!({});
        let settings = Settings::read(Documents { proxies: Some(&proxies), cloud: Some(&cloud), ..Documents::default() });
        assert!(!settings.unread && !settings.closed);
        assert_eq!(settings.routes.len(), 1);
        assert_eq!(settings.policy.max_slots, 2);
        assert!(matches!(settings.models.for_request(&ClientDeny::default(), "m", CHAT), Pick::Pool(_)));
        assert_eq!(settings.stops.get("r1").map(String::as_str), Some("preempted"));
        assert_eq!(settings.stops.get("r2").map(String::as_str), Some(""));
        assert_eq!(settings.stops.len(), 2);
    }

    #[test]
    fn a_file_that_does_not_read_has_no_route() {
        let settings = Settings::read(Documents::default());
        assert!(settings.routes.is_empty());
        assert!(settings.unread && !settings.closed, "nobody knows that it is closed");
        for closed in [json!({}), json!({"entry": {}}), json!({"entry": {"port": 0}})] {
            assert!(Settings::read(Documents { proxies: Some(&closed), ..Documents::default() }).closed, "{closed}");
        }
    }

    const OUTPUT: &str = r#"{"routers": [{"outputs": [{"id": "mm:a", "upstreamType": "machine", "upstreamModel": "m", "upstreamHost": "h", "upstreamPort": 1, "copyPorts": [2]}]}]}"#;

    #[test]
    fn no_cloud_file_is_nothing_to_doubt_and_one_that_has_not_read_since_the_start_is_a_doubt() {
        let place = Place::new("cloud", &[("agent-proxies.json", OUTPUT)]);
        assert!(matches!(place.pick(), Pick::Pool(_)));
        for text in BROKEN {
            let place = Place::new("cloud-unread", &[("agent-proxies.json", OUTPUT), ("cloud-providers.json", text)]);
            assert_eq!(place.pick(), Pick::Unsure, "{text:?}: a pool of that name may be in it");
            place.put("cloud-providers.json", r#"{"pools": [{"id": "p", "name": "m", "steps": []}]}"#);
            assert!(matches!(place.pick(), Pick::Pool(pool) if pool.id == "p"), "a name that is a pool's is the pool's");
        }
    }

    #[test]
    fn the_pools_of_the_last_good_file_answer_while_it_does_not_read() {
        let pool = r#"{"pools": [{"id": "p", "name": "m", "steps": []}]}"#;
        let place = Place::new("cloud-last", &[("agent-proxies.json", OUTPUT), ("cloud-providers.json", pool)]);
        let is_pool = || matches!(place.pick(), Pick::Pool(pool) if pool.id == "p");
        assert!(is_pool());
        for text in BROKEN {
            place.put("cloud-providers.json", text);
            assert!(is_pool(), "{text:?}");
            assert_eq!(place.clients(), Some(0), "{text:?}: the other file is read as ever");
        }
        place.put("cloud-providers.json", "{}");
        assert!(!is_pool(), "repaired, the file is gone by at once");
        assert!(matches!(place.pick(), Pick::Pool(_)), "and the name is a machine's model again");
    }

    #[test]
    fn who_has_a_credential_and_how_large_a_model_is_follow_their_files() {
        let cloud = r#"{"accounts": [{"id": "a"}], "addedModels": {"a": ["m"]}, "pools": [{"id": "p", "contextAuto": true, "steps": [{"id": "r", "accountId": "a", "model": "m"}]}]}"#;
        let clients = r#"{"routes": [{"id": "c1", "kind": "consumer"}]}"#;
        let place = Place::new("secrets", &[("agent-proxies.json", clients), ("cloud-providers.json", cloud)]);
        let current = || place.files.current();
        let names = |settings: &Settings| -> Vec<String> {
            settings.models.models(&ClientDeny::default()).into_iter().map(|pool| pool.name.clone()).collect()
        };
        assert_eq!(names(&current()), ["p"], "no document of credentials: the account cannot be called");
        assert!(current().models.sure());
        let secrets = "provider-secrets.json";
        place.put(secrets, r#"{"a": {"apiKey": "k"}}"#);
        assert_eq!(names(&current()), ["p", "m"]);
        for text in BROKEN {
            place.put(secrets, text);
            assert_eq!((names(&current()), current().models.sure()), (vec!["p".to_string(), "m".to_string()], true), "{text:?}");
            let started = Place::new(
                "secrets-unread",
                &[("agent-proxies.json", clients), ("cloud-providers.json", cloud), (secrets, text)],
            );
            assert!(!started.files.current().models.sure(), "{text:?}: one that has not read since the start is a doubt");
        }
        place.put(secrets, r#"{"a": "k"}"#);
        let window = |settings: &Settings| {
            let pool = settings.models.models(&ClientDeny::default()).into_iter().next().unwrap().clone();
            settings.models.window(&pool)
        };
        assert_eq!(window(&current()), None);
        place.put("model-catalog.json", r#"{"accounts": {"a": {"models": [{"id": "m", "contextLength": 7}]}}}"#);
        assert_eq!(window(&current()), Some(7));
    }

    /// Puts the file at `path` on a disk that takes `long` to give it: a pipe that another thread writes `text` into. A pipe is another file after each
    /// reading, so every look reads it.
    fn on_a_slow_disk(path: PathBuf, text: String, long: Duration) {
        fs::remove_file(&path).unwrap();
        assert!(std::process::Command::new("mkfifo").arg(&path).status().unwrap().success());
        std::thread::spawn(move || {
            // Opened as soon as somebody reads, and no more once the folder is gone.
            while let Ok(mut pipe) = fs::OpenOptions::new().write(true).open(&path) {
                std::thread::sleep(long);
                drop(pipe.write_all(text.as_bytes()));
                drop(pipe);
                // One that reads sees the end of it before the pipe is opened for the next.
                std::thread::sleep(Duration::from_millis(50));
            }
        });
    }

    /// The disk was silent for three seconds, and every request to the entry read the same file anew, one after another: the eighth waited for 24 (#772).
    #[test]
    fn one_waits_for_a_slow_disk_and_the_others_go_by_what_was_said_last() {
        const TEXTS: [(&str, &str); 3] = [
            ("agent-proxies.json", r#"{"routes": [{"id": "c1", "kind": "consumer"}]}"#),
            ("cloud-providers.json", "{}"),
            ("provider-secrets.json", r#"{"a": {"apiKey": "k"}}"#),
        ];
        let open =
            CloudAccounts::read(Some(&json!([{"id": "a", "type": "openai"}]))).provider("a", &Credentials::default()).unwrap();
        std::thread::scope(|scope| {
            for (name, text) in [TEXTS[0], TEXTS[2]] {
                let open = &open;
                scope.spawn(move || {
                    let place = Place::new(&format!("slow-{name}"), &TEXTS);
                    let vault = CredentialVault::over(Arc::clone(&place.files.sources.secrets));
                    let asks = || {
                        let field = vault.field_for(open, 0, &|_, _| Err(std::io::Error::other("nothing to renew")));
                        (place.clients(), field.unwrap().map(|(_, key)| key))
                    };
                    let known = (Some(1), Some("Bearer k".to_string()));
                    assert_eq!(asks(), known);
                    on_a_slow_disk(place.folder.join(name), text.to_string(), Duration::from_secs(3));
                    std::thread::scope(|scope| {
                        let first = scope.spawn(asks);
                        std::thread::sleep(Duration::from_millis(300));
                        let others: Vec<_> = (0..7).map(|_| scope.spawn(asks)).collect();
                        others.into_iter().for_each(|other| assert_eq!(other.join().unwrap(), known, "{name}"));
                        assert!(!first.is_finished(), "{name}: they did not wait for the disk");
                        assert_eq!(first.join().unwrap(), known, "{name}");
                    });
                });
            }
        });
    }

    /// Renamed on the run, the clients' file was taken for one that never was: the entry knew no client and refused each of them.
    #[test]
    fn what_a_file_said_last_is_in_force_while_it_is_gone() {
        let client = r#"{"routes": [{"id": "c1", "kind": "consumer"}]}"#;
        let cloud =
            r#"{"accounts": [{"id": "a"}], "addedModels": {"a": ["m2"]}, "pools": [{"id": "p", "name": "m", "steps": []}]}"#;
        let texts = [
            ("agent-proxies.json", client),
            ("cloud-providers.json", cloud),
            ("provider-secrets.json", r#"{"a": {"apiKey": "k"}}"#),
        ];
        let place = Place::new("gone", &texts);
        let names = |settings: &Settings| -> Vec<String> {
            settings.models.models(&ClientDeny::default()).into_iter().map(|pool| pool.name.clone()).collect()
        };
        let known = || {
            let settings = place.files.current();
            (place.clients(), names(&settings), settings.models.sure())
        };
        let whole = known();
        assert_eq!(whole, (Some(1), vec!["m".to_string(), "m2".to_string()], true));
        for (name, text) in texts {
            fs::remove_file(place.folder.join(name)).unwrap();
            assert_eq!(known(), whole, "{name} is gone");
            assert_eq!(place.files.current().stale, name == "agent-proxies.json", "{name}: whether the marks in it can change");
            place.put(name, text);
            assert_eq!((known(), place.files.current().stale), (whole.clone(), false), "{name} is back");
        }
        assert_eq!(Place::new("never", &[]).clients(), None, "negative: a start with no file knows no client");
    }

    #[test]
    fn a_reading_follows_the_file_and_the_last_good_one_stays_while_it_does_not_read() {
        let place = Place::new("clients", &[("agent-proxies.json", r#"{"routes": [{"id": "c1"}]}"#)]);
        assert_eq!(place.clients(), Some(1));
        let same = place.files.current();
        assert!(Arc::ptr_eq(&same, &place.files.current()), "no change, no new reading");
        place.put("agent-proxies.json", r#"{"routes": [{"id": "c1"}, {"id": "c2"}]}"#);
        assert_eq!(place.clients(), Some(2));
        for text in BROKEN {
            place.put("agent-proxies.json", text);
            assert_eq!(place.clients(), Some(2), "{text:?}: the clients of the last good file are let in");
        }
        place.put("agent-proxies.json", r#"{"routes": []}"#);
        assert_eq!(place.clients(), Some(0), "repaired, the file is gone by at once: a client taken out of it is out");
        for text in BROKEN {
            let started = Place::new("clients-unread", &[("agent-proxies.json", text)]);
            assert_eq!(started.clients(), None, "{text:?}: a start that reads nothing knows no client, and says so");
        }
    }
}
