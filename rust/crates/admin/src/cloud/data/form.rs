//! The forms of `cloud-providers.json`: every one a controller ever wrote is read, and the one of today is written.

use super::CloudData;
use crate::common::misc::CloudFileKeys;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

impl CloudData<'_> {
    const LEGACY_KEYS: [&'static str; 3] = ["blocks", "deletedModels", "sets"];

    fn objects_with_id(raw: Option<&Value>) -> Vec<Value> {
        let rows = raw.and_then(Value::as_array).into_iter().flatten();
        rows.filter(|row| row.is_object() && Coerce::truthy(row.get("id"))).cloned().collect()
    }

    /// `parsed`, a file in any of its forms, as accounts, pools, the subscription models' levels, the models added to Routing and the providers
    /// on the main board; and, in a file of the old form, its model blocks.
    pub fn parse(parsed: Option<&Value>) -> Value {
        let mut data = json!({"accounts": [], "pools": [], "migrations": []});
        let says = |key: &str| parsed.and_then(|parsed| parsed.get(key)).is_some();
        if says("accounts") || says("blocks") || says("pools") {
            let at = |key: &str| parsed.and_then(|parsed| parsed.get(key));
            Coerce::put(&mut data, "pools", Value::Array(Self::objects_with_id(at("pools"))));
            for (key, said) in CloudFileKeys::read(parsed) {
                Coerce::put(&mut data, &key, said);
            }
            let done = at("migrations").and_then(Value::as_array).into_iter().flatten();
            Coerce::put(&mut data, "migrations", Value::Array(done.filter(|row| row.is_string()).cloned().collect()));
            Coerce::put(&mut data, "accounts", Value::Array(Self::objects_with_id(at("accounts"))));
            if at("blocks").and_then(Value::as_array).is_some_and(|blocks| !blocks.is_empty()) {
                Coerce::put(&mut data, "blocks", Value::Array(Self::objects_with_id(at("blocks"))));
            }
            if let Some(deleted) = at("deletedModels").filter(|said| said.is_object() && Coerce::truthy(Some(*said))) {
                Coerce::put(&mut data, "deletedModels", deleted.clone());
            }
            if let Some(sets) = at("sets").filter(|said| said.is_array() && Coerce::truthy(Some(*said))) {
                Coerce::put(&mut data, "sets", sets.clone());
            }
            return data;
        }
        let legacy =
            if parsed.is_some_and(Value::is_object) { parsed.and_then(|parsed| parsed.get("providers")) } else { parsed };
        if let Some(rows) = legacy.and_then(Value::as_array) {
            Self::read_the_oldest(&mut data, rows);
        }
        data
    }

    /// The first form of the file: a provider was an account and a block at once.
    fn read_the_oldest(data: &mut Value, rows: &[Value]) {
        let (mut accounts, mut blocks) = (Vec::new(), Vec::new());
        for row in rows.iter().filter(|row| row.is_object() && Coerce::truthy(row.get("id"))) {
            let id = Coerce::str_of(row.get("id"));
            let word = |key: &str, otherwise: &str| {
                let said = Coerce::text(row.get(key));
                if said.is_empty() { otherwise.to_string() } else { said }
            };
            let account = format!("{id}-acct");
            accounts.push(json!({"id": account, "type": word("type", "openai"), "name": word("name", &id), "baseUrl": word("baseUrl", ""), "authMode": "apiKey"}));
            blocks.push(json!({"id": id, "accountId": account, "name": word("name", &id), "model": word("model", ""), "modelMode": word("modelMode", "rewrite")}));
        }
        Coerce::put(data, "accounts", Value::Array(accounts));
        Coerce::put(data, "blocks", Value::Array(blocks));
    }

    /// The migrations `data` has been through, with `more`, as a save keeps them.
    pub fn with_migrations(data: &mut Value, more: &[&str]) {
        let rows = data.get("migrations").and_then(Value::as_array).into_iter().flatten();
        let mut all: BTreeSet<String> = rows.filter_map(Value::as_str).map(str::to_string).collect();
        all.extend(more.iter().map(|word| (*word).to_string()));
        Coerce::put(data, "migrations", json!(all));
    }

    /// `data` as the file holds it, in the order a person reads it: what an account is first.
    pub(super) fn filed(data: &Value) -> Value {
        let mut migrations = json!({"migrations": data.get("migrations").cloned().unwrap_or_else(|| json!([]))});
        Self::with_migrations(&mut migrations, &[]);
        let mut out = Map::new();
        out.insert("accounts".to_string(), data.get("accounts").cloned().unwrap_or_else(|| json!([])));
        out.insert("pools".to_string(), data.get("pools").cloned().unwrap_or_else(|| json!([])));
        out.insert("migrations".to_string(), migrations.get("migrations").cloned().unwrap_or_else(|| json!([])));
        out.extend(CloudFileKeys::read(Some(data)));
        for key in Self::LEGACY_KEYS {
            if let Some(said) = data.get(key).filter(|said| Coerce::truthy(Some(*said))) {
                out.insert(key.to_string(), said.clone());
            }
        }
        Value::Object(out)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_form_becomes_an_account_and_a_block() {
        let data = CloudData::parse(Some(&json!([{"id": "p", "type": "x", "model": "m"}, {"id": ""}, 5])));
        assert_eq!(data["accounts"][0]["id"], "p-acct");
        assert_eq!(data["blocks"][0]["accountId"], "p-acct");
        assert_eq!(data["blocks"][0]["modelMode"], "rewrite");
        assert_eq!(data["accounts"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn what_a_file_keeps_is_read_with_its_shape() {
        let data = CloudData::parse(Some(&json!({
            "accounts": [{"id": "a"}, {"name": "no id"}], "pools": [{"id": "p"}, 5],
            "migrations": ["m", 5], "levels": {"a": {}}, "addedModels": {}, "sets": [],
        })));
        assert_eq!(data["accounts"], json!([{"id": "a"}]));
        assert_eq!(data["pools"], json!([{"id": "p"}]));
        assert_eq!(data["migrations"], json!(["m"]));
        assert_eq!(data["levels"], json!({"a": {}}));
        assert!(data.get("addedModels").is_none());
        assert!(data.get("sets").is_none());
    }

    #[test]
    fn a_file_of_before_opens_whole_and_its_models_schedules_are_not_read() {
        let mut file =
            json!({"accounts": [{"id": "a"}], "pools": [{"id": "p", "steps": []}], "migrations": [], "levels": {"a": {"m": {}}}});
        let without = CloudData::parse(Some(&file));
        // What a release before #766 kept of a model: the hours it was open in.
        file["schedules"] = json!({"acc:a/m": {"enabled": true, "windows": [{"days": [], "from": "09:00", "to": "18:00"}]}});
        let data = CloudData::parse(Some(&file));
        assert_eq!(data, without, "all the rest of the file is read as if they were not there");
        assert_eq!(CloudData::filed(&data).get("schedules"), None, "and the next write leaves them out");
    }
}
