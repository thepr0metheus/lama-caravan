//! The cells: their slots, their launch config, the window that talks to them.

use super::asked::Asked;
use crate::app::App;
use crate::config::builder::CellCommand;
use crate::config::extra::ExtraFlags;
use crate::config::fields::ConfigFields;
use crate::config::shown::ShownLine;
use crate::domain::build_fields::BuildFields;
use crate::domain::param_favorites::ParamFavorites;
use crate::fleet::adapter_assets::{AdapterAssets, OwnLinePreview};
use crate::fleet::build_line::{BuildLine, LineAliases, ValuesPreview};
use crate::fleet::cell_assets::CellAssets;
use crate::fleet::cell_live::CellLive;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::cell_talk::CellTalk;
use crate::fleet::launch::LaunchScript;
use crate::fleet::launch_lines::LaunchLines;
use crate::fleet::on_demand::PageTalk;
use crate::fleet::ram_plan::train::places::BuildPlaces;
use crate::fleet::ram_plan::{CellRamPlan, PlannedCell, peak::PeakWarning};
use crate::fleet::server_cells::ServerCells;
use crate::fleet::start::ScoutStart;
use crate::models::locator::Locations;
use crate::models::model_list::ModelList;
use crate::web::access::RouteAccess;
use crate::web::{Exchange, Routes};
use rules::{AppError, Coerce};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The routes.
pub struct CellRoutes;

impl CellRoutes {
    /// The table.
    pub const ROUTES: Routes = Routes {
        get: &[
            ("/api/script-preview", Self::script_preview),
            ("/api/cell-talk/voices", Self::voices),
            ("/api/cell-talk/message", Self::message),
            ("/api/cell-live", Self::live),
            ("/api/cell-assets", Self::assets),
            ("/api/cell-assets/file", Self::asset_file),
            ("/api/cell-assets/engine-id", Self::engine_id_asset),
        ],
        post: &[
            ("/api/topology/server-slot/add", Self::slot_add),
            ("/api/topology/server-slot/delete", Self::slot_delete),
            ("/api/topology/server-slot/note", Self::slot_note),
            ("/api/topology/server-cell/action", Self::action),
            ("/api/topology/server-cell/save-config", Self::save_config),
            ("/api/topology/server-cell/same-assembly", Self::same_assembly),
            ("/api/topology/server-cell/forget-peak", Self::forget_peak),
            ("/api/cell-talk", Self::talk),
            ("/api/cell-talk/voice", Self::store_voice),
            ("/api/cell-talk/message", Self::send_message),
            ("/api/cell-talk/message/cancel", Self::cancel_message),
            ("/api/llama-command-preview", Self::command_preview),
            ("/api/cell-ram-plan", Self::ram_plan),
            ("/api/cell-places", Self::places),
            ("/api/parse-extra-args", Self::parse_extra_args),
            ("/api/config-favorites", Self::favorites),
        ],
        delete: &[],
    };

