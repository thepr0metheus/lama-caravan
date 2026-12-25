//! A build's fields as the line of a build on its fields reads them (#651 step 3, plan #627 section 3 «Значения в сборках не теряются»):
//! what the move of a build onto its values writes, and what the save of a build of an engine that moved keeps (`Runner::fields_as_read`).
//! A word the line writes by itself becomes the field's — the word a hole says for a field left out or empty, the spelling of a closed
//! set —, and a field whose group the line leaves out at its value (`unless`) goes, as the line says nothing of it. What the line says
//! that no field can hold, and what it leaves out of a field that says a word, stays as written and is named (`unsaid`): the build keeps
//! its fields, and the owner says how it goes — but a flag the line says at its launcher's own word, which a line of values that names
//! it not says as well (`Runner::launcher_defaults`). Only the fields the package's meanings carry are read so — the fields aliases
//! read; the model's and its files' are the start's.

use super::{AppError, FieldWords, GroupTexts, Hole, LineTexts, Piece, StartLine};
use crate::domain::aliases::LauncherDefault;
use crate::domain::build_fields::BuildFields;
use serde_json::json;

/// What the line of fields does with one field of a build.
enum Reading {
    /// It writes this word for it.
    Writes(String),
    /// It says nothing of it at the value the build gives: its group stands not at that value (`unless`).
    LeftOut,
    /// It writes `word` for it, left out or empty, and no field of its kind holds that word: the word it stands after, apart (a flag,
    /// `--flag {FIELD}`), and why, in a sentence.
    NoValue { after: Option<&'static str>, word: String, why: String },
    /// It leaves out a word the build says: why, in a sentence.
    Unsaid(String),
    /// It reads it as it is, or refuses it at the start.
    AsIs,
}

/// A field's hole in the line of fields: the field, the words the hole says for it left out or empty, and the word it stands after,
/// apart, where it is a word of its own after a word of letters (`--flag {FIELD}`).
struct FieldHole {
    field: &'static str,
    words: Option<FieldWords<'static>>,
    after: Option<&'static str>,
}

impl StartLine {
    /// Only the frozen comparison line needs to recognize old numeric settings.
    pub(super) fn comparison_kinds(row: &crate::domain::runner::RunnerRow) -> Result<Vec<super::FieldKind>, String> {
        let mut result = Vec::new();
        for (field, meaning, kind) in crate::domain::aliases::LegacyFields::comparison_kinds(row)? {
            result.push(super::FieldKind { field, meaning, kind });
        }
        Ok(result)
    }

    /// The texts a build on its fields reads: the line of a build on fields where the package says one (#651 step 3), its head
    /// otherwise — the window it passes, the files it names, whether it needs a model.
    pub(super) fn on_fields(&self) -> &LineTexts {
        self.fields_line.as_ref().unwrap_or(&self.texts)
    }

    /// The line for a build on its fields `config`, without `exec`: the head and the groups that stand, of the line of a build on fields
    /// where the package says one; refused in words where the head has a hole with no value, or a value is one its field does not take.
    pub(in crate::domain::runner) fn command(&self, config: &BuildFields) -> Result<String, AppError> {
        self.command_laid(config).map(|(line, _)| line)
    }

    /// The fields of `config` as the line of a build on its fields reads them: each word it writes by itself written, each field whose
    /// group it leaves out at its value taken away. A field it says something of that no field holds stays as it is (`unsaid`).
    pub(in crate::domain::runner) fn fields_as_read(&self, config: &BuildFields) -> BuildFields {
        let mut read = config.clone();
        for (field, reading) in self.readings(config) {
            match reading {
                Reading::Writes(word) => {
                    read.put_named(field.to_string(), json!(word));
                }
                Reading::LeftOut => {
                    read.take_named(field);
                }
                Reading::NoValue { .. } | Reading::Unsaid(_) | Reading::AsIs => {}
            }
        }
        read
    }

