//! Boot recovery shared by the controller and scout (#680).

use serde_json::{Value, json};

/// A legacy scout erases its request on null. A legacy controller cannot say which null means deletion.
pub struct AutostartRecovery;

impl AutostartRecovery {
    /// Sent on the boot query and heartbeat so an older scout receives a safe refusal for a missing slot.
    pub const HEADER: &'static str = "X-Caravan-Autostart-Recovery";
    /// The heartbeat acknowledges support only after recording the report.
    pub const ACK: &'static str = "autostartRecovery";
    /// Only an explicit deletion or assignment to another machine permits erasing a saved entry.
    pub const FORGET: &'static str = "forgetAutostart";
    /// A deletion or move between the boot query and report also ends the wait.
    pub const FORGET_IDS: &'static str = "forgetAutostartIds";

    /// The same null still tells an older scout to discard the entry.
    pub fn forget() -> Value {
        json!({"ok": true, "request": null, Self::FORGET: true})
    }

    /// Translate only the ambiguous null for a scout without recovery support.
    pub fn for_scout(answer: Value, supported: bool) -> Value {
        if !supported && answer.get("request") == Some(&Value::Null) && answer.get(Self::FORGET).is_none() {
            json!({"ok": false, "refused": true, "error": "The cell is unknown until the scout reports it."})
        } else {
            answer
        }
    }
}
