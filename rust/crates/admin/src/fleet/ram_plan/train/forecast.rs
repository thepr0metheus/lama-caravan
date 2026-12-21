//! GPU measurements for a replacement preview, independent of launch reservations.
use super::*;
use crate::fleet::server_cells::ServerCells;
use crate::topology::nodes::TopologyNodes;
use std::collections::BTreeMap;

impl Train<'_> {
    /// Only a named replacement may set aside an existing process. A matching configuration
    /// alone can also mean a second copy. Never use the reservation as a GPU measurement.
    fn released_mib(&self, node: &Value) -> Option<BTreeMap<u32, f64>> {
        let host = self.host.as_ref()?;
        let own = TopologyNodes::pids_of(node);
        for other in host.get("llamaNodes")?.as_array()?.iter().filter(|n| !std::ptr::eq(*n, node)) {
            if !own.is_disjoint(&TopologyNodes::pids_of(other)) {
                return None;
            }
        }
        let mut cards = BTreeMap::new();
        let mut amounts = BTreeMap::new();
        for gpu in &self.gpus {
            let uuid = gpu.get("uuid")?.as_str().filter(|s| !s.is_empty())?;
            let card = Coerce::str_of(gpu.get("index")).parse::<u32>().ok()?;
            if cards.insert(uuid, card).is_some() || amounts.insert(card, 0.).is_some() {
                return None;
            }
        }
        // The scout returns an empty list on probe failure and 0 for unreadable usage.
        // Only a positive observation of this copy can establish its absence on another card.
        let mut seen = BTreeMap::new();
        for app in host.get("computeApps")?.as_array()? {
            let pid = app.get("pid")?.as_i64().filter(|p| *p > 0)?;
            let card = *cards.get(app.get("gpuUuid")?.as_str()?)?;
            if !own.contains(&pid) {
                continue;
            }
            let mib = app.get("usedMiB")?.as_f64().filter(|m| *m > 0.)?;
            if seen.insert((card, pid), mib).is_some_and(|previous| previous != mib) {
                return None;
            }
        }
        if seen.is_empty() {
            return None;
        }
        for ((card, _), mib) in seen {
            let sum = amounts.get_mut(&card)?;
            *sum += mib;
            if self.gpu(card)?.get("memoryUsedMiB").and_then(Coerce::float).is_some_and(|used| *sum > used) {
                return None;
            }
        }
        Some(amounts)
    }

    /// Compute the gap once, after the engine has identified an exact size or only a lower bound.
    pub(super) fn card_forecast(&self, result: &mut Value, cell: &PlannedCell) {
        let mut copies =
            self.host.as_ref().and_then(|h| h.get("llamaNodes")).and_then(Value::as_array).into_iter().flatten().filter(|n| {
                matches!(cell, PlannedCell::Named(id) if ServerCells::node_cell(n).as_ref()==Some(id)) && CellRamPlan::node_up(n)
            });
        let copy = copies.next();
        let measured = copy.filter(|_| copies.next().is_none()).and_then(|node| self.released_mib(node));
        let Some(lanes) = result.get_mut("memory").and_then(|m| m.get_mut("cards")).and_then(Value::as_array_mut) else { return };
        for lane in lanes {
            let mut room = lane.get("freeMiB").and_then(Value::as_f64);
            if copy.is_some() {
                let card = lane.get("card").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok());
                let release = card.and_then(|n| measured.as_ref()?.get(&n).copied());
                Coerce::put(lane, "releaseMiB", json!(release));
                room = room.zip(release).map(|(free, own)| free + own);
            }
            let total = lane.get("totalBytes").and_then(Value::as_u64);
            let known = total.or_else(|| lane.get("lowerBytes").and_then(Value::as_u64));
            let short = known
                .zip(room)
                .map(|(bytes, free)| ((bytes as f64 / CellRamPlan::MIB - free) / 1024.).max(0.))
                .filter(|gap| total.is_some() || *gap > 0.);
            Coerce::put(lane, "shortGiB", json!(short));
        }
    }
}