    /// Why the move keeps a build of `config` on its fields, one sentence a field: a word the line of fields writes for a field left out
    /// or empty that the field takes as no value, or a word of the build that the line leaves out with its group. A flag its launcher
    /// takes at the word by itself (`defaults`: Basalt's `--resident-budget-gib auto`) is no reason: a line of values that names it not
    /// says the same, and the field moves with no value. Empty where the line says every field as a value would.
    pub(in crate::domain::runner) fn unsaid(&self, config: &BuildFields, defaults: &[LauncherDefault]) -> Vec<String> {
        let own = |after: Option<&str>, word: &str| after.is_some_and(|flag| defaults.iter().any(|said| said.says(flag, word)));
        self.readings(config)
            .into_iter()
            .filter_map(|(_, reading)| match reading {
                Reading::NoValue { after, word, why } => (!own(after, &word)).then_some(why),
                Reading::Unsaid(why) => Some(why),
                Reading::Writes(_) | Reading::LeftOut | Reading::AsIs => None,
            })
            .collect()
    }

    /// Each field the package's meanings carry that a hole of the line of fields names, with what the line does with it, in the line's
    /// order: the head's holes, then each group's.
    fn readings(&self, config: &BuildFields) -> Vec<(&'static str, Reading)> {
        let texts = self.on_fields();
        let mut out: Vec<(&'static str, Reading)> = Vec::new();
        for hole in self.carried(&texts.head, None) {
            out.push((hole.field, self.standing(&hole, config)));
        }
        for group in &texts.groups {
            let stands = self.group(group, config).is_ok_and(|said| !said.is_empty());
            for (at, word) in group.words.iter().enumerate() {
                let before =
                    at.checked_sub(1).and_then(|before| group.words.get(before)).and_then(|said| match said.as_slice() {
                        [Piece::Letters(letters)] => Some(*letters),
                        _ => None,
                    });
                for hole in self.carried(word, before) {
                    let reading = if stands { self.standing(&hole, config) } else { self.left_out(group, &hole, config) };
                    out.push((hole.field, reading));
                }
            }
        }
        out
    }

    /// The field holes of `text` of fields the package's meanings carry, each with the word it stands after: in a text that is one
    /// hole, a word of a group, the word `before` it; else the last word of the letters before the hole, where a space parts them and
    /// the hole is a word of its own.
    fn carried(&self, text: &[Piece<'static>], before: Option<&'static str>) -> Vec<FieldHole> {
        let carries = |field: &str| self.kinds.iter().any(|kind| kind.field == field);
        let mut out = Vec::new();
        for (at, piece) in text.iter().enumerate() {
            let Piece::Hole(Hole::Field(field, words)) = *piece else { continue };
            if carries(field) {
                let after = if text.len() == 1 { before } else { Self::after(text, at) };
                out.push(FieldHole { field, words, after });
            }
        }
        out
    }

    /// The word the hole at `at` of `text` stands after: the last word of the letters just before it, where a space parts them and
    /// the hole is a word of its own (`--flag {FIELD}`); none where the hole is glued to a word (`--flag={FIELD}`, `--flag {FIELD}s`).
    fn after(text: &[Piece<'static>], at: usize) -> Option<&'static str> {
        let Some(Piece::Letters(letters)) = at.checked_sub(1).and_then(|before| text.get(before)) else { return None };
        let alone = match text.get(at + 1) {
            Some(Piece::Letters(next)) => next.starts_with(char::is_whitespace),
            Some(Piece::Hole(_)) => false,
            None => true,
        };
        letters.ends_with(char::is_whitespace).then(|| letters.split_whitespace().last()).flatten().filter(|_| alone)
    }

    /// What the line does with a field where its text stands: writes the word it gives it — the build's in its set's spelling, else the
    /// word its hole says or its set's first —, unless that word is one the field takes as no value: then the field stays as written,
    /// and the build with it, but where its launcher takes that word by itself (`unsaid`).
    fn standing(&self, hole: &FieldHole, config: &BuildFields) -> Reading {
        let Ok(Some(value)) = self.field_value(hole.field, hole.words, config) else { return Reading::AsIs };
        let said = config.word_named(hole.field);
        if !said.is_empty() {
            return Reading::Writes(value);
        }
        match self.holds_kind(hole.field, &value) {
            Ok(()) => Reading::Writes(value),
            Err(why) => Reading::NoValue {
                why: format!(
                    "{}: the line of before says {value} for it, and {}; kept as written, the owner says how it goes",
                    Self::shown(hole.field, config),
                    why.message
                ),
                after: hole.after,
                word: value,
            },
        }
    }

    /// What the line does with a field of `group`, which it leaves out for `config`: nothing at a value its `unless` names, and the field
    /// goes; a word of the build's it leaves out is named and kept.
    fn left_out(&self, group: &GroupTexts, hole: &FieldHole, config: &BuildFields) -> Reading {
        let value = self.field_value(hole.field, hole.words, config).ok().flatten();
        if value.as_deref().is_some_and(|value| group.unless.contains(&value)) {
            return Reading::LeftOut;
        }
        if config.word_named(hole.field).is_empty() {
            return Reading::AsIs;
        }
        Reading::Unsaid(format!(
            "{}: the line of before leaves its group out and a value would say it; kept as written, the owner says whether it goes",
            Self::shown(hole.field, config)
        ))
    }

    /// The field as a reason names it: with the build's word, or as not said.
    fn shown(field: &str, config: &BuildFields) -> String {
        if config.has_named(field) { format!("{field} = {:?}", config.word_named(field)) } else { format!("{field} (not said)") }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

    use super::super::super::{PackageShelf, RunnerDefaults, RunnerRegistry};
    use super::*;
    use serde_json::Value;

    fn config(said: Value) -> BuildFields {
        serde_json::from_value(said).unwrap()
    }

    /// #651 step 3: Basalt's fields as its line of before reads them. The words that line says for a field left out or empty are
    /// written, a cache of 0 goes with its group; a budget of experts left out or empty stays as it is: that line says `auto` for it,
    /// which the alias «Эксперты в RAM, ГиБ», a number of GiB, cannot hold, and its launcher takes `auto` where the line names no
    /// budget (the review's group 4), so the build moves with no value for it.
    #[test]
    fn basalt_s_fields_are_read_as_its_line_of_before_reads_them() {
        let registry = RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap();
        let basalt = registry.get("basalt");
        let left_out = config(json!({"MODEL_FILE": "m.basalt", "CTX_SIZE": "", "CACHE_RAM": "0"}));
        let read = basalt.fields_as_read(&left_out);
        let said = ["CTX_SIZE", "PARALLEL", "KV_CACHE_DTYPE", "BASALT_VISION"]
            .map(|field| read.get_named(field).and_then(Value::as_str));
        assert_eq!(said, [Some("0"), Some("1"), Some("auto"), Some("off")], "{read:?}");
        assert_eq!(read.get_named("CACHE_RAM"), None, "a cache of 0: its group stands not, and the field goes");
        assert_eq!(read.get_named("BASALT_RESIDENT_GIB"), None, "negative: `auto` is no number of GiB, and nothing is written");
        assert!(basalt.kept_on_fields(&left_out).is_empty(), "a budget left out: its launcher's own `auto`");
        let empty = config(json!({"MODEL_FILE": "m.basalt", "BASALT_RESIDENT_GIB": ""}));
        assert_eq!(basalt.fields_as_read(&empty)["BASALT_RESIDENT_GIB"], "", "a budget left empty stays as written");
        assert!(basalt.kept_on_fields(&empty).is_empty(), "a budget left empty: its launcher's own `auto`");
        let budget =
            config(json!({"MODEL_FILE": "m.basalt", "BASALT_RESIDENT_GIB": "30", "CACHE_RAM": "4096", "KV_CACHE_DTYPE": "q4_0"}));
        let read = basalt.fields_as_read(&budget);
        assert_eq!((read["BASALT_RESIDENT_GIB"].as_str(), read["KV_CACHE_DTYPE"].as_str()), (Some("30"), Some("q4_0")));
        assert_eq!(read["CACHE_RAM"], "4096", "a cache said stands in its group, as written");
        assert_eq!(read["CTX_SIZE"], "32768", "the window of a field left out");
        assert_eq!(read["MODEL_FILE"], "m.basalt", "the pack is the start's, as it was");
        assert!(basalt.kept_on_fields(&budget).is_empty(), "every field says what the line says");
    }

    /// A closed set's spelling is the set's, and a word of the build its line leaves out with its group, a switch off, is named and kept.
    #[test]
    fn a_closed_set_s_spelling_is_written_and_a_word_its_line_leaves_out_is_named() {
        let text = "format = 1\n\n[engine]\nid = \"basalt\"\n\n[start]\ncommand = \"serve --port {port} {commands}\"\n[start.fields_line]\ncommand = \"serve --port {port} --kv {KV_CACHE_DTYPE=auto}\"\n\n\
                    [[start.fields_line.args]]\nwords = [\"--parallel\", \"{PARALLEL}\"]\nwhen = \"ENABLE_JINJA\"\n";
        let line = StartLine::of(PackageShelf::of(&[("basalt", text)]).unwrap().take("basalt").unwrap()).unwrap();
        let build = config(json!({"KV_CACHE_DTYPE": "INT8", "PARALLEL": "2"}));
        let read = line.fields_as_read(&build);
        assert_eq!((read["KV_CACHE_DTYPE"].as_str(), read["PARALLEL"].as_str()), (Some("int8"), Some("2")), "{read:?}");
        assert_eq!(
            line.unsaid(&build, &[]),
            [
                r#"PARALLEL = "2": the line of before leaves its group out and a value would say it; kept as written, the owner says whether it goes"#
            ]
        );
        let on = config(json!({"KV_CACHE_DTYPE": "auto", "PARALLEL": "2", "ENABLE_JINJA": "1"}));
        assert!(line.unsaid(&on, &[]).is_empty(), "negative: the switch on, the line says it");
    }

    /// The review's group 4 of #651 step 3: a word the line writes for a field left out that the field's kind cannot hold is named, but
    /// where it stands as a flag's word its launcher takes by itself (`LauncherDefault`), in the head and in a group alike, the hole a
    /// word of its own, last in its text or not. Another word, another flag, or the hole glued to its flag, to a word or to another hole
    /// stays named: the line says another word than the flag's own.
    #[test]
    fn a_flag_said_at_its_launcher_s_own_word_is_no_reason_to_stay() {
        let package = |head: &str, cache: &str| {
            let text = format!(
                "format = 1\n\n[engine]\nid = \"basalt\"\n\n[start]\ncommand = \"serve --port {{port}} {{commands}}\"\n[start.fields_line]\ncommand = \"serve --port {{port}} {head}\"\n\n\
                 [[start.fields_line.args]]\nwords = [\"--cache\", \"{cache}\"]\n"
            );
            StartLine::of(PackageShelf::of(&[("basalt", &text)]).unwrap().take("basalt").unwrap()).unwrap()
        };
        let own = |flag, word| LauncherDefault { flag, word };
        let both = [own("--budget", "auto"), own("--cache", "none")];
        let build = config(json!({}));
        let line = package("--budget {BASALT_RESIDENT_GIB=auto} --x", "{CACHE_RAM=none}");
        let named = line.unsaid(&build, &[]);
        assert_eq!(named.len(), 2, "{named:?}");
        assert!(named[0].starts_with("BASALT_RESIDENT_GIB (not said): the line of before says auto for it"), "{named:?}");
        assert!(named[1].starts_with("CACHE_RAM (not said): the line of before says none for it"), "{named:?}");
        assert!(line.unsaid(&build, &both).is_empty(), "the head's flag and the group's, each at its launcher's word");
        let last = package("--budget {BASALT_RESIDENT_GIB=auto}", "{CACHE_RAM=none}");
        assert!(last.unsaid(&build, &both).is_empty(), "a hole last in the head is a word of its own");
        for others in [[own("--budget", "off"), own("--cache", "auto")], [own("--cache", "auto"), own("--budget-gib", "auto")]] {
            assert_eq!(line.unsaid(&build, &others), named, "negative: {others:?}");
        }
        let budget = |why: &String| why.starts_with("BASALT_RESIDENT_GIB (not said)");
        let cache = |why: &String| why.starts_with("CACHE_RAM (not said)");
        for (head, cache_word, said) in [
            ("--budget={BASALT_RESIDENT_GIB=auto}", "x{CACHE_RAM=none}", (true, true)),
            ("--budget{BASALT_RESIDENT_GIB=auto}", "{CACHE_RAM=none}x", (true, true)),
            ("--budget {BASALT_RESIDENT_GIB=auto}s --x", "{CACHE_RAM=none}", (true, false)),
            ("--budget {BASALT_RESIDENT_GIB=auto}{port} --x", "{CACHE_RAM=none}", (true, false)),
        ] {
            let named = package(head, cache_word).unsaid(&build, &both);
            assert_eq!((named.iter().any(budget), named.iter().any(cache)), said, "negative: {head} / {cache_word}: {named:?}");
        }
    }
}
