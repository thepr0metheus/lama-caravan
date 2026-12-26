//! One start of a build with another number of passes through its model's layers (#778): the request of the build as it is saved, and in it the
//! number the check of a nomination asks for. Nothing of the build is written. Where the number stands is the line's own matter: a count it
//! holds, in whichever of its words, is said anew in its place; a line of none gets the own words the engine reads one by (`OtherPasses`);
//! an engine with a switch gets the switch, which its memory is weighed by too (`Runner::passes_role`). What came out is read back as the
//! page of the nominations reads it, and a line that does not say the number asked is refused before anybody is stopped for it.

use super::ScoutStart;
use crate::domain::aliases::AliasRoles;
use crate::domain::build_fields::{BuildFields, Field};
use crate::domain::runner::{CheckRun, LayerPasses, OtherPasses};
use crate::fleet::scout::ScoutCall;
use crate::fleet::server_cells::VariantRun;
use rules::{AppError, Coerce, ShellWord};
use serde_json::{Value, json};

impl ScoutStart<'_> {
    /// Asks the machine for the start `body` with `other` passes, as `start` asks for one by the saved line. The build's record is not saved by it, for
    /// nothing of the build is decided: the slot says of this one run that it is a check's (`VariantRun`).
    pub(crate) fn start_passes(&self, body: &Value, other: &OtherPasses) -> Result<Value, AppError> {
        let host_id = Coerce::stripped(body.get("hostId"));
        let scout = ScoutCall::of_host(self.app, &host_id)?;
        let payload = self.payload_of_passes(body, other)?;
        let id = Coerce::text(payload.get("cellId"));
        let ask = || scout.post_heard(Self::START, &payload, Self::START_SECONDS);
        let result = VariantRun::asked(self.app, &id, other.run, ask)?;
        Ok(Self::started(&host_id, &id, &result))
    }

    /// The payload of a start of `body` with `other` passes (`payload`).
    pub(crate) fn payload_of_passes(&self, body: &Value, other: &OtherPasses) -> Result<Value, AppError> {
        let mut payload = match other.run.count() {
            Some(passes) => self.with_passes(body, passes, other.words.as_deref())?,
            None => self.payload(body)?,
        };
        if matches!(other.run, CheckRun::Quiet(_)) {
            if !super::ScoutVersion::quiet_checks(&self.host_record(body)) {
                return Err(AppError::with_status("a quiet check needs a newer scout", 409));
            }
            Coerce::put(&mut payload, "quietCheck", json!(true));
        }
        Ok(payload)
    }

    fn with_passes(&self, body: &Value, passes: u32, words: Option<&str>) -> Result<Value, AppError> {
        let mut body = body.clone();
        let runner = self.app.runners.for_config(&Self::fields_of(&body));
        if let Some(role) = runner.passes_role() {
            self.app.admin.read(|doc| AliasRoles::place_switch(doc, &self.app.runners, &mut body, role, passes > 0))?;
        }
        let mut payload = self.payload(&body)?;
        if !Self::said_anew(&mut payload, passes)
            && let Some(words) = words
        {
            Self::with_own_words(&mut body, words);
            payload = self.payload(&body)?;
        }
        if self.passes_of(&body, &payload)? == Some(LayerPasses::normalized(passes)) {
            return Ok(payload);
        }
        Err(AppError::with_status(format!("the line of this assembly cannot be started with {} passes", passes), 409))
    }

    fn fields_of(body: &Value) -> BuildFields {
        body.get("config").map_or_else(BuildFields::new, BuildFields::of_value)
    }

    /// Every count of passes in the words the scout runs said as `passes`; whether there was one.
    fn said_anew(payload: &mut Value, passes: u32) -> bool {
        let mut found = false;
        if let Some(args) = payload.get("args").and_then(Value::as_array) {
            let mut words: Vec<String> = args.iter().map(|word| Coerce::text(Some(word))).collect();
            found = LayerPasses::rewrite(&mut words, passes);
            Coerce::put(payload, "args", json!(words));
        }
        // The command is what the scout shows and finds the process by, the shell line what it runs: the same words in both.
        for key in ["command", "shellLine"] {
            let line = Coerce::text(payload.get(key));
            if let Some(line) = LayerPasses::rewrite_line(&line, passes) {
                Coerce::put(payload, key, json!(line));
                found = true;
            }
        }
        found
    }

    fn with_own_words(body: &mut Value, words: &str) {
        let own = Self::fields_of(body).word(Field::EXTRA_ARGS);
        if let Some(config) = body.get_mut("config") {
            Coerce::put(config, Field::EXTRA_ARGS.name(), json!(Coerce::strip(&format!("{own} {words}"))));
        }
    }

    /// The passes the start `payload` of `body` asks for, as the page of the nominations reads a build (`Runner::passes`).
    fn passes_of(&self, body: &Value, payload: &Value) -> Result<Option<u32>, AppError> {
        let weighed = self.weighed(body, &Self::fields_of(body))?;
        let line = match payload.get("args").and_then(Value::as_array) {
            Some(args) => args.iter().map(|word| ShellWord::quote(&Coerce::text(Some(word)))).collect::<Vec<_>>().join(" "),
            None => Coerce::text(payload.get("shellLine")),
        };
        Ok(self.app.runners.for_config(&weighed).passes(&weighed, &line))
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::domain::engine_ids::EngineIds;
    use crate::tests::{HandClock, OwnerAliases, PinsHeld, TestApp, TestFolder};
    use serde_json::Map;

    fn other(passes: u32, words: Option<&str>) -> OtherPasses {
        OtherPasses { run: CheckRun::Passes(passes), words: words.map(str::to_string) }
    }

    fn body(config: Value, values: Value) -> Value {
        json!({"hostId": "h", "cellId": "c22100", "modelPath": config["MODEL_FILE"], "config": config, "values": values})
    }

    /// The words of the line of start `body` with `passes` passes, as the scout runs them; the words of the refusal for one that is not started.
    fn line(app: &App, body: &Value, other: &OtherPasses) -> String {
        match ScoutStart::of(app).payload_of_passes(body, other) {
            Err(refused) => refused.message,
            Ok(payload) => match payload["args"].as_array() {
                Some(args) => args.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "),
                None => {
                    let (command, shell) = (Coerce::text(payload.get("command")), Coerce::text(payload.get("shellLine")));
                    assert!(shell.ends_with(&command), "one command, shown and run: {command} in {shell}");
                    command
                }
            },
        }
    }

    /// llama.cpp's own server: a count its line holds is said anew, one it does not hold is added among the build's own words, and the start of the
    /// settings as they are saved says what it said.
    #[test]
    fn a_start_with_other_passes_says_them_in_the_server_s_words_and_changes_nothing_else() {
        let folder = TestFolder::new("passes-server");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        app.admin.saving(|doc| OwnerAliases::put(doc, &app.runners));
        PinsHeld::on(&app, "h");
        let build = |own: &str| {
            body(
                json!({"RUNNER": "llama-server", "MODEL_FILE": "Sky-VarLoop/default/blue.gguf", "EXTRA_ARGS": own}),
                json!({"parallel": "2"}),
            )
        };
        let words = Some("--override-kv sky.loop.count=int:3");
        let looped = line(&app, &build("--override-kv sky.loop.count=int:5 --seed 7"), &other(3, words));
        assert_eq!(looped.matches("loop.count").count(), 1, "{looped}");
        assert!(looped.contains("--override-kv sky.loop.count=int:3 --seed 7"), "{looped}");
        let added = line(&app, &build("--seed 7"), &other(3, words));
        assert!(added.contains("--seed 7 --override-kv sky.loop.count=int:3"), "{added}");
        let plain = line(&app, &build("--override-kv sky.loop.count=int:5"), &other(0, None));
        assert!(plain.contains("sky.loop.count=int:1"), "trap 2: a loop the build is saved with is taken off: {plain}");
        let saved = ScoutStart::of(&app).payload(&build("--seed 7")).unwrap();
        assert!(!saved.to_string().contains("loop.count"), "negative: the start of the saved settings is what it was: {saved}");
        let refused = line(&app, &build("--seed 7"), &other(3, None));
        assert_eq!(refused, "the line of this assembly cannot be started with 3 passes", "negative: no word is made up for it");
    }

    /// An engine ID with a line of its own (#719): the count is in the line the ID says, in a value of the build, or in no place yet.
    #[test]
    fn a_line_of_the_engine_id_s_own_takes_other_passes_where_it_says_them() {
        let folder = TestFolder::new("passes-own-line");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        app.admin.saving(|doc| OwnerAliases::put(doc, &app.runners));
        PinsHeld::on(&app, "h");
        let on = |command: &str, own: &str| {
            let said = json!({"engine": "example", "version": {"kind": "exact", "value": "v1"}, "launch": {"command": command, "health": "/health"}});
            let number = app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &said).unwrap()["engineId"]["number"].clone());
            let mut start =
                body(json!({"RUNNER": "example", "MODEL_FILE": "Sky/default/blue.gguf", "EXTRA_ARGS": own}), Value::Null);
            start["engineId"] = number;
            start
        };
        let words = Some("--loop-passes 3");
        let fixed = line(&app, &on("serve --port {port} --loop-passes 2 --model {model}", ""), &other(3, words));
        assert!(fixed.contains("--loop-passes 3 --model") && fixed.matches("--loop-passes").count() == 1, "{fixed}");
        let added = line(&app, &on("serve --port {port} --model {model} {extra}", "--seed 7"), &other(3, words));
        assert!(added.ends_with("--seed 7 --loop-passes 3"), "{added}");
        let deaf = line(&app, &on("serve --port {port} --model {model}", ""), &other(3, words));
        assert_eq!(
            deaf, "the line of this assembly cannot be started with 3 passes",
            "negative: this line takes no own words, and none is run with one pass for three"
        );
    }

    /// An engine with a switch gets the switch: its line, and the figure of its card, which counts the file of its Loop.
    #[test]
    fn an_engine_with_a_switch_is_started_with_it_and_weighed_by_it() {
        let folder = TestFolder::new("passes-switch");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        app.admin.saving(|doc| OwnerAliases::put(doc, &app.runners));
        let wanted = super::super::tests::compact_on_a_box(&app);
        let config = json!({"RUNNER": "strata", "MODEL_FILE": wanted[0]});
        let start = |values: Value, passes: u32| {
            ScoutStart::of(&app).payload_of_passes(&body(config.clone(), values), &other(passes, None)).unwrap()
        };
        let values = |on: Option<bool>| {
            let mut values: Map<String, Value> = Coerce::fields(&json!({"context": "32768", "kv-cache": "int8"}));
            on.map(|on| values.insert("loop".to_string(), json!(on)));
            Value::Object(values)
        };
        let looped = start(values(None), 2);
        assert!(Coerce::text(looped.get("command")).contains("--loop on"), "{}", looped["command"]);
        assert_eq!(looped["vram"]["reserveMiB"], 13_374, "with its Loop file, as a build saved with it");
        let plain = start(values(Some(true)), 0);
        assert!(!Coerce::text(plain.get("command")).contains("--loop on"), "{}", plain["command"]);
        assert_eq!(plain["vram"]["reserveMiB"], 14_847, "and without it, as one saved without");
        let three = ScoutStart::of(&app).payload_of_passes(&body(config.clone(), values(None)), &other(3, None));
        assert!(three.is_err(), "negative: a switch has no third pass");
    }
}
