//! The format's shape, read from its one table (contract/engine_package.json) and held to a package: which fields there are, of what
//! kind, which a package must say, and which words a field takes. The guard (scripts/check_engine_packages.py) holds a package to the
//! same table, so the format's fields are written once; the cases at the table's end hold the two readers alike.

use super::kind::Kind;
use super::{PackageRefusal, Why};
use rules::AliasRole;
use serde_json::Value;
use toml::{Table, Value as Toml};

/// One field of a table.
struct Field {
    name: String,
    kind: Kind,
    required: bool,
    /// The words it takes, every one of a list's; empty for any word of its kind.
    choices: Vec<String>,
    /// The least whole number it takes.
    min: Option<i64>,
    /// A map's: the kind of its keys and of its values.
    keys: Kind,
    value: Option<Kind>,
    /// A table's, a list of tables', or a map of tables': what each table holds.
    inner: Option<Node>,
    /// The fields beside it a package that says it says none of: `[frozen]` excludes `[[newer]]`, a version to move to.
    excludes: Vec<String>,
}

/// What a table holds: its fields, and those of which exactly one must stand.
struct Node {
    fields: Vec<Field>,
    one_of: Vec<String>,
}

/// The words a field may take from the program's own lists: a cell's config fields, the meanings of /params and the jobs of a model.
pub(super) struct Vocabularies {
    /// `ConfigFields::ALL`.
    pub(super) config_fields: &'static [&'static str],
    /// `ModelJobs::JOBS`: what an engine does is said in the words a model's jobs are said in (#224).
    pub(super) jobs: &'static [&'static str],
}

impl Vocabularies {
    fn knows(&self, kind: Kind, word: &str) -> bool {
        match kind {
            Kind::ConfigField => self.config_fields.contains(&word),
            Kind::Job => self.jobs.contains(&word),
            _ => true,
        }
    }
}

/// The format: the root table and the version this program reads.
pub(super) struct PackageSchema {
    root: Node,
    protected: Vec<String>,
    /// The sections the format said once and no longer knows (`skipped`): a package kept from then may still say one.
    skipped: Vec<String>,
    format: i64,
}

impl PackageSchema {
    const TABLE: &'static str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../contract/engine_package.json"));

    /// The program's format. A table it cannot read is the program's defect, said as such.
    pub(super) fn program() -> Result<Self, PackageRefusal> {
        let table: Value = serde_json::from_str(Self::TABLE)
            .map_err(|error| PackageRefusal::at("", Why::Table, format!("contract/engine_package.json: {error}")))?;
        Self::of(&table).map_err(|error| PackageRefusal::at("", Why::Table, format!("contract/engine_package.json: {error}")))
    }

    /// The format a table describes.
    pub(super) fn of(table: &Value) -> Result<Self, String> {
        let format = table.get("format").and_then(Value::as_i64).ok_or("no format")?;
        let (protected, skipped) = (Self::words(table, "protected_fields"), Self::words(table, "skipped"));
        Ok(Self { root: Self::node(table, "")?, format, protected, skipped })
    }

    fn node(said: &Value, at: &str) -> Result<Node, String> {
        let fields = said.get("fields").and_then(Value::as_array).ok_or(format!("{at}: no fields"))?;
        let fields = fields.iter().map(|field| Self::field(field, at)).collect::<Result<Vec<_>, String>>()?;
        let one_of = Self::words(said, "one_of");
        if let Some(stray) = one_of.iter().find(|name| !fields.iter().any(|field| &field.name == *name)) {
            return Err(format!("{at}: one_of names {stray}, which is no field"));
        }
        let excluded = fields.iter().flat_map(|field| field.excludes.iter().map(move |name| (&field.name, name)));
        for (field, name) in excluded {
            if field == name || !fields.iter().any(|other| &other.name == name) {
                return Err(format!("{}: excludes {name}, which is no other field beside it", Place::join(at, field)));
            }
        }
        Ok(Node { fields, one_of })
    }

