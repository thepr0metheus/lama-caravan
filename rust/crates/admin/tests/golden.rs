//! The launch line of every real cell, unchanged. Each config of `tests/golden/cells` rendered and compared with `commands/<name>.sh` and, for a command cell, with
//! the one line a scout runs, `shell-lines/<name>.txt`.
//!
//! It is deliberately the dumbest possible test: the same input, the same bytes out. When it goes red, either something was lost, or a change was intended, and the
//! files are written again (`CARAVAN_GOLDEN_WRITE=1 cargo test -p admin --test golden`) in a commit of its own that says which cells changed and why. `tests/golden`
//! is a photograph of one operator's fleet and stays out of the public tree: without it there is nothing to compare, and this says so.
//!
//! Most builds write their line from their config alone. A few read something of a model — the header of its file, or the list of places its files lie — and for
//! those the test stands in for the machine that has them, `reads_something` naming each one and what it needs. A line of that machine is kept under `HOME`, so the
//! files say the same thing here, in CI, and on the controller.
//!
//! And a secret under a password, locked by another program: a settings file of yesterday opens tomorrow.
// A test may stop where it found something wrong; clippy sees only `#[test]` bodies as tests, not their helpers.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
#![allow(clippy::print_stdout, reason = "nothing compared is said out loud")]

use admin::app::{App, Outside};
use admin::common::under_password::UnderPassword;
use admin::config::text::ConfigText;
use admin::domain::aliases::{
    AliasIdMint, AliasIdsMove, AliasRecord, Aliases, AliasesLang, AliasesMove, BuildLines, BuildRoles, CaravanValues,
    FieldsToValues, OldLaunch,
};
use admin::domain::build_fields::BuildFields;
use admin::domain::engine_ids::EngineIds;
use admin::domain::launch_sets::MakerSets;
use admin::domain::param_groups::ParamGroups;
use admin::domain::runner::RunnerRow;
use admin::fleet::build_line::{BuildLine, LineAliases};
use admin::fleet::launch::LaunchScript;
use admin::fleet::launch_lines::LaunchLines;
use admin::hand_over::HandOver;
use admin::models::headers::ModelHeader;
use admin::models::locator::Locations;
use admin::paths::{AdminPaths, Environment};
use os::clock::SystemClock;
use plumbing::SystemCommands;
use rules::AliasRole;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

/// The same home the files were written under: without it every path differs and the test says everything changed, which is the same as saying nothing.
const HOME: &str = "/home/caravan";
/// The architecture a stand-in model's header names: the window it says is counted under it, and `auto_yarn_args` says it back in the same words.
const ARCHITECTURE: &str = "qwen3";
/// The window the stand-in headers say: what the trained window of a case is, and what its line must read out of the file.
const TRAINED_WINDOW: i64 = 32_768;

fn golden() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/golden")
}

fn app() -> Arc<App> {
    let data = std::env::temp_dir().join(format!("caravan-golden-{}", std::process::id()));
    let pairs = [
        ("LLAMA_HOME", format!("{HOME}/llama.cpp")),
        ("LLAMA_MODELS_DIR", format!("{HOME}/llama.cpp/models")),
        ("HOME", HOME.to_string()),
        ("CARAVAN_DATA_DIR", data.to_string_lossy().to_string()),
    ];
    let vars: BTreeMap<String, String> = pairs.into_iter().map(|(name, value)| (name.to_string(), value)).collect();
    let env = Environment::of(vars, PathBuf::from(HOME));
    let paths = AdminPaths::from_env(&env, PathBuf::from(env!("CARGO_MANIFEST_DIR")), false).unwrap();
    App::new(
        paths,
        Outside {
            clock: Arc::new(SystemClock::new()),
            commands: Arc::new(SystemCommands::default()),
            env,
            handed: HandOver::default(),
        },
    )
    .unwrap()
}

