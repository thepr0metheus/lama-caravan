//! What the board asks a machine before its last question, so that the window says what will be: the scout looks, and nothing on the machine changes. A scout of
//! before knows no such question: `look` is null then, and that is nobody's answer.

use super::ModelCache;
use crate::fleet::scout::ScoutCall;
use rules::{AppError, Coerce};
use serde_json::{Value, json};
use wire::Percent;

impl ModelCache<'_> {
    /// A folder of the machine looked at by its scout before the operator names it the library (issue #119): `{ok, hostId, look}`, `look`
    /// as the scout said it, or null from a scout older than the look — a folder nobody looked at, not one that is not there. The scout
    /// reads no package: it is told the formats of one weight file the packages declare (#435), and counts by them.
    pub fn look_at_library(&self, host_id: &str, path: &str) -> Result<Value, AppError> {
        let scout = ScoutCall::of_host(self.app, host_id)?;
        let path = Coerce::strip(path);
        if path.is_empty() {
            return Err(AppError::new("path is required: the folder to look at"));
        }
        let formats = self.app.runners.weight_formats().declared().join(",");
        let asked = format!("/api/llama-node/cache/library?path={}&formats={}", Percent::encode(path), Percent::encode(&formats));
        // The scout gives up on a folder after 5 s, a share that does not answer: what is over that is the way to it.
        let look = scout.read_if_known(&asked, 15)?;
        Ok(json!({"ok": true, "hostId": scout.host_id(), "look": look}))
    }

    /// What the library has for one model on the machine's SSD cache, as its scout finds it out for the window that is about to delete the copy: `{ok, hostId,
    /// look}`, `look` as the scout said it, or null from a scout older than the question — nobody asked the library then, and that is no answer of "it has none".
    pub fn pair_of_quant(&self, host_id: &str, name: &str) -> Result<Value, AppError> {
        let scout = ScoutCall::of_host(self.app, host_id)?;
        let name = Coerce::strip(name);
        if name.is_empty() {
            return Err(AppError::new("name is required: the model on the machine's SSD cache"));
        }
        // The scout asks this caravan for up to 5 s: what is over that is the way to it.
        let look = scout.read_if_known(&format!("/api/llama-node/cache/work/pair?name={}", Percent::encode(name)), 10)?;
        Ok(json!({"ok": true, "hostId": scout.host_id(), "look": look}))
    }
}
