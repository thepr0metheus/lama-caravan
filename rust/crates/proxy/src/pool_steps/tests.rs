//! The pool's choice by values: every reason a row is unfit, what a refusal rests and for how long, and when the usage page is asked. Each
//! stands alone, on a clock in the test's hand.

use super::*;
use crate::clock::Clock;
use rules::{CloudPools, Credentials, ModelCatalogue};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

pub(super) const NOW: f64 = 1_000_000.0;
const CHAT: &str = "/v1/chat/completions";

#[derive(Default)]
pub(super) struct HandClock(Mutex<f64>);

impl HandClock {
    pub(super) fn set(&self, at: f64) {
        *self.0.lock().unwrap() = at;
    }
}

impl Clock for HandClock {
    fn epoch(&self) -> f64 {
        *self.0.lock().unwrap()
    }
    fn monotonic(&self) -> f64 {
        self.epoch()
    }
    fn thread_cpu(&self) -> Option<f64> {
        None
    }
}

/// The usage page, with what it says now and how many times it was asked.
#[derive(Default)]
pub(super) struct Page {
    pub(super) says: Mutex<Option<Value>>,
    /// Whether nobody can connect to where it stands.
    pub(super) unreached: AtomicBool,
    pub(super) asked: AtomicUsize,
}

struct SharedPage(Arc<Page>);

impl UsagePages for SharedPage {
    fn page(&self, _settings: &Settings, _provider: &CloudProvider) -> Result<Value, PageMiss> {
        self.0.asked.fetch_add(1, Ordering::SeqCst);
        if self.0.unreached.load(Ordering::SeqCst) {
            return Err(PageMiss::Unreached);
        }
        self.0.says.lock().unwrap().clone().ok_or(PageMiss::Unread)
    }
}

fn account(id: &str, kind: &str) -> Value {
    json!({"id": id, "name": id, "type": kind, "accountType": kind, "baseUrl": "http://provider/v1", "authMode": "apiKey"})
}

pub(super) fn on_machine(id: &str, model: &str) -> Value {
    json!({"id": id, "output": format!("mm:{model}")})
}

pub(super) fn on_account(id: &str, account: &str, model: &str) -> Value {
    json!({"id": id, "accountId": account, "model": model})
}

/// A pool of `rows`, the settings around it and the state of a process that has just started.
pub(super) struct Stand {
    pub(super) clock: Arc<HandClock>,
    pub(super) page: Arc<Page>,
    pub(super) steps: PoolSteps,
    pub(super) settings: Settings,
    pub(super) pool: Pool,
    /// The machine's models with no place free.
    pub(super) busy: Vec<&'static str>,
    /// Whether the board's reader reads the request's pictures for a row that cannot (`PoolQuestion::reads`).
    reads: bool,
}

impl Stand {
    pub(super) fn new(rows: Value) -> Self {
        Self::with_policy(rows, json!({}))
    }

    pub(super) fn with_policy(rows: Value, policy: Value) -> Self {
        let output = |name: &str, stopped: bool| {
            json!({"id": format!("mm:{name}"), "upstreamType": "machine", "upstreamModel": name, "name": name, "hostId": "box",
                   "upstreamHost": "box", "upstreamPort": 1, "jobs": ["llm"], "inputs": ["text"], "stopped": stopped})
        };
        // A model that promised pictures, and one that says nothing of its inputs: the row that serves a picture is chosen
        // between them, and a row that said it cannot read it is no candidate.
        let seer = json!({"id": "mm:seer", "upstreamType": "machine", "upstreamModel": "seer", "name": "seer", "hostId": "box",
                          "upstreamHost": "box", "upstreamPort": 1, "jobs": ["llm"], "inputs": ["text", "image"]});
        let quiet = json!({"id": "mm:quiet", "upstreamType": "machine", "upstreamModel": "quiet", "name": "quiet", "hostId": "box",
                           "upstreamHost": "box", "upstreamPort": 1});
        // A chat that named its job but no inputs: the server was silent about modalities (issue #297). It serves a chat,
        // but its input promise is absent — a picture is left to it, not captioned for it.
        let unsaid = json!({"id": "mm:unsaid", "upstreamType": "machine", "upstreamModel": "unsaid", "name": "unsaid", "hostId": "box",
                            "upstreamHost": "box", "upstreamPort": 1, "jobs": ["llm"]});
        // An assembly of an on-demand group, off the card: it stands, and its requests wait for its turn (issue #302).
        let marked = |name: &str, stopped: bool, mark: Value| {
            let mut row = output(name, stopped);
            row["onDemand"] = mark;
            row
        };
        let mut parked = marked("parked", true, json!({"group": "g1", "state": "held"}));
        parked["copyPorts"] = json!([]);
        // Its neighbours: one on the card, one whose start failed, one whose group is switched off. And a model of no group no copy of
        // which runs, though nobody said it stands: it fell, or its files are still on their way (issue #754).
        let on_card = marked("on-card", false, json!({"group": "g1", "state": "open"}));
        let failing = marked("failing", true, json!({"group": "g1", "state": "failed", "why": "no room on GPU 0"}));
        let switched_off = marked("switched-off", true, json!({"group": "g2", "state": "off", "why": "the group is off"}));
        let mut fallen = output("fallen", false);
        fallen["copyPorts"] = json!([]);
        // A file of before issue #766 may still say when its models are open: this one closes a model of each kind at every hour.
        let shut = json!({"enabled": true, "windows": []});
        let proxies = json!({"routes": [], "policy": policy, "routers": [{"id": "router:default",
            "outputs": [output("free", false), output("full", false), output("still", true), seer, quiet, unsaid, parked, on_card, failing,
                switched_off, fallen, output("shut", false)]}]});
        let cloud = json!({
            "accounts": [account("key", "custom"), account("other", "custom"), account("out", "custom"), account("listed", "custom"),
                         account("api", "openai"), account("sub", "openai-subscription")],
            "pools": [{"id": "p", "name": "the pool", "steps": rows}],
            "schedules": {"acc:key/shut": shut, "out:mm:shut": shut},
            "levels": {"sub": {"levelled": {"stopAt": {"18000": 5}, "switchAt": {"18000": 30}}, "plain": {"stopAt": {}, "switchAt": {}}}},
        });
        let key = json!({"apiKey": "a"});
        let credentials = Credentials::read(Some(&json!({
            "key": key, "other": key, "listed": key, "api": key,
            "sub": {"oauth": {"accessToken": "a", "refreshToken": "b", "expiresAt": 9_000_000_000_i64}},
        })));
        let catalogue = ModelCatalogue::read(Some(&json!({"accounts": {"listed": {"models": [{"id": "another"}]}}})));
        let settings = Settings::read(files::Documents {
            proxies: Some(&proxies),
            cloud: Some(&cloud),
            credentials,
            catalogue,
            resets: None,
        });
        let clock = Arc::new(HandClock::default());
        clock.set(NOW);
        let page = Arc::new(Page::default());
        let steps = PoolSteps::new(Arc::clone(&clock) as Arc<dyn Clock>, Box::new(SharedPage(Arc::clone(&page))));
        let pool = CloudPools::read(&cloud).all()[0].clone();
        Self { clock, page, steps, settings, pool, busy: Vec::new(), reads: false }
    }

