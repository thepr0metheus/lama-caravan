//! The 98 ready aliases and 12 groups (`contract/ready_aliases.json`, issue #648 step 4, plan #627 step B4), shared by the one-time
//! migration (`AliasesMove`) and the empty-caravan loader (`POST /api/aliases/ready`).

use super::{AliasCommand, AliasCommandRule, AliasIdMint, AliasRecord, AliasTemplate, Aliases, ValueNotes};
use crate::domain::engine_ids::{EngineIdRow, EngineIds};
use crate::domain::param_entries::ParamEntries;
use crate::domain::runner::RunnerRegistry;
use crate::store::base::Document;
use rules::{AliasRole, AppError, Coerce};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// Language used when materializing single-language alias and group names from `contract/ready_aliases.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AliasesLang {
    /// Russian (`ru`), the default for migrating existing deployments (`CARAVAN_ALIASES_LANG=ru` or unset).
    #[default]
    Ru,
    /// English (`en`), used by `POST /api/aliases/ready` and when `CARAVAN_ALIASES_LANG=en`.
    En,
}

impl AliasesLang {
    /// Parse `CARAVAN_ALIASES_LANG` (`"en"` -> `En`, `"ru"` or unset/other -> `Ru`).
    pub fn from_env_value(raw: Option<&str>) -> Self {
        match raw.map(Coerce::strip) {
            Some(v) if v.eq_ignore_ascii_case("en") => Self::En,
            _ => Self::Ru,
        }
    }
}

/// One of the 12 default groups in `contract/ready_aliases.json`.
#[derive(Debug, Clone)]
pub struct ReadyGroupRow {
    /// Group key (`tabContext`, `tabMemory`, …).
    pub id: String,
    name_en: String,
    name_ru: String,
}

impl ReadyGroupRow {
    /// Display name in `lang`.
    pub fn name(&self, lang: AliasesLang) -> &str {
        match lang {
            AliasesLang::En => &self.name_en,
            AliasesLang::Ru => &self.name_ru,
        }
    }
}

/// One of the 98 ready aliases in `contract/ready_aliases.json`.
#[derive(Debug, Clone)]
pub struct ReadyAliasRow {
    /// Dictionary key (`context`, `all-experts-in-ram`, …).
    pub key: String,
    /// Default group key.
    pub group: String,
    /// Default 1-based place in `group`.
    pub place: i64,
    /// Optional system role assigned to this ready alias.
    pub role: Option<AliasRole>,
    name_en: String,
    name_ru: String,
    comment_en: String,
    comment_ru: String,
    /// Value template and constraints.
    pub template: AliasTemplate,
    /// Select tensors or sections independently of the scalar command.
    pub part: Option<super::AliasPart>,
    /// Commands keyed by catalog engine ID (`llama-server`, `vllm`, …).
    pub engine_commands: BTreeMap<String, Value>,
}

impl ReadyAliasRow {
    /// Display name in `lang`.
    pub fn name(&self, lang: AliasesLang) -> &str {
        match lang {
            AliasesLang::En => &self.name_en,
            AliasesLang::Ru => &self.name_ru,
        }
    }

    /// Mandatory comment description in `lang`.
    pub fn comment(&self, lang: AliasesLang) -> &str {
        match lang {
            AliasesLang::En => &self.comment_en,
            AliasesLang::Ru => &self.comment_ru,
        }
    }
}

/// Parsed `contract/ready_aliases.json`.
pub struct ReadyAliasesTable {
    groups: Vec<ReadyGroupRow>,
    extra_groups: BTreeMap<String, (String, String)>,
    aliases: Vec<ReadyAliasRow>,
}

impl ReadyAliasesTable {
    /// `contract/ready_aliases.json`, built into `admin`.
    pub const SOURCE: &'static str = include_str!("../../../../../../contract/ready_aliases.json");

    /// Parse the built-in table.
    pub fn get() -> Result<Self, AppError> {
        let doc: Value =
            serde_json::from_str(Self::SOURCE).map_err(|e| AppError::new(format!("ready_aliases.json unreadable: {e}")))?;
        let groups_raw =
            doc.get("groups").and_then(Value::as_array).ok_or_else(|| AppError::new("ready_aliases.json missing groups"))?;
        let mut groups = Vec::with_capacity(groups_raw.len());
        for g in groups_raw {
            let id = Self::req_str(g, "id")?;
            let names = g.get("name").ok_or_else(|| AppError::new("group missing name"))?;
            groups.push(ReadyGroupRow { id, name_en: Self::req_str(names, "en")?, name_ru: Self::req_str(names, "ru")? });
        }
        let mut extra_groups = BTreeMap::new();
        for (gid, names) in doc.get("extraGroups").and_then(Value::as_object).into_iter().flatten() {
            extra_groups.insert(gid.clone(), (Self::req_str(names, "en")?, Self::req_str(names, "ru")?));
        }
        let rows_raw =
            doc.get("aliases").and_then(Value::as_array).ok_or_else(|| AppError::new("ready_aliases.json missing aliases"))?;
        let aliases = rows_raw.iter().map(Self::parse_alias_row).collect::<Result<Vec<_>, _>>()?;
        Ok(Self { groups, extra_groups, aliases })
    }

    fn req_str(obj: &Value, key: &str) -> Result<String, AppError> {
        obj.get(key)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .ok_or_else(|| AppError::new(format!("ready_aliases.json missing {key}")))
    }

