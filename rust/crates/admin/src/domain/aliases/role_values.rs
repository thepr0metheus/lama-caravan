//! Role words come only from values on the chosen engine ID. A build without values has no known roles.
//! The save removes the derived view. Migration projects old fields explicitly when comparing the old line.

use super::fields_to_values::CarriedFields;
use super::values::{BuildValue, BuildValues};
use super::{AliasRecord, AliasTemplate, Aliases};
use crate::domain::build_fields::BuildFields;
use crate::domain::engine_ids::EngineIds;
use crate::domain::runner::{RunnerRegistry, RunnerRow};
use crate::store::base::Document;
use rules::{AliasRole, AppError, AskedWindow, Coerce, LlamaRoleFields, PyRepr, RoleAnswer, RoleWords};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The holders of the roles in one caravan.
#[derive(Debug, Clone, Default)]
pub struct AliasRoles {
    holders: BTreeMap<AliasRole, AliasRecord>,
}

impl AliasRoles {
    /// The holders of `doc`'s aliases. An alias record that does not read is no holder: `Aliases::rows` counts it as unread.
    pub fn of(doc: &Document, registry: &RunnerRegistry) -> Result<Self, AppError> {
        let (records, _unread) = Aliases::rows(doc, registry)?;
        Ok(Self::held_by(records))
    }

    /// The holders among `records`.
    pub fn held_by(records: impl IntoIterator<Item = AliasRecord>) -> Self {
        Self { holders: records.into_iter().filter_map(|record| Some((record.role?, record))).collect() }
    }

    /// The alias that holds `role`; none where no alias does.
    pub fn holder(&self, role: AliasRole) -> Option<&AliasRecord> {
        self.holders.get(&role)
    }

    /// The words of a build on values of engine ID `engine_id`: each held role in its holder's value, a holder the build gives no
    /// value to unset. A role no alias holds has no word at all, and neither has a role whose holder says nothing on the build's engine
    /// ID: its engine never hears it, and the build has no holder for it. A switch says `true` or `false`.
    pub fn words_of(&self, values: &BuildValues, engine_id: &str) -> RoleWords {
        let held = self.holders.iter().filter(|(_, holder)| holder.commands.contains_key(engine_id));
        RoleWords::of(held.map(|(role, holder)| {
            let answer = match values.get(&holder.id) {
                Some(BuildValue::Word(word)) => RoleAnswer::Present(word.clone()),
                Some(BuildValue::Placed(part)) => part.word.clone().map_or(RoleAnswer::Unset, RoleAnswer::Present),
                Some(BuildValue::Switch(on)) => RoleAnswer::Present(on.to_string()),
                None => RoleAnswer::Unset,
            };
            (*role, answer)
        }))
    }

    /// Lays the role words of a build on values of engine ID `engine_id` on `config`, the config its readers read it by.
    pub fn lay(&self, config: &mut BuildFields, values: &BuildValues, engine_id: &str) {
        config.put_named(RoleWords::KEY.to_string(), self.words_of(values, engine_id).json());
    }

    /// A group places a build on its card. Use the selected card itself, never a historical MAIN_GPU field.
    pub fn place_card(doc: &Document, registry: &RunnerRegistry, slot: &mut Value, card: u32) -> Result<(), AppError> {
        let Some(mut values) = BuildValues::stored(slot)? else {
            return Ok(());
        };
        let Some(row) = EngineIds::slot_target(doc, registry, slot)?.2 else {
            return Ok(());
        };
        let roles = Self::of(doc, registry)?;
        if let Some(holder) = roles.holder(AliasRole::PrimaryGpu).filter(|alias| alias.commands.contains_key(&row.number)) {
            values.put(&holder.id, BuildValue::Word(card.to_string()));
        }
        values.pin_parts(card);
        Coerce::put(slot, BuildValues::KEY, values.json());
        Ok(())
    }

    /// The switch of `role` set in the values of `slot`, a build or the body of one start of it (#778). Refused where no on/off alias of the
    /// build's engine ID holds the role: the caravan has nothing to say it by.
    pub fn place_switch(
        doc: &Document,
        registry: &RunnerRegistry,
        slot: &mut Value,
        role: AliasRole,
        on: bool,
    ) -> Result<(), AppError> {
        let row = EngineIds::slot_target(doc, registry, slot)?.2;
        let roles = Self::of(doc, registry)?;
        let holder = roles.holder(role).filter(|alias| alias.template == AliasTemplate::Boolean);
        let holder = holder.filter(|alias| row.is_some_and(|row| alias.commands.contains_key(&row.number)));
        let (Some(holder), Some(mut values)) = (holder, BuildValues::stored(slot)?) else {
            return Err(RoleRefusal::NoHolder(role).error());
        };
        values.put(&holder.id, BuildValue::Switch(on));
        Coerce::put(slot, BuildValues::KEY, values.json());
        Ok(())
    }

