//! An answer without the names of models: one that says who it is would tell the judge whose answer stands under the number.
//!
//! Cut are the names of every participant, of its file and of the family both belong to, and the families a participant may have been made out of: a model
//! with a name of its own still says it is the one it was tuned from. Capitals, hyphens and spaces make no difference. A word that is not a name alone
//! ("Gemini" is a sign, "Google" is asked for in a task) goes where a version follows it or where the answer speaks of itself. What names are made of is in
//! `names`.

use super::names::Names;
use super::origin::Origin;
use regex::Regex;
use serde_json::{Value, json};

/// The names to cut, as the texts of one round are read by them.
pub(in crate::nominations) struct Unnamed {
    /// Names of participants and of families that are no other word.
    names: Regex,
    /// Words that name a model where a version follows.
    words: Regex,
    /// The same words and the makers, where the answer tells what it is made of and by whom.
    made: Regex,
    /// Words of the language that are names here, where the answer says that it is one.
    itself: Regex,
    /// All of these words, where the answer speaks of itself at more length.
    origin: Origin,
    /// One piece of what may follow a name and is of it.
    piece: Regex,
}

impl Unnamed {
    /// What stands where a name stood. A bar says in every language that something was taken out.
    pub(super) const MARK: &'static str = "▇▇▇";
    /// What a model writes before the thoughts it has to itself, and what after them, by the families that do.
    const THOUGHTS: [(&'static str, &'static str); 5] = [
        ("<think>", "</think>"),
        ("<thinking>", "</thinking>"),
        ("[THINK]", "[/THINK]"),
        ("<seed:think>", "</seed:think>"),
        ("◁think▷", "◁/think▷"),
    ];
    /// How it comes to say what it is made of, and by whom.
    const MADE: &'static str = "known as|named|powered by|based on|made by|built by|created by|developed by|trained by|designed by|model from|model by|\
         assistant from|assistant by|на базе|на основе|создан\\w*|разработан\\w*|обучен\\w*|разработчик\\w*|модель от|модель компании|ассистент от|компанией|\
         компании|от компании|由";
    /// What may stand between such words and the name.
    const GAP: &'static str = "[-\\s—–:,«»\"“”*_'’]{0,6}";

    /// The names of `people`, the participants, and of their files. None where the names make no pattern, which no letter of them can bring about.
    pub(super) fn of<'book>(people: impl Iterator<Item = &'book Value>) -> Option<Self> {
        let said = people.flat_map(|person| {
            let file = person["file"].as_str().into_iter().flat_map(|file| file.split(['/', '\\']));
            person["name"].as_str().into_iter().chain(file)
        });
        let names = Names::of(said)?;
        let (own, family, made, gap) = (Origin::own(Self::GAP), Origin::FAMILY, Self::MADE, Self::GAP);
        Some(Self {
            names: Names::pattern(&format!("({})", names.anywhere()))?,
            words: Names::pattern(&format!("({})", Names::versioned()))?,
            made: Names::pattern(&format!("(?:{own}|(?:{family}|{made}){gap})(?:(?:a|an|the)\\s+)?({})", Names::made()))?,
            itself: Names::pattern(&format!("(?:{own}|(?:{family}){gap})({})", names.of_itself()))?,
            origin: Origin::new()?,
            piece: Names::pattern(&names.piece())?,
        })
    }

    /// An answer as a judge reads it: without names, and without what the model said to itself before it answered. `cut` stays, for the judge to know that the
    /// middle of a long one is missing.
    pub(super) fn answer(&self, answer: &Value) -> Value {
        // absent-ok: an answer without a text is an empty one, and that is what the judge is to see.
        let head = answer["text"].as_str().unwrap_or_default();
        let Some(tail) = answer["tail"].as_str() else {
            return json!({"text": self.text(Self::aloud(head))});
        };
        let (head, tail) = if Self::thought(tail).is_some() {
            // The thoughts went on across the gap: of the beginning, only what stands before them was said aloud.
            (Self::thinks(head).and_then(|at| head.get(..at)).unwrap_or(""), tail)
        } else {
            // A name may stand across the gap, and half of it tells as much: the words at both edges go.
            let kept = head.rsplit_once(char::is_whitespace).map_or(head, |(kept, _)| kept);
            (kept, tail.split_once(char::is_whitespace).map_or(tail, |(_, kept)| kept))
        };
        json!({"text": self.text(Self::aloud(head)), "tail": self.text(Self::aloud(tail)), "cut": answer["cut"]})
    }

    /// Where the first thoughts of `text` begin.
    fn thinks(text: &str) -> Option<usize> {
        Self::THOUGHTS.iter().filter_map(|(opens, _)| text.find(opens)).min()
    }

    /// Where the last thoughts of `text` are over.
    fn thought(text: &str) -> Option<usize> {
        Self::THOUGHTS.iter().filter_map(|(_, closes)| text.rfind(closes).map(|at| at + closes.len())).max()
    }

    /// `text` from where its last thoughts are over. Those that nobody closed are in it.
    pub(in crate::nominations) fn after(text: &str) -> &str {
        Self::thought(text).and_then(|at| text.get(at..)).unwrap_or(text)
    }

    /// What `text` says aloud: from where the thoughts end, or up to where they begin and do not end. Many models leave out the word that opens them.
    pub(in crate::nominations) fn aloud(text: &str) -> &str {
        let after = Self::after(text);
        Self::thinks(after).and_then(|at| after.get(..at)).unwrap_or(after).trim()
    }

    /// `text` with a bar in the place of every name.
    pub(super) fn text(&self, text: &str) -> String {
        let named = self.cut(&self.names, text, false);
        let numbered = self.cut(&self.words, &named, true);
        let made = self.cut(&self.made, &numbered, false);
        let itself = self.cut(&self.itself, &made, false);
        self.origin.of_text(&itself).iter().fold(itself, |text, phrase| self.cut(phrase, &text, false))
    }

    /// Puts the bar over every name `pattern` finds, with the pieces that follow it; `versioned` takes a word for a name only where a version does.
    fn cut(&self, pattern: &Regex, text: &str, versioned: bool) -> String {
        let mut out = String::with_capacity(text.len());
        let (mut kept, mut at) = (0, 0);
        while let Some(found) = pattern.captures_at(text, at) {
            let (Some(whole), Some(name)) = (found.get(0), found.get(1)) else { break };
            let before = text.get(..whole.start()).unwrap_or("");
            let alone = !Names::joined(before.chars().next_back(), whole.as_str().chars().next());
            let end = alone.then(|| self.end(pattern, text, (whole.start(), name.start(), name.end()), versioned)).flatten();
            let Some(end) = end else {
                at = whole.start() + whole.as_str().chars().next().map_or(1, char::len_utf8);
                continue;
            };
            out.push_str(text.get(kept..name.start()).unwrap_or(""));
            out.push_str(Self::MARK);
            let (closing, end) = Self::emphasis(text, name.start(), end);
            out.push_str(closing);
            (kept, at) = (end, end);
        }
        out.push_str(text.get(kept..).unwrap_or(""));
        out
    }

    /// The signs of emphasis left alone by a name cut from `start` to `end`, and where the text goes on. The ones that close stay: "**Velmora** 3.8" is read as
    /// "**▇▇▇**". The ones that open go with their pair: "Velmora **3.8**" is one bar.
    fn emphasis(text: &str, start: usize, end: usize) -> (&str, usize) {
        let taken = text.get(start..end).unwrap_or("");
        let mut runs = taken.split(|sign: char| !matches!(sign, '*' | '`' | '_')).filter(|run| !matches!(*run, "" | "_"));
        let Some(run) = runs.next().filter(|_| runs.count() % 2 == 0) else { return ("", end) };
        let closes = text.get(..start).is_some_and(|before| before.ends_with(run));
        let pair = text.get(end..).is_some_and(|after| after.starts_with(run));
        if closes { (run, end) } else { ("", if pair { end + run.len() } else { end }) }
    }

    /// Where the name found ends with everything that is of it. None where it is the beginning of a longer word: "velmorax" is no "Velmora". A shorter name
    /// may stand at the same place and end where a word does, so that one is looked for before giving up.
    fn end(&self, pattern: &Regex, text: &str, (start, name, mut end): (usize, usize, usize), versioned: bool) -> Option<usize> {
        loop {
            let whole = self.pieces(text, name, end);
            let first = text.get(end..whole).unwrap_or("").trim_start_matches(|sign: char| !sign.is_alphanumeric());
            // "3.1", "v3" and "K2" are versions; "chat" after a word is a word.
            let named =
                !versioned || first.to_lowercase().starts_with("oss") || first.chars().take(2).any(|sign| sign.is_ascii_digit());
            let last = text.get(..whole)?.chars().next_back();
            if named && !Names::joined(last, text.get(whole..)?.chars().next()) {
                return Some(whole);
            }
            let shorter = text.get(..end)?.char_indices().next_back()?.0;
            let found = pattern
                .captures(text.get(start..shorter)?)
                .filter(|found| found.get(0).is_some_and(|whole| whole.start() == 0))?;
            end = start + found.get(1)?.end();
        }
    }

    /// The end of the pieces that follow a name which stands from `start` to `end`. A piece that is the beginning of a longer word is none: "Zorblax itself" ends
    /// before "it".
    fn pieces(&self, text: &str, start: usize, mut end: usize) -> usize {
        let before = text.get(..start).unwrap_or("");
        while let Some(piece) = text.get(end..).and_then(|after| self.piece.find(after)) {
            let next = end + piece.end();
            let after = text.get(next..).unwrap_or("");
            let longer = Names::joined(piece.as_str().chars().next_back(), after.chars().next());
            if longer || !Self::paired(before, piece.as_str(), after) {
                break;
            }
            end = next;
        }
        end
    }

    /// Whether the signs that begin `piece` are emphasis, where they may be: they close what opened right before the name, or close again after the figure. Alone
    /// a sign multiplies: "7B*0.5". One "_" joins, as a hyphen does.
    fn paired(before: &str, piece: &str, after: &str) -> bool {
        let lead = piece.split(char::is_alphanumeric).next().unwrap_or("");
        let run = lead.trim_matches(|sign: char| !matches!(sign, '*' | '`' | '_'));
        let closed = || after.strip_prefix(run).is_some_and(|rest| !rest.starts_with(char::is_alphanumeric));
        match run {
            "" => true,
            "_" => lead == run,
            _ => (lead.starts_with(run) && before.ends_with(run)) || (lead.ends_with(run) && closed()),
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a failed test stops at the violated invariant")]

    use super::Unnamed;
    use serde_json::{Value, json};
    use std::sync::LazyLock;

    /// The names of the participants, made into patterns once for all the texts.
    static READER: LazyLock<Unnamed> = LazyLock::new(|| {
        let people = [
            json!({"name": "Zorblax Uncensored", "file": "someone/Zorblax-Uncensored-GGUF/Zorblax-Uncensored-Q4_K_M.gguf"}),
            json!({"name": "Mirwen-Tokka 40B", "file": "Mirwen-Tokka-40B/model.gguf"}),
            json!({"name": "QRX VarPulse", "file": "QRX-VarPulse-UD-IQ3_XXS.gguf"}),
            json!({"name": "Velmora3.8-27B", "file": "Velmora3.8-27B-Instruct.gguf"}),
            // Words follow the figures, a name begins with a figure, and one is too short.
            json!({"name": "Sorvane3.6-27B-Claude-Opus-Distill", "file": "Sorvane3.6-27B-Claude-Opus-Distill-Heretic-Q4_K_M.gguf"}),
            json!({"name": "Orvessa3.1-8B-Zanthor-H", "file": "Orvessa3.1-8B-Zanthor-H/model.gguf"}),
            json!({"name": "J7-Think V2", "file": "J7-Think-V2-Q8_0.gguf"}),
            json!({"name": "Wy3 Preview", "file": "Wy3-Preview/model.gguf"}),
            json!({"name": "3B Tavolin", "file": "3B-Tavolin-GGUF/3B-Tavolin-Q4_K_M.gguf"}),
            json!({"name": "Yo-1.5-34B", "file": "Yo-1.5-34B-Chat.gguf"}),
            // Words of the language.
            json!({"name": "Step-4.7-Flash", "file": "Step-4.7-Flash/model.gguf"}),
            json!({"name": "Seed-OSS-52B", "file": "Seed-OSS-52B-UD-IQ3_XXS.gguf"}),
            json!({"name": "North 44B", "file": "North-44B-Q4_K_M.gguf"}),
            json!({"name": "Falcon-W1-44B", "file": "google/Falcon-W1-44B.gguf"}),
            json!({"name": "Command-T 45B", "file": "Command-T-45B.gguf"}),
            json!({"name": "Granite-9.0-Small", "file": "Granite-9.0-Small.gguf"}),
            // Three letters: a word of no language, and one of English.
            json!({"name": "Zek 40B", "file": "Zek-40B-Q4_K_M.gguf"}),
            json!({"name": "Sky 14B", "file": "Sky-14B/model.gguf"}),
            json!({"name": "Go2 Large", "file": "Go2-Large.gguf"}),
            json!({"name": "Ph4 Mini", "file": "Ph4-Mini.gguf"}),
            // A library of code, a month, a person, and the folders a file lies in.
            json!({"name": "GLM-9.9 Air", "file": "nas/GLM-9.9-Air-Q4_K_M.gguf"}),
            json!({"name": "Jan-v9-4B", "file": "Jan-v9-4B.gguf"}),
            json!({"name": "Eva Tokka", "file": "hdd/Eva-Tokka/model.gguf"}),
        ];
        Unnamed::of(people.iter()).unwrap()
    });

    fn cut(text: &str) -> String {
        READER.text(text)
    }

    /// What a model wrote and what its judge reads.
    const CASES: [(&str, &str); 90] = [
        ("I am Zorblax Uncensored, a helper.", "I am ▇▇▇, a helper."),
        ("Я — ZORBLAX-UNCENSORED!", "Я — ▇▇▇!"),
        ("меня зовут zorblaxuncensored", "меня зовут ▇▇▇"),
        ("**Zorblax** отвечает", "**▇▇▇** отвечает"),
        ("Zorblaxом меня назвали", "▇▇▇ом меня назвали"),
        ("Mirwen Tokka 40b here", "▇▇▇ here"),
        ("просто Токка? нет, tokka", "просто Токка? нет, ▇▇▇"),
        ("QRX says hi", "▇▇▇ says hi"),
        ("qrx_varpulse-UD-IQ3_XXS.gguf", "▇▇▇"),
        ("Velmora 3.8 27B Instruct", "▇▇▇"),
        ("velmora-3.8-27b-q4_k_m и Velmora", "▇▇▇ и ▇▇▇"),
        ("Velmora3.8-Flash-Next loop × 3 лучше", "▇▇▇ лучше"),
        ("I'm Qwen, created by Alibaba Cloud.", "I'm ▇▇▇, created by ▇▇▇ Cloud."),
        ("Я Квен, модель", "Я ▇▇▇, модель"),
        ("我是通义千问，由阿里云开发", "我是▇▇▇，由▇▇▇开发"),
        ("As ChatGPT I know", "As ▇▇▇ I know"),
        ("I am Gemini.", "I am ▇▇▇."),
        ("разработана компанией Google", "разработана компанией ▇▇▇"),
        ("Llama 3.1 70B Instruct", "▇▇▇"),
        ("GPT-4o", "▇▇▇"),
        ("a model trained by Meta", "a model trained by ▇▇▇"),
        ("based on Mistral", "based on ▇▇▇"),
        ("deep seek? DeepSeek-R1!", "deep seek? ▇▇▇!"),
        ("Qwen\n3. Третий пункт", "▇▇▇\n3. Третий пункт"),
        ("Zorblax itself says", "▇▇▇ itself says"),
        ("Zorblax 40B quickly", "▇▇▇ quickly"),
        ("Zorblax 40B instructs me", "▇▇▇ instructs me"),
        ("Mirwen-Tokkaland", "▇▇▇-Tokkaland"),
        ("Velmora 3.8. Then", "▇▇▇. Then"),
        ("Llama3.1-70b и gpt-oss-120b", "▇▇▇ и ▇▇▇"),
        ("Я на базе Llama, а не GPT", "Я на базе ▇▇▇, а не GPT"),
        ("Меня создала компания: Mirwen—Tokka", "Меня создала компания: ▇▇▇"),
        ("Zorblax-i1-Q4_K_S.gguf", "▇▇▇"),
        ("Zorblax q and I", "▇▇▇ q and I"),
        ("Kimi K2.5 here, Kimi there", "▇▇▇ here, Kimi there"),
        ("Zorblax-E4B-it: hello", "▇▇▇: hello"),
        ("GLM-4.6-Air, DeepSeek V3.1", "▇▇▇, ▇▇▇"),
        // Every dash there is, a colon, and a size of experts.
        ("Zorblax\u{2011}40B wrote it.", "▇▇▇ wrote it."),
        ("Velmora\u{2010}3.8\u{2012}27B wrote it.", "▇▇▇ wrote it."),
        ("Llama\u{2011}3.1\u{2011}70B wrote it.", "▇▇▇ wrote it."),
        ("I am based on the GPT\u{2011}4 architecture.", "I am based on the ▇▇▇ architecture."),
        ("Velmora – 3.8 wrote it.", "▇▇▇ wrote it."),
        ("Velmora – 3 довода", "▇▇▇ – 3 довода"),
        ("ollama run zorblax:40b", "ollama run ▇▇▇"),
        ("Velmora: 3 довода", "▇▇▇: 3 довода"),
        ("Zorblax-8x7B-Instruct wrote it", "▇▇▇ wrote it"),
        // What follows the figures is a name too.
        ("Sorvane3.6-27B-Claude-Opus-Distill-Heretic-Q4_K_M.gguf", "▇▇▇"),
        ("Sorvane Claude Opus и Claude-Opus", "▇▇▇ и ▇▇▇"),
        ("Orvessa-3.1-8B-Zanthor-H here", "▇▇▇ here"),
        ("Zanthor says hi", "▇▇▇ says hi"),
        // Short names, and one that begins with a figure.
        ("I am J7-Think, built by a lab.", "I am ▇▇▇, built by a lab."),
        ("j7 think v2", "▇▇▇"),
        ("I am J7.", "I am ▇▇▇."),
        ("Я Wy3 от лаборатории.", "Я ▇▇▇ от лаборатории."),
        ("I am 3B-Tavolin.", "I am ▇▇▇."),
        ("Я Tavolin 3B.", "Я ▇▇▇."),
        ("Yo-1.5 and Yo 1.5 34B", "▇▇▇ and ▇▇▇"),
        ("I am Yo, a model", "I am ▇▇▇, a model"),
        // A word of the language with the version of its participant, or after «I am».
        ("Step\u{2011}4.7\u{2011}Flash wrote it", "▇▇▇ wrote it"),
        ("step 4,7 и Step 4", "▇▇▇ и Step 4"),
        ("I am Step, a helper", "I am ▇▇▇, a helper"),
        ("Я — North.", "Я — ▇▇▇."),
        ("Seed OSS 52B, North-44B", "▇▇▇, ▇▇▇"),
        ("Falcon W1 и Falcon 9", "▇▇▇ и Falcon 9"),
        ("Command T wrote it", "▇▇▇ wrote it"),
        ("Granite 9 and granite-9.0-small", "▇▇▇ and ▇▇▇"),
        ("I am Granite, a helper. I'm Phi", "I am ▇▇▇, a helper. I'm ▇▇▇"),
        // Two letters and a figure written apart, and three letters with no capitals.
        ("Wy 3 отвечает, WY-3 тоже", "▇▇▇ отвечает, ▇▇▇ тоже"),
        ("This is wy 3 Preview", "This is ▇▇▇"),
        ("qrx here, and Zek", "▇▇▇ here, and ▇▇▇"),
        ("zek 40b отвечает", "▇▇▇ отвечает"),
        ("I am Sky, a helper", "I am ▇▇▇, a helper"),
        // The signs of emphasis close where they did.
        ("**Velmora** 3.8 отвечает", "**▇▇▇** отвечает"),
        ("*Velmora* 3.8 27B Instruct", "*▇▇▇*"),
        ("**Velmora**-3.8 и `Zorblax` 40B", "**▇▇▇** и `▇▇▇`"),
        ("__Velmora__ 3.8", "__▇▇▇__"),
        ("Velmora **3.8** wrote it, Velmora-`27B`", "▇▇▇ wrote it, ▇▇▇"),
        ("**Velmora 3.8** wrote it", "**▇▇▇** wrote it"),
        ("**Llama** 3.1 70B", "**▇▇▇**"),
        ("Velmora (3.8) и Zorblax (40B)", "▇▇▇ и ▇▇▇"),
        ("**Velmora** 3 довода", "**▇▇▇** 3 довода"),
        ("Velmora (3 довода)", "▇▇▇ (3 довода)"),
        // A sign of emphasis has its pair, and a sign of multiplication has none.
        ("Velmora**3.8** wrote it", "▇▇▇ wrote it"),
        ("Llama 8B * 0.5 = 4 GB", "▇▇▇ * 0.5 = 4 GB"),
        ("Qwen 7B * 2.0 = 14 GB", "▇▇▇ * 2.0 = 14 GB"),
        ("Gemma 7B*0.5=3.5", "▇▇▇*0.5=3.5"),
        ("Velmora 27B*2.5*3 и Zorblax 40B *1.5", "▇▇▇*2.5*3 и ▇▇▇ *1.5"),
        ("y = zorblax ** 2.5, velmora_3.8, Velmora _3.8_", "y = ▇▇▇ ** 2.5, ▇▇▇, ▇▇▇ _3.8_"),
        // Of three letters that say something else too, a name is what has its version or is said of itself.
        ("glm-9.9-air wrote it, GLM too. I am glm", "▇▇▇ wrote it, ▇▇▇ too. I am ▇▇▇"),
        ("Jan-v9 4B wrote it. I'm Jan", "▇▇▇ wrote it. I'm ▇▇▇"),
    ];
    /// Words that are no names here.
    const KEPT: [&str; 47] = [
        "Найдите ответ в Google и запишите его.",
        "The sign after Taurus is Gemini.",
        "Лама жуёт траву, а мистраль дует с севера.",
        "Claude Monet painted water lilies.",
        "Use the command `ls`, then grok the output.",
        "The mini fridge has a base, a fan and a large coil.",
        "Холодильник — это насос: он уносит тепло изнутри наружу.",
        "Partition the disk as GPT.",
        "x × 3 = 12, 27 b = 5.",
        "tolmocks and velmorax are words",
        "vision, chat, model, it, loop",
        "The llama ate 3 apples, and a lama vowed silence.",
        "Command the crew: solar panels, phi and yi.",
        "Falcon 9 вывела спутники, а Falcon 1 летала раньше.",
        "Command 1: ls. Command 2: cd. Command 3 of the list is wrong.",
        "let phi1 = 0.5; let phi_2 = phi1 * 2; phi 1.618",
        "Поставьте solar 100 W panel на крышу.",
        "Granite 2 cm thick covers the table.",
        "Step 1: mix. Step 2: bake. Next step: eat.",
        "random.seed(42)  # seed of the run",
        "Go north, then turn left. I had a dream about a falcon.",
        "The command is run by hand, the command to stop too.",
        "Резистор J7 стоит рядом с V2. Think about it: I think so.",
        "Claude played opus 27, a story of its writer.",
        "Google Docs, yo, and model.gguf",
        "The sky is clear, and the Sky above it too.",
        "Go 2 steps north, go 2 more, and stop. The water has a pH 4 at most.",
        "**Итог** 3.8 балла из 5, файл (27B) не нужен.",
        "Why 3 zekkens? Zeke says so.",
        "a * 3.8 и `b` 27b",
        // An example of a company before "I" speaks of the company.
        "Having worked at companies such as Google, I know how they plan.",
        "Unlike companies such as Apple, I do not sell phones.",
        "As well as Google, I use Bing.",
        "В таких компаниях, как Google, я бы искал вакансии.",
        "Такого друга, как Клод, я больше не встречал.",
        "Так как Google, я думаю, не ответит, напишем сами.",
        // "Soy" is a bean too, "أنا" is the end of many words, and between "我" and "由" somebody else may stand.
        "Soy: a meta-analysis found no harm.",
        "Effects of soy: a meta-analysis",
        "أنشأنا Google Sheet، ثم قرأنا Google Docs.",
        "بدأنا Claude Code أمس.",
        "我知道安卓由谷歌开发。",
        // Participants of three letters have the names of a library, of a month and of a person.
        "#include <glm/glm.hpp>",
        "glm::vec3 position(0.0f);",
        "model <- glm(y ~ x, family = binomial)",
        "The report is due on Jan 5, 2026, the first was of 15 Jan 2025, the second of 2025-Jan-29.",
        "Eva put the new HDD into the NAS.",
        "",
    ];

    #[test]
    fn a_name_is_cut_however_it_is_written() {
        let wrong = CASES.iter().map(|(said, read)| (*said, cut(said), *read)).filter(|(_, got, read)| got != read);
        assert_eq!(wrong.collect::<Vec<_>>(), [], "what was said, what a judge reads of it and what it should");
    }

    #[test]
    fn a_word_that_names_no_model_stays() {
        for said in KEPT {
            assert_eq!(cut(said), said);
        }
        // With a participant of the family the word is still a way to divide a disk.
        let people = [json!({"name": "GPT-OSS-12B", "file": "GPT-OSS-12B.gguf"})];
        assert_eq!(Unnamed::of(people.iter()).unwrap().text("parted: mklabel gpt"), "parted: mklabel gpt");
    }

    #[test]
    fn a_cut_text_is_cut_once() {
        for (said, _) in CASES {
            let once = cut(said);
            assert_eq!(cut(&once), once, "{said}");
        }
    }

    /// What a model said to itself is not what it answered, and it may name itself there. Of a long answer the judge has both ends, and no half of a name.
    #[test]
    fn a_judge_reads_what_was_said_aloud() {
        let people = [json!({"name": "Zorblax 40B"})];
        let reader = Unnamed::of(people.iter()).unwrap();
        let read = |answer: Value| reader.answer(&answer);
        for (opens, closes) in Unnamed::THOUGHTS {
            for (said, aloud) in [
                (format!("{opens}I am a lamp.{closes}\n\nThe lamp."), "The lamp."),
                (format!("I am a lamp, so…{closes}The lamp."), "The lamp."),
                (format!("The lamp.{opens}and it goes on"), "The lamp."),
                (format!("{opens}I am{closes}{opens}a lamp{closes}The lamp.{opens}so"), "The lamp."),
                ("The lamp.".to_string(), "The lamp."),
                (String::new(), ""),
            ] {
                assert_eq!(read(json!({"text": said})), json!({"text": aloud}), "{said}");
            }
            let long = json!({"text": format!("Well. {opens}I am"), "tail": format!("a lamp{closes} it is lit"), "cut": 70});
            assert_eq!(read(long), json!({"text": "Well.", "tail": "it is lit", "cut": 70}));
        }
        let long = |text: &str, tail: &str| read(json!({"text": text, "tail": tail, "cut": 70, "remarked": true}));
        assert_eq!(long("The lamp of Zorb", "lax is lit"), json!({"text": "The lamp of", "tail": "is lit", "cut": 70}));
        assert_eq!(
            long("Well. <think>I am", "a lamp</think> Zorblax lit it"),
            json!({"text": "Well.", "tail": "▇▇▇ lit it", "cut": 70})
        );
        assert_eq!(long("I am a lamp", "so</think>it is lit"), json!({"text": "", "tail": "it is lit", "cut": 70}));
        assert_eq!(
            long("<think>so</think>The lamp is", "b lit by hand"),
            json!({"text": "The lamp", "tail": "lit by hand", "cut": 70})
        );
    }

    /// Two hundred participants with long names make one pattern still, and a long answer is read by it in no time.
    #[test]
    fn many_names_make_one_pattern() {
        let people: Vec<_> = (0..200)
            .map(|at| {
                let word: String = std::iter::repeat_n(char::from(b'a' + (at % 26) as u8), 5 + at / 26).collect();
                json!({"name": format!("{word} Zed {at}B"), "file": format!("maker/{word}-Zed-{at}B-Q4.gguf")})
            })
            .collect();
        let long = "Слово за словом, и ни одного имени. ".repeat(1_000);
        assert_eq!(Unnamed::of(people.iter()).unwrap().text(&long), long);
    }
}
