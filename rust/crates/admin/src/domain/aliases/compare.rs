//! The comparison of a build's line of before with its line from alias commands (#650 step 1, plan #627 section 7, point 2). Byte for
//! byte cannot hold, as the commands go by the places of their aliases and not in the order of the code: words without a flag must stand
//! in the same order, each flag with its words is held as one of a set, a flag said twice (`--lora`) is held in its order, the own words
//! must be the same words with the same words after them in both lines — where each line's builder lays them (`OwnRun`), never found by
//! their text (the reader's A, C and D on !1149) —, and the variables of the start must be the same.

use super::AliasRecord;
use super::command::AliasCommandRule;
use super::line::{LaunchWords, LineSource, LineUnit, OwnPlace, ServicePart};
use crate::config::shell::ShellSplit;
use rules::LlamaTree;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// One difference between the two lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Discrepancy {
    /// A flag and its words the line of before says and the new one does not.
    Lost(Vec<String>),
    /// A flag and its words the new line says and the line of before did not.
    Added(Vec<String>),
    /// The same flag with other words.
    Changed {
        /// As the line of before says it.
        before: Vec<String>,
        /// As the new line says it.
        now: Vec<String>,
    },
    /// The words without a flag stand otherwise: a launcher reads them by their place.
    Places {
        /// In the line of before.
        before: Vec<String>,
        /// In the new line.
        now: Vec<String>,
    },
    /// The own words differ, or other words follow them in one line than in the other: a flag said after them is the one a server keeps.
    OwnWords {
        /// The own words as the line of before says them, and every word after them; empty where it says none.
        before: Vec<String>,
        /// The own words as the new line says them, and every word after them; empty where it says none.
        now: Vec<String>,
    },
    /// A variable of the start differs.
    Env {
        /// The variable.
        name: String,
        /// Its value before; none where it was not set.
        before: Option<String>,
        /// Its value now; none where it is not set.
        now: Option<String>,
    },
}

impl Discrepancy {
    /// The difference as the check of lines answers it.
    pub fn json(&self) -> Value {
        match self {
            Self::Lost(words) => json!({"kind": "lost", "before": words}),
            Self::Added(words) => json!({"kind": "added", "now": words}),
            Self::Changed { before, now } => json!({"kind": "changed", "before": before, "now": now}),
            Self::Places { before, now } => json!({"kind": "places", "before": before, "now": now}),
            Self::OwnWords { before, now } => json!({"kind": "own", "before": before, "now": now}),
            Self::Env { name, before, now } => json!({"kind": "env", "name": name, "before": before, "now": now}),
        }
    }

    /// The difference in one line of words, for a test's report.
    pub fn sentence(&self) -> String {
        let said = |words: &[String]| words.join(" ");
        match self {
            Self::Lost(words) => format!("lost: {}", said(words)),
            Self::Added(words) => format!("added: {}", said(words)),
            Self::Changed { before, now } => format!("changed: {} -> {}", said(before), said(now)),
            Self::Places { before, now } => format!("places: {} -> {}", said(before), said(now)),
            Self::OwnWords { before, now } => format!("own words: {} -> {}", said(before), said(now)),
            Self::Env { name, before, now } => format!("env {name}: {before:?} -> {now:?}"),
        }
    }
}

/// The flags the aliases write on one engine ID, each with the number of words that follow it in its command.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AliasFlags {
    arity: BTreeMap<String, usize>,
}

impl AliasFlags {
    /// The flags of every command on `engine_id`, the «вкл» and «выкл» words of a switch both.
    pub fn of(aliases: &[AliasRecord], engine_id: &str) -> Self {
        let mut arity = BTreeMap::new();
        for command in aliases.iter().filter_map(|alias| alias.commands.get(engine_id)) {
            for (words, _) in command.base_patterns() {
                for (at, word) in words.iter().enumerate() {
                    let Some(flag) = AliasCommandRule::flag_of(word) else { continue };
                    let after = words.iter().skip(at + 1).take_while(|next| AliasCommandRule::flag_of(next).is_none()).count();
                    arity.entry(flag.to_string()).or_insert(if word.contains('=') { 0 } else { after });
                }
            }
        }
        Self { arity }
    }

