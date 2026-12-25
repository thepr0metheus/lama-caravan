//! How much video memory one running assembly can release, in one machine report.
use crate::topology::nodes::TopologyNodes;
use rules::Coerce;
use serde_json::Value;
use std::collections::BTreeMap;

/// Both placement previews and on-demand rotation need the measured use of this copy alone.
pub(super) struct GpuRelease;

impl GpuRelease {
    /// A positive measurement on one card also establishes zero use on other reported cards.
    pub(super) fn measured(host: &Value, gpus: &[Value], node: &Value) -> Option<BTreeMap<u32, f64>> {
        let own = TopologyNodes::pids_of(node);
        for other in host.get("llamaNodes")?.as_array()?.iter().filter(|n| !std::ptr::eq(*n, node)) {
            if !own.is_disjoint(&TopologyNodes::pids_of(other)) {
                return None;
            }
        }
        let mut cards = BTreeMap::new();
        let mut amounts = BTreeMap::new();
        for gpu in gpus {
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
            let gpu = gpus.iter().find(|g| Coerce::str_of(g.get("index")).parse() == Ok(card))?;
            if gpu.get("memoryUsedMiB").and_then(Coerce::float).is_some_and(|used| *sum > used) {
                return None;
            }
        }
        Some(amounts)
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_report_must_identify_the_copy_card_and_released_memory() {
        let cards =
            [json!({"index":"1","uuid":"B","memoryUsedMiB":"24914"}), json!({"index":"0","uuid":"A","memoryUsedMiB":400})];
        let mut host = json!({"llamaNodes":[{"pid":7,"pids":[7,8]}, {"pid":9}],
            "computeApps":[{"pid":7,"gpuUuid":"B","usedMiB":20000},{"pid":8,"gpuUuid":"B","usedMiB":4868},
                {"pid":9,"gpuUuid":"B","usedMiB":46},{"pid":7,"gpuUuid":"A","usedMiB":300}]});
        let measure = |record: &Value| GpuRelease::measured(record, &cards, &record["llamaNodes"][0]);
        assert_eq!(measure(&host), Some(BTreeMap::from([(0, 300.), (1, 24868.)])));
        host["llamaNodes"][1]["pids"] = json!([8]);
        assert_eq!(measure(&host), None);
        host["llamaNodes"][1]["pids"] = json!([]);
        for mib in [0, -1, 5000] {
            host["computeApps"][1]["usedMiB"] = json!(mib);
            assert_eq!(measure(&host), None);
        }
        host["computeApps"][1] = json!({"pid":7,"gpuUuid":"B","usedMiB":123});
        assert_eq!(measure(&host), None);
        host["computeApps"] = json!([]);
        assert_eq!(measure(&host), None);
    }
}
