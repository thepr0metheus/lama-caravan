//! The operator's words (`{extra}`) in a package's lines: where each line lays them, as its builder lays them, never found by their text
//! (the reader's A, C and D on !1149). The operator's words are `EXTRA_ARGS` alone: the words of their group before `{extra}` and after
//! it are the line's own. The line of fields says where it laid them among its words (`command_laid`), and the line of values says them
//! apart from the words of their group (`service`, on_values.rs): the comparison of the two lines holds them to each other.

use super::{Filled, GroupTexts, Stand, StartLine};
use crate::config::shell::ShellSplit;
use crate::domain::aliases::OwnRun;
use crate::domain::build_fields::BuildFields;
use rules::AppError;

impl StartLine {
    /// The line for a build on its fields `config`, without `exec` (`command`), and where it lays the operator's words among its words
    /// as the shell splits them; none where it lays none — no `{extra}` in the line, or no words of the operator's.
    pub(in crate::domain::runner) fn command_laid(&self, config: &BuildFields) -> Result<(String, Option<OwnRun>), AppError> {
        let texts = self.on_fields();
        let mut words = match self.text(&texts.head, Stand::Shell, config)? {
            Filled::Stands(head, _) => vec![head],
            Filled::Missing(hole) => return Err(self.required(hole)),
        };
        let count = |text: &str| ShellSplit::split(text).map(|split| split.len()).map_err(AppError::new);
        let mut laid = None;
        for group in &texts.groups {
            if group.extra_at().is_none() {
                words.extend(self.group(group, config)?);
                continue;
            }
            let (lead, own, follow) = self.around_extra(group, config)?;
            words.extend(lead);
            if !own.is_empty() {
                laid = Some(OwnRun { start: count(&words.join(" "))?, len: count(&own)? });
                words.push(own);
            }
            words.extend(follow);
        }
        Ok((words.join(" "), laid))
    }

    /// The group of the operator's words `group` for `config`, cut at `{extra}`: its words before it, the operator's words, its words
    /// after it, each as the shell text the start runs. All empty where the group stands not — no words of the operator's, a hole of no
    /// value, its `when` off.
    pub(super) fn around_extra(
        &self,
        group: &GroupTexts,
        config: &BuildFields,
    ) -> Result<(Vec<String>, String, Vec<String>), AppError> {
        let mut words = self.group(group, config)?;
        let Some(at) = group.extra_at().filter(|at| *at < words.len()) else {
            return Ok((Vec::new(), String::new(), Vec::new()));
        };
        let follow = words.split_off(at + 1);
        let own = words.pop().unwrap_or_default(); // absent-ok: `at` is a word of the group, held above
        Ok((words, own, follow))
    }
}