/// What a build asks of the machine it is rendered on. A build `reads_something` does not name asks nothing: its line comes from its
/// config alone, with no model file to read and no library to look in, as it always did.
enum Asks {
    /// The model lies in a library under `HOME/<name>`, so its line is written for a model read over the network. No file is laid
    /// down: the line asks nothing of its bytes, only of the library it lies in.
    Library(&'static str),
    /// The model lies under its cell's own models folder, and the header of its file says the window the line reads there.
    Header(i64),
}

/// The builds whose line reads more of a model than its config says, by the stem of their file. Each pins a case the plain
/// `render(&config, None)` could never reach: that call has no file to read a window out of, and no library to tell a network from a disk.
fn reads_something() -> BTreeMap<&'static str, Asks> {
    BTreeMap::from([
        ("synthetic-llama-network-load-mode", Asks::Library("hotel-vault")),
        ("synthetic-llama-network-mmap-off", Asks::Library("hotel-vault")),
        ("synthetic-llama-trained-window", Asks::Header(TRAINED_WINDOW)),
        ("synthetic-llama-yarn-auto", Asks::Header(TRAINED_WINDOW)),
    ])
}

/// The folder of the test's own that stands in for what a build names under `HOME`: the controller reads a model's header where the
/// line points it, and that is somewhere on this machine. Every path of a line is said back under `HOME`, which is what keeps the
/// snapshot the same here, in CI, and on a controller. The folder is gone when the test ends, whichever way it ends.
struct StandIn {
    path: PathBuf,
    /// The same folder as a line names it.
    word: String,
}

impl StandIn {
    /// The folder of test `test`, whose own name `test` must be: two tests of one run stand in for their machines side by side, and in
    /// one folder the test that ends first erases the model file the other is still reading (#685).
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("caravan-golden-machine-{test}-{}", std::process::id()));
        drop(fs::remove_dir_all(&path));
        fs::create_dir_all(&path).unwrap();
        let word = path.to_string_lossy().into_owned();
        Self { path, word }
    }

    /// A path the snapshot keeps under `HOME`, as it lies here.
    fn held(&self, path: &str) -> String {
        path.replace(HOME, &self.word)
    }

    /// A line of this machine back as the snapshot keeps it.
    fn kept(&self, line: &str) -> String {
        line.replace(&self.word, HOME)
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.path));
    }
}

/// The bytes of a GGUF of no weights whose header says this window: the mark `models/gguf_header.rs` reads a file by, the architecture
/// the window is counted under, and nothing else. The tensors of a model are no part of these cases; its header is.
fn gguf_saying(window: i64) -> Vec<u8> {
    let word = |text: &str| [(text.len() as u64).to_le_bytes().to_vec(), text.as_bytes().to_vec()].concat();
    let mut out = b"GGUF".to_vec();
    out.extend(3_u32.to_le_bytes());
    out.extend(0_u64.to_le_bytes());
    out.extend(2_u64.to_le_bytes());
    out.extend(word("general.architecture"));
    out.extend(8_u32.to_le_bytes());
    out.extend(word(ARCHITECTURE));
    out.extend(word(&format!("{ARCHITECTURE}.context_length")));
    out.extend(10_u32.to_le_bytes());
    out.extend(window.to_le_bytes());
    out
}

/// What the machine gives a build that asks something: its config as it lies here, and the libraries the controller may look in.
fn machine(asks: &Asks, app: &App, here: &StandIn, raw: &str) -> (String, Option<Locations>) {
    let config: BuildFields = serde_json::from_str(raw).unwrap();
    let model = &config.as_map()["MODEL_FILE"];
    match asks {
        Asks::Library(store) => {
            let library = json!({
                "id": store,
                "name": store,
                "path": here.held(&format!("{HOME}/{store}")),
                "state": "ok",
                // absent-ok: the size of a file no line weighs stays unsaid, as a library that looked without asking it says it.
                "files": [{"path": model, "size": 0}],
            });
            (raw.to_string(), Some(Locations::new(&[library], HOME)))
        }
        Asks::Header(window) => {
            let models = here.held(config.as_map()["LLAMA_MODELS_DIR"].as_str().unwrap());
            let at = PathBuf::from(format!("{}/{}", models.trim_end_matches('/'), model.as_str().unwrap()));
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(&at, gguf_saying(*window)).unwrap();
            assert_eq!(
                ModelHeader::of_path(app, &at).get("contextLength"),
                Some(&json!(*window)),
                "{at:?}: the case is a header the controller reads, and it says no window"
            );
            (here.held(raw), None)
        }
    }
}

