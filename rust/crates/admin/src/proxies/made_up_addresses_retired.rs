//! The addresses the proxy's document held that nobody gave, retired at the controller's start (issue #126).
//!
//! Until then the normalizer gave every client's record 127.0.0.1:8080, or left it the address of an older kind; yet a client calls
//! a pool or a model by its name, and the proxy wrote that address into the journal as where its requests had gone. A pool's output
//! was stored at 127.0.0.1:8080 as well, though a pool goes by its provider; and an output with no id or no address was named `o1`
//! and put at 127.0.0.1:8080. The normalizer makes none of these now (`RouterDsl::route`, `RouterDsl::output`), and refuses an output
//! it cannot name or call: a file written before is cleared of them first, in the file's writers' turn, or it would not read.
//!
//! Sorted, not swept: a client's record is a live client — its id, key, name and settings stay — and only the address it held is
//! junk; an output with its id and its address stays as it is. Run at every start, it finds nothing to do after the first.

use super::config::ProxiesConfig;
use super::dsl::RouterDsl;
use crate::app::App;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// The retirement of the addresses nobody gave.
pub struct MadeUpAddressesRetired;

impl MadeUpAddressesRetired {
    /// The fields of an address, on a client's record and on an output.
    const ADDRESS: [&'static str; 2] = ["upstreamHost", "upstreamPort"];

    /// `row` without its address; what it said, `None` when it said none.
    fn address_taken(row: &mut Value) -> Option<Value> {
        let [host, port] = Self::ADDRESS.map(|field| Coerce::take(row, field));
        (host.is_some() || port.is_some()).then(|| json!({"host": host, "port": port}))
    }

    /// Each client's record without the address it held: the clients that held one, each with what it said.
    fn clients(payload: &mut Value) -> Vec<Value> {
        let routes = payload.get_mut("routes").and_then(Value::as_array_mut).into_iter().flatten();
        routes
            .filter_map(|route| {
                let label = Coerce::text(route.get("label"));
                Self::address_taken(route).map(|said| json!({"label": label, "said": said}))
            })
            .collect()
    }

    /// Each router's outputs as the normalizer takes them now: a pool's without the address it never had, and one with no id or no
    /// address taken out with the reason it is refused. The outputs that moved, each with its router.
    fn outputs(payload: &mut Value) -> Vec<Value> {
        let mut moved = Vec::new();
        for router in payload.get_mut("routers").and_then(Value::as_array_mut).into_iter().flatten() {
            let router_id = Coerce::text(router.get("id"));
            if let Some(outputs) = router.get_mut("outputs").and_then(Value::as_array_mut) {
                outputs.retain_mut(|out| {
                    let id = Coerce::text(out.get("id"));
                    match RouterDsl::output(out) {
                        Err(refused) => {
                            moved.push(json!({"router": router_id, "output": id, "gone": refused.message}));
                            false
                        }
                        Ok(read) => {
                            if read.get("upstreamType").and_then(Value::as_str) == Some("cloud")
                                && let Some(said) = Self::address_taken(out)
                            {
                                moved.push(json!({"router": router_id, "output": id, "said": said}));
                            }
                            true
                        }
                    }
                });
            }
        }
        moved
    }

    /// The retirement, once a start: `None` when the document holds no such address; else the clients and the outputs it moved.
    pub fn migrate(app: &App) -> Result<Option<Value>, AppError> {
        let (clients, outputs) = ProxiesConfig::of(app).change(|payload| Ok((Self::clients(payload), Self::outputs(payload))))?;
        Ok((!clients.is_empty() || !outputs.is_empty()).then(|| json!({"clients": clients, "outputs": outputs})))
    }

    /// The log's line of what `migrate` moved.
    pub fn line(done: &Value) -> String {
        let said = |row: &Value| {
            let field = |key: &str| {
                row.get("said").and_then(|said| said.get(key)).map_or_else(String::new, |value| Coerce::str_of(Some(value)))
            };
            format!("{}:{}", field("host"), field("port"))
        };
        let clients: Vec<String> = Coerce::list(done.get("clients"))
            .iter()
            .map(|row| format!("{} {}", Coerce::text(row.get("label")), said(row)))
            .collect();
        let outputs: Vec<String> = Coerce::list(done.get("outputs"))
            .iter()
            .map(|row| {
                let what = row.get("gone").map_or_else(
                    || format!("a pool's, it said {}", said(row)),
                    |gone| format!("gone: {}", Coerce::text(Some(gone))),
                );
                format!("{}/{} ({what})", Coerce::text(row.get("router")), Coerce::text(row.get("output")))
            })
            .collect();
        let listed = |rows: Vec<String>| if rows.is_empty() { "none".to_string() } else { rows.join(", ") };
        format!(
            "proxies: no address nobody gave (issue #126) — clients' records keep their keys and settings, not the address they held: {}; outputs: {}",
            listed(clients),
            listed(outputs)
        )
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{TestApp, TestFolder};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    /// A controller whose proxy document is `document`, written as an older release left it.
    fn app_with(folder: &TestFolder, document: &Value) -> Arc<App> {
        let app = TestApp::over(&folder.path, &[]);
        std::fs::create_dir_all(app.proxies.path().parent().unwrap()).unwrap();
        std::fs::write(app.proxies.path(), document.to_string()).unwrap();
        app
    }

    /// The proxy document and its copies, each with what it holds.
    fn files(app: &App) -> BTreeMap<String, Vec<u8>> {
        let folder = std::fs::read_dir(app.proxies.path().parent().unwrap()).unwrap().flatten();
        let ours = folder.filter(|file| file.file_name().to_string_lossy().starts_with("agent-proxies.json"));
        ours.map(|file| (file.file_name().to_string_lossy().into_owned(), std::fs::read(file.path()).unwrap())).collect()
    }

    fn hotel() -> Value {
        json!({"id": "client-hotel", "label": "hotel", "kind": "consumer", "apiKey": "lcv1_hotel", "upstreamHost": "127.0.0.1",
            "upstreamPort": 8080, "upstreamType": "cloud", "providerId": "", "priority": 3})
    }

    fn engine() -> Value {
        json!({"id": "eng:1", "label": "m · Ollama", "upstreamHost": "10.0.0.5", "upstreamPort": 11434, "upstreamType": "engine", "upstreamModel": "m", "engine": "ollama", "hostId": "h"})
    }

    #[test]
    fn what_nobody_gave_leaves_the_file_once_and_what_was_given_stays() {
        let folder = TestFolder::new("made-up-addresses-retired");
        let pool = json!({"id": "cb:p", "label": "☁ P", "target": "pool:p", "upstreamHost": "127.0.0.1", "upstreamPort": 8080, "upstreamType": "cloud", "providerId": "p"});
        let nameless = json!({"label": "x", "upstreamHost": "127.0.0.1", "upstreamPort": 8080, "upstreamType": "llama"});
        let nowhere = json!({"id": "eng:2", "upstreamType": "engine", "upstreamModel": "m"});
        let app = app_with(
            &folder,
            &json!({"routes": [hotel()], "routers": [{"id": "router:default", "outputs": [pool, nameless, nowhere, engine()], "graph": {"nodes": [{"id": "n1", "type": "failover"}]}}]}),
        );
        let done = MadeUpAddressesRetired::migrate(&app).unwrap().unwrap();
        assert_eq!(
            done["clients"],
            json!([{"label": "hotel", "said": {"host": "127.0.0.1", "port": 8080}}]),
            "the client's record loses the address it held, and says what that was"
        );
        let outputs: Vec<String> =
            done["outputs"].as_array().unwrap().iter().map(|row| Coerce::text(row.get("output"))).collect();
        assert_eq!(outputs, ["cb:p", "", "eng:2"], "negative: the engine's output with its id and its address is not named");
        assert!(Coerce::text(done["outputs"][1].get("gone")).starts_with("a router's output needs its id"), "{done}");
        assert!(Coerce::text(done["outputs"][2].get("gone")).contains("names no address (no host and no port)"), "{done}");
        let stored = ProxiesConfig::of(&app).read_payload();
        let client = &stored["routes"][0];
        assert_eq!(
            (client.get("upstreamHost"), client.get("upstreamPort")),
            (None, None),
            "issue #126: no 127.0.0.1:8080 on a client"
        );
        assert_eq!(
            (client["apiKey"].clone(), client["priority"].clone()),
            (json!("lcv1_hotel"), json!(3)),
            "negative: its key and settings stay"
        );
        let kept = &stored["routers"][0]["outputs"];
        assert_eq!(kept.as_array().unwrap().len(), 2, "the pool's output and the engine's stay: {kept}");
        assert_eq!((kept[0].get("upstreamHost"), kept[0].get("upstreamPort")), (None, None), "the pool's says no address");
        assert_eq!(
            (kept[1]["upstreamHost"].clone(), kept[1]["upstreamPort"].clone()),
            (json!("10.0.0.5"), json!(11434)),
            "negative: the engine's keeps its own"
        );
        assert!(MadeUpAddressesRetired::line(&done).contains("hotel 127.0.0.1:8080"), "{}", MadeUpAddressesRetired::line(&done));
        let written = files(&app);
        assert!(
            written.keys().any(|name| name.starts_with("agent-proxies.json.bak-graph-")),
            "the file with a graph is kept beside it first"
        );
        assert_eq!(MadeUpAddressesRetired::migrate(&app).unwrap(), None, "the second start finds nothing to do");
        assert!(files(&app) == written, "and writes no byte");
    }

    #[test]
    fn a_pool_s_address_alone_is_reason_enough_to_write() {
        let folder = TestFolder::new("made-up-addresses-pool");
        let client = json!({"id": "client-hotel", "label": "hotel", "kind": "consumer", "apiKey": "lcv1_hotel"});
        let pool = json!({"id": "cb:p", "label": "☁ P", "upstreamHost": "127.0.0.1", "upstreamPort": 8080, "upstreamType": "cloud", "providerId": "p"});
        let app = app_with(&folder, &json!({"routes": [client], "routers": [{"id": "router:default", "outputs": [pool]}]}));
        let done = MadeUpAddressesRetired::migrate(&app).unwrap().unwrap();
        assert_eq!(done["clients"], json!([]), "negative: a client with no address is not named");
        assert_eq!(done["outputs"][0]["output"], json!("cb:p"));
        let kept = &ProxiesConfig::of(&app).read_payload()["routers"][0]["outputs"][0];
        assert_eq!(
            (kept["id"].clone(), kept.get("upstreamHost"), kept.get("upstreamPort")),
            (json!("cb:p"), None, None),
            "the step takes the pool's address off itself: nothing else here would have made the file be written"
        );
    }

    #[test]
    fn a_file_with_no_address_nobody_gave_is_not_written() {
        let folder = TestFolder::new("made-up-addresses-none");
        let client = json!({"id": "client-hotel", "label": "hotel", "kind": "consumer", "apiKey": "lcv1_hotel"});
        let app = app_with(&folder, &json!({"routes": [client], "routers": [{"id": "router:default", "outputs": [engine()]}]}));
        let before = files(&app);
        assert_eq!(
            MadeUpAddressesRetired::migrate(&app).unwrap(),
            None,
            "a client with no address and an output with its own: nothing to do"
        );
        assert!(files(&app) == before, "negative: the file is not touched, though an older release wrote it");
    }
}