    /// Whether an alias writes `flag`.
    pub fn has(&self, flag: &str) -> bool {
        self.arity.contains_key(flag)
    }

    /// How many words the flag at `at` holds with it: the number its command says for an alias's flag, every word up to the next flag
    /// for any other, none for a flag that carries its value (`--foo=bar`). With the flag itself.
    fn span(&self, words: &[String], at: usize) -> usize {
        let Some(word) = words.get(at) else { return 0 };
        let Some(flag) = AliasCommandRule::flag_of(word) else { return 1 };
        let free = words.iter().skip(at + 1).take_while(|next| AliasCommandRule::flag_of(next).is_none()).count();
        let follow = if word.contains('=') { 0 } else { self.arity.get(flag).map_or(free, |said| (*said).min(free)) };
        follow + 1
    }

    /// The words a line holds as one: words without a flag, in order, and each flag with its words (`span`).
    fn cut(&self, words: &[String]) -> (Vec<String>, Vec<Vec<String>>) {
        let (mut places, mut flags) = (Vec::new(), Vec::new());
        let mut at = 0;
        while let Some(word) = words.get(at) {
            if AliasCommandRule::flag_of(word).is_none() {
                places.push(word.clone());
                at += 1;
                continue;
            }
            let span = self.span(words, at);
            flags.push(words.iter().skip(at).take(span).cloned().collect());
            at += span;
        }
        (places, flags)
    }
}

/// Where a line lays the build's own words (`EXTRA_ARGS`), as the builder of that line says it (the reader's A, C and D on !1149): from
/// which of its words, and how many — the mark in front of them with them, where its engine takes them after one (Strata's `--`). Never
/// found by their text: a flag of the line that says what they say would be taken for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnRun {
    /// The first of them.
    pub start: usize,
    /// How many.
    pub len: usize,
}

impl OwnRun {
    /// The word after them.
    pub fn end(&self) -> usize {
        self.start + self.len
    }
}

/// A launch line as a start script says it: the program it runs where the script names one apart (llama.cpp's server), the words the
/// program gets, whether the script hands its own words on (`"$@"`), the variables it exports, and where its builder laid the build's
/// own words in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OldLaunch {
    /// The program, where the script runs a server binary; none where the line is a launcher's command.
    pub program: Option<String>,
    /// The words of the line.
    pub args: Vec<String>,
    /// Whether the script hands its own words on after the line.
    pub passthrough: bool,
    /// The variables the script exports, in order.
    pub env: Vec<(String, String)>,
    /// Where its builder laid the build's own words among `args` (`with_own`); none where it laid none, or did not say.
    pub own: Option<OwnRun>,
}

impl OldLaunch {
    /// What a refused build's file of the snapshot says instead of a script.
    pub const REFUSED: &'static str = "__REFUSED__";
    const PASSTHROUGH: &'static str = "$@";
    /// The word a launcher takes the own words after (Strata's `--`).
    const OWN_MARK: &'static str = "--";

    /// The line of a start script (`LaunchScript::render`): its `exec` line split as the shell splits it, and its `export` lines. A
    /// refused build, or a script with no `exec` line, is said in words.
    pub fn from_script(script: &str) -> Result<Self, String> {
        if let Some(refused) = script.strip_prefix(Self::REFUSED) {
            return Err(format!("the line of before was refused:{}", refused.trim_end()));
        }
        let exec = script.lines().find_map(|line| line.strip_prefix("exec ")).ok_or("the script has no exec line")?;
        let mut args = ShellSplit::split(exec)?;
        let program = args.first().filter(|first| first.ends_with(LlamaTree::SERVER_NAME)).cloned();
        if program.is_some() {
            args.remove(0);
        }
        let passthrough = args.last().is_some_and(|last| last == Self::PASSTHROUGH);
        if passthrough {
            args.pop();
        }
        let env = script
            .lines()
            .filter_map(|line| line.strip_prefix("export ")?.split_once('='))
            .map(|(name, value)| (name.to_string(), ShellSplit::words(value).join(" ")))
            .collect();
        Ok(Self { program, args, passthrough, env, own: None })
    }