/// `want` against `got`, by the line where they part; `CARAVAN_GOLDEN_WRITE` writes `got` over the file instead.
fn same(path: &PathBuf, got: &str, problems: &mut Vec<String>) {
    if std::env::var_os("CARAVAN_GOLDEN_WRITE").is_some() {
        fs::write(path, got).unwrap();
        return;
    }
    let want = fs::read_to_string(path).unwrap_or_else(|error| panic!("{path:?}: {error}"));
    if want == got {
        return;
    }
    let (kept, said): (Vec<&str>, Vec<&str>) = (want.lines().collect(), got.lines().collect());
    let at = (0..kept.len().max(said.len())).find(|at| kept.get(*at) != said.get(*at)).unwrap_or(0);
    problems.push(format!("{path:?}, line {}:\n  was {:?}\n  now {:?}", at + 1, kept.get(at), said.get(at)));
}

#[test]
fn every_real_cell_starts_with_the_line_it_had() {
    let root = golden();
    let Ok(cells) = fs::read_dir(root.join("cells")) else {
        println!("tests/golden is not here: nothing compared");
        return;
    };
    let app = app();
    let script = LaunchScript::of(&app);
    let here = StandIn::new("bytes");
    let asks = reads_something();
    let mut problems = Vec::new();
    let mut compared = 0;
    for entry in cells {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let raw = fs::read_to_string(&path).unwrap();
        let (text, places) = match asks.get(name.as_str()) {
            Some(asks) => machine(asks, &app, &here, &raw),
            None => (raw, None),
        };
        let config: BuildFields = serde_json::from_str(&text).unwrap();
        let refused = |words: String| format!("__REFUSED__ {words}");
        let rendered = script.before_script(&config, places.as_ref()).unwrap_or_else(|error| refused(error.message));
        same(&root.join("commands").join(format!("{name}.sh")), &here.kept(&rendered), &mut problems);
        compared += 1;
        if app.runners.for_config(&config).row().command_path {
            let line = script.before_shell_line(&config).unwrap_or_else(|error| refused(error.message));
            same(&root.join("shell-lines").join(format!("{name}.txt")), &format!("{}\n", here.kept(&line)), &mut problems);
            compared += 1;
        }
    }
    assert!(compared > 0, "tests/golden/cells holds no cell");
    assert!(problems.is_empty(), "{} of {compared} differ:\n{}", problems.len(), problems.join("\n"));
}

/// Every build the table names is a build of the snapshot, and asks something of it: a name that stops matching is the case
/// quietly leaving the snapshot, which is what this test exists to catch.
#[test]
fn every_build_that_asks_something_is_a_build_of_the_snapshot() {
    let root = golden();
    for name in reads_something().keys() {
        assert!(root.join("cells").join(format!("{name}.json")).is_file(), "{name}: the table names no build of the snapshot");
    }
}

/// The owner's caravan as #648 left it: every meaning of the dictionary moved to an alias under its own key, with its role, and the
/// alias «Все эксперты в RAM» minted — the aliases and the engine IDs the comparison of lines reads.
fn owner_aliases(app: &App) -> Map<String, Value> {
    let mut entries = Map::new();
    for ready in admin::domain::aliases::ready::ReadyAliasesTable::get().unwrap().aliases() {
        if ready.key == "all-experts-in-ram" {
            continue;
        }
        entries.insert(
            ready.key.clone(),
            json!({"id":ready.key,"group":ready.group,"kind":ready.template.agent_kind(),"memory":true,"carriers":{}}),
        );
    }
    let groups: Map<String, Value> =
        ParamGroups::seed_rows().into_iter().map(|row| (row["id"].as_str().unwrap().to_string(), row)).collect();
    let raw = json!({"paramGroups": {"groups": groups, "order": ParamGroups::SEED}, "paramEntries": entries});
    let mut doc = raw.as_object().unwrap().clone();
    assert!(AliasesMove::migrate(&mut doc, &app.runners, AliasesLang::Ru, &AliasIdMint::sequential()).unwrap());
    doc
}