impl Train<'_> {
    fn changed() -> AppError {
        AppError::with_status("occupants changed", 409).said("trainReload", std::iter::empty::<(&str, &str)>())
    }

    fn free_cards(&mut self, released: &BTreeMap<u32, f64>) -> Result<(), AppError> {
        for gpu in &mut self.gpus {
            let index = Coerce::str_of(gpu.get("index")).parse::<u32>().map_err(|_| Self::changed())?;
            let Some(&mib) = released.get(&index).filter(|m| **m > 0.) else { continue };
            let Some(free) = gpu.get("memoryFreeMiB").and_then(Coerce::float) else { continue };
            if gpu.get("memoryTotalMiB").and_then(Coerce::float).is_some_and(|total| free + mib > total) {
                return Err(Self::changed());
            }
            if let Some(used) = gpu.get("memoryUsedMiB").and_then(Coerce::float) {
                if used < mib {
                    return Err(Self::changed());
                }
                Coerce::put(gpu, "memoryUsedMiB", json!(used - mib));
            }
            Coerce::put(gpu, "memoryFreeMiB", json!(free + mib));
        }
        Ok(())
    }

    /// Simulate only the stops named in the draft. The controller measures their processes,
    /// never a byte count supplied by the browser. The original report stays untouched.
    pub(crate) fn after_stops(mut self, body: &Value) -> Result<Self, AppError> {
        let Some(request) = body.get("evict") else { return Ok(self) };
        if body.get("cellId").is_some() || body.get("train") != Some(&Value::Bool(true)) {
            return Err(Self::changed());
        }
        let nodes = self.host.as_ref().and_then(|h| h.get("llamaNodes")).and_then(Value::as_array).ok_or_else(Self::changed)?;
        let mut gone = std::collections::BTreeSet::new();
        let mut released = BTreeMap::new();
        let mut charge = 0.;
        for item in request.as_array().ok_or_else(Self::changed)? {
            let id = item.get("cellId").and_then(rules::CellId::read).ok_or_else(Self::changed)?;
            let pid = item.get("pid").and_then(Value::as_i64).filter(|p| *p > 0).ok_or_else(Self::changed)?;
            let mut copies = nodes.iter().filter(|n| ServerCells::node_cell(n).as_ref() == Some(&id));
            let node = copies.next().ok_or_else(Self::changed)?;
            if copies.next().is_some()
                || !gone.insert(id)
                || !CellRamPlan::node_up(node)
                || node.get("pid").and_then(Value::as_i64) != Some(pid)
                || nodes.iter().any(|other| {
                    !std::ptr::eq(other, node) && !TopologyNodes::pids_of(node).is_disjoint(&TopologyNodes::pids_of(other))
                })
            {
                return Err(Self::changed());
            }
            if let Some(measured) = self.released_mib(node) {
                for (card, mib) in measured {
                    *released.entry(card).or_insert(0.) += mib;
                }
            }
            // The scope charge is what a restart sets aside. RSS includes reclaimable file pages.
            if let Some(bytes) = node.get("memory").and_then(|m| m.get("chargeBytes")).and_then(Coerce::float).filter(|n| *n > 0.)
            {
                charge += bytes / 1073741824.;
            }
        }
        self.free_cards(&released)?;
        let host = self.host.as_mut().ok_or_else(Self::changed)?;
        if let Some(ram) = host.pointer_mut("/cpu/ram")
            && let Some(used) = ram.get("usedGb").and_then(Coerce::float).filter(|n| *n >= charge)
        {
            Coerce::put(ram, "usedGb", json!(used - charge));
        }
        // Removing the rows also removes their promises from ScopeBound, exactly once.
        if let Some(rows) = host.get_mut("llamaNodes").and_then(Value::as_array_mut) {
            rows.retain(|row| !ServerCells::node_cell(row).is_some_and(|id| gone.contains(&id)));
        }
        Coerce::put(host, "gpus", json!(self.gpus));
        Ok(self)
    }
}
