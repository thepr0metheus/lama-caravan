//! The fields of a llama.cpp-family build as its values say them (#651 step 1, plan #627 section 2 «Особые случаи по движкам»).
//!
//! The line of fields (`LlamaArgs`) reads a few fields otherwise than a value of their alias says them, and adds words no field says. A
//! build moves to its values with its fields written as the line of before read them, so that the same fields translate to values that
//! say the same line (`FieldsToValues`):
//!
//! - the cleaning, which the save, the trial of an engine ID and the line block of the form share (note 18165): the two switches of the
//!   loading of before folded into `LOAD_MODE`, which the form still sends; the template's words written as the server is told them,
//!   thinking among them, where both are said — two aliases cannot write one flag;
//! - the move of a saved build, on top of the cleaning: what the line of before added by itself written out — `--no-jinja` where jinja is
//!   unsaid, the draft's type and its layers on the cards, the YaRN words of a window past the trained one (`--override-kv` into the
//!   build's own words, no alias says it). A word the line of before left out would change the line as a value, and only the owner
//!   deletes a build's word (the coordinator's letter of 2026-12-13): it stays among the fields as written. A draft's word of the kind
//!   (the draft's numbers of a build that drafts nothing, among them) the values leave out, and the build moves without it
//!   (`MovedFields::unsaid`, the owner's word of 2026-12-13 on group 3 of the live caravan's check). Any other such word — a thinking
//!   word that is no switch, jinja said on beside embeddings — is named (`MovedFields::kept`), and its build stays on its fields, refused
//!   by it. An empty field goes: it says nothing.
//!
//! Transitional with the fields: #651 step 5 (B11) takes the fields away, and this with them.

use super::{LlamaArgs, OwnSwitches, PythonGeneral};
use crate::config::draft_file::Speculation;
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use rules::{Coerce, Flag, LlamaRoleFields, PythonJson, ShellWord};
use serde_json::{Value, json};

/// What a model's header says of its window, where the controller reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrainedWindow {
    /// The window it was trained for, in tokens.
    window: i64,
    /// Its architecture, the key of its window in the header.
    architecture: String,
}

impl TrainedWindow {
    /// The window a header says; none where it says no window or no architecture.
    pub fn of(header: &Value) -> Option<Self> {
        // absent-ok: a header that names no window has nothing to exceed, as the line of fields reads it.
        let window = Coerce::i64_or_zero(header.get("contextLength"));
        let architecture = Coerce::text(header.get("architecture"));
        (window > 0 && !architecture.is_empty()).then_some(Self { window, architecture })
    }
}

/// A build's fields after its move: the fields, the words the move put after its own words (they are flags of the line of before
/// that no alias says: the comparison holds them as flags, not as the build's own words), the words it kept that the line of before
/// left out, and the fields its values leave out.
#[derive(Debug, Clone, PartialEq)]
pub struct MovedFields {
    /// The fields as the build keeps them on values.
    pub config: BuildFields,
    /// The words put after the build's own words.
    pub appended: Vec<String>,
    /// Why the build stays on its fields, one sentence a word: a word the line of before left out, which as a value would change the
    /// line. The move keeps it as written; whether it goes is the owner's to say. Empty where the move kept no such word.
    pub kept: Vec<String>,
    /// The fields its values leave out, each kept among `config` as written: a draft's word the line of before left out — a number of
    /// a build that drafts nothing or drafts from its prompt, the layers of a model's own head, a type with no file to draft by, the
    /// switch of a draft's experts beside embeddings. As a value it would change the line, and the move takes no such value: the
    /// owner's word of 2026-12-13 (#651, group 3 of the live caravan's check of lines). Empty where the build says no such word.
    pub unsaid: Vec<String>,
}

impl MovedFields {
    /// The fields its values say: `config` without the fields its values leave out (`unsaid`).
    pub fn said(&self) -> BuildFields {
        let mut said = self.config.clone();
        for key in &self.unsaid {
            said.take_named(key);
        }
        said
    }
}

