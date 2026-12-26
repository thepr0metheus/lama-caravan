//! Evidence of repeated layers in a launch. Package runners can use either common syntax. What reads a count writes it too (#778): the
//! check of a nomination starts a saved build with another number of passes, and its line must read back as that number.
use crate::config::shell::ShellSplit;
use rules::ShellWord;

pub(crate) struct LayerPasses;

impl LayerPasses {
    pub(super) const VARIABLE: &'static [u32] = &[2, 3, 4, 5, 6];
    const COMMON: &'static [u32] = &[2, 3, 4];
    const FLAG: &'static str = "--loop-passes";
    const COUNT: &'static str = ".loop.count=";

    pub(crate) fn normalized(n: u32) -> u32 {
        if n == 1 { 0 } else { n }
    }

    pub(crate) fn explicit(line: &str) -> bool {
        !Self::choices(line).is_empty()
    }

    fn has_flag(words: &[String]) -> bool {
        words.iter().any(|arg| arg.split('=').next() == Some(Self::FLAG))
    }

    pub(super) fn choices(line: &str) -> &'static [u32] {
        let Ok(words) = ShellSplit::split(line) else { return &[] };
        if words.iter().any(|arg| arg.contains(Self::COUNT)) {
            Self::VARIABLE
        } else if Self::has_flag(&words) {
            Self::COMMON
        } else {
            &[]
        }
    }

    /// A runner with an on/off switch supplies its flag and the configured value. The last explicit count wins.
    pub(super) fn read(line: &str, switch: Option<(&str, &str)>) -> Option<u32> {
        let args = ShellSplit::split(line).ok()?;
        let mut words = args.iter().map(String::as_str);
        let mut count = None;
        while let Some(word) = words.next() {
            let value = if word == Self::FLAG {
                words.next()?
            } else if let Some(value) = word.strip_prefix(Self::FLAG).and_then(|v| v.strip_prefix('=')) {
                value
            } else if let Some((_, v)) = word.split_once(Self::COUNT) {
                let v = v.strip_prefix("int:")?;
                v.split_once(',').map_or(v, |(count, _)| count) // one word may override several keys
            } else if switch.is_some_and(|(flag, _)| flag == word) {
                count = Some(Self::toggle(words.next()?)?);
                continue;
            } else {
                continue;
            };
            count = Some(value.trim_matches(['\'', '"']).parse().ok()?);
        }
        count.or_else(|| switch.map_or(Some(0), |(_, setting)| Self::toggle(setting))).map(Self::normalized)
    }

    /// `words` with every count `read` reads said as `passes`: llama.cpp keeps the first of a key said twice, so none of the old ones may stay. One
    /// pass is said as 1. Whether there was a count to change.
    pub(crate) fn rewrite(words: &mut [String], passes: u32) -> bool {
        let count = passes.max(1);
        let mut found = false;
        let mut counts = false;
        for word in words {
            let said = if std::mem::take(&mut counts) {
                count.to_string()
            } else if word.strip_prefix(Self::FLAG).is_some_and(|rest| rest.starts_with('=')) {
                format!("{}={count}", Self::FLAG)
            } else if let Some((key, value)) = word.split_once(Self::COUNT) {
                let others = value.split_once(',').map_or_else(String::new, |(_, others)| format!(",{others}"));
                format!("{key}{}int:{count}{others}", Self::COUNT)
            } else {
                counts = word == Self::FLAG;
                continue;
            };
            *word = said;
            found = true;
        }
        found
    }

    /// The same of a line of the shell: what is no count stays letter for letter. None where the line holds no count, or does not split.
    pub(crate) fn rewrite_line(line: &str, passes: u32) -> Option<String> {
        let (mut words, mut places) = (Vec::new(), Vec::new());
        ShellSplit::scan(line, |word, place| {
            words.push(word);
            places.push(place);
        })
        .ok()?;
        let before = words.clone();
        if !Self::rewrite(&mut words, passes) {
            return None;
        }
        let mut out = line.to_string();
        let changed = words.iter().zip(&before).zip(places).filter(|((now, was), _)| now != was);
        for ((word, _), place) in changed.collect::<Vec<_>>().into_iter().rev() {
            out.replace_range(place, &ShellWord::quote(word));
        }
        Some(out)
    }

    /// The own words that ask an engine of the common flag for `passes` passes, where its line holds no count. One pass is said as 1 here too.
    pub(crate) fn flag_words(passes: u32) -> String {
        format!("{} {}", Self::FLAG, passes.max(1))
    }

    /// The same by the key of a model of `architecture`, as the file's header names it.
    pub(super) fn key_words(architecture: &str, passes: u32) -> String {
        format!("--override-kv {architecture}{}int:{}", Self::COUNT, passes.max(1))
    }

    fn toggle(setting: &str) -> Option<u32> {
        match setting.to_ascii_lowercase().as_str() {
            "1" | "on" | "true" => Some(2),
            "0" | "off" | "false" | "" => Some(0),
            _ => None,
        }
    }
}