    /// The same line, its builder's word on where it laid the own words: `run` among the words of its `exec` line, the program with them
    /// — the words of the line here go without a program the script names apart. A run that does not fall within the line is no word.
    pub fn with_own(self, run: Option<OwnRun>) -> Self {
        let shift = usize::from(self.program.is_some());
        let own = run
            .and_then(|run| Some(OwnRun { start: run.start.checked_sub(shift)?, len: run.len }))
            .filter(|run| run.len > 0 && run.end() <= self.args.len());
        Self { own, ..self }
    }

    /// The own words, with the mark in front of them; none where the builder laid none.
    fn own_words(&self) -> &[String] {
        // absent-ok: a line whose builder laid no own words says none, and `with_own` holds a place to the line's words.
        self.own.and_then(|run| self.args.get(run.start..run.end())).unwrap_or_default()
    }

    /// Every word after the own words; none where the builder laid none.
    fn after_own(&self) -> &[String] {
        // absent-ok: no own words laid, none follow them.
        self.own.and_then(|run| self.args.get(run.end()..)).unwrap_or_default()
    }

    /// The words of the line but the own words, in their order.
    fn without_own(&self) -> Vec<String> {
        let outside = |at: usize| self.own.is_none_or(|run| at < run.start || at >= run.end());
        self.args.iter().enumerate().filter(|(at, _)| outside(*at)).map(|(_, word)| word.clone()).collect()
    }

    /// Transitional (B6, until B7–B10 give each engine its own service part): the service part and the build fields as the line of
    /// before says them — its words without the alias flags of `flags` with their words, and without the own words where its builder
    /// laid them (`own`). Words without a flag that stand after an alias's flag go after the commands, where a launcher reads its pack.
    pub fn transitional_service(&self, flags: &AliasFlags) -> ServicePart {
        let kept = self.without_own();
        let (mut head, mut tail, mut after_alias) = (Vec::new(), Vec::new(), false);
        let own_mark = self.own_words().first().filter(|word| *word == Self::OWN_MARK).map(|_| Self::OWN_MARK);
        let mut at = 0;
        while let Some(word) = kept.get(at) {
            let span = flags.span(&kept, at);
            let flag = AliasCommandRule::flag_of(word);
            if flag.is_some_and(|flag| flags.has(flag)) {
                after_alias = true;
            } else {
                let unit = LineUnit::of(LineSource::Service, kept.iter().skip(at).take(span).cloned().collect());
                if flag.is_none() && after_alias { tail.push(unit) } else { head.push(unit) }
            }
            at += span;
        }
        ServicePart { head, tail, own: OwnPlace::Last(own_mark.map(str::to_string)) }
    }
}

/// A flag its launcher takes at a word of its own where a line names it not (#651 step 3, the review's group 4): said at that word, it
/// is the same as not said, and a line of values names no such flag where the build says no value for it. A runner names its own
/// (`Runner::launcher_defaults`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LauncherDefault {
    /// The flag.
    pub flag: &'static str,
    /// The word its launcher takes for it where a line names it not.
    pub word: &'static str,
}

impl LauncherDefault {
    /// Whether `flag` said with `word` is this flag at its launcher's own word.
    pub fn says(&self, flag: &str, word: &str) -> bool {
        flag == self.flag && word == self.word
    }
}

/// The comparison of the line of before with a new line, by the flags of the aliases on the build's engine ID.
pub struct LineComparison<'flags> {
    flags: &'flags AliasFlags,
    defaults: &'flags [LauncherDefault],
}

impl<'flags> LineComparison<'flags> {
    /// A comparison by `flags`, word for word.
    pub fn new(flags: &'flags AliasFlags) -> Self {
        Self { flags, defaults: &[] }
    }

    /// The same comparison, a flag said at its launcher's own word (`defaults`) held as not said, in either line: a line of before
    /// against the line of values of the same build (`Runner::launcher_defaults`).
    pub fn with_defaults(self, defaults: &'flags [LauncherDefault]) -> Self {
        Self { defaults, ..self }
    }

