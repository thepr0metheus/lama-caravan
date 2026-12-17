//! The switches of a command: on and off, the projector, the draft, what comes last.

use super::*;
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;

/// A start's header, unread: the loading mode is the config's alone, and asks no file of anything.
struct Unread;

impl ModelHeaders for Unread {
    fn model_header(&self, _config: &BuildFields, _model_path: &str) -> Value {
        json!({})
    }
}

impl<'config> LlamaArgs<'config> {
    /// The loading mode a start of `config` carries (`--load-mode`), "" where it carries none and the server keeps its own `auto`:
    /// the one word the start line writes, read by the rule of memory too (#502), so the rule never weighs a mapping the start
    /// takes out — a model read over the network is never mapped, and llama.cpp reads a table lazily only from a map.
    pub fn load_mode_of(config: &'config BuildFields, over_network: bool) -> String {
        Self { config, headers: &Unread, own: &OwnSwitches::Every, args: Vec::new() }.load_mode(over_network)
    }

    /// How the model is loaded: `LOAD_MODE`, else what the two old switches say. llama.cpp took `--mmap`, `--no-mmap` and `--mlock` away for `--load-mode`, and a cell with one of them does not start
    /// ("invalid argument", 2026-11-03). Empty leaves it to the server; a model read over the network is never mapped, and says so even when nothing else was asked.
    fn load_mode(&self, over_network: bool) -> String {
        let said = self.word("LOAD_MODE");
        let locked = self.yes("ENABLE_MLOCK");
        let mapped = self.has("MMAP").then(|| self.yes("MMAP"));
        let mode = match (said.is_empty(), mapped, locked) {
            (false, _, _) => said,
            (_, Some(true) | None, true) => "mmap+mlock".to_string(),
            (_, Some(false), true) => "mlock".to_string(),
            (_, Some(true), false) => "mmap".to_string(),
            (_, Some(false), false) => "none".to_string(),
            (_, None, false) => String::new(),
        };
        if !over_network {
            return mode;
        }
        Self::over_network_mode(&mode)
    }

    /// What a model read over the network is loaded with: the mode said, its map taken out, and `none` where nothing is said. The one
    /// rule for the line of fields and for the line of alias commands (`CaravanValues`, #650).
    pub fn over_network_mode(said: &str) -> String {
        if Coerce::strip(said).is_empty() { "none".to_string() } else { Self::no_mmap_mode(said) }
    }

    /// Whether a start of `config` lays its projector on a card (`--mmproj-offload`) rather than keeping it in the machine's memory
    /// (`--no-mmproj-offload`): `OFFLOAD_MMPROJ` says it, and an empty field keeps it in the memory — the caravan's own default, where the
    /// server's own is a card. The one reading of the switch, for the line and for where the projector lies (`Projector`, #517).
    pub fn offloads_projector(config: &BuildFields) -> bool {
        Flag::yes(config.get(Field::OFFLOAD_MMPROJ))
    }