/// The maker's sets of before #651, as the controller of `c250e2a11` answered them (`makerNow` of `GET /api/launch-sets`,
/// `tests/frozen/admin.jsonl`): the fields of the maker's table read through llama.cpp's carriers.
const MAKERS_BEFORE: &str = r#"{"DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF":{"temperature":1.0,"top-p":1.0},"Hermes-4-70B-GGUF":{"temperature":0.6,"top-p":0.95,"top-k":20},"Hermes-4-70B-heretic-i1-GGUF":{"temperature":0.6,"top-p":0.95,"top-k":20},"North-Mini-Code-1.0-GGUF":{"temperature":1.0,"top-p":0.95},"PhoneLLM-alpha-1-Q4_K_M":{"temperature":0},"Muse-Glimmer-30B-GGUF":{"temperature":1.0,"top-p":0.95,"top-k":64},"Qwen3-Coder-Next-GGUF":{"temperature":1.0,"top-p":0.95,"top-k":40,"min-p":0.01},"Swift-1.5-Qwen3.8-Flash-Next-GSQ-RCO-GGUF":{"temperature":1.0,"top-p":0.95,"top-k":20,"min-p":0.0},"gemma-4-12B-it-GGUF":{"temperature":1.0,"top-p":0.95,"top-k":64},"gemma-4-31B-it-GGUF":{"temperature":1.0,"top-p":0.95,"top-k":64},"gemma-4-E4B-it-GGUF":{"temperature":1.0,"top-p":0.95,"top-k":64},"google_gemma-4-31B-it-GGUF":{"temperature":1.0,"top-p":0.95,"top-k":64},"Qwen3-Next-80B-A3B-Instruct-GGUF":{"temperature":0.7,"top-p":0.8,"top-k":20,"min-p":0},"Qwen3-Next-80B-A3B-Thinking-GGUF":{"temperature":0.6,"top-p":0.95,"top-k":20,"min-p":0},"Qwen3-Coder-30B-A3B-Instruct-GGUF":{"temperature":0.7,"top-p":0.8,"top-k":20},"Qwen3-Coder-30B-A3B-Instruct-1M-GGUF":{"temperature":0.7,"top-p":0.8,"top-k":20},"flint-GGUF":{"temperature":1.0,"top-p":0.95,"top-k":20}}"#;

/// The maker's table says llama.cpp's flags since #651 (plan B7), and its sets are its flags placed on an engine ID by the one rule of
/// advice (`MakerSets`, `AdvicePlaces`). On the engine IDs of llama.cpp and PrismML of the owner's caravan as #648 left it, the 17
/// folders give the sets they gave before, number for number, and no flag is skipped.
#[test]
fn the_maker_s_sets_are_the_same_on_the_snapshot_s_engine_ids() {
    let app = app();
    let doc = owner_aliases(&app);
    let before: Value = serde_json::from_str(MAKERS_BEFORE).unwrap();
    assert_eq!(before.as_object().unwrap().len(), 17);
    for engine in ["llama-server", "prism"] {
        let id = EngineIds::first_of_engine(&doc, &app.runners, engine).unwrap().unwrap().number;
        let sets = MakerSets::on(&doc, &app.runners, &id).unwrap();
        let (now, said_id, skipped) = sets.answer();
        assert_eq!(now, before, "{engine} ({id}): other sets than before");
        assert_eq!((said_id, skipped), (json!(id), json!({})), "{engine}: every flag placed, on its ID");
    }
}

