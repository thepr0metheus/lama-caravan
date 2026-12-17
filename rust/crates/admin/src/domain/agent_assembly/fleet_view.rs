//! What the controller knows of its fleet at one agent request (issue #288): the machines as their reports say them, the library's
//! models and the kept assemblies. It is read before the agent's grants are held, so that no reading of a report or a walk of the
//! library waits under the lock every agent request takes.

use crate::paths::HostIds;
use crate::store::base::Document;
use rules::Coerce;
use serde_json::{Value, json};
use std::sync::Arc;

/// The fleet as one request sees it.
pub struct FleetView {
    hosts: Vec<Value>,
    models: Arc<Vec<Value>>,
    slots: Document,
}

impl FleetView {
    /// The machines with their `state` (`FleetReads::hosts`), the library's rows (`ModelList::rows`) and the kept slots by cell id.
    pub fn new(hosts: Vec<Value>, models: Arc<Vec<Value>>, slots: Document) -> Self {
        Self { hosts, models, slots }
    }

    /// The machine the controller knows by `id`, or its absence, said as one.
    pub fn host<'view>(&'view self, id: &'view str) -> HostFacts<'view> {
        let canonical = HostIds::canonical(id);
        let record = self.hosts.iter().find(|host| host.get("id").and_then(Value::as_str) == Some(canonical.as_str()));
        HostFacts { id, record }
    }

    /// The library's model of this path, as `MODEL_FILE` names it; none where the library holds no model there.
    pub fn model(&self, id: &str) -> Option<&Value> {
        self.models.iter().find(|row| row["kind"] == "model" && row["path"] == id)
    }

    /// A model as an agent reads it: its path is its ID, and where it lies is its source — a library store or the controller's own
    /// folder of models. `null` where the library holds no such model.
    pub fn model_brief(&self, id: &str) -> Value {
        let Some(row) = self.model(id) else { return Value::Null };
        let source = match row.get("store").filter(|store| store.is_object()) {
            Some(store) => json!({"kind": "library", "storeId": store["id"], "storeName": store["name"]}),
            None => json!({"kind": "models-folder"}),
        };
        let size = row.get("size").and_then(Value::as_f64).filter(|bytes| *bytes > 0.0);
        json!({"id": id, "name": row["name"], "sizeMiB": size.map(|bytes| (bytes / Self::MIB).trunc() as i64),
            "format": row.get("format").cloned().unwrap_or_else(|| json!("gguf")), "source": source}) // absent-ok: a row with no format is a GGUF
    }

    /// The bytes of a MiB.
    const MIB: f64 = 1024.0 * 1024.0;

    /// The kept assembly `id`, on whatever machine; none where no slot has that id.
    pub fn slot(&self, id: &str) -> Option<&Value> {
        self.slots.get(id).filter(|slot| slot.is_object())
    }

    /// The kept assembly `id` on machine `host`; none where no slot of that machine has that id.
    pub fn cell(&self, host: &str, id: &str) -> Option<&Value> {
        let machine = HostIds::canonical(host);
        self.slots.get(id).filter(|slot| HostIds::canonical(&Coerce::stripped(slot.get("hostId"))) == machine)
    }
}

/// One machine of the view: its report, or the absence of one.
pub struct HostFacts<'view> {
    id: &'view str,
    record: Option<&'view Value>,
}

impl<'view> HostFacts<'view> {
    /// The record as the last report left it; none for a machine the controller has no record of.
    pub fn record(&self) -> Option<&'view Value> {
        self.record
    }

    /// The ID the agent named it by.
    pub fn id(&self) -> &str {
        self.id
    }

    /// Whether its scout answers: `online`, `stale`, `waiting` for its first report since the controller started, or `unknown` for a
    /// machine the controller has no record of.
    pub fn report(&self) -> &'view str {
        self.record.and_then(|record| record.get("state")?.as_str()).unwrap_or("unknown") // absent-ok: no record is the word `unknown`
    }

    /// Why nothing can be planned on it now: a machine nobody heard from, or one whose report is too old to plan by.
    pub fn reasons(&self) -> Vec<Value> {
        match self.report() {
            "online" => Vec::new(),
            "stale" => vec![json!({"code": "host_stale"})],
            _ => vec![json!({"code": "host_unreported"})],
        }
    }

    /// Its memory as the report says it, in MiB; `null` where the report says none.
    pub fn ram(&self) -> Value {
        let ram = self.record.and_then(|record| record.get("cpu")?.get("ram"));
        let gib = |key: &str| ram.and_then(|ram| Coerce::float(ram.get(key)?)).filter(|gib| *gib >= 0.0);
        let Some(total) = gib("totalGb").filter(|total| *total > 0.0) else { return Value::Null };
        let used = gib("usedGb");
        json!({"totalMiB": (total * 1024.0).trunc() as i64, "freeMiB": used.map(|used| ((total - used).max(0.0) * 1024.0).trunc() as i64)})
    }

    fn gpus(&self) -> Vec<&'view Value> {
        self.record.and_then(|record| record.get("gpus")?.as_array()).into_iter().flatten().collect()
    }

    /// Its cards by UUID, with the board's number and the memory the report says; a card that reports no UUID cannot be granted.
    pub fn cards(&self) -> Vec<Value> {
        self.gpus().into_iter().filter_map(Self::card).collect()
    }

    fn card(gpu: &Value) -> Option<Value> {
        let uuid = gpu.get("uuid")?.as_str().filter(|uuid| !uuid.is_empty())?;
        let index = Coerce::int(gpu.get("index")?)?;
        let mib = |key: &str| gpu.get(key).and_then(Coerce::float).map(|mib| mib.trunc() as i64);
        Some(json!({"uuid": uuid, "index": index, "name": gpu["name"], "memoryTotalMiB": mib("memoryTotalMiB"),
            "memoryFreeMiB": mib("memoryFreeMiB")}))
    }

    /// The board's number of the card with this UUID in the current report; none where the report has no such card.
    pub fn board(&self, uuid: &str) -> Option<u32> {
        let card = self.cards().into_iter().find(|card| card["uuid"] == uuid)?;
        card.get("index").and_then(Value::as_u64).and_then(|index| u32::try_from(index).ok())
    }

    /// The board numbers of every card of the report.
    pub fn boards(&self) -> Vec<u32> {
        self.cards().iter().filter_map(|card| card["index"].as_u64().and_then(|index| u32::try_from(index).ok())).collect()
    }
}