    fn script_preview(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&CellOps::of(app).script_preview(&h.parsed.param_or("path", ""))?);
        Ok(())
    }

    fn voices(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let cell = h.parsed.param_or("cell", "");
        h.ok(&Asked::ok_with(CellTalk::of(app).voices(&cell)?));
        Ok(())
    }

    fn live(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let cell = h.parsed.param_or("cell", "");
        CellLive::of(app).serve(h, &cell)
    }

    fn assets(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&CellAssets::of(app).manifest());
        Ok(())
    }

    fn asset_file(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let data = CellAssets::of(app).bytes(&Asked::word(h, "name"))?;
        h.start(200, &[("Content-Type", "application/octet-stream".to_string()), ("Content-Length", data.len().to_string())]);
        h.write(&data);
        Ok(())
    }

    fn engine_id_asset(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let id = Asked::word(h, "id");
        let name = Asked::word(h, "name");
        let rev = h
            .parsed
            .param("rev")
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|r| *r >= 1)
            .ok_or_else(|| AppError::new("rev must be a positive integer"))?;
        let (_, file, data) = AdapterAssets::of(app).bytes(&id, Some(rev), &name)?;
        h.start(
            200,
            &[
                ("Content-Type", "application/octet-stream".to_string()),
                ("Content-Length", data.len().to_string()),
                ("X-Asset-Sha256", file.sha256),
            ],
        );
        h.write(&data);
        Ok(())
    }

    fn slot_add(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&CellOps::of(app).slot_add(&body)?);
        Ok(())
    }

    fn slot_delete(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&CellOps::of(app).slot_delete(&body)?);
        Ok(())
    }

    fn slot_note(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let id = ServerCells::asked_id(&body)?;
        let done = ServerCells::of(app).set_note(&id, body.get("note"))?;
        h.ok(&Asked::ok_with(done));
        Ok(())
    }

    fn forget_peak(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let id = ServerCells::asked_id(&body)?;
        h.ok(&Asked::ok_with(ServerCells::of(app).forget_peak(&id)?));
        Ok(())
    }

    fn action(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&CellOps::of(app).action(&body)?);
        Ok(())
    }

    fn save_config(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let board = h.field_or_empty("Host");
        h.ok(&CellOps::of(app).save_config(&body, &board)?);
        Ok(())
    }

    /// Which kept cell of a machine a new save of this config would repeat, asked before the save (issue #110, #122).
    fn same_assembly(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let board = h.field_or_empty("Host");
        h.ok(&CellOps::of(app).same_assembly(&body, &board)?);
        Ok(())
    }

    fn talk(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&Asked::ok_with(PageTalk::of(app).at_once(body)?));
        Ok(())
    }

    /// A message of a page to an assembly of an on-demand group: it may wait for its card, so its page asks by its number what became of it
    /// (issue #746). No request waits here: the proxy of the NAS breaks off one that takes a minute.
    fn send_message(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&Asked::ok_with(PageTalk::of(app).ask(body)?));
        Ok(())
    }

    fn message(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let id = h.parsed.param("id").filter(|id| !id.is_empty()).ok_or_else(|| AppError::new("id is required"))?;
        h.ok(&Asked::ok_with(PageTalk::of(app).said(&id)));
        Ok(())
    }

    fn cancel_message(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&Asked::ok_with(PageTalk::of(app).cancel(&body)?));
        Ok(())
    }

    fn store_voice(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&Asked::ok_with(CellTalk::of(app).store_voice(&body)?));
        Ok(())
    }

    /// Preview the command and its exports, masking the API key with ShownLine. A runner on alias commands uses only
    /// the supplied values and reports a source for each token. Missing or rejected values return ok=false, error,
    /// key, params and empty tokens, with no command. A runner with its own line uses its fields.
    fn command_preview(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        // absent-ok: what is no object is an empty config, previewed as such.
        let fields = body.get("config").filter(|config| config.is_object()).map(Coerce::fields).unwrap_or_default();
        let config = BuildFields::of_map(fields);
        let preview =
            Preview { app, full: body.get("runnerCommand") == Some(&json!(true)), places: ModelList::locations(app, false) };
        h.ok(&Self::preview_answer(preview.shown(&body, &config), &preview));
        Ok(())
    }

    fn preview_answer(shown: Result<Shown, AppError>, preview: &Preview<'_>) -> Value {
        let (line, owners, extra) = match shown {
            // An engine ID's own line names no field as the owner of a word. Whose each word is it says: the page's settings show the words each
            // of them says in the command (#772).
            Ok(Shown::Line(shown)) => (shown.line, Vec::new(), json!({"sources": shown.sources, "aliases": shown.aliases})),
            Ok(Shown::Values(shown)) => {
                (shown.line, shown.owners, json!({"basis": "values", "sources": shown.sources, "aliases": shown.aliases}))
            }
            Ok(Shown::Fields { built: line, config }) => {
                let owners = if line.tokens.is_empty() {
                    Vec::new()
                } else {
                    let runner = preview.app.runners.for_config(&config).row().id;
                    CellCommand::of(preview.app).fields_owners(&config, &line.tokens, |probe| {
                        // Clearing RUNNER removes its own command. Never probe another engine as a substitute.
                        if preview.app.runners.for_config(probe).row().id != runner {
                            return Ok(Vec::new());
                        }
                        preview.fields_line(probe).map(|line| line.tokens)
                    })
                };
                (line, owners, json!({}))
            }
            Err(error) => return PreviewRefusal::answer(&error),
        };
        let (tokens, command) = match line.masked() {
            Ok(masked) => masked,
            Err(error) => return PreviewRefusal::answer(&error),
        };
        let mut answer = json!({"ok": true, "tokens": tokens, "command": command, "owners": owners});
        if let (Some(answer), Value::Object(extra)) = (answer.as_object_mut(), extra) {
            answer.extend(extra);
        }
        answer
    }

    fn ram_plan(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        // The machine the form plans on, "" where it names none: its cards say what cannot lie on them, its memory says what the
        // assembly will be allowed to hold. The cell it plans (`cellId`), none for a cell not made yet: the running copy of that
        // cell is no neighbour of it, whatever setting the form has edited (issue #376).
        let (host_id, cell) = (Coerce::text(body.get("hostId")), PlannedCell::asked(&body));
        let plan = CellRamPlan::asked(app, &body, &host_id, &cell)?;
        // What the assembly's runs held at most, against what the machine has free: a warning for the form to word, where one stands
        // (#712) — beside the plan, never inside it, so a page cannot take it for the rule's «does not fit».
        let peak = if host_id.is_empty() { None } else { PeakWarning::of_form(app, &body, &host_id, &cell) };
        let plan = PeakWarning::beside(plan, peak);
        h.ok(&Asked::ok_with(plan));
        Ok(())
    }

    /// Where a build can stand (#753). An account that may not ask the plan (`/api/cell-ram-plan`) asks of kept builds alone.
    fn places(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let role = app.session_of(h)?.map(|session| session.role);
        let may_plan = role.is_some_and(|role| RouteAccess::role_may(&role, "POST", "/api/cell-ram-plan"));
        h.ok(&Asked::ok_with(BuildPlaces::asked(app, &body, may_plan)?));
        Ok(())
    }

    fn parse_extra_args(_app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let said = body.get("extraArgs").filter(|said| Coerce::truthy(Some(*said))).or_else(|| body.get("text"));
        h.ok(&Asked::ok_with(ExtraFlags::parse(&Coerce::text(said))));
        Ok(())
    }

    fn favorites(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let Some(favorites) = body.get("favorites").and_then(Value::as_array) else {
            h.ok(&json!({"ok": false, "error": "favorites must be a list"}));
            return Ok(());
        };
        let mut seen = BTreeSet::new();
        let mut clean = Vec::new();
        for said in favorites {
            let field = Coerce::str_of(Some(said));
            if ConfigFields::holds(&field) && seen.insert(field.clone()) {
                clean.push(field);
            }
        }
        app.admin.saving(|doc| ParamFavorites::replace_fields(doc, &app.runners, &clean));
        h.ok(&json!({"ok": true, "favFields": clean}));
        Ok(())
    }
}

