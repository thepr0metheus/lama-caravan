//! Who did a thing the controller keeps (#390): an operator's account by its user name, or an agent's account by its ID and name. A
//! download job (#291) and an engine ID's adapter (its writer and its reviewer, #714) say it in these words, so a page reads one shape
//! wherever it shows who did a thing. The record of who installed an engine's version went with the caravan's installs in #715.

use serde_json::{Value, json};

/// The author of one change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Author<'a> {
    /// An operator's account, the session's.
    Operator(&'a str),
    /// An agent's account.
    Agent {
        /// The account's ID.
        id: &'a str,
        /// The administrator's name for it.
        name: &'a str,
    },
}

impl Author<'_> {
    /// `{kind: "operator", user}` or `{kind: "agent", agentId, name}`.
    pub fn json(&self) -> Value {
        match self {
            Self::Operator(user) => json!({"kind": "operator", "user": user}),
            Self::Agent { id, name } => json!({"kind": "agent", "agentId": id, "name": name}),
        }
    }

    /// The same, with when it was done.
    pub fn at(&self, at: Value) -> Value {
        let mut said = self.json();
        rules::Coerce::put(&mut said, "at", at);
        said
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_author_is_said_one_way_wherever_it_is_kept() {
        assert_eq!(Author::Operator("owner").json(), json!({"kind": "operator", "user": "owner"}));
        assert_eq!(Author::Agent { id: "a1", name: "Codex" }.json(), json!({"kind": "agent", "agentId": "a1", "name": "Codex"}));
        assert_eq!(Author::Operator("owner").at(json!(7)), json!({"kind": "operator", "user": "owner", "at": 7}));
    }
}
