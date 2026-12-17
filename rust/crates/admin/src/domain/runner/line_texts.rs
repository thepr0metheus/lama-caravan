//! The texts of a package's start line (`[start]`, #397, #398), each cut into its own letters and its holes by the line's grammar
//! (`StartText`, package/start_text.rs), once, when the line is made: what its one reader fills (`StartLine`, start_line.rs), and what the
//! registry's row says of the line to the form (`RowJson`) — the fields it names and whether it takes the operator's words.

use super::package::{CaravanHole, FieldWords, Hole, Piece, StartText};
use super::{FolderRule, StartGroup, StartSpec};
use serde_json::{Value, json};

/// The texts of a start line, each cut into its letters and its holes (`StartText`): what the reader fills, and what the registry's row
/// says of the line (`RowJson`).
#[derive(Debug, Clone)]
pub(super) struct LineTexts {
    pub(super) head: Vec<Piece<'static>>,
    pub(super) groups: Vec<GroupTexts>,
    pub(super) env: Vec<(&'static str, Vec<Piece<'static>>)>,
    pub(super) folder_rule: FolderRule,
}

/// One group of words (`[[start.args]]`), its words cut.
#[derive(Debug, Clone)]
pub(super) struct GroupTexts {
    pub(super) words: Vec<Vec<Piece<'static>>>,
    pub(super) unless: &'static [&'static str],
    pub(super) when: Option<&'static str>,
}

impl GroupTexts {
    /// Which of its words is the operator's words (`{extra}`): a word of its own, by the format (start_rules.rs). The words of the group
    /// around it are the line's own, not the operator's (the reader's C on !1149). None in a group without it.
    pub(super) fn extra_at(&self) -> Option<usize> {
        self.words.iter().position(|word| matches!(word.as_slice(), [Piece::Hole(Hole::Caravan(CaravanHole::Extra))]))
    }
}

impl LineTexts {
    /// The texts of `spec`, read; the words of why where one does not read — the program's defect, for the format held each package's
    /// line to the same grammar before it became a row (start_rules.rs).
    pub(super) fn read(spec: &StartSpec) -> Result<Self, String> {
        Self::of_line(spec, spec.command, spec.args)
    }

    /// The texts of the line a build still on its fields starts by (`[start.fields_line]`, #651 step 3), with the start's variables and
    /// rule of `{model}`; none where the head is every build's line.
    pub(super) fn read_on_fields(spec: &StartSpec) -> Result<Option<Self>, String> {
        spec.fields_line.map(|line| Self::of_line(spec, line.command, line.args)).transpose()
    }

    /// The texts of the line of head `command` and groups `args`, with the variables and the rule of `{model}` of `spec`.
    fn of_line(spec: &StartSpec, command: &'static str, args: &'static [StartGroup]) -> Result<Self, String> {
        let mut groups = Vec::new();
        for group in args {
            let words = group.words.iter().copied().map(StartText::shell_pieces).collect::<Result<_, String>>()?;
            groups.push(GroupTexts { words, unless: group.unless, when: group.when });
        }
        let env =
            spec.env.iter().map(|&(name, value)| Ok((name, StartText::value_pieces(value)?))).collect::<Result<_, String>>()?;
        Ok(Self { head: StartText::shell_pieces(command)?, groups, env, folder_rule: spec.folder_rule })
    }

    /// The holes of a text, in its order.
    pub(super) fn holes(pieces: &[Piece<'static>]) -> impl Iterator<Item = Hole<'static>> {
        pieces.iter().filter_map(|piece| match piece {
            Piece::Hole(hole) => Some(*hole),
            Piece::Letters(_) => None,
        })
    }

    /// Every text of the line in its order: the head, the groups' words, the variables' values.
    fn texts(&self) -> impl Iterator<Item = &[Piece<'static>]> {
        let words = self.groups.iter().flat_map(|group| group.words.iter().map(Vec::as_slice));
        std::iter::once(self.head.as_slice()).chain(words).chain(self.env.iter().map(|(_, value)| value.as_slice()))
    }

    /// Whether the line has the caravan's hole `hole` anywhere.
    pub(super) fn reads(&self, hole: CaravanHole) -> bool {
        self.texts().flat_map(Self::holes).any(|said| said == Hole::Caravan(hole))
    }

    /// The config fields the line names, each once, in the line's order: its fields' holes and its groups' switches.
    pub(super) fn fields(&self) -> Vec<&'static str> {
        let mut fields: Vec<&'static str> = Vec::new();
        let mut name = |field: &'static str| {
            if !fields.contains(&field) {
                fields.push(field);
            }
        };
        let field = |hole| match hole {
            Hole::Field(field, _) => Some(field),
            Hole::Caravan(_) => None,
        };
        Self::holes(&self.head).filter_map(field).for_each(&mut name);
        for group in &self.groups {
            group.when.into_iter().for_each(&mut name);
            group.words.iter().flat_map(|word| Self::holes(word)).filter_map(field).for_each(&mut name);
        }
        self.env.iter().flat_map(|(_, value)| Self::holes(value)).filter_map(field).for_each(&mut name);
        fields
    }

    /// What the registry's row says of the line: the fields it names, and whether it takes the operator's words (`{extra}`).
    pub(super) fn json(&self) -> Value {
        json!({"fields": self.fields(), "extra": self.reads(CaravanHole::Extra)})
    }

    /// The words the line's first hole of `field` says for it; none where no hole of it says any.
    pub(super) fn words_of(&self, field: &str) -> Option<FieldWords<'static>> {
        self.texts().flat_map(Self::holes).find_map(|hole| match hole {
            Hole::Field(name, words) if name == field => words,
            Hole::Field(..) | Hole::Caravan(_) => None,
        })
    }
}