    /// The flags of a line, each with its words, but those said at their launcher's own word.
    fn said(&self, flags: Vec<Vec<String>>) -> Vec<Vec<String>> {
        let own =
            |segment: &[String]| matches!(segment, [flag, word] if self.defaults.iter().any(|default| default.says(flag, word)));
        flags.into_iter().filter(|segment| !own(segment)).collect()
    }

    /// Every difference between `old` and `new` with the variables `env`; empty when the lines say the same. The own words of each line
    /// are where its builder laid them, the mark in front of them with them (`OldLaunch::own`, `LineSource::of_own_run`): the same words,
    /// followed by the same words to the end of both lines — else a flag said after them in one line and before them in the other
    /// changes which of the two a server keeps. A line that says no own words beside another that says none has nothing to hold them to.
    pub fn of(&self, old: &OldLaunch, new: &LaunchWords, env: &[(String, String)]) -> Vec<Discrepancy> {
        let mut out = Vec::new();
        let units = new.units();
        let own: Vec<usize> = (0..units.len()).filter(|at| units.get(*at).is_some_and(|u| u.source.of_own_run())).collect();
        let words_of = |range: &[LineUnit]| range.iter().flat_map(|unit| unit.words.clone()).collect::<Vec<String>>();
        let now_own: Vec<String> = own.iter().filter_map(|at| units.get(*at)).flat_map(|unit| unit.words.clone()).collect();
        // absent-ok: a line that says no own words says none after them.
        let now_after = own.last().and_then(|last| units.get(last + 1..)).map(words_of).unwrap_or_default();
        let one_run = own.windows(2).all(|pair| matches!(pair, [first, next] if *next == first + 1));
        let (before_own, before_after) = (old.own_words(), old.after_own());
        if !(before_own.is_empty() && now_own.is_empty()) && (before_own != now_own || before_after != now_after || !one_run) {
            let before = [before_own, before_after].concat();
            out.push(Discrepancy::OwnWords { before, now: [now_own, now_after].concat() });
        }
        let old_rest = old.without_own();
        let new_rest: Vec<String> = units.iter().filter(|unit| !unit.source.of_own_run()).flat_map(|u| u.words.clone()).collect();
        let (old_places, old_flags) = self.flags.cut(&old_rest);
        let (new_places, new_flags) = self.flags.cut(&new_rest);
        if old_places != new_places {
            out.push(Discrepancy::Places { before: old_places, now: new_places });
        }
        out.extend(Self::flag_differences(self.said(old_flags), self.said(new_flags)));
        out.extend(Self::env_differences(&old.env, env));
        out
    }

    /// Each flag of the new line against the first flag of the same name of before not yet held: a flag said twice is held in its order.
    fn flag_differences(old: Vec<Vec<String>>, new: Vec<Vec<String>>) -> Vec<Discrepancy> {
        let name = |segment: &[String]| segment.first().and_then(|word| AliasCommandRule::flag_of(word)).map(str::to_string);
        let mut held = vec![false; old.len()];
        let mut out = Vec::new();
        for now in new {
            let found = old.iter().enumerate().find(|(at, before)| held.get(*at) == Some(&false) && name(before) == name(&now));
            match found {
                Some((at, before)) => {
                    if let Some(slot) = held.get_mut(at) {
                        *slot = true;
                    }
                    if *before != now {
                        out.push(Discrepancy::Changed { before: before.clone(), now });
                    }
                }
                None => out.push(Discrepancy::Added(now)),
            }
        }
        out.extend(old.into_iter().zip(held).filter(|(_, held)| !held).map(|(before, _)| Discrepancy::Lost(before)));
        out
    }

    /// Each variable set before or now with another value.
    fn env_differences(old: &[(String, String)], new: &[(String, String)]) -> Vec<Discrepancy> {
        let value =
            |pairs: &[(String, String)], name: &str| pairs.iter().rev().find(|(key, _)| key == name).map(|(_, v)| v.clone());
        let mut names: Vec<&String> = old.iter().chain(new).map(|(name, _)| name).collect();
        names.sort();
        names.dedup();
        names
            .into_iter()
            .filter_map(|name| {
                let (before, now) = (value(old, name), value(new, name));
                (before != now).then(|| Discrepancy::Env { name: name.clone(), before, now })
            })
            .collect()
    }
}