    fn parse_alias_row(raw: &Value) -> Result<ReadyAliasRow, AppError> {
        let key = Self::req_str(raw, "key")?;
        let group = Self::req_str(raw, "group")?;
        let place = raw.get("place").and_then(Value::as_i64).ok_or_else(|| AppError::new("ready alias missing place"))?;
        let role = Aliases::parse_role_field(raw.get("role"))?;
        let names = raw.get("name").ok_or_else(|| AppError::new("ready alias missing name"))?;
        let comments = raw.get("comment").ok_or_else(|| AppError::new("ready alias missing comment"))?;
        let template = AliasTemplate::read(raw.get("template"))?;
        let cmds_obj = raw
            .get("commands")
            .and_then(Value::as_object)
            .ok_or_else(|| AppError::new("ready alias commands must be an object"))?;
        let engine_commands = cmds_obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        Ok(ReadyAliasRow {
            key,
            group,
            place,
            role,
            name_en: Self::req_str(names, "en")?,
            name_ru: Self::req_str(names, "ru")?,
            comment_en: Self::req_str(comments, "en")?,
            comment_ru: Self::req_str(comments, "ru")?,
            part: super::AliasPart::read(raw.get("part"), &template)?,
            template,
            engine_commands,
        })
    }

    /// The 12 groups in default order.
    pub fn groups(&self) -> &[ReadyGroupRow] {
        &self.groups
    }

    /// Literal group name in `lang` for any of the 12 default groups or `extraGroups` (`tabBasics`).
    pub fn group_label(&self, id: &str, lang: AliasesLang) -> Option<&str> {
        if let Some(found) = self.groups.iter().find(|g| g.id == id) {
            return Some(found.name(lang));
        }
        self.extra_groups.get(id).map(|(en, ru)| match lang {
            AliasesLang::En => en.as_str(),
            AliasesLang::Ru => ru.as_str(),
        })
    }

    /// All 98 ready aliases in default order.
    pub fn aliases(&self) -> &[ReadyAliasRow] {
        &self.aliases
    }

    /// Look up a ready alias by its dictionary key.
    pub fn by_key(&self, key: &str) -> Option<&ReadyAliasRow> {
        self.aliases.iter().find(|r| r.key == key)
    }

    /// Expand per-engine commands (`"llama-server" -> cmd`) into every matching `engineId` (`E1`, `E2`, …) of that engine.
    pub fn commands_for_engine_ids(
        row: &ReadyAliasRow,
        template: &AliasTemplate,
        engine_ids: &[EngineIdRow],
        registry: &RunnerRegistry,
    ) -> Result<BTreeMap<String, AliasCommand>, AppError> {
        let mut out = BTreeMap::new();
        for eid_row in engine_ids {
            let Some(eng) = eid_row.engine.as_deref() else {
                continue;
            };
            let Some(raw_cmd) = row.engine_commands.get(eng) else {
                continue;
            };
            let parsed = AliasCommandRule::for_alias(raw_cmd, template, row.part.as_ref(), registry, &eid_row.number, Some(eng))?;
            out.insert(eid_row.number.clone(), parsed);
        }
        Ok(out)
    }
}

impl Aliases {
    /// Load the 98 ready aliases and 12 groups in English into an empty caravan (`POST /api/aliases/ready`, admin).
    pub fn ready(doc: &mut Document, registry: &RunnerRegistry, mint: &AliasIdMint) -> Result<Value, AppError> {
        if doc.get("paramEntries").and_then(Value::as_object).is_some_and(|e| !e.is_empty()) {
            return Err(AppError::with_status("ready aliases can only be loaded into an empty caravan", 409));
        }
        let table = ReadyAliasesTable::get()?;
        let engine_ids = EngineIds::rows(doc, registry)?;
        Self::install_ready_groups(doc, &table, AliasesLang::En);
        ParamEntries::section(doc, "paramEntries")?;
        for row in table.aliases() {
            let id = mint.next(doc)?;
            let commands = ReadyAliasesTable::commands_for_engine_ids(row, &row.template, &engine_ids, registry)?;
            if let Some(role) = row.role {
                Self::check_role_fit(role, &row.template, &commands)?;
            }
            let rec = AliasRecord {
                id: id.clone(),
                name: row.name(AliasesLang::En).to_string(),
                comment: row.comment(AliasesLang::En).to_string(),
                group: row.group.clone(),
                place: row.place,
                role: row.role,
                template: row.template.clone(),
                commands,
                part: row.part.clone(),
                notes: ValueNotes::none(),
                was: None,
            };
            ParamEntries::section(doc, "paramEntries")?.insert(id, rec.json());
        }
        let mut out = Self::list(doc, registry)?;
        Coerce::put(&mut out, "added", json!(table.aliases().len()));
        Ok(out)
    }

    pub(super) fn install_ready_groups(doc: &mut Document, table: &ReadyAliasesTable, lang: AliasesLang) {
        let mut groups_map = Map::new();
        let mut order = Vec::new();
        for g in table.groups() {
            groups_map.insert(g.id.clone(), json!({"id": g.id, "label": g.name(lang)}));
            order.push(json!(g.id));
        }
        if let Some(prev_groups) = doc.get("paramGroups").and_then(|v| v.get("groups")).and_then(Value::as_object) {
            let prev_order = doc.get("paramGroups").and_then(|v| v.get("order")).and_then(Value::as_array);
            for gid in prev_order.into_iter().flatten().filter_map(Value::as_str) {
                if groups_map.contains_key(gid) {
                    continue;
                }
                let Some(row) = prev_groups.get(gid) else { continue };
                if row.get("label").and_then(Value::as_str).is_some() {
                    groups_map.insert(gid.to_string(), row.clone());
                    order.push(json!(gid));
                }
            }
        }
        doc.insert("paramGroups".into(), json!({"groups": groups_map, "order": order}));
    }
}
