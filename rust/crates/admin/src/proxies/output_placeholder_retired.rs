//! The output a router with none was given until issue #114, retired from the proxy's document.
//!
//! A router with no outputs was stored with one: `o1`, «llama :8080», at 127.0.0.1:8080. Nothing stood behind it. The board's picture
//! did not show it — a read rewrites the outputs from the stores —, but the file held it, every save answered with it, and the proxy,
//! which reads the file, took it for a server of the controller's own: its places watch asked 127.0.0.1:8080 for `/slots` every 10 s,
//! and a pool's row naming `o1` would have sent its requests there. The normalizer gives a router with no outputs none now
//! (`RouterDsl::router`); this takes the one stored before out of the file, at the start, in the file's writers' turn
//! (`ProxiesConfig::change`). What named it — the default, a rule, a cable — goes with it through the document's door, which keeps
//! only what names an output the router has. Run at every start, it finds nothing to do after the first: nothing writes it any more.

use super::config::ProxiesConfig;
use crate::app::App;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// The retirement of the made-up output.
pub struct OutputPlaceholderRetired;

impl OutputPlaceholderRetired {
    /// The output as it was stored, field for field: what the normalizer made for a router with no outputs until issue #114. It lives
    /// here alone, to be known by: nothing makes it any more.
    pub(crate) fn stored() -> Value {
        json!({"id": "o1", "label": "llama :8080", "target": "skynet:llama-server:8080", "upstreamHost": "127.0.0.1", "upstreamPort": 8080, "upstreamType": "llama", "providerId": ""})
    }

    /// Whether `output` is that output, field for field: every write normalized it to these seven fields and no other, so nothing
    /// else can have been added to it. An output named `o1` on an address of its own is somebody's, and stays.
    fn is_it(output: &Value, stored: &Value) -> bool {
        output == stored
    }

    /// The made-up output taken out of every router of `payload`; the ids of the routers it left, in their order.
    pub fn retire(payload: &mut Value) -> Vec<String> {
        let stored = Self::stored();
        let mut left = Vec::new();
        for router in payload.get_mut("routers").and_then(Value::as_array_mut).into_iter().flatten() {
            let id = Coerce::text(router.get("id"));
            if let Some(outputs) = router.get_mut("outputs").and_then(Value::as_array_mut) {
                let held = outputs.len();
                outputs.retain(|output| !Self::is_it(output, &stored));
                if outputs.len() != held {
                    left.push(id);
                }
            }
        }
        left
    }

    /// The retirement, once a start: `None` when no router holds the output; else the routers it went from. One change of the file:
    /// a router saved in the meantime is not written over (issue #107), and a file that holds no such output is not written at all.
    pub fn migrate(app: &App) -> Result<Option<Value>, AppError> {
        let left = ProxiesConfig::of(app).change(|payload| Ok(Self::retire(payload)))?;
        Ok((!left.is_empty()).then(|| json!({"routers": left})))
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

    fn router<'doc>(payload: &'doc Value, id: &str) -> &'doc Value {
        payload["routers"].as_array().unwrap().iter().find(|row| row["id"] == json!(id)).unwrap()
    }

    #[test]
    fn the_made_up_output_leaves_the_file_once_and_an_output_of_somebody_s_stays() {
        let folder = TestFolder::new("output-placeholder-retired");
        let cabled =
            json!({"nodes": [{"id": "n1", "type": "failover"}], "edges": [{"id": "e1", "from": "rule:n1", "to": "out:o1"}]});
        let somebody_s =
            json!({"id": "o1", "label": "a cell", "upstreamHost": "10.0.0.5", "upstreamPort": 22001, "upstreamType": "llama"});
        let app = app_with(
            &folder,
            &json!({"routes": [], "routers": [
                {"id": "router:default", "outputs": [OutputPlaceholderRetired::stored()], "rules": {"default": "o1"}, "graph": cabled},
                {"id": "r-other", "outputs": [somebody_s], "rules": {"default": "o1"}},
            ]}),
        );
        assert_eq!(
            OutputPlaceholderRetired::migrate(&app).unwrap(),
            Some(json!({"routers": ["router:default"]})),
            "negative: the router whose `o1` stands on an address of its own is not named"
        );
        let stored = ProxiesConfig::of(&app).read_payload();
        let retired = router(&stored, "router:default");
        assert_eq!(retired["outputs"], json!([]), "the router with no outputs is stored with none");
        assert_eq!(retired["rules"]["default"], json!(""), "the default that named it goes, through the door");
        assert_eq!(retired["graph"]["edges"], json!([]), "and so does the cable to it");
        assert_eq!(retired["graph"]["nodes"][0]["id"], json!("n1"), "the node the cable left stays");
        assert_eq!(
            router(&stored, "r-other")["outputs"][0]["upstreamHost"],
            json!("10.0.0.5"),
            "negative: somebody's output stays"
        );
        assert_eq!(router(&stored, "r-other")["rules"]["default"], json!("o1"), "negative: and so does its default");
        let written = files(&app);
        assert!(
            written.keys().any(|name| name.starts_with("agent-proxies.json.bak-graph-")),
            "the file with a graph is kept beside it before the write: {:?}",
            written.keys().collect::<Vec<_>>()
        );
        assert_eq!(OutputPlaceholderRetired::migrate(&app).unwrap(), None, "the second start finds nothing to do");
        assert!(files(&app) == written, "and writes no byte");
    }

    #[test]
    fn a_file_with_no_made_up_output_is_not_written() {
        let folder = TestFolder::new("output-placeholder-none");
        let machine =
            json!({"id": "mm:a", "upstreamType": "machine", "upstreamModel": "m", "upstreamHost": "h", "upstreamPort": 8092});
        let app = app_with(&folder, &json!({"routes": [], "routers": [{"id": "router:default", "outputs": [machine]}]}));
        let before = files(&app);
        assert_eq!(
            OutputPlaceholderRetired::migrate(&app).unwrap(),
            None,
            "a router with an output of a machine's model has none to lose"
        );
        assert!(
            files(&app) == before,
            "negative: a file that holds no such output is not touched, though an older release wrote it"
        );
    }
}
