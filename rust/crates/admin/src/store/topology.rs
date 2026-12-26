//! The topology section: which cells exist, on which host, under which name. A slot is stored under its cell's own id (`rules::CellId`:
//! `c<port>` for a cell from before 2026-11-07, `c` and eight hex digits for a newer one); the machine is a field of the slot, and the
//! port is no fact of a slot at all — the scout leases one when the cell starts (Papyrus `caravan-scout-port-lease`, step 2).

use super::admin::AdminStore;
use super::base::{Document, Store};
use serde_json::{Map, Value};

/// A view onto the admin document's `topology` section. Holds no data of its own; saving is still the document's job.
pub struct Topology<'doc> {
    section: &'doc mut Document,
}

impl<'doc> Topology<'doc> {
    /// The view of a document.
    pub fn of(doc: &'doc mut Document) -> Self {
        Self { section: AdminStore::topology(doc) }
    }

    /// The raw section.
    pub fn raw(&mut self) -> &mut Document {
        self.section
    }

    /// A map under `name`, guaranteed to BE a map: a document where the value is null hands the caller a None that fails three frames away from the cause; this repairs it once.
    pub fn named(&mut self, name: &str) -> &mut Document {
        Store::section(self.section, name, &[])
    }

    /// The slots, by cell id.
    pub fn slots(&mut self) -> &mut Document {
        self.named(Self::SLOTS)
    }

    const SLOTS: &'static str = "serverSlots";

    /// The slots as a reader sees them, with nothing changed: none where the document has none (`hosts_and_aliases` says why).
    pub fn slots_in(doc: &Document) -> Option<&Document> {
        Self::named_in(doc, Self::SLOTS)
    }

    /// The machines as a reader sees them, with nothing changed: none where the document has none.
    pub fn hosts_in(doc: &Document) -> Option<&Document> {
        Self::named_in(doc, Self::HOSTS)
    }

    /// The names people gave the machines on the board, by the machine's id, as a reader sees them: none where the document has none.
    pub fn aliases_in(doc: &Document) -> Option<&Document> {
        Self::named_in(doc, Self::ALIASES)
    }

    /// The map under `name` as a reader sees it: what `named` gives a writer, without the repair that marks the document changed.
    fn named_in<'read>(doc: &'read Document, name: &str) -> Option<&'read Document> {
        doc.get("topology").and_then(|topology| topology.get(name)).and_then(Value::as_object)
    }

    /// The slot of cell `id`, or empty: what a caller that renders a cell wants.
    pub fn slot(&mut self, id: &str) -> Value {
        self.slots()
            .get(id)
            .filter(|slot| rules::Coerce::truthy(Some(*slot)))
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()))
    }

    /// The slot, or none: what a caller about to change something wants, to refuse.
    pub fn find_slot(&mut self, id: &str) -> Option<&mut Value> {
        self.slots().get_mut(id)
    }

    /// Whether there is one.
    pub fn has_slot(&mut self, id: &str) -> bool {
        self.slots().contains_key(id)
    }

    /// Stores a slot under its cell's id.
    pub fn put_slot(&mut self, id: &str, slot: Value) {
        self.slots().insert(id.to_string(), slot);
    }

    /// The operator's deletion and the slot leave in one document write. A late report must never reuse the id (#680).
    pub fn deleted(&self, id: &str) -> bool {
        self.section.get(Self::DELETED).is_some_and(|ids| ids.get(id).is_some())
    }

    /// Whether cell `id` was deleted here and has no slot, as a reader sees it: a cell brought back from a file of settings has one again.
    pub fn deleted_and_gone(doc: &Document, id: &str) -> bool {
        let holds = |name: &str| Self::named_in(doc, name).is_some_and(|cells| cells.contains_key(id));
        holds(Self::DELETED) && !holds(Self::SLOTS)
    }

    const DELETED: &'static str = "deletedCellIds";

    /// The section `name` gone whole.
    pub fn drop_section(&mut self, name: &str) {
        self.section.shift_remove(name);
    }

    /// Removes a slot; answers with what was there.
    pub fn drop_slot(&mut self, id: &str) -> Option<Value> {
        let slot = self.slots().shift_remove(id)?;
        self.named(Self::DELETED).insert(id.to_string(), Value::Bool(true));
        Some(slot)
    }

    /// The clients.
    pub fn clients(&mut self) -> &mut Document {
        self.named("clients")
    }

    /// Machines with a scout: what their reports say.
    pub fn hosts(&mut self) -> &mut Document {
        self.named(Self::HOSTS)
    }

    const HOSTS: &'static str = "hosts";
    const ALIASES: &'static str = "clientAliases";

    /// The machines and the clients' aliases as a reader sees them: copies, taken under the document's lock with nothing changed — not
    /// even the repair of a missing section that `of` makes, which would mark the document changed for its writer to copy and print
    /// whole every 5 s (issue #735). Empty where the document has none.
    pub fn hosts_and_aliases(doc: &Document) -> (Document, Document) {
        let section = |name| {
            // absent-ok: a document with no such section has no machine and no alias, which is what an empty map says.
            Self::named_in(doc, name).cloned().unwrap_or_default()
        };
        (section(Self::HOSTS), section(Self::ALIASES))
    }

    /// The assignments.
    pub fn assignments(&mut self) -> &mut Document {
        self.named("assignments")
    }

    /// The clients' aliases.
    pub fn aliases(&mut self) -> &mut Document {
        self.named(Self::ALIASES)
    }

    /// The machines' power schedules.
    pub fn power_schedules(&mut self) -> &mut Document {
        self.named("hostPowerSchedules")
    }

    /// The descriptions of the models, by the model's folder.
    pub fn model_notes(&mut self) -> &mut Document {
        self.named("modelNotes")
    }

    /// What each model's developer recommends to start it with.
    pub fn model_params(&mut self) -> &mut Document {
        self.named("modelParams")
    }

    /// The owner's own comment on each model.
    pub fn model_comments(&mut self) -> &mut Document {
        self.named("modelComments")
    }

    /// The owner's like or dislike of each model.
    pub fn model_ratings(&mut self) -> &mut Document {
        self.named("modelRatings")
    }

    /// The engines the owner marked each model for (issue #23).
    pub fn model_engines(&mut self) -> &mut Document {
        self.named("modelEngines")
    }
}
