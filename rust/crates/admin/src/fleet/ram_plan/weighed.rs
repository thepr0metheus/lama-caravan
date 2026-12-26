//! What a start's files weigh, as the runner's promise and the need read them: the draft a start loads, and the promise itself with the
//! loading mode the start carries (#502) — the reading of the files apart from the arithmetic of the machine (`ram_plan.rs`).

use super::part_places::PartPlaces;
use super::{CellRamPlan, PlannedCell};
use crate::app::App;
use crate::config::args::LlamaArgs;
use crate::config::builder::{FileSizes, FoundFiles};
use crate::config::draft_file::Speculation;
use crate::domain::aliases::{BuildRoles, RoleWriter};
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use crate::domain::engine_ids::EngineIds;
use crate::domain::runner::{RunnerRegistry, RunnerRow};
use crate::fleet::model_cache::ModelCache;
use crate::models::basalt_header::BasaltHeader;
use crate::models::headers::ModelHeader;
use crate::models::locator::SplitParts;
use rules::{AliasRole, BasaltMemory, CacheRam, Coerce, DraftPart, LlamaMemory, MemoryNeed, NeedFit, RoleWords};
use serde_json::{Value, json};
use std::path::Path;

impl CellRamPlan {
    /// First start without memory measurements for an engine ID with custom `launch` (#719): never guessed as llama.cpp
    /// and never blocked in `ram_plan` before a first run records real figures.
    pub(super) fn custom_launch_by_id(app: &App, id: &str) -> Option<Value> {
        let row = app.admin.read(|doc| EngineIds::find(doc, &app.runners, id)).ok().flatten().filter(|r| r.launch.is_some())?;
        Some(Self::unmeasured_custom(row.engine.as_deref().unwrap_or(id)))
    }

    /// Unmeasured custom-launch fallback when `config` names an unknown engine backed by a custom-launch engine ID.
    pub(super) fn custom_launch_for_config(app: &App, config: &BuildFields) -> Option<Value> {
        let runner_id = RunnerRegistry::runner_id(config);
        if app.runners.knows(&runner_id) {
            return None;
        }
        let has_custom = app.admin.read(|doc| {
            EngineIds::rows(doc, &app.runners).ok().is_some_and(|rows| {
                rows.iter().any(|r| r.launch.is_some() && r.engine.as_deref().is_some_and(|e| e.eq_ignore_ascii_case(&runner_id)))
            })
        });
        has_custom.then(|| Self::unmeasured_custom(&runner_id))
    }

    fn unmeasured_custom(runner: &str) -> Value {
        json!({
            "runner": runner,
            "ram": null,
            "need": null,
            "headroomMiB": Self::HEADROOM_MIB,
            "ceiling": null,
            "needVsBound": {"said": NeedFit::NeedUnweighed.word()},
        })
    }

    pub(super) fn partial_estimate(row: &RunnerRow, need: &MemoryNeed, header: &Value) -> bool {
        (!need.measured() && Self::basalt_weighs(row))
            || (row.llama_config
                && header.get("expertPrefixBytes").is_some_and(Value::is_null)
                && header.get("expertCount").and_then(Value::as_u64) != Some(0))
    }

    /// A partial measurement can prove a shortfall, never a fit.
    pub(super) fn advice_fit(bound: &rules::ScopeBound, need: &MemoryNeed, partial: bool) -> Value {
        let fit = Self::need_vs_bound(bound, Some(need));
        if partial && fit.get("said") == Some(&json!("fits")) { Self::need_vs_bound(bound, None) } else { fit }
    }