    pub(super) fn on_off_flags(&mut self, over_network: bool) {
        if self.yes("CPU_STRICT") {
            self.push(&["--cpu-strict", "1"]);
        }
        let load_mode = self.load_mode(over_network);
        if !load_mode.is_empty() {
            self.push(&["--load-mode", &load_mode]);
        }
        self.add_bool("KV_OFFLOAD", "--kv-offload", "--no-kv-offload");
        for (key, on, off) in [
            ("CACHE_PROMPT", "--cache-prompt", "--no-cache-prompt"),
            ("ENABLE_SLOTS", "--slots", "--no-slots"),
            ("SKIP_CHAT_PARSING", "--skip-chat-parsing", "--no-skip-chat-parsing"),
            ("REASONING_PRESERVE", "--reasoning-preserve", "--no-reasoning-preserve"),
            ("CONTEXT_SHIFT", "--context-shift", "--no-context-shift"),
            ("KV_UNIFIED", "--kv-unified", "--no-kv-unified"),
            ("CACHE_IDLE_SLOTS", "--cache-idle-slots", "--no-cache-idle-slots"),
            ("MMPROJ_AUTO", "--mmproj-auto", "--no-mmproj-auto"),
            ("OP_OFFLOAD", "--op-offload", "--no-op-offload"),
            ("REPACK", "--repack", "--no-repack"),
            ("WARMUP", "--warmup", "--no-warmup"),
        ] {
            self.add_bool(key, on, off);
        }
        if self.yes("CPU_MOE") {
            self.push(&["--cpu-moe"]);
        }
        if self.yes("CHECK_TENSORS") {
            self.push(&["--check-tensors"]);
        }
        if self.has("FIT") {
            let word = if self.yes("FIT") { "on" } else { "off" };
            self.push(&["--fit", word]);
        }
        if self.yes("ENABLE_PROPS") {
            self.push(&["--props"]);
        }
        if self.yes("ENABLE_CONT_BATCHING") {
            self.push(&["--cont-batching"]);
        }
        if Self::metrics_on(self.config) && self.switch("ENABLE_METRICS") {
            self.push(&["--metrics"]);
        }
    }

    pub(super) fn projector_and_embeddings(&mut self, paths: &ArgPaths<'_>) {
        let is_embedding = self.yes("ENABLE_EMBEDDINGS");
        if is_embedding {
            self.push(&["--embeddings"]);
        }
        if self.has("MMPROJ_FILE") {
            let offload = if Self::offloads_projector(self.config) { "--mmproj-offload" } else { "--no-mmproj-offload" };
            self.push(&["--mmproj", paths.mmproj, offload]);
        }
        self.speculation(paths);
        if !self.switch("ENABLE_JINJA") {
            return;
        }
        if is_embedding || !self.yes("ENABLE_JINJA") {
            self.push(&["--no-jinja"]);
        } else {
            self.push(&["--jinja"]);
        }
    }

    /// What the start does about speculation: `Speculation` decides, this only says it in the engine's words. The memory need
    /// asks the same `Speculation` whether a draft file comes along, so a draft is never loaded by one rule and weighed by another.
    pub(super) fn speculation(&mut self, paths: &ArgPaths<'_>) {
        match Speculation::of(&LlamaRoleFields::words(self.config.as_map()), self.config) {
            Speculation::None => {}
            Speculation::FromPrompt(kind) => self.push(&["--spec-type", &kind]),
            Speculation::OwnHead => {
                self.push(&["--spec-type", "draft-mtp"]);
                self.draft_counts("2");
            }
            Speculation::DraftFile(kind) => {
                self.push(&["--spec-type", &kind, "--model-draft", paths.spec]);
                let layers = self.word("SPEC_DRAFT_N_GPU_LAYERS");
                let layers = if layers.is_empty() { Speculation::EVERY_LAYER.to_string() } else { layers };
                self.push(&["--gpu-layers-draft", &layers]);
                self.draft_counts("");
            }
        }
    }

    pub(super) fn draft_counts(&mut self, most_by_default: &str) {
        let most = self.word("SPEC_DRAFT_N_MAX");
        let most = if most.is_empty() { most_by_default.to_string() } else { most };
        if !most.is_empty() {
            self.push(&["--spec-draft-n-max", &most]);
        }
        let least = self.word("SPEC_DRAFT_N_MIN");
        if !least.is_empty() {
            self.push(&["--spec-draft-n-min", &least]);
        }
    }

