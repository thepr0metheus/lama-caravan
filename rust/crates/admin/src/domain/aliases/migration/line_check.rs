//! One build's two lines side by side (#650 step 1, plan #627 section 7, points 2 and 4): its values — its own, or its fields translated
//! — the line the commands of its aliases say, and every difference with the line of before. The check of lines and the save of a build
//! of a moved engine ask it the same question; a build moves to its values only when the answer is the same line.

use super::AliasRecord;
use super::compare::{AliasFlags, Discrepancy, LineComparison, OldLaunch};
use super::fields_to_values::{FieldsToValues, Translation};
use super::line::{AliasLine, CaravanValues, LaunchWords, OwnWords};
use super::values::BuildValues;
use crate::domain::build_fields::BuildFields;
use crate::domain::runner::Runner;
use serde_json::{Value, json};

/// The answer for one build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineCheck {
    /// Its values, and what its fields could not say.
    pub translation: Translation,
    /// The line from alias commands; why there is none, when a command could not render its value.
    pub now: Result<LaunchWords, String>,
    /// Every difference with the line of before.
    pub discrepancies: Vec<Discrepancy>,
}

impl LineCheck {
    /// Whether the build says the same line from its values: no field refused, a line rendered, no difference.
    pub fn same(&self) -> bool {
        self.translation.accepted() && self.now.is_ok() && self.discrepancies.is_empty()
    }

    /// Why the build stays on its fields, one sentence each: what its fields could not say, a command that did not render, each
    /// difference. Empty when it says the same line.
    pub fn reasons(&self) -> Vec<String> {
        let mut out = self.translation.refused.clone();
        if let Err(error) = &self.now {
            out.push(error.clone());
        }
        out.extend(self.discrepancies.iter().map(Discrepancy::sentence));
        out
    }

    /// The answer as the check of lines gives it: both lines as words, the values, what was refused, each difference.
    pub fn json(&self, old: &OldLaunch) -> Value {
        json!({
            "before": old.args,
            "now": self.now.as_ref().ok().map(LaunchWords::argv),
            "nowError": self.now.as_ref().err(),
            "values": self.translation.values.json(),
            "refused": self.translation.refused,
            "discrepancies": self.discrepancies.iter().map(Discrepancy::json).collect::<Vec<_>>(),
            "same": self.same(),
        })
    }
}

/// The check of the builds on one engine ID: its aliases in their order of groups and places, and its engine's runner — its row, whether
/// it takes the build's own words, the flags its launcher takes at a word of its own (`Runner::launcher_defaults`).
pub struct BuildLines<'aliases> {
    aliases: &'aliases [AliasRecord],
    engine_id: &'aliases str,
    runner: &'aliases dyn Runner,
}

impl<'aliases> BuildLines<'aliases> {
    /// The check for builds on `engine_id`, whose engine's runner is `runner`.
    pub fn new(aliases: &'aliases [AliasRecord], engine_id: &'aliases str, runner: &'aliases dyn Runner) -> Self {
        Self { aliases, engine_id, runner }
    }

    /// Build `config` against its line of before `old`: the line from `values` where the build keeps them, else from its fields
    /// translated, with what the caravan computes `caravan`. Transitional (B6): the service part is the line of before without the
    /// commands (`OldLaunch::transitional_service`), and the variables of the start are the build's fields' on both sides; B7–B10 give
    /// each engine its own part and its own variables.
    pub fn check(
        &self,
        config: &BuildFields,
        values: Option<&BuildValues>,
        old: &OldLaunch,
        caravan: &CaravanValues,
    ) -> LineCheck {
        let row = self.runner.row();
        let translation = match values {
            Some(values) => Translation { values: values.clone(), refused: Vec::new() },
            None => FieldsToValues::new(self.aliases, self.engine_id, row).translate(config),
        };
        let own = OwnWords::of(config, self.runner.takes_extra_args(), row.llama_config);
        let flags = AliasFlags::of(self.aliases, self.engine_id);
        let service = old.transitional_service(&flags);
        let now = AliasLine::new(self.aliases, self.engine_id, &translation.values, caravan)
            .words(&service, &own)
            .map_err(|error| error.message);
        let discrepancies = match &now {
            Ok(now) => LineComparison::new(&flags).with_defaults(self.runner.launcher_defaults()).of(old, now, &old.env),
            Err(_) => Vec::new(),
        };
        LineCheck { translation, now, discrepancies }
    }
}
