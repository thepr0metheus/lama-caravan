//! The line of a build on values of a package whose head takes the commands of aliases (`{commands}`, #651 step 3): the head before
//! them and after them, with the groups that stand, is the line's service part — the program, its port, its pack —, and the commands
//! between are the build's (`BuildLine::command_line`). The operator's words (`{extra}`) stand where their group says them, as in the
//! line of fields: once, the words of the group after `{extra}` and the groups after it after them (item 10 of the fixes of !1149). The
//! operator's words are `EXTRA_ARGS` alone: the words of their group are the line's own, its service part's (the reader's C on !1149).
//! The caravan computes none of the build's values here: it says only its own.

use super::{CaravanHole, Filled, GroupTexts, Hole, LineTexts, Piece, Stand, StartLine};
use crate::domain::aliases::{OwnPlace, ServiceText};
use crate::domain::build_fields::BuildFields;
use rules::AppError;

impl StartLine {
    /// The commands of aliases, as the head holds them.
    const COMMANDS: Piece<'static> = Piece::Hole(Hole::Caravan(CaravanHole::Commands));

    /// Whether the head takes the commands of aliases (`{commands}`): the package's word that its builds start from them.
    pub(in crate::domain::runner) fn takes_commands(&self) -> bool {
        LineTexts::holes(&self.texts.head).any(|hole| hole == Hole::Caravan(CaravanHole::Commands))
    }

    /// The service part of the line of a build on values `config`: the head before its commands, and after them with the groups that
    /// stand, each as the shell text the start runs. The operator's words (`{extra}`) stand where their group says them, the group's
    /// words before them in the tail, its words after them and the groups after it after them (`OwnPlace::Said`); a line that takes
    /// none lays none. Refused in words for a head that takes no commands — its builds start from their fields —, or with a hole of no
    /// value.
    pub(in crate::domain::runner) fn service(&self, config: &BuildFields) -> Result<ServiceText, AppError> {
        let at = self.texts.head.iter().position(|piece| *piece == Self::COMMANDS).ok_or_else(|| self.row.no_service_part())?;
        let (before, after) = self.texts.head.split_at(at);
        let mut said = Vec::new();
        for pieces in [before, after.get(1..).unwrap_or(&[])] {
            match self.text(pieces, Stand::Shell, config)? {
                Filled::Stands(text, _) => said.push(text.trim().to_string()),
                Filled::Missing(hole) => return Err(self.required(hole)),
            }
        }
        let groups = &self.texts.groups;
        let extra = groups.iter().position(|group| group.extra_at().is_some()).unwrap_or(groups.len());
        let (before_extra, from_extra) = groups.split_at(extra);
        said.push(self.groups(before_extra, config)?);
        let own = match from_extra.split_first() {
            Some((group, after)) => {
                let (lead, own, follow) = self.around_extra(group, config)?;
                said.push(lead.join(" "));
                let after: Vec<String> =
                    [follow.join(" "), self.groups(after, config)?].into_iter().filter(|t| !t.is_empty()).collect();
                OwnPlace::Said { own, after: after.join(" ") }
            }
            None => OwnPlace::Last(None),
        };
        let head = said.first().cloned().unwrap_or_default(); // absent-ok: the head before {commands} holds the command, held by the format
        let tail: Vec<String> = said.into_iter().skip(1).filter(|text| !text.is_empty()).collect();
        Ok(ServiceText { head, tail: tail.join(" "), own })
    }

