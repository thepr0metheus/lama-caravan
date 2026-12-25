//! What changed in the board's picture since a version a page holds (issue #85, stage 4). A report of one machine changed its record
//! and its cells, and the whole picture went again — 33 KB zipped a read after stages 1–3, two reads in three. The picture is read by
//! its items: each machine without its cells, each cell of a machine, each scout's report, and each other part of the answer. A page
//! that names the version it holds gets the items that changed since, the order of what there is (so what went is what the order no
//! longer names), and the parts that went; it puts them together with its copy itself (static/js/topology-merge.js). What the page
//! gets back is the same picture a full read gives.

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// The picture by its items, and what changed of them.
pub struct PictureItems;

impl PictureItems {
    /// The parts that are not items of their own: the machines, their cells and the scouts' reports are; the moment and the version
    /// are the answer's own.
    const NOT_PARTS: [&'static str; 4] = ["nodes", "hosts", "time", "stateVersion"];

    fn sum(value: &Value) -> u64 {
        let mut hasher = DefaultHasher::new();
        rules::PythonJson::compact_letters(value).hash(&mut hasher);
        hasher.finish()
    }

    /// A machine without its cells.
    fn bare(node: &Value) -> Value {
        let fields = node.as_object().into_iter().flatten().filter(|(key, _)| *key != "servers");
        Value::Object(fields.map(|(key, said)| (key.clone(), said.clone())).collect())
    }

    fn rows<'a>(picture: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
        picture.get(key).and_then(Value::as_array).into_iter().flatten()
    }

    fn id(row: &Value, key: &str) -> String {
        rules::Coerce::text(row.get(key))
    }

    /// Each item of the picture by its key, with the sum of what it says: `node:<id>`, `cell:<node>/<cell>`, `host:<id>`, `part:<key>`.
    /// A machine whose cells cannot each be named (a row with no `cellId`) is one item of cells, `cells:<node>`, sent whole.
    pub fn sums(picture: &Value) -> BTreeMap<String, u64> {
        let mut out = BTreeMap::new();
        for node in Self::rows(picture, "nodes") {
            let id = Self::id(node, "id");
            out.insert(format!("node:{id}"), Self::sum(&Self::bare(node)));
            let cells: Vec<&Value> = Self::rows(node, "servers").collect();
            if cells.iter().all(|cell| !Self::id(cell, "cellId").is_empty()) {
                for cell in cells {
                    out.insert(format!("cell:{id}/{}", Self::id(cell, "cellId")), Self::sum(cell));
                }
            } else {
                out.insert(format!("cells:{id}"), Self::sum(node.get("servers").unwrap_or(&Value::Null)));
            }
        }
        for host in Self::rows(picture, "hosts") {
            out.insert(format!("host:{}", Self::id(host, "id")), Self::sum(host));
        }
        for (key, value) in picture.as_object().into_iter().flatten().filter(|(key, _)| !Self::NOT_PARTS.contains(&key.as_str()))
        {
            out.insert(format!("part:{key}"), Self::sum(value));
        }
        out
    }

    /// The sum of the whole picture, from the sums of its items.
    pub fn whole(sums: &BTreeMap<String, u64>) -> u64 {
        let mut hasher = DefaultHasher::new();
        sums.hash(&mut hasher);
        hasher.finish()
    }