/// The fields of one llama.cpp-family build, cleaned and moved.
pub struct LlamaFields {
    config: BuildFields,
}

impl LlamaFields {
    const THINKING: &'static str = "ENABLE_THINKING";
    const KWARGS: &'static str = "CHAT_TEMPLATE_KWARGS";
    const THINKING_ON: [&'static str; 4] = ["1", "true", "on", "yes"];
    const THINKING_OFF: [&'static str; 5] = ["0", "false", "off", "no", "-1"];
    /// The draft's numbers: its layers on the cards, the most and the least tokens it drafts.
    const DRAFT_LAYERS: &'static str = "SPEC_DRAFT_N_GPU_LAYERS";
    const DRAFT_MOST: &'static str = "SPEC_DRAFT_N_MAX";
    const DRAFT_LEAST: &'static str = "SPEC_DRAFT_N_MIN";
    const DRAFT_TYPE: &'static str = "SPEC_TYPE";
    /// The YaRN fields, each with its flag, and the flag of the window the model is told it has.
    const YARN: [(&'static str, &'static str); 3] =
        [("ROPE_SCALING", "--rope-scaling"), ("ROPE_SCALE", "--rope-scale"), ("YARN_ORIG_CTX", "--yarn-orig-ctx")];
    const OVERRIDE: &'static str = "--override-kv";

    /// The fields of `config`.
    pub fn of(config: &BuildFields) -> Self {
        Self { config: config.clone() }
    }

    /// The fields as they stand.
    pub fn config(self) -> BuildFields {
        self.config
    }

    fn word(&self, key: &str) -> String {
        Coerce::stripped(self.config.get_named(key))
    }

    fn yes(&self, key: &str) -> bool {
        Flag::yes(self.config.get_named(key))
    }

    fn put(&mut self, key: &str, word: &str) {
        self.config.put_named(key.to_string(), json!(word));
    }

    fn take(&mut self, key: &str) {
        self.config.take_named(key);
    }

    /// The thinking word as a switch: on, off, or none where it says neither (the line of fields leaves such a word out).
    fn thinking(&self) -> Option<bool> {
        let said = self.word(Self::THINKING).to_lowercase();
        if Self::THINKING_ON.contains(&said.as_str()) {
            Some(true)
        } else if Self::THINKING_OFF.contains(&said.as_str()) {
            Some(false)
        } else {
            None
        }
    }

    /// The save's cleaning, the one of the save, the trial of an engine ID and the line block of the form (note 18165).
    pub fn cleaned(mut self) -> Self {
        self.fold_load_mode();
        self.template_words();
        self
    }

    /// `MMAP` and `ENABLE_MLOCK` said in `LOAD_MODE`, as the line of fields reads them (`LlamaArgs::load_mode_of`): llama.cpp took their
    /// flags away for `--load-mode`, and no alias carries them.
    fn fold_load_mode(&mut self) {
        if !self.config.has(Field::MMAP) && !self.config.has(Field::ENABLE_MLOCK) {
            return;
        }
        let mode = LlamaArgs::load_mode_of(&self.config, false);
        self.take("MMAP");
        self.take("ENABLE_MLOCK");
        if !mode.is_empty() {
            self.put("LOAD_MODE", &mode);
        }
    }

    /// The template's words as the line of fields tells the server them: an object written compact, with the thinking switch in it
    /// where both are said — the alias of thinking and the alias of the template's words write the one flag `--chat-template-kwargs`.
    /// Words that are no object stay as they are: beside a thinking switch the two aliases are refused together, and the build stays
    /// on its fields, whose line says thinking alone.
    fn template_words(&mut self) {
        let raw = self.word(Self::KWARGS);
        let Some(mut kwargs) = serde_json::from_str::<Value>(&raw).ok().and_then(|parsed| parsed.as_object().cloned()) else {
            return;
        };
        if let Some(on) = self.thinking() {
            kwargs.insert("enable_thinking".to_string(), json!(on));
            self.take(Self::THINKING);
        }
        let written = PythonJson::compact_letters(&Value::Object(kwargs));
        self.put(Self::KWARGS, &written);
    }

    /// The move of a saved build on an engine that adds the switches of `own` by itself, whose model's header says `trained`: the
    /// cleaning, and what the line of fields adds and leaves out written into the fields.
    pub fn moved(self, own: &OwnSwitches, trained: Option<&TrainedWindow>) -> MovedFields {
        let mut this = self.cleaned();
        let mut kept = Vec::new();
        if this.thinking().is_none() {
            kept.extend(this.left_out(&[Self::THINKING], "it is no switch"));
        }
        kept.extend(this.jinja(own));
        let unsaid = this.speculation();
        // absent-ok: no header read, no window the model was trained for — the line of fields stretched nothing, and the move appends nothing.
        let appended = trained.map(|trained| this.yarn(trained)).unwrap_or_default();
        MovedFields { config: this.config, appended, kept, unsaid }
    }

    /// The fields of `keys` that say a word, each with it, as written; an empty one goes, for it says nothing.
    fn worded<'key>(&mut self, keys: &[&'key str]) -> Vec<(&'key str, String)> {
        let mut worded = Vec::new();
        for key in keys {
            let word = self.word(key);
            if word.is_empty() {
                self.take(key);
            } else {
                worded.push((*key, word));
            }
        }
        worded
    }