    fn resolve_on(&self, path: &str, body: &[u8], excluded: &[&str]) -> (RowChoice, Option<Value>) {
        let excluded: BTreeSet<String> = excluded.iter().map(|word| (*word).to_string()).collect();
        let free = |output: &MachineOutput| !self.busy.contains(&output.name.as_str());
        self.steps.resolve(&PoolQuestion {
            settings: &self.settings,
            pool: &self.pool,
            body,
            path,
            excluded: &excluded,
            free: &free,
            reads: self.reads,
        })
    }

    /// The row that serves a chat, or what the pool refused it with.
    pub(super) fn served(&self, excluded: &[&str]) -> String {
        match self.resolve_on(CHAT, b"{}", excluded).0 {
            RowChoice::Machine(row) => row.row_id,
            RowChoice::Cloud(row) => row.row_id,
            RowChoice::Refused(refusal) => format!("refused {}", refusal.status),
        }
    }

    /// What the last choice said of its rows.
    fn rows_said(&self) -> Value {
        self.steps.snapshot()["pools"]["p"]["steps"].clone()
    }

    /// Why the first row is as it is, a chat being asked with `excluded` tried.
    pub(super) fn first_reason(&self, excluded: &[&str]) -> String {
        self.served(excluded);
        self.rows_said()[0]["reason"].as_str().unwrap().to_string()
    }

    fn can_go_on(&self, ready: bool) -> bool {
        let excluded = BTreeSet::new();
        let free = |output: &MachineOutput| !self.busy.contains(&output.name.as_str());
        self.steps.can_go_on(
            &PoolQuestion {
                settings: &self.settings,
                pool: &self.pool,
                body: b"{}",
                path: CHAT,
                excluded: &excluded,
                free: &free,
                reads: self.reads,
            },
            ready,
        )
    }

    pub(super) fn reads(&self, used_pct: i64, reset_at: Option<i64>) {
        self.steps.usage.keep("sub", vec![rules::UsageWindow { seconds: 18_000, used_pct, reset_at }], self.clock.epoch());
    }

    /// The provider of `account` fails a request for its `model` now.
    pub(super) fn fails(&self, account: &str, model: &str) {
        self.steps.health.note_error(&EntryModels::account_place(account, model), Some(500), "", "", self.clock.epoch());
    }

    pub(super) fn provider(&self, id: &str) -> CloudProvider {
        self.settings.models.provider(id).unwrap()
    }
}

#[test]
fn each_row_that_cannot_serve_says_why() {
    let cases: [(Value, &[&str], &str, &str); 13] = [
        (json!({"id": "r", "accountId": "key", "model": "m", "enabled": false}), &[], "disabled", "refused 429"),
        (on_account("r", "key", "m"), &["row:r"], "tried", "refused 503"),
        (on_account("r", "out", "m"), &[], "credential_missing", "refused 503"),
        (on_account("r", "nobody", "m"), &[], "credential_missing", "refused 503"),
        (on_account("r", "key", "m"), &["key"], "upstream_refused", "refused 503"),
        (on_account("r", "listed", "m"), &[], "model_unavailable", "refused 503"),
        (json!({"id": "r"}), &[], "not_connected", "refused 503"),
        (json!({"id":"r","output":"mm:nothing-here","deletedAt":10}), &[], "model_deleted", "refused 503"),
        (json!({"id":"r","output":"mm:free","deletedAt":10}), &[], "model_deleted", "refused 503"),
        (on_machine("r", "nothing-here"), &[], "output_missing", "refused 503"),
        (on_machine("r", "still"), &[], "stopped", "refused 503"),
        (json!({"id": "r", "output": "mm:free", "enabled": false}), &[], "disabled", "refused 429"),
        (on_machine("r", "free"), &["row:r"], "tried", "refused 503"),
    ];
    for (row, excluded, reason, refused) in cases {
        let stand = Stand::new(json!([row]));
        assert_eq!(stand.first_reason(excluded), reason, "{row}");
        assert_eq!(stand.rows_said()[0]["eligible"], json!(false), "{row}");
        assert_eq!(stand.served(excluded), refused, "{row}");
    }
}

#[test]
fn a_row_that_can_serve_goes_with_what_it_needs() {
    let stand = Stand::new(json!([on_account("r", "key", "m")]));
    let RowChoice::Cloud(row) = stand.resolve_on(CHAT, b"{}", &[]).0 else { panic!("a provider's row") };
    assert_eq!((row.row_id.as_str(), row.model.as_str(), row.provider.account_id.as_str()), ("r", "m", "key"));
    assert_eq!(stand.rows_said()[0]["reason"], json!("ready"));
    assert_eq!(stand.rows_said()[0]["usageAccountId"], json!("key"));
    let stand = Stand::new(json!([on_machine("r", "free")]));
    let RowChoice::Machine(row) = stand.resolve_on(CHAT, b"{}", &[]).0 else { panic!("a machine's row") };
    assert_eq!((row.row_id.as_str(), row.output.name.as_str()), ("r", "free"));
}

