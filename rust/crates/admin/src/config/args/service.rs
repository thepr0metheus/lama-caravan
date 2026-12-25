//! The service part of a llama.cpp-family line, and the build's fields that are no alias (#651 step 1, plan #627 «Служебная часть»).
//!
//! The service part is what the caravan keeps for itself: where the cell listens, its model and its companions' files, the layers on the
//! cards and the fit, the cards it names, its name at the entry, its metrics — the flags no alias command may write (`reserved_flags`).
//! The build's fields are the 27 fields of the form no alias carries (question 4 of the plan, answer A): llama.cpp's own keys, its CORS
//! words, its slots, its threads of the HTTP server. Every other word of the line is the command of an alias the build gives a value
//! (`AliasLine`), and its own words come last. No alias flag is written here, whatever field says one: a build on values says those by
//! its values alone, and a field left over from its fields says nothing.
//!
//! The order of the line (the coordinator's note of 2026-12-12, docs/params.md «Порядок строки»): the service part, then the build's
//! fields, then the commands of the aliases by the groups and places of /params, then the build's own words. llama.cpp reads its flags in
//! any order, so the order changes no start; it is the one a reader of the line finds each part in.

use super::{ArgPaths, LlamaArgs, OwnSwitches, ProjectorSwitch};
use crate::config::draft_file::Speculation;
use crate::domain::aliases::{LineSource, LineUnit, OwnPlace, ServicePart};
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use rules::{CellDoor, Coerce, CudaCards, Flag, RoleWords};

/// Which of the two a word of this part is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// The caravan's own.
    Service,
    /// A field of the build no alias carries.
    Build,
}

impl Part {
    fn source(self) -> LineSource {
        match self {
            Self::Service => LineSource::Service,
            Self::Build => LineSource::Build,
        }
    }
}

/// The service part of one build on values of a llama.cpp-family engine.
pub struct LlamaServicePart<'build> {
    config: &'build BuildFields,
    /// The build's role words, by its values: what it asks of speculation.
    roles: &'build RoleWords,
    /// The switches the start adds by itself where a field says nothing (#324).
    own: &'build OwnSwitches,
    units: Vec<LineUnit>,
}