    /// What changed in `picture` since the picture whose item sums are `before` (version `since`): the machines, cells, reports and
    /// parts whose sums differ or that are new, the order of the machines, of each one's cells and of the reports, and the parts that
    /// went. `changesSince` names the version it is reckoned from.
    pub fn changes(picture: &Value, before: &BTreeMap<String, u64>, since: &str) -> Value {
        let now = Self::sums(picture);
        let moved = |key: &str| now.get(key) != before.get(key);
        let mut nodes = Vec::new();
        let mut cells = Map::new();
        let mut cell_order = Map::new();
        for node in Self::rows(picture, "nodes") {
            let id = Self::id(node, "id");
            if moved(&format!("node:{id}")) {
                nodes.push(Self::bare(node));
            }
            let rows: Vec<&Value> = Self::rows(node, "servers").collect();
            if now.contains_key(&format!("cells:{id}")) {
                if moved(&format!("cells:{id}")) {
                    cells.insert(id.clone(), json!(rows));
                }
                cell_order.insert(id, Value::Null);
                continue;
            }
            let changed: Vec<&Value> =
                rows.iter().copied().filter(|cell| moved(&format!("cell:{id}/{}", Self::id(cell, "cellId")))).collect();
            if !changed.is_empty() {
                cells.insert(id.clone(), json!(changed));
            }
            cell_order.insert(id, json!(rows.iter().map(|cell| Self::id(cell, "cellId")).collect::<Vec<_>>()));
        }
        let hosts: Vec<&Value> =
            Self::rows(picture, "hosts").filter(|host| moved(&format!("host:{}", Self::id(host, "id")))).collect();
        let fields = picture.as_object().into_iter().flatten().filter(|(key, _)| !Self::NOT_PARTS.contains(&key.as_str()));
        let parts: Map<String, Value> =
            fields.filter(|(key, _)| moved(&format!("part:{key}"))).map(|(key, said)| (key.clone(), said.clone())).collect();
        let gone: Vec<String> = before
            .keys()
            .filter_map(|key| key.strip_prefix("part:"))
            .filter(|key| !now.contains_key(&format!("part:{key}")))
            .map(String::from)
            .collect();
        json!({
            "changesSince": since,
            "stateVersion": picture.get("stateVersion"),
            "time": picture.get("time"),
            "nodes": nodes,
            "cells": cells,
            "hosts": hosts,
            "parts": parts,
            "removedParts": gone,
            "order": {
                "nodes": Self::rows(picture, "nodes").map(|node| Self::id(node, "id")).collect::<Vec<_>>(),
                "cells": cell_order,
                "hosts": Self::rows(picture, "hosts").map(|host| Self::id(host, "id")).collect::<Vec<_>>(),
            },
        })
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;

    fn picture() -> Value {
        json!({
            "nodes": [
                {"id": "box", "gpus": [1], "servers": [{"cellId": "c1", "phase": "running"}, {"cellId": "c2", "phase": "stopped"}]},
                {"id": "old", "gpus": [], "servers": [{"port": 9, "phase": "running"}]},
            ],
            "hosts": [{"id": "box", "lastSeen": 1}],
            "pools": [{"id": "a"}],
            "reader": {"name": null},
            "time": 100,
            "stateVersion": "e-1",
        })
    }

    #[test]
    fn each_item_is_summed_on_its_own_and_the_moment_is_none() {
        let sums = PictureItems::sums(&picture());
        let keys: Vec<&str> = sums.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            ["cell:box/c1", "cell:box/c2", "cells:old", "host:box", "node:box", "node:old", "part:pools", "part:reader"],
            "each machine, each named cell, a machine's cells whole when one has no name, each report and each other part"
        );
        let mut later = picture();
        later["time"] = json!(200);
        later["stateVersion"] = json!("e-2");
        assert_eq!(
            PictureItems::whole(&PictureItems::sums(&later)),
            PictureItems::whole(&sums),
            "negative: the moment is no item"
        );
        later["nodes"][0]["servers"][1]["phase"] = json!("running");
        assert_ne!(
            PictureItems::whole(&PictureItems::sums(&later)),
            PictureItems::whole(&sums),
            "a cell that changed changes the whole"
        );
    }

    #[test]
    fn what_changed_is_the_items_that_moved_and_the_order_of_what_there_is() {
        let before = PictureItems::sums(&picture());
        let mut now = picture();
        now["nodes"][0]["servers"][1]["phase"] = json!("running");
        now["nodes"][0]["servers"].as_array_mut().unwrap().remove(0);
        now["nodes"][1]["servers"][0]["phase"] = json!("stopped");
        now["pools"] = json!([{"id": "b"}]);
        now.as_object_mut().unwrap().shift_remove("reader");
        now["stateVersion"] = json!("e-2");
        let changes = PictureItems::changes(&now, &before, "e-1");
        assert_eq!(
            (changes["changesSince"].clone(), changes["stateVersion"].clone(), changes["nodes"].clone()),
            (json!("e-1"), json!("e-2"), json!([])),
            "reckoned from the version named; negative: no machine's own record moved"
        );
        assert_eq!(
            changes["cells"],
            json!({"box": [{"cellId": "c2", "phase": "running"}], "old": [{"port": 9, "phase": "stopped"}]}),
            "the cell that changed; a machine's cells that have no name, whole"
        );
        assert_eq!(
            changes["order"]["cells"],
            json!({"box": ["c2"], "old": null}),
            "the cell that went is what the order no longer names; cells sent whole have no order"
        );
        assert_eq!(
            (changes["parts"].clone(), changes["removedParts"].clone(), changes["hosts"].clone()),
            (json!({"pools": [{"id": "b"}]}), json!(["reader"]), json!([])),
            "the part that changed, the part that went; negative: the report that did not move is not sent"
        );
        let same = PictureItems::changes(&picture(), &before, "e-1");
        assert_eq!(
            (same["cells"].clone(), same["parts"].clone(), same["order"]["nodes"].clone()),
            (json!({}), json!({}), json!(["box", "old"])),
            "negative: nothing changed, nothing sent but the order"
        );
    }
}