#[test]
fn a_picture_goes_to_the_row_that_reads_it() {
    let picture = br#"{"messages":[{"role":"user","content":[{"type":"image_url","image_url":{"url":"x"}}]}]}"#;
    // The first row is a text model and the second reads pictures: the request goes to the second, not to the first.
    let stand = Stand::new(json!([on_machine("text", "free"), on_machine("seer", "seer")]));
    let RowChoice::Machine(row) = stand.resolve_on(CHAT, picture, &[]).0 else { panic!("a machine's row") };
    assert_eq!(row.row_id, "seer");
    assert_eq!(stand.rows_said()[0]["reason"], json!("media_unsupported"));
    assert_eq!(stand.rows_said()[0]["eligible"], json!(false));
    // A chat with no picture still goes to the first row.
    assert_eq!(stand.served(&[]), "text");
    // A row that says nothing of its inputs is not a refusal: it stays a candidate, and the provider decides.
    let stand = Stand::new(json!([on_machine("quiet", "quiet"), on_machine("seer", "seer")]));
    let RowChoice::Machine(row) = stand.resolve_on(CHAT, picture, &[]).0 else { panic!("a machine's row") };
    assert_eq!(row.row_id, "quiet");
    // When no row reads the picture, the pool refuses and says which row was passed over and why.
    let stand = Stand::new(json!([on_machine("text", "free")]));
    let (choice, _) = stand.resolve_on(CHAT, picture, &[]);
    let RowChoice::Refused(refusal) = choice else { panic!("no row reads the picture") };
    assert_eq!(refusal.status, 503);
    assert!(refusal.message.contains("media_unsupported"), "{}", refusal.message);
}

#[test]
fn a_picture_is_read_for_the_row_that_serves_when_the_board_s_reader_reads() {
    let picture =
        br#"{"messages":[{"role":"user","content":[{"type":"image_url","image_url":{"url":"data:image/png;base64,AA=="}}]}]}"#;
    // The pool's own order decides who serves: the first row cannot read the picture, so it serves with the picture read for
    // it first, and the row that reads pictures is not taken out of its turn (the owner, 2026-11-06: only the model that has
    // to answer now is looked at).
    let mut stand = Stand::new(json!([on_machine("text", "free"), on_machine("seer", "seer")]));
    stand.reads = true;
    let RowChoice::Machine(row) = stand.resolve_on(CHAT, picture, &[]).0 else { panic!("a machine's row") };
    assert_eq!((row.row_id.as_str(), row.read_first), ("text", true));
    assert_eq!(stand.rows_said()[0]["reason"], json!("ready"));
    assert_eq!(stand.rows_said()[0]["readFirst"], json!(true), "the pool's state says the row is read for");
    // Negative: a row that reads pictures gets them as they came — never read for.
    let mut stand = Stand::new(json!([on_machine("seer", "seer"), on_machine("text", "free")]));
    stand.reads = true;
    let RowChoice::Machine(row) = stand.resolve_on(CHAT, picture, &[]).0 else { panic!("a machine's row") };
    assert_eq!((row.row_id.as_str(), row.read_first), ("seer", false));
    assert!(stand.rows_said()[0].get("readFirst").is_none(), "{}", stand.rows_said()[0]);
    // Negative: a chat with no picture is read for no row.
    let mut stand = Stand::new(json!([on_machine("text", "free")]));
    stand.reads = true;
    let RowChoice::Machine(row) = stand.resolve_on(CHAT, b"{}", &[]).0 else { panic!("a machine's row") };
    assert!(!row.read_first);
    // Negative: without the board's reader the same row is no candidate (`a_picture_goes_to_the_row_that_reads_it`).
    stand.reads = false;
    assert!(matches!(stand.resolve_on(CHAT, picture, &[]).0, RowChoice::Refused(_)));
}

#[test]
fn a_silent_chat_is_not_read_for_even_when_the_board_s_reader_reads() {
    // Issue #297: a cell whose server was silent about modalities named its chat but no inputs. Its input promise is absent,
    // so the picture is left to it as it came — the board's reader is not spent on a row that never said it cannot see.
    let picture =
        br#"{"messages":[{"role":"user","content":[{"type":"image_url","image_url":{"url":"data:image/png;base64,AA=="}}]}]}"#;
    let mut stand = Stand::new(json!([on_machine("unsaid", "unsaid")]));
    stand.reads = true;
    let RowChoice::Machine(row) = stand.resolve_on(CHAT, picture, &[]).0 else { panic!("the silent row serves") };
    assert_eq!((row.row_id.as_str(), row.read_first), ("unsaid", false));
    assert!(stand.rows_said()[0].get("readFirst").is_none(), "{}", stand.rows_said()[0]);
    // Without the reader it is still a candidate: an unknown promise is not a refusal, the provider decides.
    stand.reads = false;
    let RowChoice::Machine(row) = stand.resolve_on(CHAT, picture, &[]).0 else {
        panic!("the silent row serves without a reader")
    };
    assert_eq!(row.row_id, "unsaid");
    // A stated text-only row beside it is still read for: the silence of one row is not the promise of the other.
    let mut stand = Stand::new(json!([on_machine("text", "free"), on_machine("unsaid", "unsaid")]));
    stand.reads = true;
    let RowChoice::Machine(row) = stand.resolve_on(CHAT, picture, &[]).0 else { panic!("a row serves") };
    assert_eq!((row.row_id.as_str(), row.read_first), ("text", true));
}

#[test]
fn a_schedule_left_in_a_file_of_before_closes_no_model() {
    for row in [on_account("r", "key", "shut"), on_machine("r", "shut")] {
        let stand = Stand::new(json!([row]));
        assert_eq!(stand.first_reason(&[]), "ready", "{row}");
        assert_eq!(stand.served(&[]), "r", "{row}");
    }
}

