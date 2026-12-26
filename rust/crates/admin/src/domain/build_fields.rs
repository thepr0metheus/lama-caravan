//! The fields of one build, as `admin.json` keeps them (issue #678). A field has a name that is data on the disk, and a name that is a word of the program: `Field`.
//! The program names a field by its `Field` (`Field::CTX_SIZE`), and a typing error in it stops the compiler; a name that arrives as data (a table of flags, a field a package
//! brings, a key of a request) is asked by `get_named`. The strings of the fields stand in `config/fields.rs`, and here.

use rules::Coerce;
use serde_core::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

/// The name of a field of a build's config: the one the program means, as the list of `config/fields.rs` has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Field(&'static str);

impl Field {
    /// The field of this name; the list of `config/fields.rs` makes every one the program names.
    pub(crate) const fn named(name: &'static str) -> Self {
        Self(name)
    }

    /// The name as `admin.json` writes it.
    pub const fn name(self) -> &'static str {
        self.0
    }

    /// This field in `config`, a config that a slot, a body or a report holds as it is (a JSON object), not yet as `BuildFields`.
    pub fn in_value(self, config: &Value) -> Option<&Value> {
        config.get(self.0)
    }
}

/// The fields of a build — its config — in the order `admin.json` holds them, whatever they are: a field no `Field` names (a package's, one of a release to come) is kept as it
/// stands and written back as it stood. It is the same ordered map as before, with a name for what is read from it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BuildFields {
    fields: Map<String, Value>,
}

impl BuildFields {
    /// A build with no field.
    pub fn new() -> Self {
        Self::default()
    }

    /// The build that `fields` say, as they are.
    pub fn of_map(fields: Map<String, Value>) -> Self {
        Self { fields }
    }

    /// Lets `change` edit the fields of `config` (a JSON object, as a slot holds it) and writes them back, in the order they stand; what `change` says is
    /// what it returns. `false`, and no write, for what is no object.
    pub fn edit_in(config: Option<&mut Value>, change: impl FnOnce(&mut Self) -> bool) -> bool {
        let Some(config) = config.filter(|config| config.is_object()) else {
            return false;
        };
        let mut fields = Self::of_value(config);
        let said = change(&mut fields);
        *config = fields.to_value();
        said
    }

    /// The fields of `config` when it is a JSON object, `None` for what is none (absent, null, a string).
    pub fn of_object(config: Option<&Value>) -> Option<Self> {
        config.filter(|config| config.is_object()).map(Self::of_value)
    }

    /// The build that the object `value` says; what is no object has no field.
    pub fn of_value(value: &Value) -> Self {
        Self::of_map(Coerce::fields(value))
    }

    /// The fields, to write them to `admin.json` or an answer.
    pub fn into_map(self) -> Map<String, Value> {
        self.fields
    }

    /// The fields as an object, to write them to `admin.json` or an answer.
    pub fn to_value(&self) -> Value {
        Value::Object(self.fields.clone())
    }

    /// The fields as they stand.
    pub fn as_map(&self) -> &Map<String, Value> {
        &self.fields
    }

    /// The fields as they stand, to change them where no `Field` names the one that changes.
    pub fn as_map_mut(&mut self) -> &mut Map<String, Value> {
        &mut self.fields
    }

    /// What the field says; none where it is not there.
    pub fn get(&self, field: Field) -> Option<&Value> {
        self.fields.get(field.0)
    }

    /// What the field named `name` says, for a name that arrives as data; none where it is not there.
    pub fn get_named(&self, name: &str) -> Option<&Value> {
        self.fields.get(name)
    }

    /// The words of the field, "" for none: `str(config.get(key) or "").strip()`.
    pub fn word(&self, field: Field) -> String {
        self.word_named(field.0)
    }

    /// The words of the field named `name`, "" for none.
    pub fn word_named(&self, name: &str) -> String {
        Self::word_in(&self.fields, name)
    }

    /// The words of the field named `name` in `fields`, "" for none: `word_named` for a reader that borrows a slot's config and makes no
    /// `BuildFields` of it — the names of the cells' pages, read at every change of the document (fleet/cell_page.rs, issue #735).
    pub fn word_in(fields: &Map<String, Value>, name: &str) -> String {
        if Coerce::truthy(fields.get(name)) { Coerce::stripped(fields.get(name)) } else { String::new() }
    }

    /// Whether the field is there, whatever it says.
    pub fn has(&self, field: Field) -> bool {
        self.fields.contains_key(field.0)
    }

    /// Whether the field named `name` is there.
    pub fn has_named(&self, name: &str) -> bool {
        self.fields.contains_key(name)
    }

    /// Puts the field, at its place if it is there and at the end if it is not; what it said before.
    pub fn put(&mut self, field: Field, value: Value) -> Option<Value> {
        self.fields.insert(field.0.to_string(), value)
    }