    fn field(said: &Value, at: &str) -> Result<Field, String> {
        let name = said.get("name").and_then(Value::as_str).ok_or(format!("{at}: a field with no name"))?.to_string();
        let place = Place::join(at, &name);
        let kind_of = |key: &str| {
            said.get(key).and_then(Value::as_str).map(|word| Kind::of(word).ok_or(format!("{place}: no kind {word}")))
        };
        let kind = kind_of("type").ok_or(format!("{place}: no type"))??;
        let value = kind_of("value").transpose()?;
        let keys = kind_of("keys").transpose()?.unwrap_or(Kind::Word);
        let holds_tables = matches!(kind, Kind::Table | Kind::Tables) || value == Some(Kind::Table);
        // Every field a package says is read by a step of the epic, and the table names which (issue #221): a leaf without one is the
        // table's defect.
        if !holds_tables && said.get("step").and_then(Value::as_str).is_none_or(str::is_empty) {
            return Err(format!("{place}: no step reads it"));
        }
        if kind == Kind::Map && value.is_none() {
            return Err(format!("{place}: a map with no kind of value"));
        }
        let inner = if holds_tables { Some(Self::node(said, &place)?) } else { None };
        Ok(Field {
            name,
            kind,
            required: said.get("required").and_then(Value::as_bool) == Some(true),
            choices: Self::words(said, "choices"),
            min: said.get("min").and_then(Value::as_i64),
            keys,
            value,
            inner,
            excludes: Self::words(said, "excludes"),
        })
    }

    fn words(said: &Value, key: &str) -> Vec<String> {
        said.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
    }

    /// Holds `doc` to the format: the first field that is not as the format says refuses the package, named by its place. The version
    /// is asked first: a package of a format to come is told so, not that its new fields are unknown.
    pub(super) fn check(&self, doc: &Table, words: &Vocabularies) -> Result<(), PackageRefusal> {
        if let Some(said) = doc.get("format").and_then(Toml::as_integer).filter(|said| *said != self.format) {
            return Err(PackageRefusal::at(
                "format",
                Why::Format,
                format!("this caravan reads format {}, not {said}", self.format),
            ));
        }
        if doc.contains_key("meanings") {
            return Err(PackageRefusal::at("meanings", Why::Unknown, PackageRefusal::UPDATE_MEMORY));
        }
        // A section the format once said is passed over with whatever stands in it: no refusal for it, and nothing reads it. Mirrored by
        // PackageFormat.check.
        let said: Table = doc
            .iter()
            .filter(|(name, _)| !self.skipped.contains(*name))
            .map(|(name, part)| (name.clone(), part.clone()))
            .collect();
        Holding { words }.table(&self.root, &said, "")?;
        Self::bindings(&said)?;
        self.declarations(&said)
    }

    /// Keep user input separate from service, placement and model fields. Mirrored by PackageFormat.declarations.
    fn declarations(&self, doc: &Table) -> Result<(), PackageRefusal> {
        use super::start_text::{Hole, StartText};
        let Some(start) = doc.get("start").and_then(Toml::as_table) else { return Ok(()) };
        let Some(head) = start.get("command").and_then(Toml::as_str) else { return Ok(()) };
        let args = start.get("args").and_then(Toml::as_array).into_iter().flatten().filter_map(Toml::as_table);
        let switches: Vec<_> = args.clone().filter_map(|group| group.get("when")?.as_str()).collect();
        let texts =
            args.flat_map(|group| group.get("words").and_then(Toml::as_array).into_iter().flatten().filter_map(Toml::as_str));
        let env = start.get("env").and_then(Toml::as_table).into_iter().flatten().filter_map(|(_, v)| v.as_str());
        let holes: Vec<_> = std::iter::once(head)
            .map(StartText::shell)
            .chain(texts.chain(env).map(StartText::value))
            .flatten()
            .flatten()
            .filter_map(|hole| if let Hole::Field(name, _) = hole { Some(name) } else { None })
            .collect();
        let mut seen = super::start_rules::StartRules::reserved(doc);
        let lists = [("fields", &holes, &switches), ("switches", &switches, &holes)];
        for (key, _, _) in lists {
            for field in start.get(key).and_then(Toml::as_array).into_iter().flatten().filter_map(Toml::as_str) {
                if head.contains("{commands}") || self.protected.iter().any(|name| name == field) || seen.contains(&field) {
                    return Err(PackageRefusal::at(format!("start.{key}"), Why::Excludes, field));
                }
                seen.push(field);
            }
        }
        for (key, used, other) in lists {
            for field in start.get(key).and_then(Toml::as_array).into_iter().flatten().filter_map(Toml::as_str) {
                if other.contains(&field) || !used.contains(&field) {
                    let why = if other.contains(&field) { Why::Excludes } else { Why::Start };
                    return Err(PackageRefusal::at(format!("start.{key}"), why, field));
                }
            }
        }
        Ok(())
    }

