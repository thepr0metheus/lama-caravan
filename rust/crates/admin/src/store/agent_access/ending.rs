//! How an account's access ends: its token is revoked and the account stays with its rights, or the account is deleted whole (#768). What it did stays in
//! the journal either way.

use super::AgentAccess;
use rules::AppError;
use serde_json::{Value, json};

impl AgentAccess {
    /// Ends access for the current token. The account's ID survives a later issue.
    pub fn revoke(&self, actor: &str, id: &str, revision: u64, now: i64) -> Result<Value, AppError> {
        self.change(|doc| {
            let row = doc.changing_account(id, revision)?;
            let fields = row.as_object_mut().ok_or_else(Self::unavailable)?;
            if fields.remove("credential").is_none() {
                return Err(
                    AppError::with_status("agent account has no token", 409).said("agentAccountNoToken", [] as [(&str, &str); 0])
                );
            }
            row["revokedAt"] = json!(now);
            let account = Self::account(row, now);
            let operation = doc.management(actor, "revoke", id, now, json!({"agentId": id}))?;
            Ok(json!({"ok": true, "account": account, "operationId": operation}))
        })
    }

    /// Deletes the account at the revision the administrator saw. The record and the event are one write of the file. The next request under the token
    /// finds no account (`identify`, `with_current`), and one that is under way ends first: it holds the same lock. The event keeps what nothing else does
    /// from then on, the name and the rights the account had. The settings are not asked for here: `admin.json` is taken before the rights, never under
    /// them (#765), so what they keep under the account's ID stays there as history.
    pub fn delete(&self, actor: &str, id: &str, revision: u64, now: i64) -> Result<Value, AppError> {
        self.change(|doc| {
            #[cfg(test)]
            let _rights = crate::tests::RightsHeld::here();
            let row = doc.changing_account(id, revision)?;
            let gone = json!({"agentId": id, "name": row["name"], "grants": Self::row_grants(row)});
            doc.accounts.retain(|row| row["id"] != id);
            let operation = doc.management(actor, "delete", id, now, gone)?;
            Ok(json!({"ok": true, "operationId": operation}))
        })
    }
}