    /// The fields of `keys` the line of fields leaves out, for the reason `why`: each word stays as written, and is named — one
    /// sentence each, the reasons its build stays on its fields.
    fn left_out(&mut self, keys: &[&str], why: &str) -> Vec<String> {
        self.worded(keys)
            .into_iter()
            .map(|(key, word)| {
                format!(
                    "{key} = {word:?}: the line of before leaves it out ({why}) and a value would say it; kept as written, the owner says whether it goes"
                )
            })
            .collect()
    }

    /// The fields of `keys` the line of fields leaves out of a draft: each word stays among the fields as written, and the values
    /// leave it out (`MovedFields::unsaid`).
    fn unsaid(&mut self, keys: &[&str]) -> Vec<String> {
        self.worded(keys).into_iter().map(|(key, _)| key.to_string()).collect()
    }

    /// `--jinja` or `--no-jinja` as the line of fields says it: «off» where the field is unsaid and the engine adds the switch. A word
    /// that already says it is left as written; jinja said on beside embeddings, which the line of fields turns off, is kept and named.
    fn jinja(&mut self, own: &OwnSwitches) -> Vec<String> {
        let key = "ENABLE_JINJA";
        let said = !self.word(key).is_empty();
        if !said && !own.adds(key) {
            return Vec::new();
        }
        let on = !self.yes("ENABLE_EMBEDDINGS") && self.yes(key);
        if !said {
            self.put(key, if on { "1" } else { "0" });
            return Vec::new();
        }
        if self.yes(key) == on {
            return Vec::new();
        }
        self.left_out(&[key], "beside embeddings it says --no-jinja")
    }