    /// A selected model or draft can be weighed with edited masks without rereading its tensor directory.
    pub(super) fn role_header(app: &App, path: &Path, config: Option<&BuildFields>) -> Value {
        let mut meta = ModelHeader::of_whole(app, path);
        let root = app.models_dir();
        let Some(rel) = path.strip_prefix(root).ok().and_then(Path::to_str) else {
            return meta;
        };
        let Ok(aliases) = crate::fleet::build_line::BuildLine::of(app).aliases() else {
            return meta;
        };
        let index = std::cell::LazyCell::new(|| crate::models::part_index::PartIndex::for_plan(app, rel));
        let roles: &[AliasRole] = match app.runners.weight_formats().of_name(rel) {
            Some(rules::WeightFormats::OWN) => &rules::PartSizes::GGUF,
            Some(_) => &[AliasRole::ExpertsInRamGib],
            None => return meta,
        };
        for &role in roles {
            let Some(part) = aliases.roles.holder(role).and_then(|a| a.part.as_ref()) else { continue };
            let bytes = index.as_ref().and_then(|i| i.union(&[part]).get("bytes").and_then(Value::as_u64));
            rules::PartSizes::set(&mut meta, role, bytes);
            let Some(cfg) = config.filter(|_| role == AliasRole::ExpertLayersInRam) else { continue };
            let layers = crate::domain::runner::LlamaLayers::of(
                cfg,
                &BuildRoles::of(app.runners.for_config(cfg).row(), cfg).words(),
                &meta,
            );
            if layers.selects() && (layers.prefix().is_none() || meta.get("blockCount").and_then(Value::as_u64).is_some()) {
                let selected = |layers: &crate::domain::runner::LlamaLayers| {
                    index.as_ref()?.selection(&[(part, Some(layers))]).get("bytes").and_then(Value::as_u64)
                };
                let size = selected(&layers);
                Coerce::put(&mut meta, "expertPrefixBytes", json!(size));
                if size.is_none() && bytes.is_some() {
                    let budget = layers.for_reserve();
                    if budget.selects() {
                        Coerce::put(&mut meta, "expertReserveBytes", json!(selected(&budget)));
                    }
                }
            }
        }
        meta
    }

    /// The roles the need of an engine that keeps a conversation cache and no rule of its own is weighed by: Strata's.
    const CACHE_ROLES: [AliasRole; 1] = [AliasRole::CacheRam];

    /// The roles the need of a start of the engine of `row` saying `roles` is weighed by (`need`) that no alias holds (#650 step 2):
    /// weighed as an empty field, and said so by name. llama.cpp's, Basalt's, the conversation cache of an engine that keeps one; an
    /// engine whose promise alone is its need weighs none.
    pub(super) fn unheld_roles(row: &RunnerRow, roles: &RoleWords) -> Vec<AliasRole> {
        let weighed: &[AliasRole] = if Self::basalt_weighs(row) {
            &BasaltMemory::ROLES
        } else if row.llama_config {
            &LlamaMemory::ROLES
        } else if row.weighs_conversation_cache() {
            &Self::CACHE_ROLES
        } else {
            &[]
        };
        roles.unheld(weighed)
    }

    /// What a start carries of its machine's memory: the runner's promise, and beside it the whole of what the start will hold while
    /// it works (`ram.need`) — the scout sizes the scope the assembly runs under by that sum, so a cell cannot be drawn at one size
    /// on the form and squeezed at another on its machine (issue #189). `host_id`/`host`: the machine the start goes to and its last
    /// report — the spare an engine sizes its own tiers from is read of it, as the form reads it (issue #203 step A2.1); `cell`: the
    /// cell the start starts, set aside by its id as the form sets it aside. `None`: the runner keeps nothing of itself in memory, and
    /// there is no finite cache budget to size the scope by either.
    pub(crate) fn carried(
        app: &App,
        config: &BuildFields,
        found: &FoundFiles,
        promise: Option<Value>,
        host_id: &str,
        host: Option<&Value>,
        cell: &PlannedCell,
    ) -> Option<Value> {
        let spare = Self::bound(app, host_id, host, config, cell).spare_mib();
        let effective = Self::cache_override(app, config);
        // absent-ok: the same last field as the form reads.
        let config = effective.as_ref().unwrap_or(config);
        let need = Self::planned_need(app, config, found, promise.as_ref(), spare)?;
        Some(Self::payload(promise, &need))
    }

    pub(super) fn payload(promise: Option<Value>, need: &MemoryNeed) -> Value {
        // absent-ok: the cache alone needs a payload without a promise of model weights.
        let mut ram = promise.unwrap_or_else(|| json!({}));
        Coerce::put(&mut ram, "need", need.to_json());
        ram
    }