/// The builds of the snapshot the move of a moved engine leaves on their fields (#651 steps 1 and 2, the coordinator's answer of
/// 13.12.2026: they stay on their fields, and the transitional line of fields starts them), each with the refusal it must name, whole
/// but for the wrapper of an alias (`unwrapped`): made-up words their aliases do not take, or a word the line of before leaves out, which
/// the move keeps as written (the coordinator's letter of 13.12.2026 on the live caravan's check of lines: only the owner deletes a
/// build's word). A build that stays for another reason, or one its fields say, is wrong (the review of step 1, point 3).
const STAY_ON_FIELDS: [(&str, &str); 5] = [
    // Jinja said on beside embeddings, which the line of before turns off.
    (
        "synthetic-llama-embeddings",
        r#"ENABLE_JINJA = "1": the line of before leaves it out (beside embeddings it says --no-jinja) and a value would say it; kept as written, the owner says whether it goes"#,
    ),
    // The keys of the KV cache in `q8_0`, its values in `q4_0`: one alias says one type for both.
    ("synthetic-llama-cache-types", r#"CACHE_TYPE_K = "q8_0", CACHE_TYPE_V = "q4_0" differ, and one value cannot say them all"#),
    // `YARN_EXT_FACTOR` 4.0: the alias takes 0 to 1.
    ("synthetic-llama-yarn", r#"YARN_EXT_FACTOR = "4.0": value 4 exceeds max 1"#),
    // Every field of the form with a made-up word: `SPEC_DRAFT_P_MIN` 7, the KV cache's two types, and more.
    ("synthetic-llama-server", r#"SPEC_DRAFT_P_MIN = "7": value 7 exceeds max 1"#),
    // Every field of the form with a made-up word on vLLM: a share of the card of 7, a type of weights vLLM has not, and more.
    ("synthetic-vllm", r#"GPU_MEMORY_UTILIZATION = "7": value 7 exceeds max 1"#),
];

/// The doc of the parameters names each build of the snapshot that stays on its fields by its ID, as this list does: a reader of the
/// doc meets the same builds as the test (the reader's finding on !1149: the doc said three made-up ones of llama.cpp, and the list
/// holds four).
#[test]
fn the_doc_of_the_parameters_names_every_build_that_stays_on_its_fields() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../docs/params.md");
    let doc = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"));
    let unnamed: Vec<&str> =
        STAY_ON_FIELDS.iter().map(|(name, _)| *name).filter(|name| !doc.contains(&format!("`{name}`"))).collect();
    assert!(
        unnamed.is_empty(),
        "docs/params.md names not {unnamed:?}, builds of the snapshot that stay on their fields (STAY_ON_FIELDS)"
    );
}

/// The builds of the snapshot that keep a draft's words their line of before leaves out: the numbers of a build that drafts nothing,
/// beside embeddings or with no draft file, and the layers of a model's own head (group 3 of the live caravan's check of lines, the
/// owner's word of 13.12.2026: «Без них»). Their values say none of them, and their fields keep them as written (`MovedFields::unsaid`):
/// the owner's seven builds move with the same line, and `synthetic-llama-server`, beside embeddings with every draft's word made up,
/// stays on its fields by its other words (`STAY_ON_FIELDS`). Any other build of the snapshot keeps every field it says among what its
/// values say.
const DRAFT_LEFT_OUT: [&str; 8] = ["22001", "22006", "22011", "22012", "22013", "22021", "22030", "synthetic-llama-server"];

/// A reason of the move without the one wrapper the code puts around the refusal of an alias, `<name> (<ID>): ` (`FieldsToValues`), of
/// an alias of `aliases`: the rest is compared whole. The reader's finding 6 on !1149: a reason that merely held the one named let
/// another reason or other words around it pass.
fn unwrapped<'a>(reason: &'a str, aliases: &[AliasRecord]) -> &'a str {
    aliases.iter().find_map(|alias| reason.strip_prefix(&format!("{} ({}): ", alias.name, alias.id))).unwrap_or(reason)
}

/// A refusal of a line of before, `said`, as the line of values says it (#651 step 5, the coordinator's word of 13.12.2026): that line
/// weighs a build by its values, and names the role of an alias (`AliasRole::said`) where the line of fields named the field
/// the engine of `row` keeps the role in — by the one table both read (`BuildRoles::fields_by_role`). A field of no role keeps its name. A
/// field two roles share stops the test where the refusal names it: its words alone do not tell which of the two was refused.
fn said_on_values(said: &str, row: &RunnerRow) -> String {
    let by_role = BuildRoles::fields_by_role(row);
    let mut roles_of: BTreeMap<&str, Vec<AliasRole>> = BTreeMap::new();
    for role in AliasRole::ALL {
        for field in by_role.get(role.id()).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            roles_of.entry(field).or_default().push(role);
        }
    }
    roles_of.iter().fold(said.to_string(), |text, (field, roles)| match roles.as_slice() {
        [role] => whole_words(&text, field, &role.said()),
        _ if whole_words(&text, field, "") == text => text,
        _ => panic!("{field} keeps the roles {roles:?}: the refusal «{said}» does not tell which of them it refuses"),
    })
}

