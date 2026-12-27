//! Basalt's model adapters and GPU modes are versioned separately from its pack format.
use super::*;
use crate::domain::{build_fields::PackCards, runner::PinnedCard};

struct PackPair;
impl PackPair {
    const SOURCE: &'static str = "aaec0942c50a7c5877833cab6fc7a8b99df29564";
    const PEER: &'static str = "0.7.3-peer-aaec0942c";

    fn main_card(gpu: &Value) -> bool {
        if let Some(cap) = gpu.get("computeCapability").filter(|v| !v.is_null()) {
            return cap == "12.0" || cap.as_f64() == Some(12.0);
        }
        let name = Coerce::text(gpu.get("name"));
        ["RTX 5090", "RTX 5080", "RTX 5070", "RTX 5060", "RTX 5050", "RTX PRO 6000 Blackwell"].iter().any(|s| name.contains(s))
    }

    fn modes(arch: &str, version: &str, installed: Option<&Value>, second: &Value) -> Result<&'static [&'static str], AppError> {
        let source = version == Self::PEER
            && installed.is_some_and(|v| {
                v.get("commit").and_then(Value::as_str) == Some(Self::SOURCE) && v.get("peerAmpere") == Some(&Value::Bool(true))
            });
        let old = version == "0.5.5";
        let late = source || version == "0.7.3";
        let supported = match arch {
            "qwen4exp" | "deepseek41" | "qwen35" => old || late || version == "0.6.0",
            "hy4flash" | "hy_v4_flash" | "ernie55" | "inkling2" => late || version == "0.6.0",
            "qwen35moe" => source,
            "glm5next" | "glm5-next" => late,
            _ => false,
        };
        if !supported {
            return Err(AppError::with_status(format!("no confirmed GPU pair for model architecture {arch} on {version}"), 409)
                .said("trainPair", [("arch", arch), ("version", version)]));
        }
        if Self::main_card(second) {
            return Ok(match (version, arch) {
                ("0.5.5", _) => &["auto"],
                (_, "glm5next" | "glm5-next") | ("0.6.0", "deepseek41" | "hy4flash" | "hy_v4_flash" | "ernie55") => &["peer"],
                _ => &["peer", "split"],
            });
        }
        if source
            && Self::named(second, "RTX 3090")
            && second.get("computeCapability").is_none_or(|v| v == "8.6" || v.as_f64() == Some(8.6))
            && matches!(arch, "qwen4exp" | "deepseek41" | "hy4flash" | "hy_v4_flash" | "glm5next" | "glm5-next")
        {
            return Ok(&["peer"]);
        }
        Err(AppError::with_status(
            "second GPU not supported by this build and model (RTX 3090 requires confirmed PEER_AMPERE)",
            409,
        )
        .said("trainSecondGpu", std::iter::empty::<(&str, &str)>()))
    }
    fn fp4(fields: &BuildFields) -> bool {
        [Field::MODEL_FILE, Field::MODEL_NAME].iter().any(|&field| fields.word(field).to_ascii_uppercase().contains("NVFP4"))
    }

    fn confirmed(
        engine: &str,
        version: &str,
        host: &Value,
        second: &Value,
        arch: &str,
        fp4: bool,
    ) -> Result<&'static [&'static str], AppError> {
        let installed = host
            .get("installedEngines")
            .and_then(Value::as_array)
            .and_then(|rows| {
                rows.iter().find(|v| {
                    v.get("engine").and_then(Value::as_str) == Some(engine)
                        && v.get("version").and_then(Value::as_str) == Some(version)
                        && v.get("state").and_then(Value::as_str) == Some("installed")
                        && v.get("path").and_then(Value::as_str).is_some_and(|s| s.starts_with('/'))
                })
            })
            .ok_or_else(|| {
                AppError::with_status(format!("no confirmed installed pack engine {version}"), 409)
                    .said("trainInstalled", [("version", version)])
            })?;
        if fp4 && !Self::main_card(second) && !matches!(arch, "qwen4exp" | "hy4flash" | "hy_v4_flash") {
            return Err(AppError::with_status(format!("no confirmed NVFP4 expert rows on Ampere for {arch}"), 409)
                .said("trainFp4", [("arch", arch)]));
        }
        Self::modes(arch, version, Some(installed), second)
    }

    fn flags(arch: &str, version: Option<&str>, roles: &rules::RoleWords) -> Result<(), AppError> {
        let late = matches!(version, Some("0.7.3" | Self::PEER));
        let glm = matches!(arch, "glm5next" | "glm5-next");
        let slots = roles
            .word(rules::AliasRole::Parallel)
            .unwrap_or("1")
            .parse::<u32>()
            .map_err(|_| AppError::new("invalid slot count").said("trainSlots", std::iter::empty::<(&str, &str)>()))?;
        if !(1..=8).contains(&slots) {
            return Err(AppError::with_status("expected 1..8 slots", 409).said("trainSlots", std::iter::empty::<(&str, &str)>()));
        }
        if late && (glm || arch == "ernie55") && slots != 1 {
            return Err(
                AppError::with_status(format!("{arch} supports one slot only"), 409).said("trainOneSlot", [("arch", arch)])
            );
        }
        let kv = roles.word(rules::AliasRole::KvCache).unwrap_or("auto");
        // Intersection of the pinned model parser and the words exposed by the package.
        // Older installations keep their existing launcher contract.
        if kv == "auto" || !(late || matches!(version, Some("0.5.5" | "0.6.0"))) {
            return Ok(());
        }
        let allowed = match arch {
            "glm5next" | "glm5-next" if late => false,
            "deepseek41" | "ernie55" | "hy4flash" | "hy_v4_flash" | "gemma4" => matches!(kv, "fp8" | "fp16"),
            "inkling2" => matches!(kv, "fp8" | "fp16") || (version != Some("0.5.5") && kv == "int8"),
            "qwen35" | "qwen35moe" => matches!(kv, "fp16" | "int8"),
            "qwen4exp" if slots > 1 && version == Some("0.5.5") => kv == "int8",
            "qwen4exp" if slots > 1 && version == Some("0.6.0") => matches!(kv, "int8" | "fp16"),
            "qwen4exp" => matches!(kv, "fp16" | "int8" | "k8v4") || (kv == "q4_0" && version != Some(Self::PEER)),
            _ => true,
        };
        if !allowed {
            return Err(AppError::with_status(
                format!("{arch} does not support --kv {kv} with {slots} slots on {version:?}"),
                409,
            )
            .said(
                "trainKv",
                [
                    ("arch", arch.to_string()),
                    ("kv", kv.to_string()),
                    ("slots", slots.to_string()),
                    ("version", version.unwrap_or("?").to_string()),
                ],
            ));
        }
        Ok(())
    }

    fn named(gpu: &Value, model: &str) -> bool {
        let name = Coerce::text(gpu.get("name"));
        name.strip_prefix("NVIDIA ").unwrap_or(&name).trim_start_matches("GeForce ") == model
    }
}