    /// The fields the memory rule and the cards take must each reach the package's own start line, once and unconditionally. Mirrored by
    /// PackageFormat.bindings.
    fn bindings(doc: &Table) -> Result<(), PackageRefusal> {
        let start = doc.get("start").and_then(Toml::as_table);
        let head = start.and_then(|s| s.get("command")).and_then(Toml::as_str);
        let own = head.is_some_and(|head| !head.contains("{commands}"));
        let mut bindings = Vec::new();

        for (section, key, rule, wants, required) in [
            ("memory", "share_field", "rule", "share", false),
            ("memory", "offload_field", "ram", "offload", true),
            ("memory", "vram_reserve_field", "rule", "free", false),
            ("devices", "tensor_parallel_field", "cards_by", AliasRole::TensorParallel.id(), true),
        ] {
            let Some(table) = doc.get(section).and_then(Toml::as_table) else { continue };
            let applies = own && table.get(rule).and_then(Toml::as_str) == Some(wants);
            let at = format!("{section}.{key}");
            if let Some(field) = table.get(key).and_then(Toml::as_str) {
                if !applies {
                    return Err(PackageRefusal::at(at, Why::Excludes, "requires an own start line and matching rule"));
                }
                bindings.push((at, field));
            } else if applies && required {
                return Err(PackageRefusal::at(at, Why::Required, "update the engine package"));
            }
        }
        let Some(head) = head else { return Ok(()) };
        Self::substitutions(head, start, bindings)
    }

    fn substitutions(head: &str, start: Option<&Table>, bindings: Vec<(String, &str)>) -> Result<(), PackageRefusal> {
        let mut seen = std::collections::BTreeSet::new();
        for (at, field) in bindings {
            if !seen.insert(field) {
                return Err(PackageRefusal::at(at, Why::Excludes, "two settings cannot share a field"));
            }
            let hole = format!("{{{field}}}");
            let args =
                start.and_then(|s| s.get("args")).and_then(Toml::as_array).into_iter().flatten().filter_map(Toml::as_table);
            let mut uses = head.split_whitespace().filter(|word| *word == hole).count();
            for group in args.filter(|group| !group.contains_key("when") && !group.contains_key("unless")) {
                let words = group.get("words").and_then(Toml::as_array).into_iter().flatten().filter_map(Toml::as_str);
                if words.clone().all(|word| !word.contains('{') || word == hole) {
                    uses += words.filter(|word| *word == hole).count();
                }
            }
            if uses != 1 {
                return Err(PackageRefusal::at(at, Why::Start, format!("use {hole} once, unconditionally")));
            }
        }
        Ok(())
    }
}

/// A place in a package, as a refusal names it: `server.health`, `install[2].run`.
struct Place;

impl Place {
    fn join(at: &str, key: &str) -> String {
        if at.is_empty() { key.to_string() } else { format!("{at}.{key}") }
    }

    /// The `number`-th item of a list, counted from one, as a person counts.
    fn item(at: &str, number: usize) -> String {
        format!("{at}[{}]", number + 1)
    }
}

/// One package held to the format: the program's lists at hand.
struct Holding<'a> {
    words: &'a Vocabularies,
}