/// What the line block is shown of a build: the line of its values, or the line of its fields — with why, for a build of a moved engine
/// its save would keep on them —, or the own line of its engine ID, which its start runs (#719, #721).
enum Shown {
    Line(OwnLinePreview),
    Values(ValuesPreview),
    Fields { built: ShownLine, config: BuildFields },
}

/// The answer of a preview its build refuses: no line, and the refusal as `AppError::answer` says it — its words, and the key and the
/// parameters a page says them by in the reader's language where the refusal has them (the reader's finding on !1149: a refusal of the
/// preview reached the page as its English words alone).
struct PreviewRefusal;

impl PreviewRefusal {
    fn answer(error: &AppError) -> Value {
        // `ok` first, then the words, then the empty line: the order the refusal of before said its keys in (a refusal of 0bc5ae062).
        let mut answer = json!({"ok": false});
        if let (Some(answer), Value::Object(said)) = (answer.as_object_mut(), error.answer()) {
            answer.extend(said);
        }
        Coerce::put(&mut answer, "tokens", json!([]));
        answer
    }
}

/// The line block's answer (`/api/llama-command-preview`): with the start's every export where `full`, with its runner's own otherwise,
/// its files where `places` find them.
struct Preview<'app> {
    app: &'app App,
    full: bool,
    places: Locations,
}

