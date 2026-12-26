//! Ordered physical cards and the roles a particular release can use.
use super::*;
use crate::config::args::ProjectorSwitch;
use crate::config::draft_file::Speculation;
use crate::domain::aliases::{BuildValue, Destination};
use crate::domain::build_fields::CompanionCards;
use crate::domain::runner::Projector;
use rules::{AliasRole, CudaCards};

impl Train<'_> {
    pub(super) const LAYOUT: Field = CompanionCards::KEY;
    const DRAFT_FLAGS: &[&str] = &[
        "--spec-draft-ngl",
        "-ngld",
        "--gpu-layers-draft",
        "--n-gpu-layers-draft",
        "--device-draft",
        "--spec-draft-device",
        "-devd",
    ];
    const MODEL_FLAGS: &[&str] = &[
        "-ngl",
        "--gpu-layers",
        "--n-gpu-layers",
        "-dev",
        "--device",
        "--main-gpu",
        "-mg",
        "--tensor-split",
        "-ts",
        "--split-mode",
        "-sm",
        "--cards",
        "--gpu",
        "--gpu-share",
        "--gpu-mode",
    ];

    pub(super) fn set_role(&mut self, role: AliasRole, word: Option<String>) -> Result<(), AppError> {
        let holder = self.aliases.roles.holder(role).filter(|a| a.commands.contains_key(&self.id));
        match (holder, word) {
            (Some(a), Some(s)) => self.values.put(&a.id, BuildValue::Word(s)),
            (Some(a), None) => self.values.remove(&a.id),
            (None, None) => {}
            (None, Some(_)) => {
                return Err(AppError::with_status(format!("{} has no {} command", self.id, role.id()), 409)
                    .said("trainRole", [("id", self.id.as_str()), ("role", role.id())]));
            }
        }
        Ok(())
    }

    pub(super) fn model_cards(&self) -> Vec<u32> {
        let runner = self.app.runners.for_config(&self.fields);
        if runner.row().llama_config {
            if CudaCards::of(self.fields.as_map()).is_cpu() {
                return Vec::new();
            }
            let roles = self.aliases.roles.words_of(&self.values, &self.id);
            if let Some(cards) = CompanionCards::model(&self.fields, &roles) {
                return cards;
            }
        }
        // absent-ok: no named card to report for an unknown placement.
        runner.cards(&self.fields).on(&self.machine).unwrap_or_default()
    }

    fn supported(&self) -> &'static [&'static str] {
        self.app.runners.for_config(&self.fields).split_modes(self.version.as_deref())
    }
    pub(super) fn automatic(&self) -> bool {
        self.supported() == ["auto"]
    }
    fn command(&self, role: AliasRole) -> Option<&crate::domain::aliases::AliasCommand> {
        self.aliases.roles.holder(role)?.commands.get(&self.id)
    }
    fn modes(&self) -> Vec<&'static str> {
        if self.automatic() {
            return self.supported().to_vec();
        }
        let choices = self.command(AliasRole::GpuSplitMode).and_then(|c| c.choices());
        self.supported()
            .iter()
            .copied()
            .filter(|m| {
                self.command(AliasRole::PrimaryGpu).is_some() && choices.is_some_and(|words| words.iter().any(|word| word == m))
            })
            .collect()
    }
    fn requested_cards(change: &Value) -> Result<Vec<u32>, AppError> {
        if let Some(raw) = change.get("cards") {
            if change.get("card").is_some() || change.get("place").is_some_and(|p| p != "card") {
                return Err(AppError::new("cards cannot be combined with card or RAM"));
            }
            let cards: Vec<u32> =
                serde_json::from_value(raw.clone()).map_err(|_| AppError::new("cards must be physical GPU numbers"))?;
            if matches!(cards.as_slice(), [_]) || matches!(cards.as_slice(),[a,b] if a!=b) {
                return Ok(cards);
            }
            return Err(AppError::new("choose one or two distinct cards").said("trainCount", std::iter::empty::<(&str, &str)>()));
        }
        match Destination::read(change)? {
            Destination::Card(n) => Ok(vec![n]),
            Destination::Ram => Ok(Vec::new()),
            Destination::Layers => Err(AppError::new("a model needs a physical destination")),
            Destination::Ssd => Err(AppError::with_status("the main model cannot run on SSD", 409)
                .said("trainNoSsd", std::iter::empty::<(&str, &str)>())),
        }
    }

    fn split(&mut self, cards: &[u32], change: &Value) -> Result<(), AppError> {
        let mode = change.get("mode");
        let shares = change.get("shares");
        let auto = self.automatic();
        if cards.len() != 2 || auto {
            if mode.is_some() || shares.is_some() {
                return Err(AppError::with_status("manual mode and shares require two adjustable cards", 409)
                    .said("trainManual", std::iter::empty::<(&str, &str)>()));
            }
            self.set_role(AliasRole::GpuSplitMode, None)?;
            self.set_role(AliasRole::GpuSplitProportions, None)?;
        } else {
            let mode = mode.map_or(Some("layer"), Value::as_str).filter(|m| self.modes().contains(m)).ok_or_else(|| {
                AppError::with_status(format!("{} does not support this split mode", self.id), 409)
                    .said("trainSplit", [("id", self.id.as_str())])
            })?;
            let ratio = shares.map(Self::shares).transpose()?.map(|[a, b]| format!("{a},{b}"));
            self.set_role(AliasRole::GpuSplitMode, Some(mode.into()))?;
            self.set_role(AliasRole::GpuSplitProportions, ratio)?;
        }
        if !auto {
            let primary = cards.first().map(u32::to_string);
            if cards.len() == 2
                || self.aliases.roles.holder(AliasRole::PrimaryGpu).is_some_and(|a| a.commands.contains_key(&self.id))
            {
                self.set_role(AliasRole::PrimaryGpu, primary)?;
            }
        }
        Ok(())
    }

    pub(super) fn move_model(&mut self, change: &Value) -> Result<(), AppError> {
        let cards = Self::requested_cards(change)?;
        self.unled(Self::MODEL_FLAGS)?;
        for &card in &cards {
            self.available(card)?;
        }
        let same_boards = cards == self.model_cards();
        self.follow_layers(&cards)?;
        let follow = ["projector", "draft"].map(|kind| (kind, self.companion(kind)));
        let cpu_before = CudaCards::of(self.fields.as_map()).is_cpu();
        let runner = self.app.runners.for_config(&self.fields);
        let devices = cards.iter().map(|c| format!("CUDA{c}")).collect::<Vec<_>>().join(",");
        if self.is_pack() {
            return self.move_pack(cards, change);
        }
        if cards.len() == 2 && self.modes().is_empty() {
            let words = format!("{} {:?} has no confirmed two-card launch", self.engine, self.version);
            return Err(AppError::with_status(words, 409)
                .said("trainNoPair", [("engine", self.engine.as_str()), ("version", self.version.as_deref().unwrap_or("?"))]));
        }
        if runner.row().llama_config {
            let layers = if cards.is_empty() { "0" } else { "-1" };
            self.fields.put(Field::DEVICE, json!(devices));
            if !same_boards {
                self.fields.put(Field::N_GPU_LAYERS, json!(layers));
            }
        } else if cards.is_empty() {
            return Err(AppError::with_status(format!("{} requires a GPU", self.engine), 409)
                .said("trainGpu", [("engine", self.engine.as_str())]));
        } else if self.automatic() {
            self.fields.put(Field::STRATA_DEVICES, json!(devices));
        } else if let [card] = cards.as_slice() {
            self.fields = runner.on_card(&self.fields, *card).ok_or_else(|| {
                AppError::with_status("this engine cannot select a card", 409)
                    .said("trainChoose", std::iter::empty::<(&str, &str)>())
            })?;
        } else {
            return Err(AppError::with_status("unconfirmed card layout", 409)
                .said("trainUnconfirmed", std::iter::empty::<(&str, &str)>()));
        }
        self.split(&cards, change)?;
        if self.model_cards() != cards {
            return Err(AppError::with_status("runner did not preserve the requested GPU order", 409)
                .said("trainOrder", std::iter::empty::<(&str, &str)>()));
        }
        self.changes.push(json!({"kind":"model","cards":cards}));
        // Changing only the split does not move the model or reset either independent selector.
        if same_boards {
            return Ok(());
        }
        self.fields.put(Self::LAYOUT, json!({}));
        for (kind, now) in follow {
            if cpu_before && now == Some(Destination::Ram) && !cards.is_empty() {
                self.companion_to(kind, Destination::Ram)?;
            } else if matches!(now, Some(Destination::Card(_))) {
                self.companion_to(kind, cards.first().copied().map_or(Destination::Ram, Destination::Card))?;
            }
        }
        Ok(())
    }

    pub(super) fn companion(&self, kind: &str) -> Option<Destination> {
        let roles = self.aliases.roles.words_of(&self.values, &self.id);
        let runner = self.app.runners.for_config(&self.fields);
        if !runner.row().llama_config {
            return None;
        }
        let off = match kind {
            "projector" if !self.fields.word(Field::MMPROJ_FILE).is_empty() => {
                !ProjectorSwitch::of(&self.fields, &runner.own_switches()).on_card()
            }
            "draft" if Speculation::of(&roles, &self.fields).loads_a_draft() => roles.word(AliasRole::DraftLayers) == Some("0"),
            _ => return None,
        };
        let cards = self.model_cards();
        if off || cards.is_empty() {
            return Some(Destination::Ram);
        }
        let card = CompanionCards::selected(&self.fields, kind).or_else(|| cards.first().copied())?;
        Some(Destination::Card(card))
    }

    pub(super) fn move_companion(&mut self, change: &Value) -> Result<(), AppError> {
        let kind = Coerce::text(change.get("kind"));
        if self.companion(&kind).is_none() {
            return Err(AppError::with_status(format!("{} has no active {kind}", self.id), 409)
                .said("trainInactive", [("id", self.id.as_str()), ("kind", kind.as_str())]));
        }
        self.companion_to(&kind, Destination::read(change)?)
    }

    fn companion_to(&mut self, kind: &str, at: Destination) -> Result<(), AppError> {
        let mut layout = self.fields.get(Self::LAYOUT).cloned().unwrap_or_else(|| json!({}));
        Coerce::take(&mut layout, kind);
        let gpu = match at {
            Destination::Ssd | Destination::Layers => {
                return Err(AppError::with_status(format!("{kind} must be loaded at startup"), 409)
                    .said("trainStartup", [("kind", kind)]));
            }
            Destination::Ram => false,
            Destination::Card(n) => {
                self.available(n)?;
                let cards = self.model_cards();
                if cards.is_empty() || (kind == "projector" && !cards.contains(&n)) {
                    return Err(AppError::with_status(format!("{kind} needs model layers on GPU {n}"), 409)
                        .said("trainNeedsGpu", [("kind", kind.to_owned()), ("card", n.to_string())]));
                }
                if cards.as_slice() != [n] {
                    self.selector(kind, n)?;
                    Coerce::put(&mut layout, kind, json!(n));
                }
                true
            }
        };
        if kind == "projector" {
            Projector::into_memory(&self.fields)?;
            self.fields.put(Field::OFFLOAD_MMPROJ, json!(if gpu { "1" } else { "0" }));
        } else {
            self.unled(Self::DRAFT_FLAGS)?;
            if self.command(AliasRole::DraftDevice).is_some() {
                self.set_role(AliasRole::DraftDevice, layout.get("draft").and_then(Value::as_u64).map(|n| n.to_string()))?;
            }
            self.set_role(AliasRole::DraftLayers, Some(if gpu { "999" } else { "0" }.into()))?;
        }
        self.fields.put(Self::LAYOUT, layout);
        self.changes.push(json!({"kind":kind,"to":at.json()}));
        Ok(())
    }

    fn selector(&self, kind: &str, card: u32) -> Result<(), AppError> {
        self.available(card)?;
        let boards = self.model_cards();
        if !self.supported().contains(&"tensor")
            || boards.is_empty()
            || (!boards.contains(&card) && (kind == "projector" || boards.len() > 1))
        {
            return Err(AppError::with_status(format!("{} cannot select GPU {card} for {kind}", self.id), 409)
                .said("trainSelector", [("id", self.id.clone()), ("card", card.to_string()), ("kind", kind.to_owned())]));
        }
        Ok(())
    }

    pub(super) fn ratios(&self) -> Result<Option<[f64; 2]>, AppError> {
        let roles = self.aliases.roles.words_of(&self.values, &self.id);
        if self.is_pack() {
            return Ok(crate::domain::build_fields::PackCards::read(&self.fields)?.and_then(|p| p.shares));
        }
        let Some(raw) = roles.word(AliasRole::GpuSplitProportions) else { return Ok(None) };
        let numbers = raw.split(',').map(|s| s.trim().parse::<f64>().ok()).collect::<Option<Vec<_>>>();
        Self::shares(&json!(numbers)).map(Some)
    }

    fn check_layer_count(&self) -> Result<(), AppError> {
        let layers = self.fields.word(Field::N_GPU_LAYERS);
        if matches!(layers.as_str(), "" | "auto" | "max" | "all" | "-1" | "0")
            || layers.parse::<u32>().is_ok_and(|n| n > 0 && n <= i32::MAX as u32)
        {
            return Ok(());
        }
        Err(AppError::new("invalid model GPU layer count").said("trainLayerCount", std::iter::empty::<(&str, &str)>()))
    }

    pub(super) fn check_layout(&self) -> Result<(), AppError> {
        let layout = self.fields.get(Self::LAYOUT).ok_or_else(|| AppError::new("placement needs a layout"))?;
        self.unled(Self::MODEL_FLAGS)?;
        let cards = self.model_cards();
        let runner = self.app.runners.for_config(&self.fields);
        if runner.row().llama_config {
            self.check_layer_count()?;
            self.unled(&["--no-kv-offload", "-nkvo", "--kv-offload", "-kvo"])?;
            if self.companion("projector").is_some() {
                Projector::unled(&self.fields)?;
            }
            if self.companion("draft").is_some() {
                self.unled(Self::DRAFT_FLAGS)?;
            }
            if !CudaCards::of(self.fields.as_map()).is_cpu()
                && CudaCards::named_boards(&self.fields.word(Field::DEVICE)).is_none()
            {
                return Err(AppError::new("placement requires explicit model GPUs")
                    .said("trainExplicit", std::iter::empty::<(&str, &str)>()));
            }
            if crate::domain::runner::RunCards::pinned(&self.fields).is_some() {
                return Err(AppError::with_status("ENV already controls CUDA_VISIBLE_DEVICES", 409)
                    .said("trainEnv", std::iter::empty::<(&str, &str)>()));
            }
        }
        for &n in &cards {
            self.available(n)?;
        }
        if self.is_pack() {
            return self.check_pack(&cards);
        }
        if cards.len() > 2 || (cards.len() == 2 && self.modes().is_empty()) {
            return Err(AppError::with_status(format!("unsupported card count on {}", self.id), 409)
                .said("trainCountId", [("id", self.id.as_str())]));
        }
        let roles = self.aliases.roles.words_of(&self.values, &self.id);
        let mode = roles.word(AliasRole::GpuSplitMode);
        if let [primary, _] = cards.as_slice()
            && !self.automatic()
        {
            if roles.word(AliasRole::PrimaryGpu) != Some(primary.to_string().as_str())
                || !mode.is_some_and(|m| self.modes().contains(&m))
            {
                return Err(AppError::with_status("incompatible split mode or primary GPU", 409)
                    .said("trainBadSplit", std::iter::empty::<(&str, &str)>()));
            }
            self.ratios()?;
        } else if mode.is_some_and(|mode| mode != "none" || cards.len() != 1 || !runner.row().llama_config)
            || roles.word(AliasRole::GpuSplitProportions).is_some()
        {
            return Err(AppError::with_status("split mode or ratio without two adjustable GPUs", 409)
                .said("trainManual", std::iter::empty::<(&str, &str)>()));
        } else if let Some(said) = roles.word(AliasRole::PrimaryGpu)
            && said.parse::<u32>().ok().as_ref() != cards.first()
        {
            return Err(AppError::with_status("primary GPU differs from the selected card", 409)
                .said("trainPrimary", std::iter::empty::<(&str, &str)>()));
        }
        self.check_companions(layout, roles.word(AliasRole::DraftDevice))
    }

    fn check_companions(&self, layout: &Value, selected: Option<&str>) -> Result<(), AppError> {
        if let Some(card) = selected
            && !card.parse::<u64>().is_ok_and(|n| layout.get("draft").and_then(Value::as_u64) == Some(n))
        {
            return Err(AppError::with_status("draft-device differs from the draft selector", 409)
                .said("trainDraftMismatch", std::iter::empty::<(&str, &str)>()));
        }
        for (kind, raw) in layout.as_object().ok_or_else(|| AppError::new("invalid trainLayout"))? {
            let card =
                raw.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or_else(|| AppError::new("invalid companion selector"))?;
            if self.companion(kind) != Some(Destination::Card(card)) {
                return Err(AppError::with_status(format!("inactive {kind} on GPU {card}"), 409)
                    .said("trainInactiveGpu", [("kind", kind.clone()), ("card", card.to_string())]));
            }
            self.selector(kind, card)?;
        }
        Ok(())
    }

    pub(super) fn layout(&self) -> Result<Value, AppError> {
        let roles = self.aliases.roles.words_of(&self.values, &self.id);
        let cards = self.model_cards();
        if self.is_pack() {
            return self.pack_layout(&cards);
        }
        let mode = roles.word(AliasRole::GpuSplitMode);
        let ratios = if cards.len() == 2 { self.ratios()? } else { None };
        Ok(json!({"cards":cards,"primary":cards.first(),"mode":mode,"shares":ratios,
            "modes":self.modes(),"adjustable":!self.modes().is_empty() && !self.automatic() && self.command(AliasRole::GpuSplitProportions).is_some(),"version":self.version,"engine":self.engine,
            "projector":self.companion("projector").map(Destination::json),"draft":self.companion("draft").map(Destination::json)}))
    }
}