impl Holding<'_> {
    fn table(&self, node: &Node, table: &Table, at: &str) -> Result<(), PackageRefusal> {
        if table.is_empty() && !at.is_empty() {
            return Err(PackageRefusal::at(at, Why::Empty, "nothing is said by leaving it out"));
        }
        for (key, value) in table {
            let place = Place::join(at, key);
            let field = node.fields.iter().find(|field| field.name == *key).ok_or_else(|| {
                let known: Vec<&str> = node.fields.iter().map(|field| field.name.as_str()).collect();
                PackageRefusal::at(&place, Why::Unknown, format!("the format knows {}", known.join(", ")))
            })?;
            self.value(field, value, &place)?;
        }
        if let Some(field) = node.fields.iter().find(|field| field.required && !table.contains_key(&field.name)) {
            return Err(PackageRefusal::at(Place::join(at, &field.name), Why::Required, ""));
        }
        let standing = node.one_of.iter().filter(|name| table.contains_key(name.as_str())).count();
        if !node.one_of.is_empty() && standing != 1 {
            return Err(PackageRefusal::at(at, Why::OneOf, format!("exactly one of {}", node.one_of.join(", "))));
        }
        let said = node.fields.iter().filter(|field| table.contains_key(&field.name));
        if let Some((field, name)) = said
            .flat_map(|field| field.excludes.iter().map(move |name| (field, name)))
            .find(|(_, name)| table.contains_key(*name))
        {
            return Err(PackageRefusal::at(
                Place::join(at, name),
                Why::Excludes,
                format!("a package that says {} says no {name}", field.name),
            ));
        }
        Ok(())
    }

    fn value(&self, field: &Field, value: &Toml, at: &str) -> Result<(), PackageRefusal> {
        let wrong = || PackageRefusal::at(at, Why::Type, format!("{:?} is written otherwise", field.kind));
        match (field.kind, &field.inner) {
            (Kind::Table, Some(inner)) => self.table(inner, value.as_table().ok_or_else(wrong)?, at),
            (Kind::Tables, Some(inner)) => {
                let items = value.as_array().ok_or_else(wrong)?;
                if items.is_empty() {
                    return Err(PackageRefusal::at(at, Why::Empty, "nothing is said by leaving it out"));
                }
                for (number, item) in items.iter().enumerate() {
                    let place = Place::item(at, number);
                    let table = item.as_table().ok_or_else(|| PackageRefusal::at(&place, Why::Type, "a table"))?;
                    self.table(inner, table, &place)?;
                }
                Ok(())
            }
            (Kind::Map, inner) => self.map(field, inner.as_ref(), value.as_table().ok_or_else(wrong)?, at),
            (kind, _) => self.of_kind(kind, &field.choices, field.min, value, at),
        }
    }

    fn map(&self, field: &Field, inner: Option<&Node>, map: &Table, at: &str) -> Result<(), PackageRefusal> {
        if map.is_empty() {
            return Err(PackageRefusal::at(at, Why::Empty, "nothing is said by leaving it out"));
        }
        for (key, value) in map {
            let place = Place::join(at, key);
            self.text(field.keys, &[], key, &place)?;
            match (field.value, inner) {
                (Some(Kind::Table), Some(inner)) => {
                    self.table(inner, value.as_table().ok_or_else(|| PackageRefusal::at(&place, Why::Type, "a table"))?, &place)?
                }
                (Some(kind), _) => self.of_kind(kind, &[], None, value, &place)?,
                (None, _) => return Err(PackageRefusal::at(&place, Why::Table, "a map with no kind of value")),
            }
        }
        Ok(())
    }

    fn of_kind(&self, kind: Kind, choices: &[String], min: Option<i64>, value: &Toml, at: &str) -> Result<(), PackageRefusal> {
        let wrong = || PackageRefusal::at(at, Why::Type, format!("{kind:?} is written otherwise"));
        if let Some(item) = kind.item() {
            return self.list(item, choices, value.as_array().ok_or_else(wrong)?, at);
        }
        match (kind, value) {
            (Kind::Boolean, Toml::Boolean(_)) | (Kind::Number, Toml::Integer(_)) => Ok(()),
            (Kind::Integer, Toml::Integer(number)) => match min {
                Some(least) if *number < least => Err(PackageRefusal::at(at, Why::Range, format!("{number} is below {least}"))),
                _ => Ok(()),
            },
            (Kind::Number, Toml::Float(number)) if number.is_finite() => Ok(()),
            (Kind::Number, Toml::Float(_)) => Err(PackageRefusal::at(at, Why::Form, "a number")),
            (Kind::Date, Toml::Datetime(day)) if day.date.is_some() && day.time.is_none() && day.offset.is_none() => Ok(()),
            (Kind::Date, Toml::Datetime(_)) => Err(PackageRefusal::at(at, Why::Form, "a day, with no time")),
            (kind, Toml::String(text)) if kind.is_text() => self.text(kind, choices, text, at),
            _ => Err(wrong()),
        }
    }

    fn list(&self, item: Kind, choices: &[String], items: &[Toml], at: &str) -> Result<(), PackageRefusal> {
        if items.is_empty() {
            return Err(PackageRefusal::at(at, Why::Empty, "nothing is said by leaving it out"));
        }
        for (number, value) in items.iter().enumerate() {
            let place = Place::item(at, number);
            let text = value.as_str().ok_or_else(|| PackageRefusal::at(&place, Why::Type, "a word"))?;
            self.text(item, choices, text, &place)?;
            if items.iter().take(number).any(|before| before.as_str() == Some(text)) {
                return Err(PackageRefusal::at(at, Why::Repeat, format!("{text} twice")));
            }
        }
        Ok(())
    }

    fn text(&self, kind: Kind, choices: &[String], text: &str, at: &str) -> Result<(), PackageRefusal> {
        if text.is_empty() {
            return Err(PackageRefusal::at(at, Why::Empty, "nothing is said by leaving it out"));
        }
        if !kind.holds(text) {
            return Err(PackageRefusal::at(at, Why::Form, format!("{text:?} is no {kind:?}")));
        }
        if !self.words.knows(kind, text) {
            return Err(PackageRefusal::at(at, Why::Vocabulary, format!("the program has no {kind:?} {text}")));
        }
        if !choices.is_empty() && !choices.iter().any(|choice| choice == text) {
            return Err(PackageRefusal::at(at, Why::Choice, format!("{text} is none of {}", choices.join(", "))));
        }
        Ok(())
    }
}
