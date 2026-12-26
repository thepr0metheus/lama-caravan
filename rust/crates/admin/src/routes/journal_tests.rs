#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod cases {
    //! The journal of actions through the whole server (issue #488): the route table, the guard of sessions, the dispatcher that writes
    //! the record, and the read of it — with real sessions of an operator and of a viewer, a machine whose scout is a stand-in, and a
    //! controller that starts again over the same folder.

    use crate::app::App;
    use crate::routes::AllRoutes;
    use crate::store::journal::{Journal, Said};
    use crate::tests::{HandClock, TestApp, TestFolder};
    use crate::web::journal::Journalled;
    use crate::web::{RouteTable, server::ServedOnce};
    use serde_json::{Value, json};
    use std::path::Path;
    use std::sync::Arc;

    const REPO: &str = "acme/model";
    const SIZE: usize = 3_000;
    /// A hub that is not there: a job starts, and nothing is fetched. Its start is journalled either way.
    const NO_HUB: &str = "http://127.0.0.1:0";

    /// A controller over `folder`, its clock at `at`: an operator and a viewer. An account is made only where the controller has none,
    /// so a test may start a second controller over the same folder.
    fn controller(folder: &Path, at: u64, vars: &[(&str, &str)]) -> Arc<App> {
        let mut env: Vec<(&str, &str)> = vec![("CARAVAN_HUB_URL", NO_HUB)];
        env.extend(vars.iter().copied());
        let app = TestApp::with_clock(folder, &env, HandClock::at(at));
        if !app.auth.enabled().unwrap() {
            app.auth.create_user("operator", "a test password", "admin", at as i64).unwrap();
            app.auth.create_user("observer", "a test password", "viewer", at as i64).unwrap();
        }
        app
    }

    /// The routes, and the two accounts of the controller, read through the whole server.
    struct Read {
        app: Arc<App>,
        routes: RouteTable,
        operator: String,
        observer: String,
    }

    impl Read {
        fn of(app: &Arc<App>) -> Self {
            let cookie = |id| format!("caravan_session={}", app.auth.create_session(id, "local", "test", 1_000).unwrap());
            Self { app: Arc::clone(app), routes: AllRoutes::table().unwrap(), operator: cookie(1), observer: cookie(2) }
        }

        /// One request past the door, and its answer.
        fn call(&self, cookie: &str, method: &str, target: &str, body: Option<Value>) -> (u16, Value) {
            let body = body.map_or_else(String::new, |doc| doc.to_string());
            let request = format!(
                "{method} {target} HTTP/1.1\r\nHost: board\r\nCookie: {cookie}\r\nContent-Type: application/json\r\nContent-Length: \
                 {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let answer = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
            let (head, rest) = answer.split_once("\r\n\r\n").unwrap();
            let status = head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
            (status, if rest.is_empty() { Value::Null } else { serde_json::from_str(rest).unwrap() })
        }

        fn asked(&self, method: &str, target: &str, body: Option<Value>) -> (u16, Value) {
            self.call(self.operator.as_str(), method, target, body)
        }

        /// What the journal keeps: the records of the routes asked for, newest first, and the counts of what it lost.
        fn read(&self, query: &str) -> Value {
            let (status, answer) = self.asked("GET", &format!("/api/journal?{query}"), None);
            assert_eq!(status, 200, "{answer}");
            answer
        }

        fn kept(&self, query: &str) -> Vec<Value> {
            let said = self.read(&format!("kind=route&{query}"));
            assert!(said["failedWrites"].is_number(), "the read says what it lost: {said}");
            said["records"].as_array().unwrap().clone()
        }

        /// The /hf page's download of a model this caravan does not have.
        fn started(&self) -> String {
            let (status, said) = self.asked("POST", "/api/hf/download", Some(json!({"repo": REPO, "files": Self::files()})));
            assert_eq!(status, 200, "{said}");
            assert_eq!(said["ok"], true, "{said}");
            said["jobId"].as_str().unwrap().to_string()
        }

        fn files() -> Value {
            json!([{"path": "m.gguf", "name": "m.gguf", "destDir": "m", "size": SIZE}])
        }

        /// A partial a restart left behind, with the manifest that names it.
        fn left_behind(&self) {
            let folder = self.app.models_dir().join("m");
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("m.gguf.part"), vec![7u8; 1_000]).unwrap();
            let manifest = json!({"repo": REPO, "path": "m.gguf", "name": "m.gguf", "destDir": "m", "size": SIZE});
            std::fs::write(folder.join("m.gguf.part.json"), manifest.to_string()).unwrap();
        }

        /// The journal's file, whole: what must never be in it is looked for in the bytes, and not only in the answer that filters.
        fn bytes(&self) -> String {
            std::fs::read_to_string(&self.app.paths.action_journal_file).unwrap_or_default()
        }
    }

    /// The /hf page's download leaves the operator's name, the repository and its files behind (#488).
    #[test]
    fn an_operator_s_download_is_journalled_with_their_name() {
        let folder = TestFolder::new("journal-download");
        let app = controller(&folder.path, 1_000, &[]);
        let asked = Read::of(&app);
        let job = asked.started();
        let records = asked.kept("route=/api/hf/download");
        assert_eq!(records.len(), 1, "{records:?}");
        assert_eq!(
            records[0],
            json!({
                "at": 1_000,
                "kind": "route",
                "route": "/api/hf/download",
                "author": {"kind": "operator", "user": "operator", "at": 1_000},
                "target": {"repo": REPO, "fileNames": ["m.gguf"], "totalBytes": SIZE, "jobId": job},
                "outcome": {"ok": true, "status": 200},
            }),
            "who, when, which route, at what, and how it ended"
        );
    }

    #[test]
    fn a_failed_launch_follows_the_signed_request_once() {
        let folder = TestFolder::new("journal-launch");
        // Moving the app leaves its original weak reference detached. No worker can be started.
        let app = Arc::new(Arc::try_unwrap(controller(&folder.path, 1_000, &[])).ok().unwrap());
        let asked = Read::of(&app);
        let id = asked.started();
        let records = asked.read("");
        let rows = records["records"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1]["kind"], "route");
        assert_eq!(rows[0]["kind"], "download");
        assert_eq!(rows[0]["outcome"]["finished"], "failed");
        assert_eq!(rows[0]["outcome"]["ok"], false);
        for row in rows {
            assert_eq!(row["target"]["jobId"], id);
            assert_eq!(row["author"]["user"], "operator");
        }
        let job = crate::models::downloads::Downloads::of(&app).job(&id).unwrap();
        assert_eq!(job["done"], true);
        assert_eq!(job["status"], "error");
    }

    #[test]
    fn resuming_a_parked_job_keeps_its_owner_and_records_the_requester_once() {
        let folder = TestFolder::new("journal-parked");
        let app = controller(&folder.path, 1_000, &[]);
        let asked = Read::of(&app);
        let downloads = crate::models::downloads::Downloads::of(&app);
        downloads.put_job(
            "parked",
            json!({
                "author":{"kind":"operator","user":"first"}, "status":"paused", "repo":REPO,
                "fileNames":["m.gguf"], "total_bytes":SIZE
            }),
        );
        let (_, answer) = asked.asked("POST", "/api/hf/download/resume", Some(json!({"jobId":"parked"})));
        assert_eq!(answer["ok"], true);
        let rows = asked.kept("route=/api/hf/download/resume");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["author"]["user"], "operator");
        assert_eq!(rows[0]["target"]["repo"], REPO);
        assert_eq!(downloads.job("parked").unwrap()["author"]["user"], "first");
    }

    #[test]
    fn a_journal_read_failure_is_explicit() {
        let folder = TestFolder::new("journal-read-failed");
        let app = controller(&folder.path, 1_000, &[]);
        let asked = Read::of(&app);
        assert_eq!(asked.read("")["ok"], true);
        std::fs::create_dir_all(&app.paths.action_journal_file).unwrap();
        let answer = asked.read("");
        assert_eq!(answer["ok"], false);
        assert_eq!(answer["error"], "journal read failed");
        assert_eq!(answer["unreadable"], 0);
    }

    /// The page's resume is journalled too: it is how a model cut short comes back, and who brought it back is the question the owner
    /// asked of the trail.
    #[test]
    fn a_resumed_download_is_journalled_with_their_name() {
        let folder = TestFolder::new("journal-resume");
        let app = controller(&folder.path, 1_000, &[]);
        let asked = Read::of(&app);
        asked.left_behind();
        let (status, said) = asked.asked("POST", "/api/hf/download/resume", Some(json!({"destDir": "m", "name": "m.gguf"})));
        assert_eq!(status, 200, "{said}");
        assert_eq!(said["ok"], json!(true), "{said}");
        let records = asked.kept("route=/api/hf/download/resume");
        assert_eq!(records.len(), 1, "{records:?}");
        assert_eq!(records[0]["author"], json!({"kind": "operator", "user": "operator", "at": 1_000}), "whose it was");
        assert_eq!(records[0]["target"]["repo"], REPO);
        assert_eq!(records[0]["target"]["fileNames"], json!(["m.gguf"]));
        assert_eq!(records[0]["target"]["totalBytes"], SIZE);
        assert_eq!(records[0]["target"]["destDir"], "m");
        assert_eq!(records[0]["target"]["name"], "m.gguf");
        assert_eq!(records[0]["target"]["jobId"], said["jobId"], "the same job the answer names");
        assert_eq!(records[0]["outcome"], json!({"ok": true, "status": 200}));
    }

    /// An engine action is journalled — the one that went, and the one the controller refused. The refusal is the more telling of the
    /// two: these routes answer 200 with `ok: false` as often as not, so only the answer says whether anything happened.
    #[test]
    fn an_engine_action_is_journalled_with_their_name() {
        let folder = TestFolder::new("journal-engine");
        let app = controller(&folder.path, 1_000, &[]);
        let asked = Read::of(&app);

        let add = json!({"engine": "moonshine", "license": {"spdx": "MIT", "version": "0.1.6"}});
        let (status, said) = asked.asked("POST", "/api/engines/add", Some(add));
        assert_eq!(status, 200, "{said}");
        assert_eq!(said["ok"], json!(true), "{said}");
        let (status, said) = asked.asked("POST", "/api/engines/add", Some(json!({"engine": "no-such"})));
        assert_eq!(status, 404, "{said}");
        let records = asked.kept("route=/api/engines/add");
        assert_eq!(records.len(), 2, "{records:?}");
        assert_eq!(records[1]["author"]["user"], "operator");
        assert_eq!(
            records[1]["target"],
            json!({"engine": "moonshine"}),
            "what the add was aimed at, not the licence it agreed to"
        );
        assert_eq!(records[1]["outcome"], json!({"ok": true, "status": 200}));
        assert_eq!(records[0]["target"], json!({"engine": "no-such"}));
        assert_eq!(
            records[0]["outcome"],
            json!({"ok": false, "status": 404, "error": "requestRefused"}),
            "the refusal, in one word"
        );
    }

    /// The whole of what the journal is for: the controller starts again over its folder, and the trail is still there. The first
    /// controller is asked while it still answers, because `failedWrites` counts the writes of the process that made them: after a
    /// restart the controller says nothing of what its predecessor could not write. And the second read names what the disk holds, so a
    /// red run says which of the three it met — no file, an empty file, a file the read does not show.
    #[test]
    fn the_trail_is_read_after_the_controller_starts_again() {
        let folder = TestFolder::new("journal-restart");
        {
            let app = controller(&folder.path, 1_000, &[]);
            let asked = Read::of(&app);
            asked.started();
            let said = asked.read("kind=route&route=/api/hf/download");
            assert_eq!(said["records"].as_array().unwrap().len(), 1, "its own answer holds the record: {said}");
            assert_eq!(said["failedWrites"], json!(0), "and its own answer says the record was written: {said}");
        }
        let again = controller(&folder.path, 2_000, &[]);
        let on_disk = match std::fs::metadata(&again.paths.action_journal_file) {
            Ok(file) => format!("{} of bytes", file.len()),
            Err(error) => format!("no file, the disk said {error}"),
        };
        let records = Read::of(&again).read("kind=route");
        assert_eq!(records["records"].as_array().unwrap().len(), 1, "the journal's file holds {on_disk}: {records}");
        assert_eq!(records["records"][0]["route"], "/api/hf/download");
        assert_eq!(records["records"][0]["at"], json!(1_000), "kept as it was written, not as now reads");
        assert_eq!(records["failedWrites"], json!(0), "a controller starting over counts nothing of the last one's failures");
        assert_eq!(records["kept"], json!(Journal::KEPT));
    }

    /// The trail is an administrator's read, and a filter that is not a number is refused rather than passed over.
    #[test]
    fn a_viewer_is_not_read_into_the_trail_and_a_filter_is_a_number() {
        let folder = TestFolder::new("journal-access");
        let app = controller(&folder.path, 1_000, &[]);
        let asked = Read::of(&app);
        asked.started();
        let (status, answer) = asked.call(asked.observer.as_str(), "GET", "/api/journal", None);
        assert_eq!(status, 403, "a viewer reads the trail not: {answer}");
        assert_eq!(answer["error"], json!("read-only account"));
        assert!(asked.bytes().contains("/api/hf/download"), "and the record stands for all that");

        for filter in ["limit=0", "limit=5001", "kind=other"] {
            assert_eq!(asked.asked("GET", &format!("/api/journal?{filter}"), None).0, 400);
        }
        let (status, answer) = asked.asked("GET", "/api/journal?limit=one", None);
        assert_eq!(status, 400, "{answer}");
        assert_eq!(answer["error"], "limit must be a whole number of records, not \"one\"");
    }

    /// A journal that cannot write does not stop the action, and says so where its records are read (issue #488: no silent hole).
    #[test]
    fn a_journal_that_cannot_write_says_so_and_the_action_goes_on() {
        let folder = TestFolder::new("journal-unwritable");
        // A folder under a file: nothing is ever made there.
        let app = controller(&folder.path, 1_000, &[("CARAVAN_JOURNAL", "/dev/null/nope/action-journal.jsonl")]);
        let asked = Read::of(&app);
        let (status, said) = asked.asked("POST", "/api/hf/download", Some(json!({"repo": REPO, "files": Read::files()})));
        assert_eq!(status, 200, "the download started, journal or no journal: {said}");
        assert_eq!(said["ok"], json!(true), "{said}");

        let records = asked.read("");
        // The job the download started ends on its own and asks for its line too, so the count is of this test's moment, not a fixed one.
        assert!(records["failedWrites"].as_i64().unwrap_or_default() >= 1, "one record the journal could not write: {records}");
        assert_eq!(records["records"], json!([]), "and it is not there, which is said plainly");
        assert_eq!(records["unreadable"], json!(0), "nothing torn either: what is lost is what did not get written");
    }

    /// The hub's token is the one thing a trail must never carry: neither its records, nor the file they stand in.
    #[test]
    fn the_hub_s_token_is_never_in_the_trail() {
        let folder = TestFolder::new("journal-token");
        let app = controller(&folder.path, 1_000, &[]);
        let asked = Read::of(&app);
        let (status, said) = asked.asked("POST", "/api/hf/token", Some(json!({"token": "hf_QVANdEnfGzZTQCUiJCLfXLEsTbC"})));
        assert_eq!(status, 200, "{said}");
        assert_eq!(said["ok"], json!(true), "{said}");
        asked.started();
        asked.asked("POST", "/api/engines/add", Some(json!({"engine": "moonshine"})));
        let records = asked.read("");
        assert!(records["records"].as_array().unwrap().len() >= 2, "both actions are in it: {records}");

        let whole = [asked.bytes(), records.to_string()].join("\n");
        for hidden in ["hf_QVANdEnfGzZTQCUiJCLfXLEsTbC", asked.operator.as_str(), "caravan_session", "password"] {
            assert!(!whole.contains(hidden), "the trail carries {hidden:?}");
        }
    }

    /// A private engine's address may carry a login and a password where the name of a host should be. `link.url` of an add is a target,
    /// and was copied whole, the pair with it: what the trail keeps of an address is its host and path, and nothing that would let a
    /// reader of the file in anywhere (issue #488). An add that still says a link is refused since #715, and journalled all the same.
    #[test]
    fn an_address_of_a_login_and_a_password_is_not_kept_in_the_trail() {
        let folder = TestFolder::new("journal-address");
        let app = controller(&folder.path, 1_000, &[]);
        let asked = Read::of(&app);
        let secret = "ghp_TvEryTokenNobodyReads";
        let aimed = format!("https://operator:{secret}@private.example.org/maya");

        let (status, answer) = asked.asked(
            "POST",
            "/api/engines/add",
            Some(json!({"toml": "name = \"maya\"\n", "link": {"url": aimed, "tag": "v1", "commit": "0".repeat(40)}})),
        );
        assert_eq!(status, 400, "{answer}");
        let added = asked.kept("route=/api/engines/add");
        assert_eq!(added.len(), 1, "the add is journalled, whatever it answered: {status} {answer}");
        assert_eq!(added[0]["target"]["link"]["url"], "https://private.example.org/maya", "the host stays, the pair does not");

        let whole = [asked.bytes(), asked.read("").to_string()].join("\n");
        assert!(whole.contains("private.example.org/maya"), "the address the action was aimed at is in it, cleared: {whole}");
        for hidden in [secret, "operator:"] {
            assert!(!whole.contains(hidden), "the trail carries {hidden:?}");
        }
    }

    /// The words a route answers with may give the address back, quoted and whole, and an address is where a login, a password and a
    /// token of a query come riding: such words carried all three into the record, into the journal's file, and out again to whoever
    /// reads the trail (issue #488). A refusal is kept in one word, `requestRefused`, and its target cleared: here an add that still says
    /// a link of `http://` with all three, refused by the field's name since #715.
    #[test]
    fn the_words_of_a_refusal_are_cleared_before_the_record_keeps_them() {
        let folder = TestFolder::new("journal-refusal");
        let app = controller(&folder.path, 1_000, &[]);
        let asked = Read::of(&app);
        let (status, answer) = asked.asked(
            "POST",
            "/api/engines/add",
            Some(json!({"link": {"url": "http://operator:SECRET1@host/maya?token=SECRET2", "tag": "v1"}})),
        );
        assert_eq!(status, 400, "a link is no field of an add: {answer}");

        let refused = asked.kept("route=/api/engines/add");
        assert_eq!(refused.len(), 1, "the refusal is journalled: {refused:?}");
        assert_eq!(
            refused[0]["outcome"],
            json!({"ok": false, "status": 400, "error": "requestRefused"}),
            "one word, not the route's"
        );
        assert_eq!(refused[0]["target"]["link"]["url"], "http://host/maya", "and the target of the same record, cleared");

        let whole = [asked.bytes(), asked.read("").to_string()].join("\n");
        assert!(whole.contains("http://host/maya"), "which address was refused is still said: {whole}");
        for hidden in ["SECRET1", "SECRET2", "operator:", "no field of an add"] {
            assert!(!whole.contains(hidden), "the trail carries {hidden:?}");
        }
    }

    /// Exercise the journal boundary directly, without a server or a repository.
    #[test]
    fn journal_uses_public_reasons_for_untrusted_fields() {
        use crate::web::held::Held;
        let folder = TestFolder::new("journal-address-types");
        let app = TestApp::over(&folder.path, &[]);
        let journal = Journal::of(&app);
        for value in [json!({}), json!([]), Value::Null, json!(42), json!(false)] {
            for (field, expected) in [
                (json!({"url":value}), json!({"url":"[invalid URL]"})),
                (json!({"link":{"url":value,"tag":"v1"}}), json!({"link":{"url":"[invalid URL]","tag":"v1"}})),
            ] {
                let target = Journalled::target(&field);
                assert!(target == expected, "missing invalid address marker");
                let mut held = Held { at: 1, target, status: Some(400), answer: None };
                held.capture(&json!({"error":"sample diagnostic"}));
                let outcome = Journalled::outcome(&held);
                assert!(outcome == json!({"ok":false,"status":400,"error":"[invalid URL]"}));
                journal.record(&Said {
                    at: held.at,
                    kind: Journal::ROUTE,
                    route: Some("/api/engines/add"),
                    author: Value::Null,
                    target: held.target,
                    outcome,
                });
            }
        }
        assert!(Journalled::target(&json!({"link":false})) == json!({"link":{"url":"[invalid URL]"}}));
        let target = Journalled::target(&json!({"hostId":"box","url":"https://example.test/project"}));
        let mut held = Held { at: 2, target, status: Some(200), answer: None };
        held.capture(&json!({"ok":false,"error":"sample diagnostic"}));
        let outcome = Journalled::outcome(&held);
        assert!(outcome == json!({"ok":false,"status":200,"error":"requestRefused"}));
        journal.record(&Said {
            at: held.at,
            kind: Journal::ROUTE,
            route: Some("/api/engines/add"),
            author: Value::Null,
            target: held.target,
            outcome,
        });
        let bytes = std::fs::read_to_string(&app.paths.action_journal_file).unwrap();
        assert!(bytes.contains("https://example.test/project") && !bytes.contains("sample diagnostic"));
    }

    #[test]
    fn journal_keeps_only_public_address_parts_on_disk() {
        let folder = TestFolder::new("journal-address-parts");
        let app = controller(&folder.path, 1_000, &[]);
        let asked = Read::of(&app);
        for (input, public) in [
            ("http://demo:sample(test)@example.test/project", "http://example.test/project"),
            ("http://example.test/a,b?item=sample#demo", "http://example.test/a,b"),
            ("http://[2001:db8::1]:8080/model?item=sample", "http://[2001:db8::1]:8080/model"),
            ("http://example.test:invalid/model?item=sample", "[invalid URL]"),
        ] {
            asked.asked("POST", "/api/engines/add", Some(json!({"link":{"url":input,"tag":"v1"}})));
            let bytes = asked.bytes();
            assert!(!bytes.contains("sample"), "private data in a journal entry for {public}");
            let record: Value = serde_json::from_str(bytes.lines().last().unwrap()).unwrap();
            assert!(record["target"]["link"]["url"] == public, "expected {public}");
            let refusal = if public == "[invalid URL]" { public } else { "requestRefused" };
            assert!(record["outcome"]["error"] == refusal, "expected {refusal}");
        }
    }

    /// The ceiling holds what it says it holds: the oldest records leave the file, the newest are what the route reads back, and the
    /// number it keeps is in the answer.
    #[test]
    fn the_ceiling_of_records_evicts_the_oldest() {
        let folder = TestFolder::new("journal-ceiling");
        let app = controller(&folder.path, 1_000, &[]);
        let asked = Read::of(&app);
        let journal = Journal::of(&app);
        let said = |number: i64| Said {
            at: number,
            kind: Journal::ROUTE,
            route: Some("/api/engines/stop"),
            author: json!({"kind": "operator", "user": "operator", "at": number}),
            target: json!({"hostId": format!("box-{number}")}),
            outcome: json!({"ok": true, "status": 200}),
        };
        for number in 0..(Journal::KEPT + Journal::MARGIN + 1) {
            journal.record(&said(number as i64));
        }
        let records = asked.read("");
        assert_eq!(records["kept"], json!(Journal::KEPT), "the read says its own ceiling");
        assert_eq!(records["records"].as_array().unwrap().len(), Journal::KEPT, "and holds to it");
        let newest = (Journal::KEPT + Journal::MARGIN) as i64;
        assert_eq!(records["records"][0]["at"], json!(newest), "the newest first");
        assert_eq!(records["records"][Journal::KEPT - 1]["at"], json!(newest - Journal::KEPT as i64 + 1), "the oldest kept");

        let lines = asked.bytes().lines().count();
        assert_eq!(lines, Journal::KEPT, "the file itself was rewritten: the oldest left it, not only the read");
        assert_eq!(asked.read("limit=1")["records"].as_array().unwrap().len(), 1, "and a limit is a limit");
    }

    /// What the description of the API says of the journal's route is the journal's route: its own summary, the access it holds it to,
    /// and the words of what it answers (`scripts/check_api_spec.py` holds the page to this document).
    #[test]
    fn the_description_of_the_api_names_the_journal_and_who_reads_it() {
        let document: Value = serde_json::from_str(include_str!("openapi.json")).unwrap();
        let read = &document["paths"]["/api/journal"]["get"];
        assert!(read["summary"].as_str().unwrap_or_default().len() > 10, "a route the description cannot name: {read}");
        assert_eq!(read["security"], json!([{"session": []}]));
        assert_eq!(read["x-caravan-roles"], json!(["admin"]), "the trail is an administrator's read");
        let filters: Vec<&str> =
            read["parameters"].as_array().unwrap().iter().map(|param| param["name"].as_str().unwrap()).collect();
        assert_eq!(filters, ["kind", "route", "limit"], "what the read is filtered by is said once, here");
        let described = read["description"].as_str().unwrap();
        for named in ["author", "target", "outcome", "failedWrites", "unreadable", "kept", "jobId"] {
            assert!(described.contains(named), "the description does not say the answer carries {named}: {described}");
        }
    }

    #[test]
    fn retired_parameter_and_version_routes_are_absent() {
        let routes = AllRoutes::table().unwrap();
        for (_, path) in routes.paths() {
            assert!(
                !path.starts_with("/api/param-entries/") && !matches!(path, "/api/param-usage" | "/api/engines/use"),
                "{path}"
            );
        }
    }

    /// No build keeps copies of its settings since #772: a page of before finds no address to list, save or delete one by.
    #[test]
    fn the_routes_of_a_builds_copies_are_absent() {
        for (_, path) in AllRoutes::table().unwrap().paths() {
            assert!(!path.starts_with("/api/topology/client-llama/configs"), "{path}");
        }
    }

    /// The caravan installs no engine since #715: the routes of the install (step 2) and of the copies on the NAS the install took its
    /// pieces from (step 3) are no routes of the server, and no scout is let in to ask a piece. The pictures of the install's guides
    /// went with their windows (step 2), and their folder `img/` is served no more (step 5): no page has a picture there.
    #[test]
    fn the_routes_of_an_install_and_of_its_copies_are_absent() {
        let gone = [
            "/api/engines/inspect",
            "/api/engines/check",
            "/api/engines/package",
            "/api/engines/install",
            "/api/engines/install-status",
            "/api/engines/consent",
        ];
        let routes = AllRoutes::table().unwrap();
        for (_, path) in routes.paths() {
            assert!(!gone.contains(&path) && !path.starts_with("/api/engines/copies"), "{path}");
        }
        assert!(!routes.is_file("/img/a-guide.webp") && routes.get("/img/a-guide.webp").is_none(), "img/ is served no more");
        for kept in ["/js/main.js", "/js/i18n/en.js", "/css/board.css"] {
            assert!(
                routes.is_file(kept) && routes.get(kept).is_some(),
                "negative: the modules and the styles are served: {kept}"
            );
        }
    }

    /// The journal's table, held to the server's own: its two downloads of a model, its POSTs of `/api/engines/` and those of
    /// `/api/engine-moves/` that write (#760) are the routes that leave a record, and no other route does. A route added to the server
    /// without its record being thought of reddens here.
    #[test]
    fn the_journal_table_holds_the_two_downloads_and_the_engine_routes() {
        let changes: Vec<&str> = AllRoutes::table()
            .unwrap()
            .paths()
            .into_iter()
            .filter(|(method, _)| *method == "POST")
            .map(|(_, path)| path)
            .filter(|path| {
                path.starts_with("/api/engines/")
                    || (path.starts_with("/api/engine-moves/") && *path != "/api/engine-moves/preview")
                    || matches!(*path, "/api/hf/download" | "/api/hf/download/resume")
            })
            .collect();
        let mut kept = Journalled::paths();
        kept.sort_unstable();
        let mut changes = changes;
        changes.sort_unstable();
        assert_eq!(changes, kept, "the routes that change something, and the routes the journal keeps, are one list");
        assert_eq!(kept.len(), 11, "two downloads of a model, five of engines, four of moves of their builds");
    }
}
