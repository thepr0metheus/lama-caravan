//! Grants of actions the controller no longer has, taken out of the accounts as the document is read, before its strict reading: a
//! grant of an action the table of rights does not know closes the whole document (503 for every agent and for the panel). #648
//! removed the binding grant without replacing it with a wider alias grant. #715 removed the agent's install of an engine through
//! the controller (`engines.install`): an agent installs an engine itself since #714. The journal keeps what it said of them:
//! history is no grant.

use super::{AgentDocument, AtomicFile};
use serde_json::Value;
use std::path::Path;

/// An action no longer granted.
#[derive(Clone, Copy, PartialEq, Eq)]
struct RetiredAction {
    action: &'static str,
    /// The extension of the copy of the document from before its grants left: written once, never over an earlier copy.
    copy: &'static str,
    /// The grant that still lets an account do what the retired one did, and its words: an account left without it is named, and
    /// never given one (#648). None where nothing replaces the action.
    heir: Option<(&'static str, &'static str)>,
}

/// The grants of retired actions taken out of the accounts, and what the log says of them once the document is written.
pub(super) struct RetiredGrants {
    taken: Vec<RetiredAction>,
    notes: Vec<String>,
}

impl RetiredGrants {
    const ACTIONS: [RetiredAction; 2] = [
        RetiredAction {
            action: "bindings.write",
            copy: "json.bak-before-alias-grants",
            heir: Some(("aliases.write", "alias writing")),
        },
        RetiredAction { action: "engines.install", copy: "json.bak-before-engine-install-grants", heir: None },
    ];

    pub(super) fn take(accounts: &mut [Value]) -> Self {
        let mut retired = Self { taken: Vec::new(), notes: Vec::new() };
        let action_of = |grant: &Value| grant.get("action").and_then(Value::as_str).map(str::to_string);
        for retiring in Self::ACTIONS {
            for row in accounts.iter_mut() {
                let agent = format!("{} ({})", super::Coerce::text(row.get("name")), super::Coerce::text(row.get("id")));
                let Some(grants) = row.get_mut("grants").and_then(Value::as_array_mut) else { continue };
                let before = grants.len();
                grants.retain(|grant| action_of(grant).as_deref() != Some(retiring.action));
                let gone = before.saturating_sub(grants.len());
                if gone == 0 {
                    continue;
                }
                if !retired.taken.contains(&retiring) {
                    retired.taken.push(retiring);
                }
                match retiring.heir {
                    Some((heir, words)) if !grants.iter().any(|grant| action_of(grant).as_deref() == Some(heir)) => {
                        retired.notes.push(format!("agent access: removed the last {words} grant from {agent}"));
                    }
                    Some(_) => {}
                    None => retired.notes.push(format!("agent access: removed {gone} {} grant(s) from {agent}", retiring.action)),
                }
            }
        }
        retired
    }

    /// The copies first, each of the bytes as they were read, then the file: a copy that cannot be written leaves the file as it was,
    /// and the document unread rather than changed with no copy of before.
    pub(super) fn keep(self, path: &Path, old: &[u8], doc: &AgentDocument) -> Option<()> {
        if self.taken.is_empty() {
            return Some(());
        }
        let copied = self.taken.iter().try_for_each(|retired| {
            let copy = path.with_extension(retired.copy);
            if copy.is_file() { Ok(()) } else { AtomicFile::write_private(&copy, old) }
        });
        if let Err(error) = copied.and_then(|()| AtomicFile::write_private(path, doc.text().as_bytes())) {
            plumbing::Log::line(&format!("agent access: could not retire the old grants: {error}"));
            return None;
        }
        for note in self.notes {
            plumbing::Log::line(&note);
        }
        Some(())
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