    /// The words of `groups` that stand for `config`, as one shell text; empty where none stands.
    fn groups(&self, groups: &[GroupTexts], config: &BuildFields) -> Result<String, AppError> {
        let mut words = Vec::new();
        for group in groups {
            words.extend(self.group(group, config)?);
        }
        Ok(words.join(" "))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::super::super::PackageShelf;
    use super::*;
    use crate::config::shell::ShellSplit;
    use rules::RoleWords;
    use serde_json::json;

    /// A package whose builds start from the commands of their aliases, a group of the model's draft after its pack, and the line of a
    /// build still on its fields beside it.
    const VALUES: &str = "format = 1\n\n[engine]\nid = \"sample\"\n\n[models]\nmodel_field = \"MODEL_FILE\"\n\
                          model_files = [\"MODEL_FILE\", \"SPEC_DRAFT_MODEL_FILE\"]\n\n\
                          [start]\ncommand = \"bash $HOME/run_sample.sh {port} {commands} {model}\"\n\n\
                          [[start.args]]\nwords = [\"--draft\", \"{SPEC_DRAFT_MODEL_FILE}\"]\n\n\
                          [start.fields_line]\ncommand = \"bash $HOME/run_sample.sh {port} --context {CTX_SIZE=32768|0} {model}\"\n\n\
                          [[start.fields_line.args]]\nwords = [\"--parallel\", \"{PARALLEL=1}\"]\nunless = [\"1\"]\n\n\
                          [[start.fields_line.args]]\nwords = [\"--draft\", \"{SPEC_DRAFT_MODEL_FILE}\"]\n";

    const ROOT: &str = "\"${LLAMA_MODELS_DIR:-$HOME/llama-model-cache}\"/";

    fn line_of(text: &str) -> StartLine {
        StartLine::of(PackageShelf::of(&[("sample", text)]).unwrap().take("sample").unwrap()).unwrap()
    }

    fn config(said: serde_json::Value) -> BuildFields {
        serde_json::from_value(said).unwrap()
    }

    /// #651 step 3: the head of a line that takes the commands of aliases is cut around them — the program and its port before, the
    /// pack and the groups that stand after —, and a build on its fields starts by the line of before, which says every word itself.
    #[test]
    fn a_head_that_takes_commands_is_the_service_part_around_them() {
        let line = line_of(VALUES);
        assert!(line.takes_commands());
        let build = config(json!({"MODEL_FILE": "q/a/Q4/m.gguf", "SPEC_DRAFT_MODEL_FILE": "q/a/Q4/d.gguf", "CTX_SIZE": "8192"}));
        let service = line.service(&build).unwrap();
        assert_eq!(service.head, "bash $HOME/run_sample.sh \"$PORT\"");
        assert_eq!(service.tail, format!("{ROOT}q/a/Q4/m.gguf --draft {ROOT}q/a/Q4/d.gguf"));
        assert_eq!(
            line.command(&build).unwrap(),
            format!("bash $HOME/run_sample.sh \"$PORT\" --context 8192 {ROOT}q/a/Q4/m.gguf --draft {ROOT}q/a/Q4/d.gguf"),
            "the line of fields: its own word for one slot leaves its group out"
        );
        let alone = config(json!({"MODEL_FILE": "q/a/Q4/m.gguf"}));
        assert_eq!(line.service(&alone).unwrap().tail, format!("{ROOT}q/a/Q4/m.gguf"), "a group with no value leaves the tail");
        let fields_only = VALUES.replace("{commands} ", "");
        assert!(
            !line_of(fields_only.split("[start.fields_line]").next().unwrap()).takes_commands(),
            "negative: a line of before"
        );
    }

    /// Item 10 of the fixes of !1149 (#670): a line of values that takes the operator's words (`{extra}`) says them where their group
    /// stands, as the operator wrote them, the group's mark before them, and the groups after it after them: the builder lays none
    /// again. The operator's words are theirs alone, the mark the line's (the reader's C), and the line of fields says where it laid
    /// them (the reader's A). A group of them that does not stand leaves the words after it; a line that takes none leaves them to the
    /// builder, which has none.
    #[test]
    fn a_line_of_values_says_the_operator_s_words_where_its_extra_stands() {
        let groups = |table: &str| {
            format!("[[{table}]]\nwords = [\"--\", \"{{extra}}\"]\n\n[[{table}]]\nwords = [\"--log-format\", \"json\"]\n\n")
        };
        let extra = VALUES.replace("[start.fields_line]", &format!("{}[start.fields_line]", groups("start.args")));
        let extra = format!("{extra}\n{}", groups("start.fields_line.args"));
        let line = line_of(&extra);
        let own = "--label a --label a 'two words'";
        let build = config(json!({"MODEL_FILE": "q/a/Q4/m.gguf", "SPEC_DRAFT_MODEL_FILE": "q/a/Q4/d.gguf", "EXTRA_ARGS": own}));
        let service = line.service(&build).unwrap();
        assert_eq!(
            service.tail,
            format!("{ROOT}q/a/Q4/m.gguf --draft {ROOT}q/a/Q4/d.gguf --"),
            "the groups before theirs, and the words of their group before them: the line's, not the operator's (the reader's C)"
        );
        let after = "--log-format json".to_string();
        assert_eq!(service.own, OwnPlace::Said { own: own.to_string(), after: after.clone() });
        let (fields, laid) = line.command_laid(&build).unwrap();
        assert!(fields.ends_with(&format!(" -- {own} {after}")), "where the line of fields says them: {fields}");
        assert_eq!(fields, line.command(&build).unwrap(), "one line");
        let split = ShellSplit::split(&fields).unwrap();
        let at = laid.unwrap();
        assert_eq!(
            split.get(at.start..at.end()).unwrap(),
            ShellSplit::split(own).unwrap(),
            "where it laid them, they alone: {at:?}"
        );
        assert_eq!(split.get(at.start - 1).map(String::as_str), Some("--"), "the word of their group before them is no own word");
        let none = config(json!({"MODEL_FILE": "q/a/Q4/m.gguf"}));
        assert_eq!(line.service(&none).unwrap().own, OwnPlace::Said { own: String::new(), after }, "no words: no group of them");
        assert_eq!(line.command_laid(&none).unwrap().1, None, "no words: none laid");
        assert_eq!(
            line_of(VALUES).service(&build).unwrap().own,
            OwnPlace::Last(None),
            "negative: a line that takes none, as before"
        );
    }

    /// A head that takes no commands has no service part to cut: its builds start from their fields, in the words the trait says it
    /// with. A head that takes them, with no line of a build on its fields, starts no build on fields: it would keep none of its values.
    #[test]
    fn a_service_part_and_a_line_of_fields_are_refused_where_the_package_says_none() {
        let build = config(json!({"MODEL_FILE": "q/a/Q4/m.gguf"}));
        let fields_only = VALUES.replace(" {commands}", "");
        let fields_only = fields_only.split("[start.fields_line]").next().unwrap();
        let refused = line_of(fields_only).service(&build).unwrap_err().message;
        assert_eq!(refused, "sample builds no line from the commands of aliases: its builds start from their fields");
        let values_only = VALUES.split("[start.fields_line]").next().unwrap();
        let refused = line_of(values_only).command(&build).unwrap_err().message;
        assert!(refused.contains("starts from the commands of its aliases ({commands})"), "{refused}");
    }

    /// A build on values passes the window its alias says, whatever a field left behind says; a build on its fields, the word of its
    /// line's hole.
    #[test]
    fn a_build_on_values_passes_the_window_its_alias_says() {
        let line = line_of(VALUES);
        let mut values = config(json!({"MODEL_FILE": "q/a/Q4/m.gguf", "CTX_SIZE": "4096"}));
        values.insert(RoleWords::KEY.to_string(), json!({"context": "8192"}));
        assert_eq!(line.window(&values, Some(131_072)), Some(8192), "the alias's word, not the field's");
        values.insert(RoleWords::KEY.to_string(), json!({"context": null}));
        assert_eq!(line.window(&values, Some(131_072)), Some(131_072), "no word: the window the model was trained for");
        let fields = config(json!({"MODEL_FILE": "q/a/Q4/m.gguf"}));
        assert_eq!(line.window(&fields, Some(131_072)), Some(32768), "the word of the line of fields for a field left out");
    }
}