/// Another number of passes for one start of a build whose settings stay (#778).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherPasses {
    /// The temporary settings, including whether the scout disconnects the engine output.
    pub(crate) run: super::CheckRun,
    /// The own words that say it on a line that holds no count. None: nothing says how such a line is asked.
    pub(crate) words: Option<String>,
}

/// A declared or observed command-line flag applies to this engine ID, not to every engine
/// of its kind. A metadata override, in contrast, only names a model.
pub(crate) struct PassEngines(std::collections::HashSet<String>);

impl PassEngines {
    pub(crate) fn from_aliases(aliases: &[crate::domain::aliases::AliasRecord]) -> Self {
        let ids = aliases
            .iter()
            .flat_map(|a| &a.commands)
            .filter(|(_, command)| command.declared_flags().iter().any(|flag| flag == LayerPasses::FLAG))
            .map(|(id, _)| id.clone())
            .collect();
        Self(ids)
    }

    pub(crate) fn observe(&mut self, engine: Option<&str>, line: &str) {
        if let Some(id) = engine
            && ShellSplit::split(line).is_ok_and(|words| LayerPasses::has_flag(&words))
        {
            self.0.insert(id.to_owned());
        }
    }

    pub(crate) fn choices(&self, engine: &str) -> Option<&'static [u32]> {
        self.0.contains(engine).then_some(LayerPasses::COMMON)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::build_fields::BuildFields;
    use crate::domain::runner::{Runner, RunnerDefaults, RunnerRegistry};

    fn read(runner: &dyn Runner, line: &str) -> Option<u32> {
        runner.passes(&BuildFields::new(), line)
    }

    /// Trap 1 of #778: what a start writes is what the page of the nominations reads. Every engine that offers a choice of passes by its line, by
    /// each word it is said by, on a line that holds a count and on one that holds none.
    #[test]
    fn a_count_written_on_a_line_reads_back_as_the_same_number_on_every_engine_with_a_choice() {
        let registry = RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".into(), home: "/h".into() }).unwrap();
        let held = [
            "serve --loop-passes 2 --seed 7",
            "serve --loop-passes=4",
            "serve --loop-passes 1 --loop-passes '3'",
            "serve --override-kv sky.loop.count=int:3 --seed 7",
            "serve --override-kv 'sky.loop.count=int:2,sky.deep=bool:true' --name 'a b'",
            "set -e; export X=\"${Y:-1}\"; exec serve --loop-passes 3 --name 'a  b'",
        ];
        let mut offered = 0;
        for runner in registry.all().filter(|runner| runner.passes_role().is_none()) {
            for line in held {
                for passes in [0].iter().chain(runner.pass_choices("", line)) {
                    let written = LayerPasses::rewrite_line(line, *passes).unwrap();
                    assert_eq!(read(runner, &written), Some(*passes), "{}: {line} → {written}", runner.row().id);
                    offered += 1;
                }
            }
            for passes in [0, 3] {
                let flagged = LayerPasses::flag_words(passes);
                assert_eq!(read(runner, &format!("serve {flagged}")), Some(passes), "{}: {flagged}", runner.row().id);
            }
            // A file that loops by itself is asked for one pass by a word too: its line says nothing of the count it brings.
            let looping = runner.pass_choices("Sky-VarLoop/default/blue.gguf", "");
            for passes in looping.iter().chain(looping.first().map(|_| &0)) {
                let words = runner.pass_words("Sky-VarLoop/default/blue.gguf", "sky", *passes).unwrap();
                assert_eq!(words, format!("--override-kv sky.loop.count=int:{}", passes.max(&1)));
                assert_eq!(read(runner, &format!("serve {words}")), Some(*passes));
                offered += 1;
            }
        }
        assert!(offered > 40, "a table of no engine checks nothing: {offered}");
        let server = registry.get("llama-server");
        assert_eq!(
            server.pass_words("Sky-VarLoop/default/blue.gguf", "", 3),
            None,
            "negative: no name is made up for a header not read"
        );
        assert_eq!(server.pass_words("Sky/default/blue.gguf", "sky", 3), None, "negative: nothing says that this file loops");
    }

    /// Only the counts change: the rest of a line stays letter for letter, its quotes and its double spaces too. A word that only looks like one is
    /// another flag's, or text.
    #[test]
    fn a_count_is_written_in_its_own_place_and_nothing_else_moves() {
        let line = "exec  \"$HOME\"/serve --name 'a  b' --loop-passes '2' --override-kv x.loop.count=int:5,y.z=int:5 \"$PORT\"";
        assert_eq!(
            LayerPasses::rewrite_line(line, 3).unwrap(),
            "exec  \"$HOME\"/serve --name 'a  b' --loop-passes 3 --override-kv x.loop.count=int:3,y.z=int:5 \"$PORT\""
        );
        assert_eq!(LayerPasses::rewrite_line(line, 0).unwrap().matches(['3', '2']).count(), 0, "one pass is said as 1");
        for bare in ["serve --seed 7", "serve --name 'x --loop-passes 4 y'", "serve --loop-passes-max 4", "serve 'open", ""] {
            assert_eq!(LayerPasses::rewrite_line(bare, 3), None, "negative: {bare} holds no count");
        }
    }
}