    /// A model that fits the cards has no promise of weights. Keep that absence, but still size the
    /// scope for the RAM cache (#660). Do not invent host KV or buffers for an all-card plan.
    pub(super) fn planned_need(
        app: &App,
        config: &BuildFields,
        found: &FoundFiles,
        promise: Option<&Value>,
        spare: Option<f64>,
    ) -> Option<MemoryNeed> {
        let llama = app.runners.for_config(config).row().llama_config;
        if promise.is_some() {
            return Some(Self::need(app, config, found, Self::promised_mib(promise), spare));
        }
        if !llama || found.sizes().get(Field::MODEL_FILE.name()).is_none_or(|size| *size <= 0) {
            return None;
        }
        let roles = BuildRoles::of(app.runners.for_config(config).row(), config).words();
        let budget = CacheRam::of(&roles).budget_mib().filter(|mib| *mib > 0.)?;
        Some(MemoryNeed { cache_mib: Some(budget), ..MemoryNeed::default() })
    }

    /// EXTRA_ARGS follows field flags in LlamaArgs. The last spelling wins, including a short or joined flag: the role `cache-ram`
    /// takes its word. A build with no place for the role is weighed by its words as they are.
    pub(super) fn cache_override(app: &App, config: &BuildFields) -> Option<BuildFields> {
        let row = app.runners.for_config(config).row();
        if !row.llama_config {
            return None;
        }
        let words = crate::config::shell::ShellSplit::words(&config.word(Field::EXTRA_ARGS));
        for (index, word) in words.iter().enumerate().rev() {
            let (flag, joined) = word.split_once('=').map_or((word.as_str(), None), |(flag, v)| (flag, Some(v)));
            if matches!(flag, "--cache-ram" | "-cram") {
                let value = joined.or_else(|| words.get(index + 1).map(String::as_str))?;
                let mut effective = config.clone();
                RoleWriter::of(row, &mut effective).set(AliasRole::CacheRam, Some(value)).ok()?;
                return Some(effective);
            }
        }
        None
    }

    /// The draft this start loads, as far as the need weighs it: `None` where the builder loads none — the same `Speculation` the
    /// builder matches on to push `--model-draft`, so a draft is never loaded by one rule and weighed by another.
    pub(super) fn draft(app: &App, config: &BuildFields, found: &FoundFiles) -> Option<DraftPart> {
        let roles = BuildRoles::of(app.runners.for_config(config).row(), config).words();
        if !Speculation::of(&roles, config).loads_a_draft() {
            return None;
        }
        let at = found.get(Field::SPEC_DRAFT_MODEL_FILE.name()).filter(|at| !at.path.is_empty());
        let sizes = found.sizes();
        // absent-ok: a draft the controller has no file for has no weight to say, which the need keeps unknown rather than nought.
        let size = at.and_then(|_| sizes.get(Field::SPEC_DRAFT_MODEL_FILE.name())).map(|bytes| *bytes as f64 / Self::MIB);
        let meta = at.map_or_else(|| json!({}), |at| Self::role_header(app, Path::new(&at.path), None));
        // absent-ok: no word is the builder's own default, said below.
        let layers = roles.word(AliasRole::DraftLayers).unwrap_or_default().to_string();
        Some(DraftPart {
            size_mib: size.filter(|bytes| *bytes > 0.0),
            layers: Coerce::float_or_zero(meta.get("blockCount")),
            expert_bytes: Coerce::float_or_zero(rules::PartSizes::read(&meta, AliasRole::ExpertLayersInRam)),
            expert_count: Coerce::float_or_zero(meta.get("expertCount")),
            // The word the start will carry: `--gpu-layers-draft` of an empty field is the builder's own default.
            gpu_layers: if layers.is_empty() { Speculation::EVERY_LAYER.to_string() } else { layers },
            cpu_moe: Speculation::draft_cpu_moe(&roles),
        })
    }

