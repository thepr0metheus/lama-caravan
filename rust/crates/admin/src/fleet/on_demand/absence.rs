//! A card missing from consecutive reports (#772). The controller's first sight of the gap times it, even when no request
//! waits. The scout's clock identifies a report, never its age. The history lives and dies with the report's other figures.

use super::Kept;
use super::placement::CardRoom;
use super::view::{CellView, GroupView};
use crate::domain::host_figures::HostFigures;
use crate::fleet::reports::CardsRead;
use crate::store::base::Document;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

pub(in crate::fleet) struct CardGaps;

impl CardGaps {
    const GRACE: f64 = 30.0;

    /// Only a report replaces these figures, in the same change as the cards. Rebuild from the cards still missing:
    /// even one report naming a card between two passes ends its absence.
    pub(in crate::fleet) fn record(doc: &Document, host: &str, report: &Value, payload: &Value, now: f64) -> Value {
        let kept = Kept::of(doc);
        let groups = kept.readings().iter().filter_map(|(_, read)| read.as_ref().ok()).filter(|group| group.host == host);
        let rooms = CardRoom::of_record(report);
        let previous = kept.section("hosts").and_then(|hosts| hosts.get(host)?.get(HostFigures::GAPS));
        // Older scouts give only the report's time. Without either stamp the controller has only the receipt.
        let stamp = match (CardsRead::said_at(payload), CardsRead::of(payload)) {
            (None, None) => json!(now as i64),
            stamps => json!(stamps),
        };
        let mut gaps = Map::new();
        for card in groups.flat_map(|group| group.cards()) {
            if rooms.iter().any(|room| room.card == *card) {
                continue;
            }
            let key = card.to_string();
            let gap = match previous.and_then(|rows| rows.get(&key)) {
                Some(row) => {
                    json!({"since": row["since"], "first": row["first"], "again": row["again"] == true || row["first"] != stamp})
                }
                None => json!({"since": now, "first": stamp, "again": false}),
            };
            gaps.insert(key, gap);
        }
        let mut stored = report.clone();
        if !gaps.is_empty() {
            Coerce::put(&mut stored, HostFigures::GAPS, Value::Object(gaps));
        }
        stored
    }

    pub(super) fn confirmed(record: &Value, now: f64) -> BTreeSet<u32> {
        let rows = record.get(HostFigures::GAPS).and_then(Value::as_object);
        rows.into_iter()
            .flatten()
            .filter_map(|(card, gap)| {
                let old = now - gap.get("since")?.as_f64()? >= Self::GRACE;
                card.parse().ok().filter(|_| old && gap["again"] == true)
            })
            .collect()
    }
}

impl GroupView {
    /// A placement refusal for this reading alone. Do not bar a running model or start a retry timer when a card returns.
    pub(super) fn lost(&self, cell: &CellView) -> Option<String> {
        if self.gone.is_empty() || cell.up || cell.coming || cell.restarting {
            return None;
        }
        cell.mover.fit(&self.rooms, self.group.cards()).lost(&self.gone)
    }
}