impl<'build> LlamaServicePart<'build> {
    /// The fields with a value, each with its flag, in the order the line of fields says them: the service part's and the build's.
    pub const VALUES: [(&'static str, &'static str); 19] = [
        ("--n-gpu-layers", "N_GPU_LAYERS"),
        ("--cpu-range", "CPU_RANGE"),
        ("--numa", "NUMA"),
        ("--device", "DEVICE"),
        ("--fit-target", "FIT_TARGET"),
        ("--fit-ctx", "FIT_CTX"),
        ("--alias", "ALIAS"),
        ("--api-prefix", "API_PREFIX"),
        ("--threads-http", "THREADS_HTTP"),
        ("--api-key", "API_KEY"),
        ("--log-verbosity", "LOG_VERBOSITY"),
        ("--cors-origins", "CORS_ORIGINS"),
        ("--tools-runtime", "TOOLS_RUNTIME"),
        ("--api-key-file", "API_KEY_FILE"),
        ("--slot-save-path", "SLOT_SAVE_PATH"),
        ("--sse-ping-interval", "SSE_PING_INTERVAL"),
        ("--prio", "PRIO"),
        ("--cors-methods", "CORS_METHODS"),
        ("--cors-headers", "CORS_HEADERS"),
    ];
    /// Of `VALUES`, the caravan's own: the layers on the cards, the cards, the fit's words, the name at the entry.
    const SERVICE_VALUES: [&'static str; 5] = ["N_GPU_LAYERS", "DEVICE", "FIT_TARGET", "FIT_CTX", "ALIAS"];
    /// The files only this machine's line names, with their flags: the chat template is the caravan's, the keys of TLS the build's.
    const LOCAL_FILES: [(&'static str, &'static str, Part); 3] = [
        ("CHAT_TEMPLATE_FILE", "--chat-template-file", Part::Service),
        ("SSL_CERT_FILE", "--ssl-cert-file", Part::Build),
        ("SSL_KEY_FILE", "--ssl-key-file", Part::Build),
    ];
    /// The build's switches that say both words.
    const BUILD_PAIRS: [(&'static str, &'static str, &'static str); 3] = [
        ("ENABLE_SLOTS", "--slots", "--no-slots"),
        ("MMPROJ_AUTO", "--mmproj-auto", "--no-mmproj-auto"),
        ("CORS_CREDENTIALS", "--cors-credentials", "--no-cors-credentials"),
    ];
    /// The build's switches that say only «on».
    const BUILD_ONS: [(&'static str, &'static str); 4] = [
        ("ENABLE_PROPS", "--props"),
        ("ENABLE_RERANK", "--rerank"),
        ("ENABLE_AGENT", "--agent"),
        ("ENABLE_MCP_PROXY", "--ui-mcp-proxy"),
    ];
    /// The fields the part reads by their names, beside its tables: the port it falls back on, the switches it says each in its own way
    /// (`switches`, `last_switches`), and the projector with its offload (`companions`).
    const READ_BY_NAME: [&'static str; 7] =
        ["PORT", "CPU_STRICT", "FIT", "ENABLE_METRICS", "MMPROJ_FILE", "OFFLOAD_MMPROJ", "ENABLE_WEBUI"];

    /// Every field the part reads, each once (#651 step 5, `ServiceFields`): its tables' and those it reads by name. The files its paths
    /// name are the model's files of its engine's row (`ArgPaths`, `RunnerRow::model_files`).
    pub fn fields() -> Vec<&'static str> {
        let values = Self::VALUES.into_iter().map(|(_, key)| key);
        let files = Self::LOCAL_FILES.into_iter().map(|(key, _, _)| key);
        let pairs = Self::BUILD_PAIRS.into_iter().map(|(key, _, _)| key);
        let ons = Self::BUILD_ONS.into_iter().map(|(key, _)| key);
        values.chain(files).chain(pairs).chain(ons).chain(Self::READ_BY_NAME).collect()
    }

    /// The part of build `config`, whose values say `roles`, on an engine that adds the switches of `own` by itself.
    pub fn new(config: &'build BuildFields, roles: &'build RoleWords, own: &'build OwnSwitches) -> Self {
        Self { config, roles, own, units: Vec::new() }
    }

    fn word(&self, key: &str) -> String {
        Coerce::stripped(self.config.get_named(key))
    }

    fn has(&self, key: &str) -> bool {
        !self.word(key).is_empty()
    }

    fn yes(&self, key: &str) -> bool {
        Flag::yes(self.config.get_named(key))
    }

    fn push(&mut self, part: Part, words: &[&str]) {
        self.units.push(LineUnit::of(part.source(), words.iter().map(|word| (*word).to_string()).collect()));
    }

    /// The part, with the paths of `paths`: the words before the commands of the aliases, the caravan's own first and the build's fields
    /// after them, each in the order the line of fields says it. Nothing of it comes after the commands.
    pub fn part(mut self, paths: &ArgPaths<'_>) -> ServicePart {
        let port = if !paths.port.is_empty() {
            paths.port.to_string()
        } else if Coerce::truthy(self.config.get(Field::PORT)) {
            Coerce::text(self.config.get(Field::PORT))
        } else {
            LlamaArgs::LEASED_PORT.to_string()
        };
        self.push(Part::Service, &["--host", CellDoor::LISTEN]);
        self.push(Part::Service, &["--port", &port]);
        self.push(Part::Service, &["--model", paths.model]);
        self.values();
        if paths.local_paths {
            self.local_files();
        }
        self.switches();
        self.companions(paths);
        self.last_switches();
        let (service, build): (Vec<LineUnit>, Vec<LineUnit>) =
            self.units.into_iter().partition(|unit| unit.source == LineSource::Service);
        ServicePart { head: service.into_iter().chain(build).collect(), tail: Vec::new(), own: OwnPlace::Last(None) }
    }

    fn values(&mut self) {
        let cards = CudaCards::of(self.config.as_map());
        for (flag, key) in Self::VALUES {
            // A fork's cards are the ones it sees; it names them by `--device` only where its package names the field (#324).
            if !self.has(key) || (key == "DEVICE" && !self.own.adds(key)) {
                continue;
            }
            let part = if Self::SERVICE_VALUES.contains(&key) { Part::Service } else { Part::Build };
            let said = cards.flag_value(key, &self.word(key));
            self.push(part, &[flag, &said]);
        }
    }

    fn local_files(&mut self) {
        for (key, flag, part) in Self::LOCAL_FILES {
            if self.has(key) {
                let said = self.word(key);
                self.push(part, &[flag, &said]);
            }
        }
    }

    fn switches(&mut self) {
        if self.yes("CPU_STRICT") {
            self.push(Part::Build, &["--cpu-strict", "1"]);
        }
        for (key, on, off) in Self::BUILD_PAIRS.into_iter().take(2) {
            if self.has(key) {
                let flag = if self.yes(key) { on } else { off };
                self.push(Part::Build, &[flag]);
            }
        }
        if self.has("FIT") {
            let word = if self.yes("FIT") { "on" } else { "off" };
            self.push(Part::Service, &["--fit", word]);
        }
        if self.yes("ENABLE_PROPS") {
            self.push(Part::Build, &["--props"]);
        }
        if LlamaArgs::metrics_on(self.config) && (self.has("ENABLE_METRICS") || self.own.adds("ENABLE_METRICS")) {
            self.push(Part::Service, &["--metrics"]);
        }
    }

    /// The projector, and the draft's file where the build drafts by one (`Speculation`, the rule the memory need weighs it by too).
    fn companions(&mut self, paths: &ArgPaths<'_>) {
        if self.has("MMPROJ_FILE") {
            let place = ProjectorSwitch::of(self.config, self.own).word();
            self.push(Part::Service, &["--mmproj", paths.mmproj].into_iter().chain(place).collect::<Vec<_>>());
            if let Some(device) = crate::domain::build_fields::CompanionCards::device(self.config, "projector") {
                self.push(Part::Service, &["--mmproj-device", &device]);
            }
        }
        if Speculation::of(self.roles, self.config).loads_a_draft() {
            self.push(Part::Service, &["--model-draft", paths.spec]);
            if self.roles.word(rules::AliasRole::DraftDevice).is_none()
                && let Some(device) = crate::domain::build_fields::CompanionCards::device(self.config, "draft")
            {
                self.push(Part::Service, &["--device-draft", &device]);
            }
        }
    }

    fn last_switches(&mut self) {
        if !self.yes("ENABLE_WEBUI") && (self.has("ENABLE_WEBUI") || self.own.adds("ENABLE_WEBUI")) {
            self.push(Part::Build, &["--no-webui"]);
        }
        let (key, on, off) = Self::BUILD_PAIRS[2];
        if self.has(key) {
            let flag = if self.yes(key) { on } else { off };
            self.push(Part::Build, &[flag]);
        }
        for (key, flag) in Self::BUILD_ONS.into_iter().skip(1) {
            if self.yes(key) {
                self.push(Part::Build, &[flag]);
            }
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::config::args::ModelHeaders;
    use rules::{AliasRole, RoleAnswer};
    use serde_json::{Value, json};

    struct NoHeaders;

    impl ModelHeaders for NoHeaders {
        fn model_header(&self, _config: &BuildFields, _model_path: &str) -> Value {
            json!({})
        }
    }

    fn paths() -> ArgPaths<'static> {
        ArgPaths { model: "/m.gguf", mmproj: "/p.gguf", spec: "/d.gguf", local_paths: true, ..ArgPaths::default() }
    }

    fn part(config: &Value, roles: &RoleWords) -> Vec<String> {
        let config = config.as_object().unwrap().clone();
        let units = LlamaServicePart::new(&BuildFields::of_map(config.clone()), roles, &OwnSwitches::Every).part(&paths()).head;
        units.into_iter().flat_map(|unit| unit.words).collect()
    }

    /// The part says each service field and each build field as the line of fields says it, and no flag of an alias: the line of
    /// fields (`LlamaArgs`, transitional until B11) is the measure. A field an alias carries says nothing here.
    #[test]
    fn the_part_says_the_service_and_build_fields_as_the_line_of_fields_and_no_alias_flag() {
        let config = json!({
            "N_GPU_LAYERS": "99", "DEVICE": "CUDA1", "FIT_TARGET": "512", "FIT_CTX": "4096", "ALIAS": "m", "FIT": "0",
            "CPU_RANGE": "0-7", "NUMA": "distribute", "API_PREFIX": "/v", "THREADS_HTTP": "4", "API_KEY": "k",
            "LOG_VERBOSITY": "3", "CORS_ORIGINS": "*", "TOOLS_RUNTIME": "py", "API_KEY_FILE": "/k", "SLOT_SAVE_PATH": "/s",
            "SSE_PING_INTERVAL": "9", "PRIO": "2", "CORS_METHODS": "GET", "CORS_HEADERS": "X", "CHAT_TEMPLATE_FILE": "/t.jinja",
            "SSL_CERT_FILE": "/c", "SSL_KEY_FILE": "/kk", "CPU_STRICT": "1", "ENABLE_SLOTS": "0", "MMPROJ_AUTO": "1",
            "ENABLE_PROPS": "1", "ENABLE_METRICS": "1", "MMPROJ_FILE": "p.gguf", "OFFLOAD_MMPROJ": "1", "ENABLE_WEBUI": "0",
            "CORS_CREDENTIALS": "1", "ENABLE_RERANK": "1", "ENABLE_AGENT": "1", "ENABLE_MCP_PROXY": "1",
            "CTX_SIZE": "8192", "TEMPERATURE": "0.7", "CACHE_TYPE_K": "q8_0", "CACHE_TYPE_V": "q8_0", "ENABLE_JINJA": "1",
            "LOAD_MODE": "mmap", "ENABLE_FLASH_ATTN": "1", "CPU_MOE": "1", "SPEC_TYPE": "ngram-cache", "EXTRA_ARGS": "--seed 1",
        });
        let roles = RoleWords::of([]);
        let said = part(&config, &roles);
        let fields = {
            let config = config.as_object().unwrap().clone();
            let paths = paths();
            LlamaArgs::build(&BuildFields::of_map(config.clone()), &paths, &NoHeaders)
        };
        let mut at = 0;
        while at < said.len() {
            let span = said.iter().skip(at + 1).take_while(|next| !next.starts_with("--")).count() + 1;
            let unit = &said[at..at + span];
            let found = fields.windows(span).any(|window| window == unit);
            assert!(found, "{unit:?} is said as the line of fields says it: {fields:?}");
            at += span;
        }
        for alias_flag in [
            "--ctx-size",
            "--temp",
            "--cache-type-k",
            "--jinja",
            "--load-mode",
            "--flash-attn",
            "--cpu-moe",
            "--spec-type",
            "--seed",
        ] {
            assert!(
                !said.iter().any(|word| word == alias_flag),
                "negative: {alias_flag} is an alias's or the build's own: {said:?}"
            );
        }
        assert!(said.windows(2).any(|pair| pair == ["--fit", "off"]), "{said:?}");
        assert!(said.windows(2).any(|pair| pair == ["--device", "CUDA0"]), "the card as the process sees it: {said:?}");
    }

    /// The order of the part (docs/params.md «Порядок строки»): every word of the caravan's own before every field of the build, each
    /// part in the order the line of fields says it — the build's `--cpu-range`, said by the line of fields before `--device` and the
    /// name at the entry, comes after them.
    #[test]
    fn the_part_says_the_caravan_s_words_before_the_build_s_fields() {
        let config = json!({
            "N_GPU_LAYERS": "99", "CPU_RANGE": "0-7", "DEVICE": "CUDA0", "ALIAS": "m", "THREADS_HTTP": "4", "FIT": "1",
            "CPU_STRICT": "1", "ENABLE_METRICS": "1", "MMPROJ_FILE": "p.gguf", "ENABLE_WEBUI": "0", "ENABLE_RERANK": "1",
            "CHAT_TEMPLATE_FILE": "/t.jinja", "SSL_CERT_FILE": "/c",
        });
        let config = config.as_object().unwrap().clone();
        let roles = RoleWords::of([]);
        let units = LlamaServicePart::new(&BuildFields::of_map(config.clone()), &roles, &OwnSwitches::Every).part(&paths()).head;
        let sources: Vec<LineSource> = units.iter().map(|unit| unit.source.clone()).collect();
        let first_build = sources.iter().position(|source| *source == LineSource::Build).unwrap();
        assert!(sources[..first_build].iter().all(|source| *source == LineSource::Service), "{units:?}");
        assert!(sources[first_build..].iter().all(|source| *source == LineSource::Build), "{units:?}");
        let flags: Vec<&str> = units.iter().map(|unit| unit.words[0].as_str()).collect();
        assert_eq!(
            flags,
            [
                "--host",
                "--port",
                "--model",
                "--n-gpu-layers",
                "--device",
                "--alias",
                "--chat-template-file",
                "--fit",
                "--metrics",
                "--mmproj",
                "--cpu-range",
                "--threads-http",
                "--ssl-cert-file",
                "--cpu-strict",
                "--no-webui",
                "--rerank",
            ]
        );
    }

    /// The draft's file goes with the line only where the build drafts by it, by its role words (`Speculation`): a type of its own, or the
    /// file's own type; an embedding build, or a type `none`, loads none.
    #[test]
    fn the_draft_s_file_goes_only_where_the_build_drafts_by_it() {
        let config = json!({"SPEC_DRAFT_MODEL_FILE": "m/draft.gguf"});
        let with = |answers: Vec<(AliasRole, &str)>| {
            let roles = RoleWords::of(answers.into_iter().map(|(role, word)| (role, RoleAnswer::Present(word.to_string()))));
            part(&config, &roles).contains(&"--model-draft".to_string())
        };
        assert!(with(vec![]), "the file's own type");
        assert!(with(vec![(AliasRole::DraftType, "draft")]));
        assert!(!with(vec![(AliasRole::DraftType, "none")]), "negative: a type none loads no file");
        assert!(!with(vec![(AliasRole::EmbeddingMode, "true")]), "negative: an embedding build drafts with nothing");
    }

    /// Issue #324 on the part: a fork names its cards by `--device`, and adds `--metrics` and `--no-webui` by itself, only where its
    /// package names the field; a field the operator set goes in as said.
    #[test]
    fn a_fork_adds_only_the_switches_its_package_names() {
        let roles = RoleWords::of([]);
        let said = |config: Value, own: &OwnSwitches| {
            let config = config.as_object().unwrap().clone();
            let units = LlamaServicePart::new(&BuildFields::of_map(config.clone()), &roles, own).part(&paths()).head;
            units.into_iter().flat_map(|unit| unit.words).collect::<Vec<_>>()
        };
        let none = OwnSwitches::Named(vec![]);
        let base = ["--host", "127.0.0.1", "--port", "{{PORT}}", "--model", "/m.gguf"];
        assert_eq!(said(json!({"DEVICE": "CUDA1"}), &none), base, "negative: no switch of a field the package does not name");
        assert_eq!(said(json!({}), &OwnSwitches::Every)[base.len()..], ["--metrics", "--no-webui"]);
        assert_eq!(said(json!({"ENABLE_WEBUI": "0", "ENABLE_METRICS": "1"}), &none)[base.len()..], ["--metrics", "--no-webui"]);
    }
}