impl Train<'_> {
    pub(super) fn is_pack(&self) -> bool {
        CellRamPlan::basalt_weighs(self.app.runners.for_config(&self.fields).row())
    }
    fn pack_modes(&self, first: u32, other: u32) -> Result<&'static [&'static str], AppError> {
        let second = self
            .gpu(other)
            .ok_or_else(|| AppError::new("missing second GPU").said("trainMissingSecond", std::iter::empty::<(&str, &str)>()))?;
        if !PackPair::main_card(second) && !self.gpu(first).is_some_and(|g| PackPair::named(g, "RTX 5090")) {
            return Err(AppError::with_status("RTX 3090 needs RTX 5090 as primary GPU", 409)
                .said("trainAmpere", std::iter::empty::<(&str, &str)>()));
        }
        let version = self
            .version
            .as_deref()
            .ok_or_else(|| AppError::new("unknown build").said("trainBuild", std::iter::empty::<(&str, &str)>()))?;
        let host = self
            .host
            .as_ref()
            .ok_or_else(|| AppError::new("missing machine").said("trainMachine", std::iter::empty::<(&str, &str)>()))?;
        PackPair::confirmed(
            &self.engine,
            version,
            host,
            second,
            &Coerce::text(self.header.get("architecture")),
            PackPair::fp4(&self.fields),
        )
    }

    /// The group already holds the document lock. Resolve the installed version on that snapshot. `arch` is the architecture the model's file named when it
    /// was last read: nobody goes to its disk here (#793). While nobody has read it nothing is refused for it, and the start, which reads the file, says it.
    pub(crate) fn pack_pair_supported(
        app: &App,
        doc: &crate::store::base::Document,
        slot: &Value,
        config: &BuildFields,
        host: &Value,
        arch: Option<&str>,
    ) -> bool {
        let Ok(Some(pair)) = PackCards::read(config) else { return false };
        let Ok((engine, Some(version), _)) = Self::target(app, doc, slot) else { return false };
        if engine != RunnerRegistry::runner_id(config)
            || PinnedCard::written(config).is_some()
            || app.runners.for_config(config).row().one_card
        {
            return false;
        }
        let Some(boards) = host.get("gpus").and_then(Value::as_array) else { return false };
        let board = |number| boards.iter().find(|g| Coerce::str_of(g.get("index")).parse::<u32>() == Ok(number));
        let [a, b] = pair.cards;
        let (Some(first), Some(second)) = (board(a), board(b)) else { return false };
        if [first, second].iter().any(|gpu| gpu.get("available") == Some(&Value::Bool(false)))
            || !PackPair::main_card(first)
            || (!PackPair::main_card(second) && !PackPair::named(first, "RTX 5090"))
        {
            return false;
        }
        arch.is_none_or(|arch| {
            PackPair::confirmed(&engine, &version, host, second, arch, PackPair::fp4(config))
                .is_ok_and(|modes| modes.contains(&pair.mode.as_str()))
        })
    }

    /// The model file of a build of `config` on a pair of cards, whose engine takes only some models there (`pack_pair_supported`); none of any other.
    pub(crate) fn pair_file(app: &App, config: &Value) -> Option<String> {
        // Most builds lay out no cards, and are told apart before their fields are copied.
        config.get(Self::LAYOUT.name())?.get("cards")?;
        let config = BuildFields::of_value(config);
        let pack = CellRamPlan::basalt_weighs(app.runners.for_config(&config).row());
        (pack && matches!(PackCards::read(&config), Ok(Some(_)))).then(|| config.word(Field::MODEL_FILE))
    }

    /// The architecture the model file `rel` of the library names; empty for one that is not here, or names none. It asks the disk, which may hang.
    pub(crate) fn pack_arch(app: &App, rel: &str) -> String {
        let root = app.models_dir();
        if crate::models::part_index::PartIndex::safe(&root, rel).is_err() {
            return String::new();
        }
        Coerce::text(crate::models::headers::ModelHeader::of_path(app, &root.join(rel)).get("architecture"))
    }

    /// A single-card build with values still uses the same model adapter. Do not opt legacy slots into layout.
    pub(crate) fn check_pack_words(app: &App, body: &Value) -> Result<(), AppError> {
        let Some(config) = BuildFields::of_object(body.get("config")) else { return Ok(()) };
        if !CellRamPlan::basalt_weighs(app.runners.for_config(&config).row())
            || !body.get("values").and_then(Value::as_object).is_some_and(|v| !v.is_empty())
        {
            return Ok(());
        }
        let (_, version, id) = app.admin.read(|doc| Self::target(app, doc, body))?;
        let roles = BuildLine::of(app).aliases()?.roles.words_of(&BuildValues::of_slot(body)?, &id);
        if roles.word(rules::AliasRole::Parallel).is_some() || roles.word(rules::AliasRole::KvCache).is_some() {
            PackPair::flags(&Self::pack_arch(app, &config.word(Field::MODEL_FILE)), version.as_deref(), &roles)?;
        }
        Ok(())
    }

    pub(super) fn move_pack(&mut self, cards: Vec<u32>, change: &Value) -> Result<(), AppError> {
        let mode = change.get("mode");
        let shares = change.get("shares");
        match cards.as_slice() {
            [one] if mode.is_none() && shares.is_none() => {
                self.fields = PinnedCard::pin(&self.fields, *one);
                self.fields.put(Self::LAYOUT, json!({}));
            }
            [first, second] => {
                let mode = match mode {
                    None if self.version.as_deref() == Some("0.5.5") => "auto",
                    Some(Value::String(s)) => s,
                    _ => {
                        return Err(AppError::new("choose a supported pack GPU mode")
                            .said("trainPickMode", std::iter::empty::<(&str, &str)>()));
                    }
                };
                let mut layout = json!({"cards":[first,second],"mode":mode});
                if let Some(raw) = shares {
                    Coerce::put(&mut layout, "shares", json!(Self::shares(raw)?));
                }
                self.fields = PinnedCard::with_pin(&self.fields, None);
                self.fields.put(Self::LAYOUT, layout);
            }
            [] => return Err(self.needs_a_card()),
            _ => {
                return Err(AppError::with_status("pack needs one GPU, or a pair for mode and shares", 409)
                    .said("trainPackCount", std::iter::empty::<(&str, &str)>()));
            }
        }
        self.changes.push(json!({"kind":"model","cards":cards}));
        Ok(())
    }
    pub(super) fn check_pack(&self, cards: &[u32]) -> Result<(), AppError> {
        PackPair::flags(
            &Coerce::text(self.header.get("architecture")),
            self.version.as_deref(),
            &self.aliases.roles.words_of(&self.values, &self.id),
        )?;
        let pair = PackCards::read(&self.fields)?;
        if !cards.first().and_then(|n| self.gpu(*n)).is_some_and(PackPair::main_card) {
            return Err(AppError::with_status("the first GPU must be sm_120, e.g. RTX 5090", 409)
                .said("trainFirst", std::iter::empty::<(&str, &str)>()));
        }
        let Some(pair) = pair else { return Ok(()) };
        if PinnedCard::written(&self.fields).is_some() || self.app.runners.for_config(&self.fields).row().one_card {
            return Err(AppError::with_status("a single-card pin conflicts with this pair", 409)
                .said("trainPin", std::iter::empty::<(&str, &str)>()));
        }
        let [first, second] = pair.cards;
        let modes = self.pack_modes(first, second)?;
        if !modes.contains(&pair.mode.as_str()) {
            return Err(AppError::with_status(format!("this model and build support {modes:?} only"), 409)
                .said("trainModes", [("modes", modes.join(", "))]));
        }
        Ok(())
    }
    pub(super) fn pack_peer(&self) -> bool {
        self.is_pack() && self.fields.get(Self::LAYOUT).and_then(|v| v.get("mode")).is_some_and(|v| v == "peer")
    }
    pub(super) fn pack_layout(&self, cards: &[u32]) -> Result<Value, AppError> {
        let pair = PackCards::read(&self.fields)?;
        let mut choices = Vec::new();
        if let Some(&primary) = cards.first() {
            for &n in &self.machine {
                if n == primary {
                    continue;
                }
                choices.push(match self.pack_modes(primary, n) {
                    Ok(modes) => json!({"card":n,"modes":modes,"adjustable":modes!=["auto"]}),
                    Err(reason) => {
                        let mut choice = reason.answer();
                        Coerce::put(&mut choice, "card", json!(n));
                        Coerce::put(&mut choice, "reason", json!(reason.message));
                        choice
                    }
                });
            }
        }
        let modes = match cards {
            [a, b] => self.pack_modes(*a, *b)?,
            _ => &[],
        };
        Ok(json!({"cards":cards,"primary":cards.first(),"mode":pair.as_ref().map(|v|&v.mode),"shares":self.ratios()?,
            "modes":modes,"adjustable":!modes.is_empty() && modes!=["auto"],"version":self.version,"engine":self.engine,"partners":choices}))
    }
}
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod cases {
    use super::*;
    #[test]
    fn train_place_peer_needs_model_source_and_installed_confirmation() {
        let new = json!({"name":"RTX 5090"});
        let old = json!({"name":"RTX 3090"});
        let build = json!({"commit":PackPair::SOURCE,"peerAmpere":true});
        assert!(PackPair::main_card(&new) && !PackPair::main_card(&old));
        let modes = |arch, ver, installed, card| PackPair::modes(arch, ver, installed, card);
        assert_eq!(modes("deepseek41", "0.6.0", None, &new).unwrap_or_default(), ["peer"]);
        assert_eq!(modes("qwen4exp", "0.6.0", None, &new).unwrap_or_default(), ["peer", "split"]);
        assert_eq!(modes("glm5-next", "0.7.3", None, &new).unwrap_or_default(), ["peer"]);
        assert!(modes("inkling2", PackPair::PEER, Some(&build), &old).is_err());
        assert_eq!(modes("deepseek41", PackPair::PEER, Some(&build), &old).ok(), Some(["peer"].as_slice()));
        assert_eq!(modes("qwen4exp", PackPair::PEER, Some(&build), &new).ok(), Some(["peer", "split"].as_slice()));
        assert_eq!(modes("deepseek41", "0.5.5", None, &new).ok(), Some(["auto"].as_slice()));
        assert!(modes("gemma4", PackPair::PEER, Some(&build), &old).is_err());
        assert!(modes("deepseek41", "0.7.3", Some(&build), &old).is_err());
        assert!(PackPair::modes("deepseek41", PackPair::PEER, Some(&json!({"commit":PackPair::SOURCE})), &old).is_err());
        assert!(modes("deepseek41", PackPair::PEER, None, &old).is_err());
    }
}
