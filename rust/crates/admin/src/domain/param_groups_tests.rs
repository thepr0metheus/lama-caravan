//! Value and refusal tests for the operator's parameter groups.

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod cases {
    use super::super::*;
    use crate::domain::param_entries::ParamEntries;
    use crate::web::access::{Access, RouteAccess};

    #[test]
    fn a_document_without_groups_reads_the_seed_and_keeps_its_order() {
        let doc = Document::new();
        let rows = ParamGroups::list(&doc).unwrap();
        assert_eq!(rows.len(), ParamGroups::SEED.len());
        assert_eq!(rows[0]["id"], "tabBasics");
        assert_eq!(rows[0]["labelKey"], "tabBasics");
        assert_eq!(rows[10]["id"], "tabToolsService");
        assert_eq!(ParamGroups::ids(&doc).unwrap().len(), ParamGroups::SEED.len());
    }

    #[test]
    fn a_new_group_is_added_renamed_and_ordered_without_touching_the_seed() {
        let mut doc = Document::new();
        let added = ParamGroups::put(&mut doc, &json!({"id": "g-mine", "label": "Mine"})).unwrap();
        let rows = added["groups"].as_array().unwrap();
        assert_eq!(rows.len(), ParamGroups::SEED.len() + 1);
        let added = rows.last().unwrap();
        assert_eq!(added["id"], "g-mine");
        assert_eq!(added["label"], "Mine");
        assert!(added.get("labelKey").is_none());
        let renamed = ParamGroups::put(&mut doc, &json!({"id": "tabChat", "label": "Conversation"})).unwrap();
        let chat = renamed["groups"].as_array().unwrap().iter().find(|g| g["id"] == "tabChat").unwrap();
        assert_eq!(chat["label"], "Conversation");
        assert!(chat.get("labelKey").is_none(), "a renamed group keeps one label, not a key and a text");
        let ids: Vec<Value> = ParamGroups::list(&doc).unwrap().iter().map(|g| g["id"].clone()).collect();
        let mut reversed = ids.clone();
        reversed.reverse();
        let ordered = ParamGroups::order(&mut doc, &json!(reversed)).unwrap();
        assert_eq!(ordered["groups"][0]["id"], "g-mine");
        // A rename without a label keeps the group as it was.
        let kept = ParamGroups::put(&mut doc, &json!({"id": "g-mine"})).unwrap();
        assert_eq!(kept["groups"].as_array().unwrap().iter().find(|g| g["id"] == "g-mine").unwrap()["label"], "Mine");
    }

    #[test]
    fn malformed_groups_and_stale_orders_are_refused_without_a_write() {
        let mut doc = Document::new();
        for bad in [
            json!([]),
            json!({"groups": [], "order": []}),
            json!({"groups": {"g-x": {"id": "g-other", "label": "X"}}, "order": []}),
            json!({"groups": {"g-x": {"id": "g-x"}}, "order": []}),
            json!({"groups": {}, "order": ["g-x", "g-x"]}),
            json!({"groups": {}, "order": [], "futureVersion": 2}),
        ] {
            doc.insert("paramGroups".into(), bad);
            let before = doc.clone();
            assert!(ParamGroups::list(&doc).is_err());
            assert!(ParamGroups::put(&mut doc, &json!({"id": "g-new", "label": "New"})).is_err());
            assert_eq!(doc, before);
        }
        let mut doc = Document::new();
        ParamGroups::put(&mut doc, &json!({"id": "g-mine", "label": "Mine"})).unwrap();
        for bad in [json!(["tabBasics"]), json!(["g-mine", "g-mine"]), json!(["missing"]), Value::Null] {
            let before = doc.clone();
            assert!(ParamGroups::order(&mut doc, &bad).is_err());
            assert_eq!(doc, before);
        }
        for bad in [json!({"id": "g-new"}), json!({"id": "g-new", "label": " Mine "}), json!({"id": "../x", "label": "X"})] {
            assert!(ParamGroups::put(&mut doc, &bad).is_err());
        }
        assert!(ParamGroups::put(&mut doc, &json!({"id": "g-other", "label": "mine"})).is_err(), "labels are unique");
    }

    #[test]
    fn a_group_in_use_is_not_removed_and_an_empty_one_is() {
        let mut doc = Document::new();
        ParamGroups::put(&mut doc, &json!({"id": "g-mine", "label": "Mine"})).unwrap();
        let entry = json!({"id": "u-test", "label": "Test", "help": "A test", "group": "g-mine",
            "kind": {"type": "boolean"}, "memory": false, "carriers": {}});
        ParamEntries::section(&mut doc, "paramEntries").unwrap().insert("u-test".into(), entry);
        let before = doc.clone();
        assert!(ParamGroups::remove(&mut doc, "g-mine").is_err());
        assert_eq!(doc, before);
        ParamEntries::section(&mut doc, "paramEntries").unwrap().shift_remove("u-test");
        let answer = ParamGroups::remove(&mut doc, "g-mine").unwrap();
        assert_eq!(answer["groups"].as_array().unwrap().len(), ParamGroups::SEED.len());
        assert!(ParamGroups::ids(&doc).unwrap().iter().all(|id| id != "g-mine"));
    }

    #[test]
    fn every_group_write_is_administrator_only() {
        assert!(RouteAccess::viewer_may("GET", "/api/param-groups"));
        for path in ["/api/param-groups/put", "/api/param-groups/remove", "/api/param-groups/order"] {
            assert_eq!(RouteAccess::kind("POST", path), Access::Session);
            assert!(!RouteAccess::viewer_may("POST", path));
        }
    }
}
