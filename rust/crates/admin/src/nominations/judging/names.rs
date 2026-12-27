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
        if self.text().chars().count() == 1 { self.exact() } else { self.spaced().unwrap_or_else(|| regex::escape(self.text())) }
    }

    /// The pattern of a word of letters and a figure, which a text may write apart: "Hy3" is "Hy 3" and "HY-3" too. None of another word, and of one whose
    /// letters are a word of the language: "go 3 steps".
    fn spaced(self) -> Option<String> {
        let at = self.text().find(|letter: char| letter.is_ascii_digit()).filter(|at| *at > 0)?;
        let (letters, figure) = self.text().split_at_checked(at)?;
        (!Names::short(letters)).then(|| format!("{}[{} _]?{}", regex::escape(letters), Names::DASHES, regex::escape(figure)))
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
    /// More of them, for an answer that speaks of itself.
    const MORE_MAKERS: &'static str = "яндекс|deepmind|amazon|apple|huawei|samsung|xiaomi|bytedance|databricks|salesforce|stability|hugging ?face|антропик|\
         нвидиа|谷歌|微软|百度|腾讯|英伟达|字节跳动|جوجل|ميتا|مايكروسوفت";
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
    /// Words of two and three letters an answer is full of, in the languages it is written in, with the months, the words of a computer and the names of people:
    /// a participant named by one of them is cut only where a name is told by its capitals, by its version or by the answer itself.
    const SHORT: &'static str = "ad ah am an as at be by do eh ex go ha he hi if in is it la lo ma me my no of oh ok on or ox so to uh um up us we ye yo km \
         cm mm kg mg ml gb mb kb tb hz kw mv db cc oz lb ft yd mi hr ph ch pt px nr ed st nd rd th ie eg pm id ip os pc tv ui vs al da de du el en er es im \
         je le ne ob se si su te tu un wo ya zu ace act add age ago aid aim air ale all and ant any ape apt arc are arm art ash ask ate awe axe bad bag ban \
         bar bat bay bed bee beg bet bid big bin bit bow box boy bud bug bun bus but buy bye cab cam can cap car cat cop cow cry cub cue cup cut dad dam \
         day den dew did die dig dim dip dog dot dry due dug ear eat egg ego elf elm end era eve eye fan far fat fax fed fee few fig fin fir fit fix flu \
         fly foe fog for fox fun fur gap gas gay gel gem get gin god got gum gun gut guy gym had ham has hat hay hen her hey hid him hip his hit hop hot \
         how hub hue hug hut ice icy ill ink inn ion its ivy jam jar jaw jay jet job jog joy jug key kid kin kit lab lad lag lap law lay leg let lid lie \
         lip lit log lot low mad man map mat max may men met mid min mix mob mom mud mug nap net new nil nod nor not now nut oak odd off oil old one opt \
         orb ore our out owe owl own pad pan par pat paw pay pea peg pen per pet pie pig pin pit pop pot pub put rag ram ran rap rat raw ray red rib rid \
         rig rim rip rob rod rot row rub rug run sad sat saw say sea see set sew she shy sin sip sir sit six ski sky sly son sow spa spy sub sue sum sun \
         tab tag tan tap tar tax tea ten the tie tin tip toe ton too top toy try tub two use van vet via vow wag war was wax way web wet who why wig win \
         wit won wow yes yet you zen zip zoo api app aws bmp cfg cli cpu css csv dev dns env exe ftp gif git gpu gui hex htm img int ios iso jpg lan lib \
         llm mac mod mp3 mp4 npm num pdf php png pos ppm ref reg req res rgb rpm sdk seq sql src ssd ssh ssl str svg tcp tls tmp txt udp uri url usb utc \
         var vpn wan wav xml yml bak etc usr srv mnt obj doc aus bei das dem der des ein ich ist mit nur und uns vom von vor wie wir zum zur con del dos \
         eso las los mis mas muy por que qui ser sur sus una uno ver vez les est pas mes nos jan feb mar apr jun jul aug sep oct nov dec mon tue wed thu fri \
         nas hdd amd rtx gtx mlx rom ups mhz ghz fps avi mov mkv wmv rar deb apk dll sys cmd com org edu gov www ide nvm jit gcc gdb sed awk pip yum sha md5 \
         aes rsa jwt sso nat abe ada amy ana ann ava ben dan eli eva gus hal ian ida ira jed jen jim joe jon kai kay ken kim lea lee len leo lev lex liv \
         liz lou lyn mae meg mel mia ned nia nik pam rae rex ron roy sal sam seb sid tad ted tim tom val vic viv zoe";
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

    /// Names that are cut where an answer speaks of itself (`Origin`): of families and of makers, whoever takes part.
    pub(super) fn of_a_writer() -> String {
        let list = Self::WORDS.into_iter().chain(Self::MAKERS).chain(Self::MORE_MAKERS.split('|')).map(Self::bent);
        Self::any(list.collect::<Vec<_>>().iter().map(String::as_str))
    }

    /// `word` with the endings it is said with, where it is written in Russian: "Гуглом", "Ламы", "Мистралью".
    fn bent(word: &str) -> String {
        let ends = |last: char| word.strip_suffix(last);
        match (ends('а'), ends('ь')) {
            (Some(stem), _) => format!("{stem}(?:ой|а|ы|у|е)"),
            (_, Some(stem)) => format!("{stem}(?:ем|ью|ь|я|ю|е|и)"),
            _ if word.ends_with(|last: char| matches!(last, 'а'..='я') && last != 'и') => format!("{word}(?:ом|а|у|е)?"),
            _ => word.to_string(),
        }
    }

    /// Whether `word` is one of the short words of a language.
    fn short(word: &str) -> bool {
        Self::SHORT.split_ascii_whitespace().any(|short| short.eq_ignore_ascii_case(word))
    }

    /// Names that are cut where an answer says that it is one.
    pub(super) fn of_itself(&self) -> String {
        Self::any(Self::SPOKEN.into_iter().chain(self.of_itself.iter().map(String::as_str)))
    }

    /// One piece of what may follow a name and is of it: a figure, a common word, or a word that follows one in the name of a participant. Left there,
    /// "3.8-27B" names the model as well as its name does. After a dash with a gap on each side it is one only where it can be nothing but a version or a size:
    /// "– 3 reasons" is none. A sign of emphasis stands close to the name or to the figure: with a gap on each side it multiplies, "7B * 2.0".
    pub(super) fn piece(&self) -> String {
        let (dashes, signs, figure) = (Self::DASHES, Self::SIGNS, Self::FIGURE);
        let words = Self::any(Self::COMMON.into_iter().chain(Self::ENDINGS).chain(self.after.iter().map(String::as_str)));
        format!(
            r"^(?:[{dashes}{signs}]?(?:{figure}|[x×]\s?\d+|{words})|(?: [{dashes}] |[*`_]{{1,3}}[{dashes} ]|[{dashes} ]?[*`_]{{1,3}})(?:v?\d+[.,]\d+|\d+b)| ?\((?:v?\d+[.,]\d+|\d+b)\))"
        )
    }

    /// Whether two letters stand in one word: both of one alphabet. A name in Latin letters with a Russian ending is a name, and Chinese has no gaps.
    pub(super) fn joined(left: Option<char>, right: Option<char>) -> bool {
        let alphabet = |letter: char| match letter {
            '0'..='9' | 'a'..='z' | 'A'..='Z' | '\u{c0}'..='\u{24f}' => Some(0),
            '\u{400}'..='\u{52f}' => Some(1),
            // The letters and the signs over them: "I" in Arabic is also the end of "we made".
            '\u{620}'..='\u{65f}' | '\u{670}'..='\u{6d3}' => Some(2),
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
            // A family has its version and its phrases: "glm" alone is a library of code.
            let rare = at == 0 && letters == 3 && !Self::short(text) && !Self::listed(text, &[&Self::WORDS]);
            if word && !plain && (letters > 3 || numbered || capitals || rare) {
                self.anywhere.insert(if late || (capitals && !rare) { part.exact() } else { part.pattern() });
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
