//! What holds the cards of an on-demand group apart from an assembly (#361): a trial of an engine on its machine, which runs or waits for
//! its install to end (`HandedTrials`). A group is not switched on against it where it holds, or may take, a card of the group: one that
//! waits takes a card free when it starts, and so does one that runs and has not chosen yet, or whose scout does not say its card. Where
//! its scout says the card it runs on (#362), that card alone is held: a group of other cards is switched on beside it, and a trial on
//! the processor holds none. The trial is not stopped: it ends by its own limits. Beside `holders`, which names the assemblies: the
//! cards a group switched on holds are `holding` alone, as before.

use super::admission::GroupRules;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::engine_trials::{HandedTrials, TrialSeat, TrialThere};
use rules::AppError;

impl GroupRules<'_, '_> {
    /// The trial on the machine of `group` that holds, or may take, one of its cards now; none otherwise — none runs or waits there, or
    /// each runs where its scout says, on another card or the processor.
    pub(super) fn trial_holding(&self, group: &OnDemandGroup) -> Option<TrialThere> {
        let trials = HandedTrials::there(self.kept.doc(), &group.host, self.app.now_whole());
        trials.into_iter().find(|trial| trial.holds_any(group.cards()))
    }

    /// Whether no trial holds the cards of `group` now. The refusal in words otherwise: the group's cards, the trial, the card it runs
    /// on or why its card is not said, and how long it may take — under its own key where the card is said (`onDemandCardsTrialOn`).
    pub(super) fn trial_clear(&self, group: &OnDemandGroup) -> Result<(), AppError> {
        let Some(trial) = self.trial_holding(group) else {
            return Ok(());
        };
        let cards = OnDemandGroup::words_of(group.cards());
        let words = format!(
            "the on-demand group {} cannot take its cards: {cards}: {} — wait for its end, then try again",
            group.id,
            trial.words()
        );
        let refused = AppError::with_status(words, 409);
        let (group, tag) = (group.id.clone(), trial.tag);
        Err(match trial.seat {
            TrialSeat::Card(card) => {
                let on = OnDemandGroup::words_of(&[card]);
                refused.said("onDemandCardsTrialOn", [("group", group), ("cards", cards), ("trial", tag), ("card", on)])
            }
            TrialSeat::Cpu | TrialSeat::Choosing | TrialSeat::Unsaid => {
                refused.said("onDemandCardsTrial", [("group", group), ("cards", cards), ("trial", tag)])
            }
        })
    }
}