/// `text` with each whole word `word` in it — no letter, digit or `_` beside it — said as `by`.
fn whole_words(text: &str, word: &str, by: &str) -> String {
    let inside = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let (mut out, mut from) = (String::new(), 0);
    for (at, _) in text.match_indices(word) {
        let end = at + word.len();
        if text[..at].chars().next_back().is_some_and(inside) || text[end..].chars().next().is_some_and(inside) {
            continue;
        }
        out.push_str(&text[from..at]);
        out.push_str(by);
        from = end;
    }
    out.push_str(&text[from..]);
    out
}

/// A refusal on values (`said_on_values`) names the role of each field Strata keeps a role in, the field whole; a field of no role, and
/// a field's name inside a longer word, keep their words. Without the snapshot too: the rule of the check is its own.
#[test]
fn a_refusal_on_values_names_the_role_of_each_whole_field_of_a_role() {
    let app = app();
    let row = app.runners.get("strata").row();
    assert_eq!(said_on_values("… alone: clear STRATA_LOOP", row), "… alone: clear alias role loop");
    assert_eq!(
        said_on_values("STRATA_LOOP, STRATA_VRAM_RESERVE_MIB and MODEL_FILE", row),
        "alias role loop, alias role vram-reserve and MODEL_FILE",
        "every field of a role, and a field of none as written"
    );
    let inside = "clear STRATA_LOOP_OF, XSTRATA_LOOP or STRATA_LOOP2";
    assert_eq!(said_on_values(inside, row), inside, "negative: no whole field of a role");
}

/// Each build of the snapshot said from the commands of its aliases beside its line of before (#650 step 1, plan #627 section 7, point
/// 2). A build of an engine that moved to its commands (`Runner::starts_from_commands`, #651) is checked as its move checks it (`LaunchLines::move_of`,
/// on the machine `reads_something` stands in for): it must go onto its values with no difference, but for the builds `STAY_ON_FIELDS`
/// names, which must stay on their fields, refused by the reason each names. A build of any other engine is said by its fields translated, and the count of builds that
/// say the same line, that its fields cannot say, and of differences is said, for B8–B10 to bring to none. The differences are those of
/// the builds whose fields say their values: a build its fields cannot say stays on them and keeps its line, and it is counted as
/// refused, with no difference. `CARAVAN_LINES_SAY=1` says each build's reasons too.
#[test]
fn every_build_of_the_snapshot_says_its_line_from_alias_commands_or_its_differences() {
    says_every_line(false, "commands");
}

/// The same, after the move of the ready aliases onto `u-` IDs (#651 step 7): the lines of every build are the lines they were, the
/// counts the same, and each build still stays on its fields or moves by the reason it had.
#[test]
fn every_build_of_the_snapshot_says_the_same_line_after_its_aliases_got_new_ids() {
    says_every_line(true, "new-ids");
}