    /// What a cell of this config promises to keep in its machine's memory, by its runner's own rule (`Runner::ram_reservation`): what
    /// `/api/cell-ram-plan` answers for the form's scale, and what a start sends the scout — one reading, so the scout refuses a start by the
    /// figure the page showed. `None`: the runner promises nothing it can weigh. `gpus`: the cards of the machine it starts on as its scout
    /// reported them, `None` where no report was had at all; `host`: that machine's last report, `None` where none was had.
    ///
    /// The runner weighs the config with the loading mode the start will carry in the role `load-mode` (`LlamaArgs::load_mode_of`,
    /// #502): a model read over the network — a library file, or a machine whose cache is off, as the start itself decides
    /// (`server_part`) — is never mapped, and what llama.cpp reads lazily from a map it then reads whole.
    pub fn promise(
        app: &App,
        config: &BuildFields,
        found: &FoundFiles,
        host: Option<&Value>,
        gpus: Option<&[Value]>,
    ) -> Option<Value> {
        let weighed = Self::weighed_config(app, config, found, host);
        Self::promise_with_header(app, &weighed, &found.sizes(), gpus, &Self::weight_header(app, found, Some(config)))
    }

    /// `config` with the loading mode its start carries in the role `load-mode`. An engine with no place for the role starts with
    /// no mode of the caravan's, and is weighed as it is.
    pub(super) fn weighed_config(app: &App, config: &BuildFields, found: &FoundFiles, host: Option<&Value>) -> BuildFields {
        let over_network = found.over_network() || host.is_some_and(ModelCache::reads_over_network);
        let mut weighed = config.clone();
        let mode = LlamaArgs::load_mode_of(config, over_network);
        let _no_place = RoleWriter::of(app.runners.for_config(config).row(), &mut weighed).set(AliasRole::LoadMode, Some(&mode));
        weighed
    }

    pub(super) fn promise_with_header(
        app: &App,
        weighed: &BuildFields,
        sizes: &FileSizes,
        gpus: Option<&[Value]>,
        header: &Value,
    ) -> Option<Value> {
        app.runners.for_config(weighed).ram_reservation(weighed, sizes, gpus, header).filter(|said| Coerce::truthy(Some(said)))
    }

    /// No part of an incomplete set is a whole measurement.
    pub(super) fn weight_parts(
        runner: &RunnerRow,
        found: &FoundFiles,
        header: &Value,
        places: &PartPlaces<'_>,
        form: Option<super::part_places::WeightForm<'_>>,
    ) -> Vec<Value> {
        let Some(model) = found.get(Field::MODEL_FILE.name()) else {
            return Vec::new();
        };
        if !runner.uses_llama_ram() || (SplitParts::of(&model.rel).is_some() && header.get("wholeBytes").is_none()) {
            return Vec::new();
        }
        places.weights(form)
    }
    /// What the model's own header says, where this controller finds the file — the words `ModelHeader::runtime_meta` gives, which
    /// are the words the form's chips are drawn from, weighed over every part of a model in parts (`ModelHeader::of_whole`, #502).
    /// A file it does not find says nothing, and weighs nothing. For a `.basalt` pack
    /// the table's own section bytes come along under `sections`: the pack's sizes are the rule its RAM need is weighed by (issue #203),
    /// and they are asked of the reader here, at the form and the start, where the path is known — the listing and the library speak
    /// without them.
    pub(super) fn weight_header(app: &App, found: &FoundFiles, config: Option<&BuildFields>) -> Value {
        let Some(at) = found.get(Field::MODEL_FILE.name()).filter(|at| !at.path.is_empty()) else {
            return json!({});
        };
        let path = Path::new(&at.path);
        // The model whole, every part of it (#502): a rule that weighs the first part of a model in parts weighs a part of the model.
        let mut meta = Self::role_header(app, path, config);
        if app.runners.package_formats().of_name(&at.rel).is_some_and(|format| format != rules::WeightFormats::OWN)
            && let Some(sections) = BasaltHeader::sections(path)
        {
            Coerce::put(&mut meta, "sections", serde_json::to_value(sections).unwrap_or_default()); // absent-ok: a table of no sizes says no parts, as no table does
        }
        meta
    }

    pub(super) fn describe_roles(app: &App, settings: &BuildFields, answer: &mut Value) {
        let row = app.runners.for_config(settings).row();
        let roles = BuildRoles::of(row, settings).words();
        if row.llama_config && CacheRam::of(&roles) == CacheRam::Unlimited {
            Coerce::put(answer, "cacheUnlimited", json!(true));
        }
        let unheld = Self::unheld_roles(row, &roles);
        if !unheld.is_empty() {
            Coerce::put(answer, "rolesUnheld", json!(unheld.iter().map(|role| role.id()).collect::<Vec<_>>()));
        }
    }
}