    /// Takes the view away from a config about to be stored: the values of a build are kept by alias ID, and the words are read again.
    pub fn unlay(config: &mut Map<String, Value>) {
        config.remove(RoleWords::KEY);
    }
}

/// What one build says for the roles, as every reader reads it: `AliasRoles::value` of the plan.
pub struct BuildRoles<'build> {
    row: &'build RunnerRow,
    config: &'build BuildFields,
}

impl<'build> BuildRoles<'build> {
    /// The build `config` of the engine of `row`.
    pub fn of(row: &'build RunnerRow, config: &'build BuildFields) -> Self {
        Self { row, config }
    }

    /// Every role's answer, for the rules to weigh the build by.
    pub fn words(&self) -> RoleWords {
        RoleWords::laid(self.config.as_map()).unwrap_or_default() // absent-ok: no alias values means no known role
    }

    /// The answer for `role`: a word, unset, or no holder.
    pub fn value(&self, role: AliasRole) -> RoleAnswer {
        self.words().answer(role).clone()
    }

    /// The word the build gives `role`; none where it gives none or nobody holds the role.
    pub fn word(&self, role: AliasRole) -> Option<String> {
        self.words().word(role).map(str::to_string)
    }

    /// The window the build asks for (`AskedWindow`): its word for the role `context`, and for none the window the model was trained
    /// for. A word that is no number is refused by the name the operator gives the role, never replaced: a cell started with another
    /// window than the one its build shows is the wrong cell.
    pub fn window(&self, trained: Option<i64>) -> Result<Option<i64>, AppError> {
        // absent-ok: a build that gives the window no word asks for the trained one, as an empty field does.
        let raw = self.word(AliasRole::Context).unwrap_or_default();
        let window = AskedWindow::of(&raw, trained);
        if window.is_none() && !AskedWindow::empty(&raw) {
            let name = self.said_as(AliasRole::Context);
            return Err(AppError::new(format!("{name} must be a number of tokens, not {}", PyRepr::of(&raw))));
        }
        Ok(window)
    }

    /// Whether the build stands on values: its role words are laid on its config.
    pub fn on_values(&self) -> bool {
        self.laid().is_some_and(|view| !view.contains_key(Self::BEFORE))
    }

    /// Whether the build's engine hears `role` at all: an alias holds it with a command on the build's engine ID, for a build on
    /// values; its package keeps it in a field of its own (before migration), for a build on fields — a fork's package that names
    /// no field for a role keeps the flag away from its line.
    pub fn carried(&self, role: AliasRole) -> bool {
        match self.laid() {
            Some(laid) if laid.contains_key(Self::BEFORE) => CarriedFields::of_role(role, self.row).is_some(),
            Some(laid) => laid.contains_key(role.id()),
            None => false,
        }
    }