fn says_every_line(moved: bool, stand_in: &str) {
    let root = golden();
    let Ok(cells) = fs::read_dir(root.join("cells")) else {
        println!("tests/golden is not here: nothing compared");
        return;
    };
    let app = app();
    let mut doc = owner_aliases(&app);
    if moved {
        let given = AliasIdsMove::apply(&mut doc, &AliasIdMint::sequential(), &|_, _| {}).unwrap();
        assert!(given.len() >= 90 && doc["paramEntries"].as_object().unwrap().keys().all(|id| id.starts_with("u-")));
    }
    let (aliases, unread) = Aliases::rows(&doc, &app.runners).unwrap();
    assert_eq!(unread, 0, "every alias of the owner's caravan reads");
    let line_aliases = LineAliases::of(aliases.clone());
    let asks = reads_something();
    let (lines, here) = (LaunchLines::of(&app), StandIn::new(stand_in));
    let mut names: Vec<PathBuf> = cells.map(|entry| entry.unwrap().path()).collect();
    names.sort();
    // builds, the same line, refused, differing, no line of before, differences
    let mut counts: BTreeMap<String, [usize; 6]> = BTreeMap::new();
    let mut wrong = Vec::new();
    let mut refused_alike = 0;
    let mut refused_starts = 0;
    for path in names {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let raw = fs::read_to_string(&path).unwrap();
        let config: BuildFields = serde_json::from_str(&raw).unwrap();
        let runner = app.runners.for_config(&config);
        let engine = runner.row().id.to_string();
        let count = counts.entry(engine.clone()).or_default();
        count[0] += 1;
        let script = fs::read_to_string(root.join("commands").join(format!("{name}.sh"))).unwrap();
        let engine_id = || {
            let (_, _, row) = EngineIds::slot_target(&doc, &app.runners, &json!({"config": config})).unwrap();
            row.unwrap_or_else(|| panic!("{name}: {engine} has no engine ID")).number
        };
        // A moved engine's build is held as the machine that reads its files holds it.
        let held = || {
            let (text, places) = match asks.get(name.as_str()) {
                Some(asks) => machine(asks, &app, &here, &raw),
                None => (raw.clone(), None),
            };
            (serde_json::from_str::<BuildFields>(&text).unwrap(), places.unwrap_or_else(|| Locations::new(&[], HOME)))
        };
        let Ok(old) = OldLaunch::from_script(&script) else {
            count[4] += 1;
            // Its line of before refused it (`__REFUSED__`): on a moved engine the move keeps it on its fields by those words, and the
            // line of its values refuses it by them too (the review of #651 steps 2–4, point 4), a field of a role named by the role of
            // its alias, as that line weighs it by its values (#651 step 5, `said_on_values`).
            if let Some(said) =
                script.lines().next().and_then(|line| line.strip_prefix("__REFUSED__ ")).filter(|_| runner.starts_from_commands())
            {
                let (engine_id, (held, locations)) = (engine_id(), held());
                let kept = lines.move_of(&held, &engine_id, &line_aliases, &locations).err();
                let values = FieldsToValues::new(&aliases, &engine_id, runner.row()).translate(&held).values;
                let line = BuildLine::of(&app).command_line(&held, &values, &engine_id, &line_aliases);
                let on_values = said_on_values(said.trim(), runner.row());
                for (road, why, said) in [
                    ("the move", kept, said.trim()),
                    ("the line of its values", line.err().map(|error| error.message), on_values.as_str()),
                ] {
                    // Whole: the move and the line of values say the refusal of the runner with no wrapper.
                    if why.as_deref() != Some(said) {
                        wrong.push(format!("{name}: {road} must refuse it by «{said}», not {why:?}"));
                    }
                }
                refused_alike += 1;
            }
            continue;
        };
        let engine_id = engine_id();
        if runner.starts_from_commands() {
            let (held, locations) = held();
            let check = lines.move_of(&held, &engine_id, &line_aliases, &locations).unwrap_or_else(|why| panic!("{name}: {why}"));
            let at = if check.same() {
                1
            } else if check.translated() {
                3
            } else {
                2
            };
            count[at] += 1;
            if at != 2 {
                count[5] += check.differences();
            }
            let only: BuildFields =
                check.unsaid().iter().filter_map(|key| Some((key.clone(), check.fields().get_named(key)?.clone()))).collect();
            let unsaid = FieldsToValues::new(&aliases, &engine_id, runner.row()).translate(&only).values;
            if check.unsaid().is_empty() == DRAFT_LEFT_OUT.contains(&name.as_str())
                || only.len() != check.unsaid().len()
                || only.iter().any(|(key, word)| held.get_named(key) != Some(word))
                || unsaid.is_empty() != only.is_empty()
                || unsaid.aliases().any(|alias| check.values().get(alias).is_some())
            {
                wrong.push(format!(
                    "{name}: the values leave out {:?}, kept among its fields as written {only:?}",
                    check.unsaid()
                ));
            }
            match STAY_ON_FIELDS.iter().find(|(stay, _)| *stay == name) {
                // It must be refused — its fields cannot say its values — and by the reason named, whole, not merely differ.
                Some((_, why)) => {
                    let reasons = check.reasons();
                    let body = json!({"config": config, "valuesRefused": reasons});
                    let start = BuildLine::of(&app);
                    let error = if runner.row().llama_config {
                        start.scout_line(&body, &config, &Default::default(), false).unwrap_err()
                    } else {
                        start.command(&body, &config).unwrap_err()
                    };
                    assert_eq!(error.answer()["key"], "buildStartNeedsValues", "{name}");
                    let field = why.split_whitespace().next().unwrap();
                    assert!(error.message.contains(field) && !error.message.contains(why), "{name}: {error}");
                    refused_starts += 1;
                    if check.translated() || !reasons.iter().any(|reason| unwrapped(reason, &aliases) == *why) {
                        let translated = check.translated();
                        wrong.push(format!("{name}: must stay refused by «{why}»; translated {translated}, reasons {reasons:?}"));
                    }
                }
                None if !check.same() => wrong.push(format!("{name}: {}", check.reasons().join("; "))),
                None => {}
            }
            if std::env::var_os("CARAVAN_LINES_SAY").is_some() && !check.same() {
                println!("{name} ({engine}, stays on its fields): {}", check.reasons().join("; "));
            }
            continue;
        }
        let merged = ConfigText::merged(&config);
        let window = match asks.get(name.as_str()) {
            Some(Asks::Header(window)) => Some(*window),
            Some(Asks::Library(_)) | None => None,
        };
        let network = matches!(asks.get(name.as_str()), Some(Asks::Library(_)));
        let caravan = CaravanValues::of(&merged, runner.zero_window(&merged, window), network);
        // Where the line of before laid the build's own words: its builder's word, as the start script of the snapshot is rendered
        // (`every_real_cell_starts_with_the_line_it_had`) — never found by their text (the reader's A on !1149).
        let (text, places) = match asks.get(name.as_str()) {
            Some(asks) => machine(asks, &app, &here, &raw),
            None => (raw.clone(), None),
        };
        let rendered = LaunchScript::of(&app).render_laid(&serde_json::from_str(&text).unwrap(), places.as_ref());
        let old = old.with_own(rendered.unwrap_or_else(|error| panic!("{name}: {}", error.message)).1);
        let check = BuildLines::new(&aliases, &engine_id, runner).check(&merged, None, &old, &caravan);
        let at = if check.same() {
            1
        } else if check.translation.accepted() && check.now.is_ok() {
            3
        } else {
            2
        };
        count[at] += 1;
        if at != 2 {
            count[5] += check.discrepancies.len();
        }
        if std::env::var_os("CARAVAN_LINES_SAY").is_some() && !check.same() {
            println!("{name} ({engine}): {}", check.reasons().join("; "));
        }
    }
    println!("engine: builds, the same line, refused, differing, no line of before, differences");
    for (engine, [builds, same, refused, differing, none, differences]) in &counts {
        println!("{engine}: {builds}, {same}, {refused}, {differing}, {none}, {differences}");
    }
    assert!(!counts.is_empty(), "tests/golden/cells holds no cell");
    assert_eq!(refused_starts, STAY_ON_FIELDS.len());
    assert_eq!(refused_alike, 3, "the three Strata builds whose line of before refused them are held to the same reason");
    assert!(wrong.is_empty(), "a moved engine's build moves otherwise than the snapshot says:\n{}", wrong.join("\n"));
}

/// Node locked it: `scryptSync` with N = 2^15, r = 8, p = 1, then `aes-256-gcm` with the tag after the text. The controller's own tests count a password with less
/// (`UnderPassword::COST`), so the program's number is held here.
#[test]
fn a_secret_locked_by_another_program_opens() {
    let said = json!({
        "enc": "aes-256-gcm/scrypt",
        "salt": "ABEiM0RVZneImaq7zN3u/w==",
        "nonce": "AQIDBAUGBwgJCgsM",
        "data": "ftcy90ZHfDdcu6qGBxZcJ0PIu/6o3ANJSVTVNuZtQYWdKfcd/RoDAtg=",
    });
    assert_eq!(UnderPassword::open(&said, "a password of yesterday").unwrap(), b"what was locked yesterday");
}