    /// The draft as the line of fields starts it (`Speculation`): its type written out, its layers on the cards where it loads a file,
    /// the most tokens its model's own head drafts. The fields of a draft's word the line of fields leaves out, which the values leave
    /// out (`MovedFields::unsaid`): a number of a build that drafts nothing or drafts from its prompt, the layers of a model's own head,
    /// a type with no file to draft by, the switch of a draft's experts beside embeddings.
    fn speculation(&mut self) -> Vec<String> {
        let speculation = |config: &BuildFields| Speculation::of(&LlamaRoleFields::words(config.as_map()), config);
        let numbers = [Self::DRAFT_LAYERS, Self::DRAFT_MOST, Self::DRAFT_LEAST];
        let mut unsaid = match speculation(&self.config) {
            Speculation::None => {
                let mut unsaid = self.unsaid(&numbers);
                let mut probe = self.config.clone();
                probe.take_named(Self::DRAFT_TYPE);
                // A type that keeps a file from drafting (`none`) is what keeps the line of fields silent: without it the file would
                // draft by its own type. Any other type drafts by nothing here.
                if speculation(&probe) == Speculation::None {
                    unsaid.extend(self.unsaid(&[Self::DRAFT_TYPE]));
                }
                unsaid
            }
            Speculation::FromPrompt(kind) => {
                self.put(Self::DRAFT_TYPE, &kind);
                self.unsaid(&numbers)
            }
            Speculation::OwnHead => {
                self.put(Self::DRAFT_TYPE, "draft-mtp");
                if self.word(Self::DRAFT_MOST).is_empty() {
                    self.put(Self::DRAFT_MOST, "2");
                }
                self.unsaid(&[Self::DRAFT_LAYERS])
            }
            Speculation::DraftFile(kind) => {
                self.put(Self::DRAFT_TYPE, &kind);
                if self.word(Self::DRAFT_LAYERS).is_empty() {
                    self.put(Self::DRAFT_LAYERS, Speculation::EVERY_LAYER);
                }
                Vec::new()
            }
        };
        if self.yes("ENABLE_EMBEDDINGS") {
            unsaid.extend(self.unsaid(&["CPU_MOE_DRAFT"]));
        }
        unsaid
    }