    /// Closed vocabulary of a runner, independent of owner aliases.
    pub fn choices(&self, role: AliasRole) -> &'static [&'static str] {
        Self::field_of(self.row, role).map_or(&[], |field| self.row.choices_of(field))
    }

    /// The word a refusal names `role` by: the field the operator fills, on a build on fields; the role, on a build on values or where
    /// the engine keeps the role in no field (`AliasRole::said`).
    pub fn said_as(&self, role: AliasRole) -> String {
        match Self::fields_of(self.row, role).first().filter(|_| !self.on_values()) {
            Some(field) => (*field).to_string(),
            None => role.said(),
        }
    }

    /// What a write of `role` to `word` lays over the build (`None`: unset): the fields its engine keeps the role in; and for a build
    /// on values its view as well, whole, with the role's word in it. Refused in words where the build has no place for the role
    /// (`refusal`), and then nothing is laid.
    pub fn write(&self, role: AliasRole, word: Option<&str>) -> Result<BuildFields, AppError> {
        if let Some(refusal) = self.refusal(role) {
            return Err(refusal);
        }
        let said = word.map_or(Value::Null, |word| json!(word));
        let mut over = BuildFields::new();
        for field in Self::fields_of(self.row, role) {
            over.put_named(field.to_string(), said.clone());
        }
        if let Some(laid) = self.laid().filter(|_| self.on_values()) {
            let mut laid = laid.clone();
            laid.insert(role.id().to_string(), said);
            over.put_named(RoleWords::KEY.to_string(), Value::Object(laid));
        }
        Ok(over)
    }

    /// The refusal a write of `role` would meet on this build; none where it has a place for it. A build on values needs an alias
    /// that holds the role, and — while the writers by role write fields (#651 step 5 moves them to values) — a field to lay its word
    /// in, which `follow_fields` carries into the value.
    pub fn refusal(&self, role: AliasRole) -> Option<AppError> {
        if self.laid().is_some_and(|laid| !laid.contains_key(role.id())) {
            return Some(RoleRefusal::NoHolder(role).error());
        }
        if Self::fields_of(self.row, role).is_empty() {
            return Some(RoleRefusal::NoField(role, self.row.id).error());
        }
        None
    }

    /// The role words laid on a build on values.
    fn laid(&self) -> Option<&Map<String, Value>> {
        self.config.get_named(RoleWords::KEY).and_then(Value::as_object)
    }

    /// Every role the engine of `row` keeps in a field, by its ID, with those fields (`fields_of`): the registry row tells the page
    /// them as `roleFields` (#650 step 3), and the page reads a build on fields by them with no copy of this rule
    /// (`static/js/alias-roles.js`). A role the engine keeps in no field is not listed.
    pub fn fields_by_role(row: &RunnerRow) -> Map<String, Value> {
        AliasRole::ALL
            .into_iter()
            .filter_map(|role| {
                let fields = Self::fields_of(row, role);
                (!fields.is_empty()).then(|| (role.id().to_string(), json!(fields)))
            })
            .collect()
    }

    /// The field a build on fields of the engine of `row` keeps `role` in, its first. None where the engine keeps the role in no field.
    pub fn field_of(row: &RunnerRow, role: AliasRole) -> Option<&'static str> {
        Self::fields_of(row, role).first().copied()
    }

    /// The fields the engine of `row` keeps `role` in, while its builds stand on fields: its package's carrier of the role, the expert
    /// pair split between its two roles (`CarriedFields`); a llama.cpp fork's own field where its package names none, and llama.cpp's
    /// window field for the window of any engine that carries none, as the rules read them before the roles.
    pub(super) fn fields_of(row: &RunnerRow, role: AliasRole) -> Vec<&'static str> {
        if let Some(fields) = CarriedFields::of_role(role, row) {
            return fields;
        }
        if row.llama_config || role == AliasRole::Context { LlamaRoleFields::of(role).to_vec() } else { Vec::new() }
    }
}

/// Writes one build's value by role, in place: `AliasRoles::set` of the plan. The card layout, the agent's plan and the load mode the
/// RAM plan weighs write so; the move of the table of n-grams lays `BuildRoles::write` over its build.
pub struct RoleWriter<'build> {
    row: &'build RunnerRow,
    config: &'build mut BuildFields,
}

impl<'build> RoleWriter<'build> {
    /// The writer of build `config` of the engine of `row`.
    pub fn of(row: &'build RunnerRow, config: &'build mut BuildFields) -> Self {
        Self { row, config }
    }

    /// Sets `role` to `word`; `None` leaves it unset. Every field its engine keeps the role in takes it, and a build on values its view
    /// as well (`BuildRoles::write`). Where the build has no place for the role the write is refused in words (409), and nothing is
    /// written.
    pub fn set(&mut self, role: AliasRole, word: Option<&str>) -> Result<(), AppError> {
        let over = BuildRoles::of(self.row, self.config).write(role, word)?;
        self.config.extend(over.into_map());
        if let Some(view) = self.config.as_map_mut().get_mut(RoleWords::KEY).and_then(Value::as_object_mut) {
            view.insert(role.id().into(), json!(word));
        }
        Ok(())
    }
}

/// Why a write by role is refused, in words a page says by its key.
pub enum RoleRefusal<'engine> {
    /// No alias holds the role: a build on values has no value to write it in.
    NoHolder(AliasRole),
    /// The build stands on fields, and its engine keeps the role in none.
    NoField(AliasRole, &'engine str),
}

impl RoleRefusal<'_> {
    /// The refusal: 409, its words, and the key and parameters a page says them by.
    pub fn error(&self) -> AppError {
        match self {
            Self::NoHolder(role) => {
                AppError::with_status(format!("no alias holds the role {}: give the role to an alias on /params", role.id()), 409)
                    .said("aliasRoleNoHolder", [("role", role.id())])
            }
            Self::NoField(role, engine) => {
                AppError::with_status(format!("{engine} keeps the role {} in no field", role.id()), 409)
                    .said("aliasRoleNoField", [("role", role.id()), ("engine", engine)])
            }
        }
    }
}
