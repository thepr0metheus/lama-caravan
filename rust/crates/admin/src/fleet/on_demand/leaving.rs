//! What a removal does to the machine of the assembly that leaves its group (issue #354). An assembly on the group's machine stops
//! (issue #333, the owner: «и её остановка»). One the group keeps but that is gone from its machine — deleted, or moved to another
//! machine — is taken out of the list and nothing else: its row says «this assembly is no longer on the machine», and the operator who
//! clears it asked for no stop. A stop sent there would reach the machine it was moved to, where it may serve.
//!
//! Decided under the lock the removal takes it out under, from the slot read there: the stop goes to the machine that reading named,
//! and a move a moment after the lock never redirects it.

use super::admission::{Gone, Here};
use super::hands::ScoutHands;
use crate::app::App;
use crate::fleet::start::ScoutStart;
use rules::Coerce;
use serde_json::{Value, json};

/// What leaving the group does to the assembly's machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Leaving {
    /// It stops on `host`, the group's machine as its slot named it.
    Stops { host: String },
    /// No stop is sent anywhere: it is gone from the group's machine, as said.
    Kept(Gone),
}

impl Leaving {
    /// What leaving does to an assembly that stands as `standing` to its group.
    pub(super) fn of(standing: Result<Here<'_>, Gone>) -> Self {
        match standing {
            Ok(here) => Self::Stops { host: here.host },
            Err(gone) => Self::Kept(gone),
        }
    }

    /// The journal's line of `cell` taken out of the group `group`: where it stops, or that nothing was stopped and why.
    pub(super) fn line(&self, cell: &str, group: &str) -> String {
        match self {
            Self::Stops { host } => format!("[on-demand] {cell} taken out of the group {group}: it stops on {host}"),
            Self::Kept(gone) => format!("[on-demand] {cell} taken out of the group {group}: {}", Self::why(cell, gone)),
        }
    }

    /// The stop of `cell` done, as the answer says it (`stopped`): `{sent: true, hostId, ok}` with the machine's words where it did not
    /// stop, or `{sent: false, why}` where none was sent.
    pub(super) fn act(&self, app: &App, cell: &str) -> Value {
        let host = match self {
            Self::Stops { host } => host,
            Self::Kept(gone) => return json!({"sent": false, "why": Self::why(cell, gone)}),
        };
        let said = ScoutStart::of(app).stop(&json!({"hostId": host, "cellId": cell}));
        let mut answer = json!({"sent": true, "hostId": host});
        match said {
            Ok(said) if Coerce::truthy(said.get("ok")) => Coerce::put(&mut answer, "ok", json!(true)),
            Ok(said) => Coerce::extend(&mut answer, &json!({"ok": false, "error": ScoutHands::refusal(&said)})),
            Err(error) => Coerce::extend(&mut answer, &json!({"ok": false, "error": error.message})),
        }
        answer
    }

    fn why(cell: &str, gone: &Gone) -> String {
        format!("{cell}: {} — only its record left the group, nothing was stopped", gone.words())
    }
}