    /// Puts the field named `name`.
    pub fn put_named(&mut self, name: impl Into<String>, value: Value) -> Option<Value> {
        self.fields.insert(name.into(), value)
    }

    /// Takes the field out; what it said.
    pub fn take(&mut self, field: Field) -> Option<Value> {
        self.take_named(field.0)
    }

    /// Takes the field named `name` out, as a map takes a key out (`Map::remove`: the last field takes its place).
    pub fn take_named(&mut self, name: &str) -> Option<Value> {
        self.fields.remove(name)
    }

    /// Takes the field named `name` out and closes the gap, the fields after it keeping their order (`Map::shift_remove`).
    pub fn take_in_order(&mut self, name: &str) -> Option<Value> {
        self.fields.shift_remove(name)
    }

    /// The names and what they say, in their order.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.fields.iter()
    }

    /// The names, in their order.
    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.fields.keys()
    }

    /// How many fields there are.
    pub fn len(&self) -> usize {
        self.fields.len()
    }

    /// Whether there is no field.
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    /// The fields of `more` put after these: a field that is here keeps its place and takes the new word.
    pub fn extend(&mut self, more: impl IntoIterator<Item = (String, Value)>) {
        self.fields.extend(more);
    }
}

/// What a test says of a build by the name of a field, as it says it of a map: the program does not (`Field`), and `scripts/check_field_names.py` does not count it.
#[cfg(test)]
impl BuildFields {
    /// Puts the field named `name`; what it said before.
    pub fn insert(&mut self, name: String, value: Value) -> Option<Value> {
        self.fields.insert(name, value)
    }

    /// Takes the field named `name` out.
    pub fn remove(&mut self, name: &str) -> Option<Value> {
        self.fields.remove(name)
    }

    /// Whether the field named `name` is there.
    pub fn contains_key(&self, name: &str) -> bool {
        self.fields.contains_key(name)
    }

    /// The names, in their order.
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.fields.keys()
    }
}

#[cfg(test)]
impl std::ops::Index<&str> for BuildFields {
    type Output = Value;

    fn index(&self, name: &str) -> &Value {
        &self.fields[name]
    }
}

impl From<Map<String, Value>> for BuildFields {
    fn from(fields: Map<String, Value>) -> Self {
        Self::of_map(fields)
    }
}

impl FromIterator<(String, Value)> for BuildFields {
    fn from_iter<Fields: IntoIterator<Item = (String, Value)>>(fields: Fields) -> Self {
        Self::of_map(fields.into_iter().collect())
    }
}

impl Serialize for BuildFields {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.fields.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for BuildFields {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Map::deserialize(deserializer).map(Self::of_map)
    }
}

mod pack_cards;
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
pub(crate) use pack_cards::PackCards;

/// Physical companion selectors kept beside DEVICE, never arbitrary launch words.
pub(crate) struct CompanionCards;
impl CompanionCards {
    /// Presence records that the new placement rules govern this assembly.
    pub(crate) const KEY: Field = Field::named("trainLayout");

    /// All selected devices remain visible in the launch line. With splitting off, only the main one holds the model.
    pub(crate) fn model(config: &BuildFields, roles: &rules::RoleWords) -> Option<Vec<u32>> {
        let boards = rules::CudaCards::named_boards(&config.word(Field::DEVICE))?;
        if roles.word(rules::AliasRole::GpuSplitMode) != Some("none") {
            return Some(boards);
        }
        // --main-gpu is renumbered in the launch line. By default the server uses its first visible card.
        let index = match roles.word(rules::AliasRole::PrimaryGpu) {
            Some(word) => rules::CudaCards::of(config.as_map()).main_gpu(word).parse::<usize>().ok()?,
            None => 0,
        };
        boards.get(index).map(|card| vec![*card])
    }

    /// Extend process visibility for a separate draft without splitting the main model.
    pub(crate) fn visible(config: &BuildFields) -> Option<Vec<u32>> {
        let boards = rules::CudaCards::named_boards(&config.word(Field::DEVICE))?;
        Some(Self::with_draft(config, boards))
    }

    /// A draft may hold a card even if the main model does not.
    pub(crate) fn with_draft(config: &BuildFields, mut boards: Vec<u32>) -> Vec<u32> {
        if let Some(card) = Self::selected(config, "draft")
            && !boards.contains(&card)
        {
            boards.push(card);
        }
        boards
    }

    /// A physical selector, never a process-local number.
    pub(crate) fn selected(config: &BuildFields, kind: &str) -> Option<u32> {
        u32::try_from(config.get(Self::KEY)?.get(kind)?.as_u64()?).ok()
    }

    /// Compute after visibility is applied, including when the primary GPU is not GPU 0.
    pub(crate) fn device(config: &BuildFields, kind: &str) -> Option<String> {
        let card = Self::selected(config, kind)?;
        let local = Self::visible(config)?.iter().position(|&id| id == card)?;
        Some(format!("CUDA{local}"))
    }
}
