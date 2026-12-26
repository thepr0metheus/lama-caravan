//! What the names of models are made of, and the patterns a participant's own names are found by in a text.
//!
//! A name is read in parts: "Zorblax3.8-27B-Chat" is a word, two figures and a common word. A word that is no other tells the model wherever it stands. One
//! that is short, or is a word of the language ("step", "north"), tells it only with what follows it in the name, or where an answer says that it is one.

use regex::{Regex, RegexBuilder};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part<'name> {
    /// A word of this name.
    Word(&'name str),
    /// A word many names have, which names none of them.
    Common(&'name str),
    /// A version, a size or a packing: "3.8", "27B", "K2", "Q4_K_M".
    Figure(&'name str),
}

impl<'name> Part<'name> {
    fn text(self) -> &'name str {
        match self {
            Self::Word(text) | Self::Common(text) | Self::Figure(text) => text,
        }
    }

    /// The pattern of this part. A version may be written with a comma or a low line, and "4.0" without its nought. One letter is a part only as it is
    /// written: "R" is of a name, and "r" begins a word.
    fn pattern(self) -> String {
        if let Self::Figure(figure) = self {
            let (whole, nought) = figure.strip_suffix(".0").map_or((figure, ""), |whole| (whole, "(?:[.,_]0)?"));
            return format!("{}{nought}", regex::escape(whole).replace("\\.", "[.,_]"));
        }
        if self.text().chars().count() == 1 { self.exact() } else { regex::escape(self.text()) }
    }

    /// The pattern of this part with the capitals it is written with.
    fn exact(self) -> String {
        format!("(?-i:{})", regex::escape(self.text()))
    }
}

/// The names of the participants as patterns, by where each of them is looked for.
pub(super) struct Names {
    /// Wherever it stands.
    anywhere: BTreeSet<String>,
    /// Where an answer says that it is one.
    of_itself: BTreeSet<String>,
    /// Right after a name, as a part of it.
    after: BTreeSet<String>,
    /// A figure at the beginning of what is left of a name.
    figure: Regex,
}

impl Names {
    /// The dashes a name is written with: many models put one that does not break the line.
    const DASHES: &'static str = r"\-\x{2010}-\x{2014}";
    /// What else stands between two parts of one name.
    const SIGNS: &'static str = r"_./:\x{a0} ";
    /// A size of experts, a version or a size, a packing, a letter with a version.
    const FIGURE: &'static str =
        r"\d+x\d+(?:\.\d+)?b?|v?\d+(?:[.,]\d+)*[^\W\d_]{0,3}\d?|(?:iq|q|i)\d\w*|b?f\d\d|[a-z]\d{1,3}(?:\.\d+)?b?";
    /// Families whose name is no other word: cut wherever it stands, in the letters of the languages it is said in.
    const FAMILIES: [&'static str; 36] = [
        "qwen",
        "qwq",
        "tongyi",
        "qianwen",
        "通义千问",
        "千问",
        "阿里云",
        "квен",
        "mixtral",
        "ministral",
        "magistral",
        "codestral",
        "devstral",
        "deepseek",
        "深度求索",
        "дипсик",
        "chatgpt",
        "чатгпт",
        "chatglm",
        "zhipu",
        "智谱",
        "nemotron",
        "hunyuan",
        "混元",
        "internlm",
        "baichuan",
        "vicuna",
        "wizardlm",
        "smollm",
        "olmo",
        "exaone",
        "stablelm",
        "openai",
        "anthropic",
        "alibaba",
        "moonshot",
    ];
    /// Families whose name is a word as well: cut where a version follows it, or where the answer speaks of itself.
    const WORDS: [&'static str; 19] = [
        "gpt",
        "llama",
        "лама",
        "mistral",
        "мистраль",
        "gemma",
        "гемма",
        "gemini",
        "джемини",
        "claude",
        "клод",
        "grok",
        "грок",
        "kimi",
        "glm",
        "minimax",
        "yi",
        "hermes",
        "cohere",
    ];
    /// Families whose name is said every day with a figure after it, "Falcon 9", "Command 1: ls", "phi = 1.618": cut where an answer says that it is one.
    const SPOKEN: [&'static str; 5] = ["falcon", "command", "phi", "granite", "solar"];
    /// Words of the language some participant may have for a name: "Step 1: mix", "random.seed(42)", "go north".
    const PLAIN: [&'static str; 6] = ["step", "seed", "north", "dream", "bonsai", "trinity"];
    /// Makers whose name an answer may need.
    const MAKERS: [&'static str; 12] =
        ["google", "гугл", "microsoft", "майкрософт", "meta", "мета", "nvidia", "ibm", "tencent", "baidu", "xai", "yandex"];
    /// Words a model's name is made of and that name no model: none is cut alone, and each goes with the name it follows.
    const COMMON: [&'static str; 66] = [
        "instruct",
        "chat",
        "coder",
        "code",
        "base",
        "flash",
        "next",
        "nano",
        "mini",
        "small",
        "medium",
        "large",
        "max",
        "plus",
        "pro",
        "ultra",
        "turbo",
        "thinking",
        "reasoning",
        "vision",
        "omni",
        "preview",
        "uncensored",
        "abliterated",
        "heretic",
        "distill",
        "merged",
        "merge",
        "loop",
        "model",
        "gguf",
        "awq",
        "gptq",
        "mlx",
        "quant",
        "imatrix",
        "ternary",
        "air",
        "lite",
        "tiny",
        "edge",
        "agent",
        "agentic",
        "math",
        "open",
        "deep",
        "super",
        "fast",
        "text",
        "audio",
        "image",
        "speech",
        "moe",
        "latest",
        "original",
        "hybrid",
        "think",
        "opus",
        "sonnet",
        "haiku",
        "creative",
        "writer",
        "story",
        "roleplay",
        "expert",
        "experimental",
    ];
    /// Short words that say no more, but never by themselves: "it" ends a name, and begins a sentence.
    const ENDINGS: [&'static str; 8] = ["vl", "it", "hf", "ud", "oss", "exp", "dpo", "sft"];

    pub(super) fn of<'name>(said: impl Iterator<Item = &'name str>) -> Option<Self> {
        let figure = Self::pattern(&format!("^(?:{})", Self::FIGURE))?;
        let mut names = Self { anywhere: BTreeSet::new(), of_itself: BTreeSet::new(), after: BTreeSet::new(), figure };
        for name in said {
            names.add(name);
        }
        Some(names)
    }

    pub(super) fn pattern(text: &str) -> Option<Regex> {
        RegexBuilder::new(text).case_insensitive(true).build().ok()
    }

    /// Any of `patterns`, the longest first: a pattern takes the first that fits, and a part of a name left behind is a name still.
    fn any<'list>(patterns: impl Iterator<Item = &'list str>) -> String {
        let mut list: Vec<&str> = patterns.collect();
        list.sort_by_key(|pattern| std::cmp::Reverse(pattern.chars().count()));
        list.join("|")
    }

    /// Names that are cut wherever they stand.
    pub(super) fn anywhere(&self) -> String {
        Self::any(Self::FAMILIES.into_iter().chain(self.anywhere.iter().map(String::as_str)))
    }

    /// Names that are cut where a version follows.
    pub(super) fn versioned() -> String {
        Self::any(Self::WORDS.into_iter())
    }

    /// Names that are cut where an answer tells what it is made of and by whom.
    pub(super) fn made() -> String {
        Self::any(Self::WORDS.into_iter().chain(Self::MAKERS))
    }

    /// Names that are cut where an answer says that it is one.
    pub(super) fn of_itself(&self) -> String {
        Self::any(Self::SPOKEN.into_iter().chain(self.of_itself.iter().map(String::as_str)))
    }

    /// One piece of what may follow a name and is of it: a figure, a common word, or a word that follows one in the name of a participant. Left there,
    /// "3.8-27B" names the model as well as its name does. After a dash with a gap on each side it is one only where it can be nothing but a version or a size:
    /// "– 3 reasons" is none.
    pub(super) fn piece(&self) -> String {
        let (dashes, signs, figure) = (Self::DASHES, Self::SIGNS, Self::FIGURE);
        let words = Self::any(Self::COMMON.into_iter().chain(Self::ENDINGS).chain(self.after.iter().map(String::as_str)));
        format!(r"^(?:[{dashes}{signs}]?(?:{figure}|[x×]\s?\d+|{words})| [{dashes}] (?:v?\d+[.,]\d+|\d+b))")
    }

    /// Whether two letters stand in one word: both of one alphabet. A name in Latin letters with a Russian ending is a name, and Chinese has no gaps.
    pub(super) fn joined(left: Option<char>, right: Option<char>) -> bool {
        let alphabet = |letter: char| match letter {
            '0'..='9' | 'a'..='z' | 'A'..='Z' | '\u{c0}'..='\u{24f}' => Some(0),
            '\u{400}'..='\u{52f}' => Some(1),
            _ => None,
        };
        matches!((left.and_then(alphabet), right.and_then(alphabet)), (Some(left), Some(right)) if left == right)
    }

    /// The parts of `name`. A figure right after three letters is one of its own ("Velmora3.8"), and after fewer it is of the word ("Hy3").
    fn parts<'name>(&self, name: &'name str) -> Vec<Part<'name>> {
        let mut parts = Vec::new();
        let mut rest = name;
        while let Some(at) = rest.find(char::is_alphanumeric) {
            rest = rest.get(at..).unwrap_or("");
            let run = |kept: fn(char) -> bool| rest.find(|letter: char| !kept(letter)).unwrap_or(rest.len());
            let apart = |end: &usize| {
                let (before, after) = (rest.get(..*end).unwrap_or(""), rest.get(*end..).unwrap_or(""));
                !Self::joined(before.chars().next_back(), after.chars().next())
            };
            let figure = self.figure.find(rest).map(|found| found.end()).filter(apart);
            let end = figure.unwrap_or_else(|| {
                let letters = run(char::is_alphabetic);
                let short = rest.get(..letters).is_none_or(|word| word.chars().count() < 3);
                if short { run(char::is_alphanumeric) } else { letters }
            });
            let (text, after) = rest.split_at(end);
            parts.push(match figure {
                Some(_) => Part::Figure(text),
                None if Self::listed(text, &[&Self::COMMON, &Self::ENDINGS]) => Part::Common(text),
                None => Part::Word(text),
            });
            rest = after;
        }
        parts
    }

    fn listed(word: &str, lists: &[&[&str]]) -> bool {
        lists.iter().any(|list| list.iter().any(|one| word.eq_ignore_ascii_case(one)))
    }

    /// Takes in every way `name`, a participant's or of its file, is said in a text.
    fn add(&mut self, name: &str) {
        let parts = self.parts(name);
        let joint = format!(r"[{}{}\x{{ad}}\x{{200b}}*`]{{0,3}}", Self::DASHES, Self::SIGNS);
        let together = |parts: &[Part<'_>]| parts.iter().map(|part| part.pattern()).collect::<Vec<_>>().join(&joint);
        // The words before the first figure are one name, whatever it begins with. A common word at its end is one of the pieces that may follow, and a text
        // may leave it out.
        let figure = parts.iter().skip(1).position(|part| matches!(part, Part::Figure(_))).map_or(parts.len(), |at| at + 1);
        let family = parts.get(..figure).unwrap_or_default();
        let last = family.iter().rposition(|part| matches!(part, Part::Word(_)));
        if let Some(whole) = last.filter(|last| *last > 0).and_then(|last| family.get(..=last)) {
            self.anywhere.insert(together(whole));
        }
        for (at, part) in parts.iter().enumerate() {
            let (text, letters, late) = (part.text(), part.text().chars().count(), at > figure);
            let word = matches!(part, Part::Word(_));
            let plain = word
                && (Self::listed(text, &[&Self::PLAIN, &Self::SPOKEN, &Self::MAKERS])
                    || (late && Self::listed(text, &[&Self::WORDS])));
            // "Hy3" is short and no word of any language; of three letters without a figure only the capitals tell.
            let numbered = letters == 3 && text.chars().any(|letter| letter.is_ascii_digit());
            let capitals = at == 0 && letters == 3 && text.chars().all(char::is_uppercase);
            if word && !plain && (letters > 3 || numbered || capitals) {
                self.anywhere.insert(if late || capitals { part.exact() } else { part.pattern() });
            } else if at == 0 || plain {
                let pair = parts.get(at..at + 2).filter(|pair| pair.iter().any(|part| !matches!(part, Part::Common(_))));
                self.anywhere.extend(pair.map(together));
                if letters > 1 && !matches!(part, Part::Common(_)) && text.starts_with(char::is_alphabetic) {
                    self.of_itself.insert(if word && !plain { part.exact() } else { part.pattern() });
                }
            }
            // "I gave Zorblax a lamp": the letters that are words by themselves are no part of a name before them.
            if late && word && !matches!(text, "A" | "I" | "a" | "i") {
                self.after.insert(if letters < 4 { part.exact() } else { part.pattern() });
            }
        }
    }
}