impl Preview<'_> {
    /// What the block is shown of build `config` asked by `body`: a build of a moved engine as its save would keep it (`LaunchLines::tried`),
    /// any other by its fields as asked.
    fn shown(&self, body: &Value, config: &BuildFields) -> Result<Shown, AppError> {
        let app = self.app;
        if crate::fleet::ram_plan::train::Train::checked(app, body)
            && let Some(host) = body.get("hostId").and_then(Value::as_str)
        {
            crate::fleet::ram_plan::train::Train::prepare(app, body, host)?;
        } else {
            crate::fleet::ram_plan::train::Train::check_pack_words(app, body)?;
        }
        let engine_id = Coerce::text(body.get("engineId"));
        let tried = LaunchLines::of(app).tried(config, &engine_id, body.get("values")).map_err(|error| {
            if error.said.as_ref().is_some_and(|said| said.key == "buildValuesRequired") { error } else { Self::refused() }
        })?;
        // A build on an engine ID with its own line starts by the line, its engine's runner or not (#719): the block shows that line.
        if let Some(row) = AdapterAssets::of(app).launch_row(body)? {
            return Ok(Shown::Line(AdapterAssets::of(app).preview(&row, body, &tried.config)?));
        }
        let original = config;
        let config = &tried.config;
        let runner = app.runners.for_config(config);
        if self.full && body.get("hostId").is_some() {
            if runner.row().model_field.is_some() && !runner.row().id.is_empty() && runner.model_ref(config).is_empty() {
                return Ok(Shown::Fields { built: ShownLine::joined(Vec::new()), config: config.clone() });
            }
            ScoutStart::of(app).preview_version(body, runner)?;
        }
        if let Some(values) = tried.values {
            let aliases = LineAliases::of(tried.aliases);
            let line = BuildLine::of(app);
            let shown = line
                .preview(config, &values, &tried.engine_id, &aliases, self.full, &self.places)
                .map_err(|_| Self::refused())?;
            if shown.line.tokens.len() != shown.sources.len()
                || shown.line.tokens.len() != shown.owners.len()
                || shown.line.tokens.len() != shown.aliases.len()
            {
                return Err(Self::refused());
            }
            return Ok(Shown::Values(shown));
        }
        let fields = if engine_id.is_empty() { original.clone() } else { tried.config };
        Ok(Shown::Fields { built: self.fields_line(&fields)?, config: fields })
    }

    fn refused() -> AppError {
        AppError::new("Cannot preview this command. Check the engine and alias values in Settings.")
            .said("buildPreviewRefused", [] as [(&str, &str); 0])
    }

    /// The line of fields of `config`. Only a runner with its own command reaches this branch.
    fn fields_line(&self, config: &BuildFields) -> Result<ShownLine, AppError> {
        LaunchScript::of(self.app).preview(config, &self.places)
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]
    use crate::domain::build_fields::BuildFields;

    use super::PreviewRefusal;
    use crate::domain::engine_adds::EngineAdds;
    use crate::fleet::launch::LaunchScript;
    use crate::routes::AllRoutes;
    use crate::tests::{HandClock, TestApp, TestFolder};
    use crate::web::server::ServedOnce;
    use rules::{AppError, Coerce};
    use serde_json::{Value, json};

    fn preview_request(app: &super::App) -> impl Fn(Value) -> Value + '_ {
        app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
        let cookie = format!("caravan_session={}", app.auth.create_session(1, "local", "test", 1_000).unwrap());
        let routes = AllRoutes::table().unwrap();
        move |body: Value| {
            let body = body.to_string();
            let request = format!(
                "POST /api/llama-command-preview HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
                 Cookie: {cookie}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let response = ServedOnce::answer(app, &routes, &request).unwrap();
            let answer = response.split_once("\r\n\r\n").unwrap().1.to_string();
            serde_json::from_str::<Value>(&answer).unwrap()
        }
    }

    #[test]
    fn a_preview_mismatch_returns_only_the_safe_refusal() {
        let folder = TestFolder::new("preview-mismatch");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let preview = super::Preview { app: &app, full: true, places: super::ModelList::locations(&app, false) };
        let shown = super::Shown::Values(super::ValuesPreview {
            line: super::ShownLine::shell(vec!["--api-key=fake".into()], 0, "--api-key=other".into(), false),
            owners: vec![json!("EXTRA_ARGS")],
            sources: vec!["own"],
            aliases: vec![None],
        });
        let answer = super::CellRoutes::preview_answer(Ok(shown), &preview);
        assert_eq!(
            answer,
            json!({"ok": false, "tokens": [], "error": "Cannot safely show the launch command: its text and arguments disagree"})
        );
    }

    fn start_line(app: &super::App, config: &Value) -> String {
        let fields = Coerce::fields(config);
        let command =
            super::BuildLine::of(app).command(&json!({"config": config}), &BuildFields::of_map(fields.clone())).unwrap();
        LaunchScript::of(app).command_cell_shell_line_on(&BuildFields::of_map(fields.clone()), None, &command).unwrap()
    }

    // A moved engine uses its fields when values are absent, and its alias commands even for an explicit empty object.
    fn on_basis(config: Value, id: &str, basis: &str) -> Value {
        let mut body = json!({"config": config, "runnerCommand": true, "engineId": id});
        if basis == "values" {
            body["values"] = json!({});
        }
        body
    }

    fn add_package(app: &super::App, package: &str) {
        app.admin.change(|doc| {
            let link = json!({"url": "https://example.org/sierra-serve.git", "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
            let entry = json!({"from": "link", "by": "admin", "at": 900, "agreed": [], "link": link, "package": package});
            doc.insert("addedEngines".to_string(), json!({"sierra-serve": entry}));
        });
        let linked = app.admin.read(|doc| EngineAdds::linked(doc, &app.runners)).unwrap();
        linked.get("sierra-serve").unwrap().reading.as_ref().unwrap();
    }

    /// A package whose builds start from the commands of their aliases (#651 step 3): its head takes `{commands}`, its line of values says the
    /// operator's words at `{extra}`. It has no field of its own to start from, so a build of it on its fields is refused (5.5).
    fn package_with_commands() -> String {
        crate::domain::runner::LINKED_SERVE
            .replace("fields = [\"CTX_SIZE\"]\n", "")
            .replace("[[start.args]]\nwords = [\"--ctx\", \"{CTX_SIZE}\"]\n\n", "")
            .replace("--model {model}\"", "--model {model} {commands}\"")
    }

    /// The refusal a build on its fields gets of a preview where its engine starts from alias commands: no line, and the words of the
    /// refusal by their key (5.5 — a save with no values is refused the same way).
    fn refused_on_fields(answer: &Value) {
        assert_eq!(answer["ok"], false, "{answer}");
        assert_eq!(answer["key"], "buildValuesRequired", "{answer}");
        assert_eq!(answer["tokens"], json!([]), "{answer}");
        assert!(answer.get("command").is_none(), "negative: no line made up: {answer}");
    }

    #[test]
    fn a_catalog_package_keeps_the_word_after_one_key_and_a_build_on_fields_is_refused() {
        use crate::domain::engine_ids::EngineIds;
        use crate::domain::runner::{PackageShelf, RunnerDefaults, RunnerRegistry};
        let folder = TestFolder::new("preview-catalog-single");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let mut app = std::sync::Arc::into_inner(app).unwrap();
        let package = package_with_commands();
        let mut texts = PackageShelf::BUILT_IN.to_vec();
        texts.push(("sierra-serve", &package));
        let defaults = RunnerDefaults { models_dir: "/m".into(), home: "/home/u".into() };
        app.runners = std::sync::Arc::new(RunnerRegistry::with(&defaults, PackageShelf::of(&texts).unwrap()).unwrap());
        assert!(app.runners.own("sierra-serve"));
        let id = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "sierra-serve")).unwrap().number;
        let ask = preview_request(&app);
        let basis = "values";
        let preview = |extra: &str| {
            let config = json!({"RUNNER":"sierra-serve","MODEL_FILE":"m/q.gguf","EXTRA_ARGS":extra});
            ask(on_basis(config, &id, basis))
        };
        let plain = preview("--label a b");
        let said = preview("--api-key a b");
        assert_eq!(said["basis"], basis, "{said}");
        let tokens: Vec<String> = serde_json::from_value(said["tokens"].clone()).unwrap();
        let plain_tokens: Vec<String> = serde_json::from_value(plain["tokens"].clone()).unwrap();
        let expected = "--api-key •••• b";
        assert!(tokens.ends_with(&["--api-key".into(), "••••".into(), "b".into()]), "{basis}: {said}");
        assert_eq!(tokens.join(" "), plain_tokens.join(" ").replace("--label a b", expected), "{basis}");
        assert_eq!(said["command"], plain["command"].as_str().unwrap().replace("--label a b", expected), "{basis}");
        assert_eq!(said["owners"], plain["owners"]);
        assert!(said["owners"].as_array().unwrap().contains(&json!("EXTRA_ARGS")));
        assert_eq!(said.get("sources"), plain.get("sources"));
        assert_eq!(said.get("aliases"), plain.get("aliases"));
        assert!(said["sources"].as_array().unwrap().contains(&json!("own")));
        let config = json!({"RUNNER":"sierra-serve","MODEL_FILE":"m/q.gguf","EXTRA_ARGS":"--api-key a b"});
        refused_on_fields(&ask(on_basis(config, &id, "fields")));
    }

    #[test]
    fn a_linked_package_on_values_hides_multiple_keys() {
        use crate::domain::engine_ids::EngineIds;
        let folder = TestFolder::new("preview-linked-values");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        add_package(&app, &package_with_commands());
        let id = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "sierra-serve")).unwrap().number;
        let ask = preview_request(&app);
        let preview = |extra: &str| {
            let config = json!({"RUNNER":"sierra-serve","MODEL_FILE":"m/q.gguf","EXTRA_ARGS":extra});
            ask(on_basis(config, &id, "values"))
        };
        let visible = "--label one two --label=three public";
        let plain = preview(visible);
        let said = preview("--api-key one two --api-key=three public");
        assert_eq!(said["basis"], "values", "{said}");
        let tokens: Vec<String> = serde_json::from_value(said["tokens"].clone()).unwrap();
        let tail = "--api-key •••• •••• --api-key=•••• public";
        assert!(said["command"].as_str().unwrap().ends_with(tail), "{said}");
        assert!(tokens.join(" ").ends_with(tail));
        assert_eq!(said["owners"], plain["owners"]);
        assert_eq!(said["sources"], plain["sources"]);
        assert_eq!(said["aliases"], plain["aliases"]);
        assert!(said["sources"].as_array().unwrap().contains(&json!("own")));
        assert_eq!(said["command"], plain["command"].as_str().unwrap().replace(visible, tail));
        let plain_tokens: Vec<String> = serde_json::from_value(plain["tokens"].clone()).unwrap();
        assert_eq!(tokens.join(" "), plain_tokens.join(" ").replace(visible, tail));
    }

    /// The reader's finding on !1149: a refusal of the preview keeps the key and the parameters a page says it by in the reader's
    /// language, beside its words, and says no line; a refusal of no key answers as before.
    #[test]
    fn a_refusal_of_the_preview_keeps_its_key_and_its_parameters() {
        let keyed =
            AppError::with_status("no alias holds the role context", 409).said("aliasRoleNoHolder", [("role", "context")]);
        assert_eq!(
            PreviewRefusal::answer(&keyed),
            json!({"ok": false, "error": "no alias holds the role context", "key": "aliasRoleNoHolder", "params": {"role": "context"},
                   "tokens": []})
        );
        assert_eq!(
            PreviewRefusal::answer(&AppError::new("engine id E9 does not exist")),
            json!({"ok": false, "error": "engine id E9 does not exist", "tokens": []}),
            "negative: a refusal of no key answers as before"
        );
    }

    /// Issue #398: the form's preview of a package's line is the line whole, as its one reader builds it — the runner's variables, the
    /// variables of the package's line, then its command —, each token with the field behind it; a line that cannot be built answers its
    /// refusal in words, never a line made up.
    #[test]
    fn the_preview_of_a_package_s_line_is_the_line_whole_with_its_variables() {
        let folder = TestFolder::new("preview-package-line");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        add_package(&app, crate::domain::runner::LINKED_SERVE);
        let ask = preview_request(&app);
        let preview_on = |config: Value, host: Option<&str>| {
            let mut body = json!({"config": config, "runnerCommand": true});
            if let Some(host) = host {
                body["hostId"] = json!(host);
            }
            ask(body)
        };
        let preview = |config| preview_on(config, None);
        let said = preview(json!({"RUNNER": "sierra-serve", "MODEL_FILE": "m/q.gguf", "CTX_SIZE": "8192"}));
        assert_eq!(said["ok"], true, "{said}");
        let tokens: Vec<&str> = said["tokens"].as_array().unwrap().iter().map(|token| token.as_str().unwrap()).collect();
        assert_eq!(tokens[..2], ["CUDA_DEVICE_ORDER=\"PCI_BUS_ID\"", "SERVE_LIB=\"$CARAVAN_ENGINE_HOME/lib\""], "{tokens:?}");
        assert_eq!(tokens[tokens.len() - 2..], ["--ctx", "8192"], "{tokens:?}");
        assert_eq!(said["owners"][tokens.len() - 1], "CTX_SIZE", "the field behind its token: {said}");
        let package = json!({"RUNNER": "sierra-serve", "MODEL_FILE": "m/q.gguf", "PORT": "22002",
            "EXTRA_ARGS": "--api-key \"a'b\" second --api-key=third public", "ENV": "SERVE_LIB=/my/lib,VLLM_API_KEY=fake-package"});
        let said = preview(package.clone());
        let start = start_line(&app, &package);
        assert!(start.contains("fake-package") && start.contains(&rules::ShellWord::quote("a'b")), "{start}");
        assert!(start.ends_with("second --api-key=third public"), "{start}");
        assert!(said["command"].as_str().unwrap().ends_with("--api-key '••••' •••• --api-key=•••• public"), "{said}");
        let tail = said["tokens"].as_array().unwrap();
        assert_eq!(
            &tail[tail.len() - 5..],
            &[json!("--api-key"), json!("••••"), json!("••••"), json!("--api-key=••••"), json!("public")]
        );
        assert_eq!(said["owners"][tail.len() - 3], "EXTRA_ARGS");
        assert!(said["tokens"].as_array().unwrap().contains(&json!("VLLM_API_KEY=\"••••\"")), "{said}");
        assert!(!said.to_string().contains("fake-package") && !said.to_string().contains("a'b"), "{said}");
        let refused = preview(json!({"RUNNER": "sierra-serve"}));
        assert_eq!(refused["ok"], false);
        assert_eq!(refused["error"], "MODEL_FILE is required for a sierra-serve cell: its start line names the model ({model})");
        assert_eq!(refused["tokens"], json!([]), "negative: no line made up");
        let missing_model = preview_on(json!({"RUNNER": "sierra-serve"}), Some("box"));
        assert_eq!(missing_model, json!({"ok": true, "tokens": [], "command": "", "owners": []}));
        let missing_version = preview_on(json!({"RUNNER": "sierra-serve", "MODEL_FILE": "m/q.gguf"}), Some("box"));
        assert_eq!(missing_version["ok"], false);
        let refused = missing_version["error"].as_str().unwrap();
        assert!(refused.contains("runs only from a version of its package") && refused.contains("box"), "{refused}");

        let config = json!({"RUNNER": "sierra-serve", "MODEL_FILE": "m/q.gguf", "CTX_SIZE": "8192", "PORT": "22002", "ENV": "SERVE_LIB=/my/lib"});
        let script = LaunchScript::of(&app).before_script(&BuildFields::of_value(&config), None).unwrap();
        let exports: Vec<_> =
            script.lines().filter_map(|line| line.strip_prefix("export ")).filter(|word| !word.starts_with("PORT=")).collect();
        assert!(exports.contains(&"SERVE_LIB=\"/my/lib\""));
        let said = preview(config);
        assert_eq!(
            json!(said["tokens"].as_array().unwrap()[..exports.len()]),
            json!(exports),
            "all start environment in order: {said}"
        );

        let config = json!({"RUNNER": "custom", "PORT": "22002", "ENV": "LABEL=two words", "WORKDIR": "~/my scripts", "COMMAND": "exec bash \"$HOME/run one.sh\""});
        let script = LaunchScript::of(&app).before_script(&BuildFields::of_value(&config), None).unwrap();
        let lines: Vec<_> =
            script.lines().filter(|line| ["export ", "cd ", "exec "].iter().any(|prefix| line.starts_with(prefix))).collect();
        assert_eq!(
            lines,
            [
                "export PORT=22002",
                "export CUDA_DEVICE_ORDER=\"PCI_BUS_ID\"",
                "export LABEL=\"two words\"",
                "cd \"$HOME/my scripts\"",
                "exec bash \"$HOME/run one.sh\""
            ]
        );
        let said = preview(config);
        assert_eq!(said["command"], lines.join("\n"), "the command preview agrees with start.sh: {said}");
        assert_eq!(said["tokens"].as_array().unwrap().last().unwrap(), "$HOME/run one.sh");
        let leased = preview(json!({"RUNNER": "custom", "COMMAND": "bash run.sh"}));
        assert_eq!(leased["tokens"][0], format!("export PORT={}", crate::config::args::LlamaArgs::LEASED_PORT));
        let refused = preview(json!({"RUNNER": "no-such-runner", "COMMAND": "bash run.sh"}));
        assert_eq!(refused["ok"], false);
        assert_eq!(refused["tokens"], json!([]));
    }

    /// #650, the owner's mockup 4: the page is shown the key of the engine's own API by dots — in the words, in the text, in both kinds of
    /// the preview — and the word stays the field's; the key itself is in no answer.
    #[test]
    fn the_preview_says_the_key_of_the_engine_s_api_by_dots() {
        let folder = TestFolder::new("preview-api-key");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let ask = preview_request(&app);
        let preview = |body| {
            let answer = ask(body);
            assert!(!answer.to_string().contains("sk-fake-650"), "the key is in no answer: {answer}");
            answer
        };
        let config = json!({"MODEL_FILE": "m/q.gguf", "API_KEY": "sk-fake-650", "PARALLEL": "2"});
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        for full in [true, false] {
            let said = preview(json!({"config": config, "runnerCommand": full, "values":{"parallel":"3"}}));
            assert_eq!(said["ok"], true, "{said}");
            let tokens = said["tokens"].as_array().unwrap();
            let at = tokens.iter().position(|word| word == "--api-key").unwrap();
            assert_eq!(tokens[at + 1], "••••", "{said}");
            assert_eq!(said["owners"][at + 1], "API_KEY", "the word is still the field's: {said}");
            assert!(said["command"].as_str().unwrap().contains("--api-key •••• "), "{said}");
            let parallel = tokens.iter().position(|word| word == "--parallel").unwrap();
            assert_eq!(tokens[parallel + 1], "3");
            assert_eq!(said["owners"][parallel + 1], Value::Null);
            assert_eq!(said["sources"][parallel + 1], "alias");
            assert_eq!(said["owners"].as_array().unwrap().len(), tokens.len());
            assert_eq!(said["sources"].as_array().unwrap().len(), tokens.len());
        }
        let custom = json!({"RUNNER": "custom", "PORT": "22002", "COMMAND": "exec ./serve --api-key 'sk-fake-650' --port $PORT"});
        let said = preview(json!({"config": custom, "runnerCommand": true}));
        assert!(said["command"].as_str().unwrap().ends_with("exec ./serve --api-key '••••' --port $PORT"), "{said}");

        let llama = json!({"MODEL_FILE":"m/q.gguf","API_KEY":"a'b \"c\\d","ENV":"LLAMA_API_KEY=fake-llama"});
        let said = preview(json!({"config":llama,"runnerCommand":true,"values":{}}));
        let tokens: Vec<String> = serde_json::from_value(said["tokens"].clone()).unwrap();
        assert!(tokens.iter().any(|word| word == "LLAMA_API_KEY=\"••••\""), "{said}");
        assert!(tokens.windows(2).any(|pair| pair == ["--api-key", "••••"]));
        assert_eq!(said["command"], tokens.join(" "));

        let custom = json!({"RUNNER":"custom","COMMAND":r#"run  --api-k 'a'\''b' --api-ke="c\"d" --api-key e\\f"#,
            "ENV":"OTHER_API_KEY=fake custom,LABEL=two words"});
        let said = preview(json!({"config":custom,"runnerCommand":true}));
        assert!(said["command"].as_str().unwrap().ends_with(
            "export OTHER_API_KEY=\"••••\"\nexport LABEL=\"two words\"\nexec run  --api-k '••••' --api-ke=\"••••\" --api-key ••••"), "{said}");
        assert!(said["tokens"].as_array().unwrap().contains(&json!("export OTHER_API_KEY=\"••••\"")));
        assert!(!said.to_string().contains("fake custom"));
    }

    #[test]
    fn the_preview_masks_vllm_keys_on_values_and_a_build_on_fields_is_refused() {
        use crate::domain::engine_ids::EngineIds;
        let folder = TestFolder::new("preview-vllm-key");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let id = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "vllm")).unwrap().number;
        let preview = preview_request(&app);
        let config = json!({"RUNNER":"vllm","VLLM_MODEL":"org/model","EXTRA_ARGS":"--api-k \"a'b\" --api-ke=fake-short",
            "ENV":"VLLM_API_KEY=fake-env,SERVE_LIB=/lib"});
        let said = preview(on_basis(config.clone(), &id, "values"));
        let response = said.to_string();
        assert_eq!(said["basis"], "values", "{said}");
        let tokens = said["tokens"].as_array().unwrap();
        assert!(said["command"].as_str().unwrap().ends_with("--api-k '••••' --api-ke=••••"), "{said}");
        assert_eq!(&tokens[tokens.len() - 3..], &[json!("--api-k"), json!("••••"), json!("--api-ke=••••")]);
        assert_eq!(said["owners"][tokens.len() - 2], "EXTRA_ARGS");
        assert_eq!(said["sources"][tokens.len() - 2], "own");
        assert!(tokens.contains(&json!("SERVE_LIB=\"/lib\"")));
        assert!(!response.contains("fake-env") && !response.contains("fake-short"), "{said}");
        let refused = preview(on_basis(config, &id, "fields"));
        refused_on_fields(&refused);
        assert!(
            !refused.to_string().contains("fake-env") && !refused.to_string().contains("fake-short"),
            "negative: no key in a refusal: {refused}"
        );
    }

    #[test]
    fn vllm_takes_multiple_keys_on_values_and_a_build_on_fields_is_refused() {
        use crate::domain::engine_ids::EngineIds;
        let folder = TestFolder::new("preview-vllm-many");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let id = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "vllm")).unwrap().number;
        let preview = preview_request(&app);
        let config = json!({"RUNNER":"vllm","VLLM_MODEL":"org/model","ENV":"API_KEY=fake-env",
            "EXTRA_ARGS":"--api-key one two --api_k three four --port 8900 --api_key=five public --name one"});
        let said = preview(on_basis(config.clone(), &id, "values"));
        assert_eq!(said["basis"], "values", "{said}");
        let tokens: Vec<String> = serde_json::from_value(said["tokens"].clone()).unwrap();
        let tail = "--api-key •••• •••• --api_k •••• •••• --port 8900 --api_key=•••• public --name one";
        assert!(said["command"].as_str().unwrap().ends_with(tail), "{said}");
        assert!(tokens.join(" ").ends_with(tail));
        assert!(tokens.contains(&"API_KEY=\"••••\"".to_string()));
        assert!(!said.to_string().contains("fake-env"));
        let at = tokens.iter().position(|word| word == "--api-key").unwrap();
        assert_eq!(said["owners"][at + 2], "EXTRA_ARGS");
        assert_eq!(said["sources"][at + 2], "own");
        let refused = preview(on_basis(config, &id, "fields"));
        refused_on_fields(&refused);
        assert!(!refused.to_string().contains("fake-env"), "negative: no key in a refusal: {refused}");
    }

    #[test]
    fn custom_commands_can_forward_a_list_of_keys() {
        let folder = TestFolder::new("preview-custom-many");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let preview = preview_request(&app);
        let command = "run --api_key one two --api-key=three public --env=Api_Key=four";
        let custom = json!({"RUNNER":"custom","PORT":"22002","COMMAND":command,"ENV":"API_KEY=fake-custom"});
        let start = start_line(&app, &custom);
        assert!(start.ends_with(&format!("exec {command}")) && start.contains("fake-custom"), "{start}");
        let said = preview(json!({"config":custom,"runnerCommand":true}));
        assert!(
            said["command"]
                .as_str()
                .unwrap()
                .ends_with("export API_KEY=\"••••\"\nexec run --api_key •••• •••• --api-key=•••• public --env=Api_Key=••••"),
            "{said}"
        );
        let tokens: Vec<String> = serde_json::from_value(said["tokens"].clone()).unwrap();
        assert!(tokens.join(" ").ends_with("run --api_key •••• •••• --api-key=•••• public --env=Api_Key=••••"));
        assert_eq!(said["owners"][tokens.len() - 4], "RUNNER");
        assert!(!said.to_string().contains("fake-custom"));
    }

    #[test]
    fn repeated_key_flags_refuse_the_preview_without_echoing_the_command() {
        let folder = TestFolder::new("preview-key-repeat");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let preview = preview_request(&app);
        for command in ["run --api-key --api-key fake-repeat", "run --api-key --port fake-repeat"] {
            let config = json!({"RUNNER":"custom","COMMAND":command});
            let said = preview(json!({"config":config,"runnerCommand":true}));
            assert_eq!(said["ok"], false, "{said}");
            assert_eq!(said["tokens"], json!([]));
            assert!(said.get("command").is_none() && !said.to_string().contains("fake-repeat"));
        }
    }
}