#[test]
fn a_request_goes_where_its_format_is_spoken() {
    let responses = "/v1/responses";
    let chat_only = Stand::new(json!([on_account("r", "key", "m")]));
    chat_only.resolve_on(responses, b"{}", &[]);
    assert_eq!(chat_only.rows_said()[0]["reason"], json!("format_unsupported"));
    let by_body = Stand::new(json!([on_account("r", "key", "m")]));
    by_body.resolve_on(CHAT, br#"{"input": []}"#, &[]);
    assert_eq!(by_body.rows_said()[0]["reason"], json!("format_unsupported"));
    let openai = Stand::new(json!([on_account("r", "api", "m")]));
    openai.resolve_on(responses, b"{}", &[]);
    assert_eq!(openai.rows_said()[0]["reason"], json!("ready"));
    let subscription = Stand::new(json!([on_account("r", "sub", "m")]));
    subscription.resolve_on("/v1/embeddings", b"{}", &[]);
    assert_eq!(subscription.rows_said()[0]["reason"], json!("format_unsupported"));
    assert_eq!(subscription.page.asked.load(Ordering::SeqCst), 0, "a row that cannot serve spends no question");
    let on_a_machine = Stand::new(json!([on_machine("r", "free")]));
    on_a_machine.resolve_on(responses, b"{}", &[]);
    assert_eq!(on_a_machine.rows_said()[0]["reason"], json!("ready"), "a machine's row takes any path");
}

#[test]
fn the_pool_goes_back_up_as_soon_as_a_row_is_fit_again() {
    let stand = Stand::new(json!([on_account("first", "key", "m"), on_account("second", "other", "m")]));
    assert_eq!(stand.served(&[]), "first");
    assert_eq!(stand.served(&["row:first"]), "second");
    assert!(stand.steps.failed(&stand.provider("key"), 429, None));
    assert_eq!(stand.served(&[]), "second", "the account rests");
    stand.clock.set(NOW + 29.0);
    assert_eq!(stand.served(&[]), "second");
    stand.clock.set(NOW + 31.0);
    assert_eq!(stand.served(&[]), "first");
}

#[test]
fn a_refusal_rests_an_account_for_its_own_time() {
    let cases: [(u16, Option<&str>, &str, f64); 7] = [
        (401, None, "auth_rejected", 300.0),
        (402, None, "payment", 300.0),
        (429, None, "quota", 30.0),
        (429, Some("200"), "quota", 200.0),
        (429, Some("99999"), "quota", 3600.0),
        (429, Some("0"), "quota", 1.0),
        (429, Some("soon"), "quota", 30.0),
    ];
    for (status, said, reason, rest) in cases {
        let stand = Stand::new(json!([on_account("r", "key", "m")]));
        assert!(stand.steps.failed(&stand.provider("key"), status, said), "{status}");
        assert_eq!(stand.first_reason(&[]), reason, "{status} {said:?}");
        assert_eq!(stand.rows_said()[0]["resetAt"], json!(NOW + rest), "{status} {said:?}");
        stand.clock.set(NOW + rest - 0.5);
        assert_eq!(stand.first_reason(&[]), reason, "{status} {said:?}");
        stand.clock.set(NOW + rest);
        assert_eq!(stand.first_reason(&[]), "ready", "{status} {said:?}");
    }
    let stand = Stand::new(json!([on_account("r", "key", "m")]));
    for other in [200, 400, 403, 404, 500, 503] {
        assert!(!stand.steps.failed(&stand.provider("key"), other, Some("100")), "{other}");
    }
    assert_eq!(stand.first_reason(&[]), "ready", "any other answer is the row's, and nothing rests");
    assert!(stand.steps.failed(&stand.provider("key"), 429, Some("")));
    assert_eq!(stand.rows_said()[0]["reason"], json!("ready"), "the word is read at the next choice");
    assert_eq!(stand.first_reason(&[]), "quota");
    assert_eq!(stand.rows_said()[0]["resetAt"], json!(NOW + 30.0), "an empty word is no word");
}

#[test]
fn a_reset_by_hand_ends_a_rest_for_a_limit_and_no_other() {
    let mut stand = Stand::new(json!([on_account("r", "key", "m")]));
    assert!(stand.steps.failed(&stand.provider("key"), 429, Some("1000")));
    stand.settings.resets.insert("key".to_string(), NOW - 1.0);
    assert_eq!(stand.first_reason(&[]), "quota", "a reset before the refusal says nothing of it");
    stand.settings.resets.insert("key".to_string(), NOW);
    assert_eq!(stand.first_reason(&[]), "ready", "a reset at its moment does");
    let mut stand = Stand::new(json!([on_account("r", "key", "m")]));
    assert!(stand.steps.failed(&stand.provider("key"), 401, None));
    stand.settings.resets.insert("key".to_string(), NOW + 1.0);
    assert_eq!(stand.first_reason(&[]), "auth_rejected");
}

#[test]
fn a_subscription_row_goes_by_its_limits() {
    let later = NOW as i64 + 1000;
    let cases: [(&str, i64, &str, bool); 7] = [
        ("levelled", 50, "ready", true),
        ("levelled", 69, "ready", true),
        ("levelled", 71, "switch", true),
        ("levelled", 94, "switch", true),
        ("levelled", 96, "reserve", false),
        ("plain", 99, "ready", true),
        ("plain", 100, "quota", false),
    ];
    for (model, used, reason, fit) in cases {
        let stand = Stand::new(json!([on_account("r", "sub", model)]));
        stand.reads(used, Some(later));
        assert_eq!(stand.first_reason(&[]), reason, "{model} at {used}");
        assert_eq!(stand.rows_said()[0]["eligible"], json!(fit), "{model} at {used}");
        assert_eq!(stand.page.asked.load(Ordering::SeqCst), 0, "a fresh reading needs no page");
        assert_eq!(stand.rows_said()[0]["windows"][0]["usedPct"], json!(used));
    }
}

#[test]
fn a_refused_request_waits_only_for_the_remaining_seconds() {
    let stand = Stand::new(json!([on_account("r", "sub", "levelled")]));
    stand.reads(96, Some(NOW as i64 + 199));
    let RowChoice::Refused(reason) = stand.resolve_on(CHAT, b"{}", &[]).0 else { panic!("expected a refusal") };
    let reply = reason.told(&rules::OpenAiDialect::new("model"));
    assert_eq!(reply.status, 429);
    assert!(reply.headers.contains(&("Retry-After", "199".into())), "{:?}", reply.headers);
    assert!(String::from_utf8(reply.body).unwrap().contains("4 min"));
}

#[test]
fn a_limit_says_when_it_resets() {
    let later = NOW as i64 + 1000;
    let stand = Stand::new(json!([on_account("r", "sub", "levelled")]));
    stand.reads(96, Some(later));
    assert_eq!(stand.first_reason(&[]), "reserve");
    assert_eq!(stand.rows_said()[0]["resetAt"], json!(later));
    assert_eq!(stand.rows_said()[0]["reserve"]["reservePct"], json!(5));
    let stand = Stand::new(json!([on_account("r", "sub", "levelled")]));
    stand.reads(71, Some(later));
    assert_eq!(stand.first_reason(&[]), "switch");
    assert_eq!(stand.rows_said()[0]["resetAt"], json!(later));
    let stand = Stand::new(json!([on_account("r", "sub", "plain")]));
    stand.steps.usage.keep(
        "sub",
        vec![
            rules::UsageWindow { seconds: 18_000, used_pct: 100, reset_at: Some(later) },
            rules::UsageWindow { seconds: 604_800, used_pct: 100, reset_at: None },
            rules::UsageWindow { seconds: 900, used_pct: 10, reset_at: Some(later + 9000) },
        ],
        NOW,
    );
    assert_eq!(stand.first_reason(&[]), "quota");
    assert_eq!(stand.rows_said()[0]["resetAt"], json!(later as f64), "the latest of the exhausted windows");
}

#[test]
fn a_level_on_a_window_with_no_reset_is_a_limit_nobody_can_answer_for() {
    let stand = Stand::new(json!([on_account("r", "sub", "levelled")]));
    stand.reads(10, None);
    assert_eq!(stand.first_reason(&[]), "usage_unknown");
    let stand = Stand::new(json!([on_account("r", "sub", "plain")]));
    stand.reads(10, None);
    assert_eq!(stand.first_reason(&[]), "ready", "no level names it");
}

#[test]
fn a_row_held_at_its_switch_gives_way_to_a_ready_one_and_serves_when_there_is_none() {
    let stand = Stand::new(json!([on_account("held", "sub", "levelled"), on_account("next", "key", "m")]));
    stand.reads(71, Some(NOW as i64 + 1000));
    assert_eq!(stand.served(&[]), "next");
    assert_eq!(stand.served(&["row:next"]), "held");
    assert!(stand.can_go_on(true));
}

#[test]
fn the_usage_page_is_asked_when_no_reading_answers_and_not_more_often() {
    let page_says = |used: i64| json!({"rate_limit": {"primary_window": {"limit_window_seconds": 18_000, "used_percent": used, "reset_at": NOW as i64 + 10_000}}});
    let asked = |stand: &Stand| stand.page.asked.load(Ordering::SeqCst);
    let stand = Stand::new(json!([on_account("r", "sub", "levelled")]));
    assert_eq!(stand.first_reason(&[]), "usage_unknown", "a page that says nothing");
    assert_eq!(asked(&stand), 1);
    stand.clock.set(NOW + 29.0);
    assert_eq!(stand.first_reason(&[]), "usage_unknown");
    assert_eq!(asked(&stand), 1, "a failed page is left alone for a while");
    stand.clock.set(NOW + 30.0);
    *stand.page.says.lock().unwrap() = Some(page_says(10));
    assert_eq!(stand.first_reason(&[]), "ready");
    assert_eq!(asked(&stand), 2);
    assert_eq!(stand.rows_said()[0]["readAt"], json!(NOW + 30.0));
    stand.clock.set(NOW + 30.0 + 299.0);
    assert_eq!(stand.first_reason(&[]), "ready");
    assert_eq!(asked(&stand), 2, "a reading is fresh for five minutes");
    stand.clock.set(NOW + 30.0 + 300.0);
    assert_eq!(stand.first_reason(&[]), "ready");
    assert_eq!(asked(&stand), 3, "and no longer");
}

#[test]
fn a_reading_past_its_window_s_reset_or_older_than_a_reset_by_hand_is_no_reading() {
    let stand = Stand::new(json!([on_account("r", "sub", "plain")]));
    stand.reads(100, Some(NOW as i64 + 10));
    assert_eq!(stand.first_reason(&[]), "quota");
    stand.clock.set(NOW + 10.0);
    assert_eq!(stand.first_reason(&[]), "usage_unknown", "the window has reset, and what it says now is not known");
    assert_eq!(stand.page.asked.load(Ordering::SeqCst), 1);
    let mut stand = Stand::new(json!([on_account("r", "sub", "plain")]));
    stand.reads(100, Some(NOW as i64 + 1000));
    stand.settings.resets.insert("sub".to_string(), NOW + 1.0);
    assert_eq!(stand.first_reason(&[]), "usage_unknown");
    assert_eq!(stand.page.asked.load(Ordering::SeqCst), 1);
}

#[test]
fn a_page_that_says_there_are_no_limits_is_believed_for_a_while() {
    let no_limits = json!({"rate_limit": {"allowed": true, "limit_reached": false, "primary_window": null}});
    let stand = Stand::new(json!([on_account("r", "sub", "plain")]));
    *stand.page.says.lock().unwrap() = Some(no_limits);
    assert_eq!(stand.first_reason(&[]), "ready");
    assert_eq!(stand.rows_said()[0]["windows"], json!([]));
    assert_eq!(stand.rows_said()[0]["readAt"], json!(NOW));
    stand.clock.set(NOW + 299.0);
    assert_eq!(stand.first_reason(&[]), "ready");
    assert_eq!(stand.page.asked.load(Ordering::SeqCst), 1);
    assert_eq!(stand.rows_said()[0]["readAt"], json!(NOW));
    stand.clock.set(NOW + 300.0);
    assert_eq!(stand.first_reason(&[]), "ready");
    assert_eq!(stand.page.asked.load(Ordering::SeqCst), 2);
    for says in [
        json!({"rate_limit": {"allowed": false, "primary_window": null}}),
        json!({"rate_limit": {"allowed": true, "limit_reached": true}}),
        json!({"rate_limit": {"allowed": true, "primary_window": {"x": 1}}}),
        json!({"rate_limit": {"allowed": true, "secondary_window": {"x": 1}}}),
        json!({"rate_limit": "none"}),
        json!({}),
    ] {
        let stand = Stand::new(json!([on_account("r", "sub", "plain")]));
        *stand.page.says.lock().unwrap() = Some(says.clone());
        assert_eq!(stand.first_reason(&[]), "usage_unknown", "{says}");
    }
}

#[test]
fn a_busy_model_gives_way_to_a_ready_row_or_waits_its_patience() {
    let rows = json!([on_machine("first", "full"), on_machine("second", "free")]);
    let mut gives_way = Stand::with_policy(rows.clone(), json!({"queueYieldSec": 0}));
    gives_way.busy = vec!["full"];
    assert_eq!(gives_way.served(&[]), "second");
    assert_eq!(gives_way.rows_said()[0]["reason"], json!("busy"));
    assert_eq!(gives_way.rows_said()[0]["eligible"], json!(true));
    let mut waits = Stand::with_policy(rows, json!({"queueYieldSec": 60}));
    waits.busy = vec!["full"];
    let RowChoice::Machine(row) = waits.resolve_on(CHAT, b"{}", &[]).0 else { panic!("a machine's row") };
    assert_eq!(row.row_id, "first");
    assert_eq!(row.leave, QueueLeave::at_admission(&waits.settings.policy, true), "with a ready row to go on to");
    let mut alone = Stand::with_policy(json!([on_machine("first", "full")]), json!({"queueYieldSec": 0}));
    alone.busy = vec!["full"];
    let RowChoice::Machine(row) = alone.resolve_on(CHAT, b"{}", &[]).0 else { panic!("a machine's row") };
    assert_eq!(row.row_id, "first", "nobody to give way to");
    assert_eq!(row.leave, QueueLeave::at_admission(&alone.settings.policy, false));
}

#[test]
fn whether_a_request_can_go_on_is_asked_without_a_word_recorded() {
    let mut stand = Stand::new(json!([on_machine("r", "full")]));
    stand.busy = vec!["full"];
    assert!(stand.can_go_on(false), "a busy row can still serve");
    assert!(!stand.can_go_on(true), "but it is not ready");
    stand.busy = Vec::new();
    assert!(stand.can_go_on(true));
    assert_eq!(stand.steps.snapshot()["pools"], json!({}));
    assert_eq!(stand.steps.snapshot()["events"], json!([]));
    let nothing = Stand::new(json!([{"id": "r"}]));
    assert!(!nothing.can_go_on(false));
}

#[test]
fn a_deleted_row_does_not_interrupt_a_response() {
    let goes_on = br#"{"previous_response_id": "resp_1"}"#;
    let one = Stand::new(json!([{"id": "gone", "output": "mm:nothing-here", "deletedAt": 10}, on_account("b", "key", "m")]));
    assert!(matches!(one.resolve_on(CHAT, b"{}", &[]).0, RowChoice::Cloud(_)), "the condition: a plain request is served");
    assert!(matches!(one.resolve_on(CHAT, goes_on, &[]).0, RowChoice::Cloud(_)), "one row serves, as with an open row beside it");
}

#[test]
fn a_response_to_go_on_from_stays_with_a_pool_of_one_row() {
    let goes_on = br#"{"previous_response_id": "resp_1"}"#;
    let two = Stand::new(json!([on_account("a", "key", "m"), on_account("b", "other", "m")]));
    let (RowChoice::Refused(refusal), event) = two.resolve_on(CHAT, goes_on, &[]) else { panic!("refused") };
    assert_eq!((refusal.status, refusal.kind), (400, "pool_context_required"));
    assert_eq!(event, None);
    assert!(matches!(two.resolve_on(CHAT, br#"{"previous_response_id": ""}"#, &[]).0, RowChoice::Cloud(_)));
    assert!(matches!(two.resolve_on(CHAT, b"not json", &[]).0, RowChoice::Cloud(_)));
    let one = Stand::new(
        json!([on_account("a", "key", "m"), {"id": "open"}, {"id": "off", "accountId": "other", "model": "m", "enabled": false}]),
    );
    assert!(
        matches!(one.resolve_on(CHAT, goes_on, &[]).0, RowChoice::Cloud(_)),
        "an open row and a row switched off do not count"
    );
}

#[test]
fn the_journal_keeps_a_switch_when_the_choice_moves_and_not_otherwise() {
    let stand = Stand::new(json!([on_account("a", "key", "m"), on_account("b", "other", "m")]));
    let (_, first) = stand.resolve_on(CHAT, b"{}", &[]);
    let first = first.unwrap();
    assert_eq!((&first["poolId"], &first["from"], &first["to"]), (&json!("p"), &json!(null), &json!("a")));
    assert_eq!(first["at"], json!(NOW));
    assert_eq!(first["reasons"], json!([]));
    assert_eq!(stand.resolve_on(CHAT, b"{}", &[]).1, None);
    let (_, moved) = stand.resolve_on(CHAT, b"{}", &["row:a"]);
    let moved = moved.unwrap();
    assert_eq!((&moved["from"], &moved["to"]), (&json!("a"), &json!("b")));
    assert_eq!(moved["reasons"], json!([{"stepId": "a", "reason": "tried"}]));
    let (_, nothing) = stand.resolve_on(CHAT, b"{}", &["row:a", "row:b"]);
    assert_eq!(nothing.unwrap()["to"], json!(null));
    let (_, back) = stand.resolve_on(CHAT, b"{}", &[]);
    assert_eq!(back.unwrap()["from"], json!(null), "a pool with no row chosen has none to move from");
    assert_eq!(stand.steps.snapshot()["pools"]["p"]["selectedStepId"], json!("a"));
    assert_eq!(stand.steps.snapshot()["pools"]["p"]["decidedAt"], json!(NOW));
}

#[test]
fn the_journal_of_switches_stays_short() {
    let stand = Stand::new(json!([on_account("a", "key", "m"), on_account("b", "other", "m")]));
    for turn in 0..120 {
        stand.resolve_on(CHAT, b"{}", if turn % 2 == 0 { &[] } else { &["row:a"] });
    }
    let said = stand.steps.snapshot()["events"].as_array().unwrap().clone();
    assert_eq!(said.len(), 50);
    assert_eq!(said[49]["to"], json!("b"), "the newest stay");
}

#[test]
fn a_refusal_names_the_pool_and_each_row() {
    let stand = Stand::new(json!([{"id": "open"}, on_account("r", "out", "m")]));
    let (RowChoice::Refused(refusal), _) = stand.resolve_on(CHAT, b"{}", &[]) else { panic!("refused") };
    assert_eq!(refusal.status, 503);
    assert_eq!(refusal.message, "Pool the pool has no step that fits now: open (not_connected); r (credential_missing)");
    assert!(refusal.journal_body.contains(r#""pool_id": "p""#), "{}", refusal.journal_body);
}

#[test]
fn a_back_cell_is_probed_before_the_quarantine_is_over() {
    // issue #209: the cell failed a request while it was stopping, came back loaded, and the proxy kept refusing for the whole five
    // minutes — nothing but a successful request could revive the verdict, and no request was let through.
    let stand = Stand::new(json!([on_machine("r", "free")]));
    stand.steps.health.note_error("mm:free", None, "connect", "refused", NOW);
    assert_eq!(stand.first_reason(&[]), "unavailable", "the fresh verdict holds at first");
    stand.clock.set(NOW + 30.0);
    assert_eq!(stand.served(&[]), "r", "the turn's probe goes to the cell instead of a refusal");
    assert_eq!(stand.rows_said()[0]["reason"], json!("probe"));
    assert_eq!(stand.rows_said()[0]["eligible"], json!(true));
    // The probe answered: the output is alive again, four and a half minutes before the verdict would have expired.
    stand.steps.health.note_ok("mm:free", NOW + 31.0);
    assert_eq!(stand.first_reason(&[]), "ready");
    assert!(!stand.steps.health.is_dead("mm:free", NOW + 31.0));
}

#[test]
fn a_dead_cell_is_probed_once_a_turn_and_refused_between() {
    let stand = Stand::new(json!([on_machine("r", "free")]));
    stand.steps.health.note_error("mm:free", None, "connect", "refused", NOW);
    for at in [1.0, 15.0, 29.0] {
        stand.clock.set(NOW + at);
        assert_eq!(stand.first_reason(&[]), "unavailable", "between turns the quarantine holds, at +{at}");
    }
    stand.clock.set(NOW + 30.0);
    assert_eq!(stand.served(&[]), "r", "the turn's probe");
    // The probe failed: the verdict is new, and the next turn is counted from it.
    stand.steps.health.note_error("mm:free", None, "connect", "refused", NOW + 30.0);
    stand.clock.set(NOW + 59.0);
    assert_eq!(stand.first_reason(&[]), "unavailable");
    stand.clock.set(NOW + 60.0);
    assert_eq!(stand.served(&[]), "r");
    // The quarantine's own end is unchanged: an expired verdict is a memory, and the row goes as normal.
    stand.clock.set(NOW + 330.0);
    assert_eq!(stand.first_reason(&[]), "ready");
}

#[test]
fn a_stopped_cell_is_not_probed() {
    let stand = Stand::new(json!([on_machine("r", "still")]));
    stand.steps.health.note_error("mm:still", None, "connect", "refused", NOW);
    stand.clock.set(NOW + 60.0);
    assert_eq!(stand.first_reason(&[]), "stopped", "the board's word that the cell stands still comes before any probe");
}

#[test]
fn a_request_s_own_400_leaves_the_output_alive() {
    let stand = Stand::new(json!([on_machine("r", "free")]));
    stand.steps.health.note_status("mm:free", 400, "the context is too long", NOW);
    assert_eq!(stand.first_reason(&[]), "ready", "a 400 is the request's problem, not the cell's");
    assert!(!stand.steps.health.is_dead("mm:free", NOW + 299.0));
}

#[test]
fn a_probe_goes_only_when_no_other_row_fits() {
    let stand = Stand::new(json!([on_machine("first", "free"), on_machine("second", "full")]));
    stand.steps.health.note_error("mm:free", None, "connect", "refused", NOW);
    stand.clock.set(NOW + 30.0);
    assert_eq!(stand.served(&[]), "second", "a sound row serves; the doubtful one's probe is not spent");
    assert_eq!(stand.rows_said()[0]["reason"], json!("probe"));
    assert_eq!(stand.served(&["row:second"]), "first", "with nothing else fit, the probe goes");
    // A busy row that does not give way still goes before a probe.
    let mut busy =
        Stand::with_policy(json!([on_machine("first", "free"), on_machine("second", "full")]), json!({"queueYieldSec": 0}));
    busy.busy = vec!["full"];
    busy.steps.health.note_error("mm:free", None, "connect", "refused", NOW);
    busy.clock.set(NOW + 30.0);
    assert_eq!(busy.served(&[]), "second");
}

#[test]
fn a_probe_is_a_way_on_but_not_a_ready_row() {
    let stand = Stand::new(json!([on_machine("r", "free")]));
    stand.steps.health.note_error("mm:free", None, "connect", "refused", NOW);
    stand.clock.set(NOW + 30.0);
    assert!(stand.can_go_on(false), "the probe can still serve the request");
    assert!(!stand.can_go_on(true), "but it is not known ready");
}

#[test]
fn an_output_nothing_is_known_of_is_ready_not_a_probe() {
    let stand = Stand::new(json!([on_machine("r", "free")]));
    assert_eq!(stand.first_reason(&[]), "ready", "no verdict is unknown, not dead: the request goes as normal");
    assert!(!stand.steps.health.probe_due("mm:free", NOW));
    assert!(!stand.steps.health.claim_probe("mm:free", NOW));
}

#[test]
fn an_assembly_of_an_on_demand_group_is_a_row_while_another_has_the_card() {
    let mut stand = Stand::new(json!([on_machine("r", "parked")]));
    stand.busy.push("parked");
    assert_eq!(stand.first_reason(&[]), "busy", "it stands, and a request waits in its queue: no refusal for a stop");
    assert_eq!(stand.served(&[]), "r");
    stand.steps.health.note_error("mm:parked", Some(503), "", "model_not_running", NOW);
    assert_eq!(stand.first_reason(&[]), "busy", "negative: a 503 of its turn away is no verdict on it");
    let still = Stand::new(json!([on_machine("r", "still")]));
    assert_eq!(still.first_reason(&[]), "stopped", "negative: an assembly of no group that stands is refused, as it was");
}

#[test]
fn a_provider_nobody_could_connect_to_is_asked_last() {
    // Issue #772: every request waited for its connection in vain before it went on to the next row.
    let stand = Stand::new(json!([on_account("a", "key", "m"), on_account("b", "other", "m"), on_machine("c", "free")]));
    assert_eq!(stand.served(&[]), "a");
    stand.steps.unreached.note(&stand.provider("key"));
    assert_eq!(stand.served(&[]), "c", "the second account stands at the same address");
    let said = stand.rows_said();
    assert_eq!((&said[0]["reason"], &said[0]["eligible"]), (&json!("unreached"), &json!(true)));
    assert_eq!(stand.served(&["row:c"]), "a", "with nothing else fit the provider is asked, as ever");
    assert!(stand.can_go_on(true), "a row ready now is there");
    stand.steps.unreached.clear(&stand.provider("other"));
    assert_eq!(stand.served(&[]), "a", "it answered: the pool goes back up at once");

    let alone = Stand::new(json!([on_account("a", "key", "m")]));
    alone.steps.unreached.note(&alone.provider("key"));
    assert!(alone.can_go_on(false) && !alone.can_go_on(true), "a way on, but nothing a request leaves a model's queue for");
}

#[test]
fn a_busy_model_goes_before_a_provider_nobody_could_connect_to_and_one_that_failed() {
    for (patience, failed) in [(0, false), (60, false), (0, true), (60, true)] {
        let rows = json!([on_account("a", "key", "m"), on_machine("b", "full")]);
        let mut stand = Stand::with_policy(rows, json!({"queueYieldSec": patience}));
        stand.busy = vec!["full"];
        if failed {
            stand.fails("key", "m")
        } else {
            stand.steps.unreached.note(&stand.provider("key"))
        }
        assert_eq!(stand.served(&[]), "b", "patience {patience}, it failed: {failed}");
    }
}

/// Issue #787: a provider that failed was the first to be asked by the next request too, and by every one after it.
#[test]
fn a_provider_that_failed_is_asked_last_for_half_a_minute() {
    let stand =
        Stand::new(json!([on_account("a", "key", "m"), on_account("b", "other", "m"), on_account("c", "key", "another")]));
    assert_eq!((stand.served(&[]).as_str(), stand.first_reason(&[]).as_str()), ("a", "ready"), "nothing is known of it");
    stand.fails("key", "m");
    for after in [0.0, 15.0, 29.9] {
        stand.clock.set(NOW + after);
        assert_eq!(stand.served(&[]), "b", "+{after}");
        let said = stand.rows_said();
        assert_eq!((&said[0]["reason"], &said[0]["eligible"]), (&json!("failing"), &json!(true)), "+{after}");
        assert_eq!(said[2]["reason"], "ready", "+{after}: another model of the account is a row of its own");
        assert_eq!(stand.served(&["row:b", "row:c"]), "a", "+{after}: with nothing else fit it is asked, as ever");
    }
    stand.clock.set(NOW + 30.0);
    assert_eq!((stand.served(&[]).as_str(), stand.first_reason(&[]).as_str()), ("a", "ready"), "its rest is over");
    // The request that goes there takes the turn, and answers for the row: whoever comes meanwhile goes past it.
    assert!(stand.steps.health.claim_probe("acc:key/m", NOW + 30.0));
    assert_eq!((stand.served(&[]).as_str(), stand.first_reason(&[]).as_str()), ("b", "failing"));
    stand.steps.health.note_ok("acc:key/m", NOW + 31.0);
    assert_eq!((stand.served(&[]).as_str(), stand.first_reason(&[]).as_str()), ("a", "ready"), "it answered");
}

#[test]
fn providers_that_failed_are_asked_in_their_order_and_nobody_is_refused() {
    let stand = Stand::new(json!([on_account("a", "key", "m"), on_account("b", "other", "m")]));
    stand.fails("other", "m");
    stand.clock.set(NOW + 1.0);
    stand.fails("key", "m");
    assert_eq!([stand.served(&[]), stand.served(&["row:a"])], ["a", "b"]);
    assert!(stand.can_go_on(false) && !stand.can_go_on(true), "a way on, but nothing a request leaves a model's queue for");
}

/// A subscription is judged by its windows first: a row that gives way, or does not serve at all, is not made fit by a failure.
#[test]
fn a_subscription_whose_provider_failed_is_judged_by_its_windows_first() {
    let ahead = Some(NOW as i64 + 9000);
    for (used, reason, serves) in [(50, "failing", "b"), (80, "failing", "b"), (96, "reserve", "b")] {
        let stand = Stand::new(json!([on_account("a", "sub", "levelled"), on_machine("b", "free")]));
        stand.reads(used, ahead);
        stand.fails("sub", "levelled");
        assert_eq!((stand.first_reason(&[]).as_str(), stand.served(&[]).as_str()), (reason, serves), "{used}");
    }
}

#[test]
fn a_subscription_nobody_could_connect_to_is_judged_by_what_was_read() {
    let ahead = Some(NOW as i64 + 9000);
    // (used, read how long ago) -> the reason of its row, and who serves.
    for (used, age, reason, serves) in [
        (50, 10.0, "unreached", "b"),
        (80, 10.0, "unreached", "b"),
        (96, 10.0, "reserve", "b"),
        (50, 300.0, "usage_unknown", "b"),
    ] {
        let stand = Stand::new(json!([on_account("a", "sub", "levelled"), on_machine("b", "free")]));
        stand.clock.set(NOW - age);
        stand.reads(used, ahead);
        stand.clock.set(NOW);
        stand.steps.unreached.note(&stand.provider("sub"));
        assert_eq!((stand.first_reason(&[]).as_str(), stand.served(&[]).as_str()), (reason, serves), "{used} read {age} s ago");
        assert_eq!(stand.page.asked.load(Ordering::SeqCst), 0, "its page stands at the same address: no request waits for it");
    }
}

#[test]
fn a_page_nobody_could_connect_to_holds_one_request_and_not_the_next() {
    let stand = Stand::new(json!([on_account("a", "sub", "plain"), on_machine("b", "free")]));
    stand.page.unreached.store(true, Ordering::SeqCst);
    let asked = |at: f64| {
        stand.clock.set(NOW + at);
        assert_eq!((stand.served(&[]).as_str(), stand.first_reason(&[]).as_str()), ("b", "usage_unknown"), "at +{at}");
        stand.page.asked.load(Ordering::SeqCst)
    };
    assert_eq!([0.0, 31.0, 62.0, 400.0].map(asked), [1, 1, 1, 1], "the first request waited for it, and nobody after it");
    stand.steps.unreached.clear(&stand.provider("sub"));
    stand.page.unreached.store(false, Ordering::SeqCst);
    assert_eq!(asked(500.0), 2, "it is back, and is asked again");
}