    pub(super) fn last_switches(&mut self) {
        if self.has("ENABLE_FLASH_ATTN") {
            let word = if self.yes("ENABLE_FLASH_ATTN") { "on" } else { "off" };
            self.push(&["--flash-attn", word]);
        }
        if !self.yes("ENABLE_WEBUI") && self.switch("ENABLE_WEBUI") {
            self.push(&["--no-webui"]);
        }
        self.add_bool("CORS_CREDENTIALS", "--cors-credentials", "--no-cors-credentials");
        if self.yes("SWA_FULL") {
            self.push(&["--swa-full"]);
        }
        if self.yes("ENABLE_RERANK") {
            self.push(&["--rerank"]);
        }
        if Speculation::draft_cpu_moe(&LlamaRoleFields::words(self.config.as_map())) {
            self.push(&["--spec-draft-cpu-moe"]);
        }
        if self.yes("ENABLE_TOOLS") {
            self.push(&["--tools", "all"]);
        }
        if self.yes("ENABLE_AGENT") {
            self.push(&["--agent"]);
        }
        if self.yes("ENABLE_MCP_PROXY") {
            self.push(&["--ui-mcp-proxy"]);
        }
    }

    /// The operator's own flags, as written, but for the two the caravan writes itself: where the cell listens is its machine's
    /// loopback at the port its run leased, and a `--host` or `--port` of the operator's would come after the caravan's and win.
    pub(super) fn extra_args(&mut self) {
        let own = Self::own_words(self.config);
        self.args.extend(own);
    }

    /// The operator's own words of `config` as a start writes them: `EXTRA_ARGS` without the caravan's own `--host` and `--port` and
    /// their words. The one reading for the line of fields and for the line of alias commands (`OwnWords`, #650).
    pub fn own_words(config: &BuildFields) -> Vec<String> {
        let raw = config.get(Field::EXTRA_ARGS).filter(|value| !value.is_null()).map(|value| Coerce::str_of(Some(value)));
        let Some(raw) = raw.filter(|raw| !Coerce::strip(raw).is_empty()) else {
            return Vec::new();
        };
        let mut kept = Vec::new();
        let mut words = ShellSplit::words(&raw).into_iter();
        while let Some(word) = words.next() {
            let flag = word.split_once('=').map_or(word.as_str(), |(flag, _)| flag);
            if Self::CARAVANS_OWN.contains(&flag) {
                if !word.contains('=') {
                    words.next();
                }
                continue;
            }
            kept.push(word);
        }
        kept
    }

    /// The YaRN flags implied by CTX_SIZE exceeding the model's native window.
    pub(super) fn auto_yarn_args(&self, header_at: &str) -> Vec<String> {
        let said = self.word("CTX_SIZE");
        // absent-ok: a window that is no number asks for none: the server chooses.
        let context: i64 = if said.is_empty() { 0 } else { said.parse().unwrap_or(0) };
        if context <= 0 {
            return Vec::new();
        }
        let meta = self.headers.model_header(self.config, header_at);
        // absent-ok: a header that names no window has nothing to exceed, as the next line says.
        let native = Coerce::i64_or_zero(meta.get("contextLength"));
        let arch = Coerce::text(meta.get("architecture"));
        if native == 0 || arch.is_empty() || context <= native {
            return Vec::new();
        }
        let extra_raw = Coerce::text(self.config.get(Field::EXTRA_ARGS));
        let present = |flag: &str| self.args.iter().any(|arg| arg == flag);
        let mut out = Vec::new();
        if !present("--rope-scaling") {
            out.extend(["--rope-scaling".to_string(), "yarn".to_string()]);
        }
        if !present("--rope-scale") {
            let scale = (context as f64 / native as f64 * 100.0).ceil() / 100.0;
            out.extend(["--rope-scale".to_string(), PythonGeneral::of(scale)]);
        }
        if !present("--yarn-orig-ctx") && !extra_raw.contains("--yarn-orig-ctx") {
            out.extend(["--yarn-orig-ctx".to_string(), native.to_string()]);
        }
        if !present("--override-kv") && !extra_raw.contains("--override-kv") {
            out.extend(["--override-kv".to_string(), format!("{arch}.context_length=int:{context}")]);
        }
        out
    }
}