    /// The YaRN words of a window past the one the model was trained for, as the line of fields adds them: each where neither its
    /// field nor the build's own words say it. The window the model is told it has goes into the build's own words, after them: the
    /// words put there.
    fn yarn(&mut self, trained: &TrainedWindow) -> Vec<String> {
        // absent-ok: a window that is no number asks for none, as the line of fields reads it.
        let window: i64 = self.word("CTX_SIZE").parse().unwrap_or(0);
        if window <= 0 || window <= trained.window {
            return Vec::new();
        }
        let own = LlamaArgs::own_words(&self.config);
        let raw = Coerce::text(self.config.get(Field::EXTRA_ARGS));
        let scale = (window as f64 / trained.window as f64 * 100.0).ceil() / 100.0;
        for (key, flag) in Self::YARN {
            let said = !self.word(key).is_empty() || own.iter().any(|word| word == flag);
            if said || (key == "YARN_ORIG_CTX" && raw.contains(flag)) {
                continue;
            }
            let word = match key {
                "ROPE_SCALING" => "yarn".to_string(),
                "ROPE_SCALE" => PythonGeneral::of(scale),
                _ => trained.window.to_string(),
            };
            self.put(key, &word);
        }
        if own.iter().any(|word| word == Self::OVERRIDE) || raw.contains(Self::OVERRIDE) {
            return Vec::new();
        }
        let appended = vec![Self::OVERRIDE.to_string(), format!("{}.context_length=int:{window}", trained.architecture)];
        let written: Vec<String> = appended.iter().map(|word| ShellWord::quote(word)).collect();
        let extra =
            if Coerce::strip(&raw).is_empty() { written.join(" ") } else { format!("{} {}", raw.trim_end(), written.join(" ")) };
        self.put("EXTRA_ARGS", &extra);
        appended
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::config::args::{ArgPaths, ModelHeaders};
    use serde_json::Map;

    fn fields(raw: Value) -> BuildFields {
        BuildFields::of_map(raw.as_object().cloned().unwrap_or_else(Map::new))
    }

    /// A line as a set of flags, each with its words: llama.cpp reads its flags in any order (`common_params_parse_ex`).
    fn flags(words: &[String]) -> Vec<Vec<String>> {
        let mut out: Vec<Vec<String>> = Vec::new();
        for word in words {
            match out.last_mut() {
                Some(last) if !word.starts_with("--") => last.push(word.clone()),
                _ => out.push(vec![word.clone()]),
            }
        }
        out.sort();
        out
    }

    struct Header(Value);

    impl ModelHeaders for Header {
        fn model_header(&self, _config: &BuildFields, _model_path: &str) -> Value {
            self.0.clone()
        }
    }

    fn line(config: &BuildFields, header: &Value) -> Vec<String> {
        let paths = ArgPaths { model: "/m.gguf", mmproj: "/p.gguf", spec: "/d.gguf", local_paths: true, ..ArgPaths::default() };
        LlamaArgs::build(config, &paths, &Header(header.clone()))
    }

    fn moved(raw: Value, header: &Value) -> MovedFields {
        LlamaFields::of(&fields(raw)).moved(&OwnSwitches::Every, TrainedWindow::of(header).as_ref())
    }

    /// The move keeps the line of fields: the fields it writes say, by the line of fields, every flag the fields of before said — the
    /// line a release of before starts the build by, should it be started again on the fields the move wrote (the way back).
    #[test]
    fn the_moved_fields_say_the_same_line_by_the_line_of_fields() {
        let header = json!({"contextLength": 32768, "architecture": "qwen3"});
        for raw in [
            json!({}),
            json!({"ENABLE_MLOCK": "1"}),
            json!({"MMAP": "0", "ENABLE_MLOCK": "1"}),
            json!({"MMAP": "0"}),
            json!({"ENABLE_EMBEDDINGS": "1", "ENABLE_JINJA": "1", "SPEC_DRAFT_N_MAX": "6", "SPEC_DRAFT_N_GPU_LAYERS": "999", "CPU_MOE_DRAFT": "1"}),
            json!({"SPEC_DRAFT_MODEL_FILE": "m/draft.gguf"}),
            json!({"SPEC_DRAFT_MODEL_FILE": "m/mtp-q.gguf", "SPEC_DRAFT_N_MAX": "4"}),
            json!({"SPEC_TYPE": "mtp", "SPEC_DRAFT_N_MIN": "0"}),
            json!({"SPEC_TYPE": "ngram-cache", "SPEC_DRAFT_N_MAX": "8"}),
            json!({"SPEC_TYPE": "none", "SPEC_DRAFT_MODEL_FILE": "m/draft.gguf"}),
            json!({"ENABLE_THINKING": "0", "CHAT_TEMPLATE_KWARGS": "{\"a\": 1}"}),
            json!({"CHAT_TEMPLATE_KWARGS": "{\"b\": 2, \"a\": 1}"}),
            json!({"ENABLE_THINKING": "auto"}),
            json!({"CTX_SIZE": "131072"}),
            json!({"CTX_SIZE": "131072", "EXTRA_ARGS": "--seed 1"}),
            json!({"CTX_SIZE": "131072", "ROPE_SCALE": "2", "EXTRA_ARGS": "--rope-scaling linear"}),
        ] {
            let before = line(&fields(raw.clone()), &header);
            let now = line(&moved(raw.clone(), &header).config, &header);
            assert_eq!(flags(&before), flags(&now), "{raw}: {before:?} -> {now:?}");
        }
    }

    /// A word the line of fields leaves out stays among the fields as written (the coordinator's letter of 13.12.2026: only the owner
    /// deletes a build's word). A draft's such word the values leave out, and its build moves without it (the owner's word of
    /// 13.12.2026 on group 3 of the live caravan's check); any other is named, one sentence a word, and keeps its build on its fields.
    /// An empty field goes, for it says nothing; what the line of fields says by itself is written out, and a draft file keeps every
    /// word of its draft.
    #[test]
    fn a_word_the_line_of_before_leaves_out_stays_and_a_draft_s_is_left_out_of_the_values() {
        let header = json!({});
        // The fields named, and the fields the values leave out: each kept among the fields as written.
        let left = |raw: Value| -> (Vec<String>, Vec<String>) {
            let after = moved(raw.clone(), &header);
            let named: Vec<String> =
                after.kept.iter().map(|said| said.split(" = ").next().unwrap_or_default().to_string()).collect();
            for key in named.iter().chain(&after.unsaid) {
                assert_eq!(after.config.get_named(key), fields(raw.clone()).get_named(key), "{raw}: {key} kept as written");
            }
            let said = after.said();
            assert!(after.unsaid.iter().all(|key| !said.contains_key(key)), "{raw}: the values leave out {:?}", after.unsaid);
            assert_eq!(said.len() + after.unsaid.len(), after.config.len(), "{raw}: they leave out nothing more");
            (named, after.unsaid)
        };
        let none: Vec<String> = Vec::new();
        assert_eq!(
            left(json!({"SPEC_DRAFT_N_GPU_LAYERS": "999", "SPEC_DRAFT_N_MAX": "6", "SPEC_DRAFT_N_MIN": "0"})),
            (none.clone(), vec!["SPEC_DRAFT_N_GPU_LAYERS".into(), "SPEC_DRAFT_N_MAX".into(), "SPEC_DRAFT_N_MIN".into()]),
            "a build that drafts nothing"
        );
        assert_eq!(
            left(
                json!({"ENABLE_EMBEDDINGS": "1", "ENABLE_JINJA": "1", "SPEC_DRAFT_MODEL_FILE": "m/draft.gguf", "SPEC_TYPE": "draft-simple", "CPU_MOE_DRAFT": "1"})
            ),
            (vec!["ENABLE_JINJA".into()], vec!["SPEC_TYPE".into(), "CPU_MOE_DRAFT".into()]),
            "beside embeddings nothing drafts, and jinja is off: no draft's word, named"
        );
        assert_eq!(
            left(json!({"SPEC_TYPE": "ngram-cache", "SPEC_DRAFT_N_MAX": "8"})),
            (none.clone(), vec!["SPEC_DRAFT_N_MAX".into()]),
            "a draft from the prompt"
        );
        assert_eq!(
            left(json!({"SPEC_TYPE": "mtp", "SPEC_DRAFT_N_GPU_LAYERS": "999"})),
            (none.clone(), vec!["SPEC_DRAFT_N_GPU_LAYERS".into()]),
            "a model's own head"
        );
        assert_eq!(left(json!({"SPEC_TYPE": "draft-simple"})), (none.clone(), vec!["SPEC_TYPE".into()]), "a type with no file");
        assert_eq!(
            left(json!({"ENABLE_THINKING": "auto"})),
            (vec!["ENABLE_THINKING".into()], none.clone()),
            "negative: a thinking word that is no switch is no draft's: named, its build on its fields"
        );
        let reason = &moved(json!({"ENABLE_THINKING": "auto"}), &header).kept[0];
        assert!(reason.contains("it is no switch") && reason.contains("the owner says whether it goes"), "{reason}");
        let empty = moved(json!({"SPEC_DRAFT_N_MAX": "", "ENABLE_THINKING": " ", "SPEC_TYPE": ""}), &header);
        let gone: Vec<&String> = empty.config.keys().filter(|key| *key != "ENABLE_JINJA").collect();
        assert_eq!(
            (empty.kept.len(), empty.unsaid.len(), gone.len()),
            (0, 0, 0),
            "negative: an empty field says nothing, and goes: {empty:?}"
        );
        let file =
            moved(json!({"SPEC_DRAFT_MODEL_FILE": "m/draft.gguf", "SPEC_DRAFT_N_MAX": "6", "CPU_MOE_DRAFT": "1"}), &header);
        assert_eq!(
            (file.kept.len(), file.unsaid.len()),
            (0, 0),
            "negative: a draft file keeps every word of its draft: {file:?}"
        );
        assert_eq!(file.config["SPEC_DRAFT_N_GPU_LAYERS"], "999", "its layers on the cards said out loud");
        let mtp = moved(json!({"SPEC_TYPE": "mtp"}), &header);
        assert_eq!(
            (mtp.kept.len(), mtp.unsaid.len(), mtp.config["SPEC_DRAFT_N_MAX"].as_str()),
            (0, 0, Some("2")),
            "negative: a model's own head, no layers"
        );
    }

    #[test]
    fn the_switches_of_the_loading_of_before_are_folded_into_the_one_field() {
        let cleaned = |raw: Value| LlamaFields::of(&fields(raw)).cleaned().config();
        assert_eq!(cleaned(json!({"ENABLE_MLOCK": "1"})), fields(json!({"LOAD_MODE": "mmap+mlock"})));
        assert_eq!(cleaned(json!({"MMAP": "0"})), fields(json!({"LOAD_MODE": "none"})));
        assert_eq!(
            cleaned(json!({"LOAD_MODE": "dio", "MMAP": "1"})),
            fields(json!({"LOAD_MODE": "dio"})),
            "the field that says it wins"
        );
        assert_eq!(cleaned(json!({"ENABLE_MLOCK": "0"})), fields(json!({})), "nothing asked: the server's own");
        assert_eq!(cleaned(json!({"LOAD_MODE": "mmap"})), fields(json!({"LOAD_MODE": "mmap"})), "negative: nothing to fold");
    }

    #[test]
    fn thinking_goes_into_the_template_s_words_where_both_are_said() {
        let cleaned = |raw: Value| LlamaFields::of(&fields(raw)).cleaned().config();
        assert_eq!(
            cleaned(json!({"ENABLE_THINKING": "0", "CHAT_TEMPLATE_KWARGS": "{\"a\": 1}"})),
            fields(json!({"CHAT_TEMPLATE_KWARGS": "{\"a\":1,\"enable_thinking\":false}"}))
        );
        assert_eq!(
            cleaned(json!({"ENABLE_THINKING": "1"})),
            fields(json!({"ENABLE_THINKING": "1"})),
            "thinking alone: its alias says it"
        );
        let broken = json!({"ENABLE_THINKING": "1", "CHAT_TEMPLATE_KWARGS": "not json"});
        assert_eq!(cleaned(broken.clone()), fields(broken), "negative: words that are no object are not guessed at");
    }

    #[test]
    fn the_move_writes_out_what_the_line_of_fields_added() {
        let header = json!({"contextLength": 32768, "architecture": "qwen3"});
        let after = moved(json!({"CTX_SIZE": "131072", "SPEC_DRAFT_MODEL_FILE": "m/draft.gguf"}), &header);
        assert_eq!(after.config["ENABLE_JINJA"], "0");
        assert_eq!(after.config["SPEC_DRAFT_N_GPU_LAYERS"], "999");
        assert_eq!(after.config["SPEC_TYPE"], "draft-simple", "the type the line of fields gave a plain draft's file");
        assert_eq!((after.config["ROPE_SCALING"].as_str(), after.config["ROPE_SCALE"].as_str()), (Some("yarn"), Some("4")));
        assert_eq!(after.config["YARN_ORIG_CTX"], "32768");
        assert_eq!(after.appended, ["--override-kv", "qwen3.context_length=int:131072"]);
        assert_eq!(after.config["EXTRA_ARGS"], "--override-kv qwen3.context_length=int:131072");
        let fork = LlamaFields::of(&fields(json!({}))).moved(&OwnSwitches::Named(vec![]), None);
        assert_eq!(fork.config, fields(json!({})), "negative: a fork whose package names no jinja is told none");
        let unread = moved(json!({"CTX_SIZE": "131072"}), &json!({}));
        assert_eq!(
            unread.config.get_named("ROPE_SCALING"),
            None,
            "negative: no header read, no YaRN: the line of fields said none"
        );
    }
}
