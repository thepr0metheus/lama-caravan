//! A group switched on with the assembly outside it that holds its card stopped first, by one request (issue #459, «Остановить её и
//! включить» of frame 4 of the mock-ups of #453): `POST /api/on-demand/group/switch` with `stopCellId`. Sent as two requests, the switch
//! heard `onDemandCardsHeld` until the machine's next report, and a switch refused for another reason came after the assembly was stopped.
//!
//! A stop is the one step that is not taken back. So whatever would keep the group off once that assembly stops — another one on the
//! card — is refused before it, and nothing is stopped for nothing; the switch is written after it by the same rule
//! (`GroupRules::cards_clear_but`), under the document's lock, with the machine's record read again at the stop (`ScoutStart::stop`). The
//! caravan still never stops an assembly outside a group by itself for a group that is off (#333): this stop is the operator's, named by
//! the request, as the board's Stop is — its answers are cut as the board's are.

use super::OnDemandGroups;
use super::admission::GroupRules;
use super::hands::ScoutHands;
use crate::fleet::engine_moves::{EngineMoves, PersonsWord};
use plumbing::log::Log;
use rules::{AppError, CellId, Coerce};
use serde_json::{Value, json};

impl OnDemandGroups<'_> {
    /// The assembly `stopCellId` names, to stop before the group is switched on; none where the request names none. It goes with `on`
    /// true: a group switched off stops nothing of another's.
    pub(super) fn stop_first(body: &Value, on: bool) -> Result<Option<String>, AppError> {
        let Some(said) = body.get("stopCellId").filter(|said| !said.is_null()) else {
            return Ok(None);
        };
        let Some(cell) = CellId::read(said) else {
            return Err(AppError::new("stopCellId must name an assembly by its id, as c0a1b2c3d"));
        };
        if !on {
            return Err(AppError::new(
                "stopCellId names the assembly to stop before the group is switched on: it goes with on true",
            ));
        }
        Ok(Some(cell))
    }

    /// The group `id` switched on, the assembly `cell` stopped first where its machine's last report names it on the group's card. One
    /// that holds no card of the group is not stopped: what the operator asked for is the card free, and it is. Answers as the switch does,
    /// with `stopped`: `{sent: true, hostId, ok: true}` for the stop made, `{sent: false, why}` for none. Refused before the stop where the
    /// group would stay off once it stopped; refused whole where the machine does not stop it; and after the stop only where something
    /// came onto the card since, the words saying the stop that was made.
    pub(super) fn stop_and_switch_on(&self, id: &str, cell: &str) -> Result<Value, AppError> {
        // A request that would take the same assembly into a group waits for its turn: it is not taken in while its stop is under way. The lock of the
        // groups is let go of meanwhile (issue #772): a machine has 40 s to answer a stop, and the other groups wait for no machine.
        let _turn = self.app.on_demand.turns.take(&[cell.to_string(), id.to_string()]);
        let (host, holds) = self.may_clear(id, cell)?;
        let stopped = if holds {
            self.stop_holder(id, &host, cell)?
        } else {
            json!({"sent": false, "why": format!("{cell} holds no card of the on-demand group {id}: nothing was stopped")})
        };
        let stays_off = |mut refused: AppError| {
            if holds {
                refused.message = format!("{cell} stopped on {host}, and the group stays off: {}", refused.message);
            }
            refused
        };
        let membership = self.app.on_demand.membership();
        let available = EngineMoves::of(self.app).reserved(id);
        let (group, switched) = self.app.admin.saving(|doc| {
            // The operator's own stop of it, as the board's is: it was made, whatever becomes of the switch.
            if holds {
                EngineMoves::heard(doc, &[cell.to_string()], PersonsWord::Stop);
            }
            available.map_err(stays_off)?;
            let rules = GroupRules::of(self.app, &*doc);
            let mut group = rules.kept.group(id)?;
            if !group.on {
                rules.cards_clear_but(&group, holds.then_some(cell)).map_err(stays_off)?;
            }
            let switched = !group.on;
            group.on = true;
            Self::put(doc, &group);
            self.pressed(doc, id);
            Ok::<_, AppError>((group, switched))
        })?;
        if switched {
            self.app.on_demand.reset_failures(id, self.app.now_whole());
        }
        drop(membership);
        if switched {
            super::switch::OnDemandSwitch::of(self.app).publish();
        }
        let how = if holds { format!("{cell} stopped on {host} for it") } else { format!("{cell} held none of its cards") };
        Log::line(&format!("[on-demand] group {id} switched on: {how}"));
        let mut answer = self.answer(&group)?;
        Coerce::put(&mut answer, "stopped", stopped);
        Ok(answer)
    }

    /// The machine of the group `id`, and whether the assembly `cell` holds a card of it. Refused where the group would stay off once `cell` stopped.
    fn may_clear(&self, id: &str, cell: &str) -> Result<(String, bool), AppError> {
        let _membership = self.app.on_demand.membership();
        EngineMoves::of(self.app).reserved(id)?;
        self.app.admin.read(|doc| {
            let rules = GroupRules::of(self.app, doc);
            let group = rules.kept.group(id)?;
            let holds = rules.holders(&group).iter().any(|holder| holder.cell == cell);
            if !group.on {
                rules.cards_clear_but(&group, holds.then_some(cell))?;
            }
            Ok((group.host, holds))
        })
    }

    /// The stop of `cell`, which holds the card of the group `id`, asked of its machine `host`: `{sent: true, hostId, ok: true}`, or the
    /// refusal of the whole request in the machine's words — the group is left as it was.
    fn stop_holder(&self, id: &str, host: &str, cell: &str) -> Result<Value, AppError> {
        let words = match (ScoutHands { app: self.app }).stop_on(host, cell) {
            Ok(()) => return Ok(json!({"sent": true, "hostId": host, "ok": true})),
            Err(error) if crate::fleet::scout::ScoutCall::wrong_machine(&error) => return Err(error),
            Err(error) => error.message,
        };
        let message = format!("{cell} did not stop on {host}: {words} — the on-demand group {id} is left as it was");
        Log::line(&format!("[on-demand] {message}"));
        let params = [("cell", cell.to_string()), ("group", id.to_string()), ("error", words)];
        Err(AppError::with_status(message, 502).said("onDemandStopFailed", params))
    }
}
