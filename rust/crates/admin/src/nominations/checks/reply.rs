//! What a model answered, held to the right answer (#778, #793). It is asked for one last line, `ANSWER: <value>`, and writes that line its own way: in bold type, with a unit after
//! the number, with a few words under it. What goes for the same answer and what does not is the table of `checks_read_the_answer_line_like_the_original_checks`.
use crate::nominations::judging::Unnamed;
use regex::{Captures, Regex};

pub(in crate::nominations) struct Reply {
    pub mark: &'static str,
    pub seconds: f64,
    pub text: Option<String>,
}

impl Reply {
    /// The words that a model writes before that one: `Final answer`, `So, my ANSWER`, `FINAL_ANSWER`.
    const BEFORE: &'static str = "(?i:(?:(?:so|thus|hence|therefore|the|my|final)(?:,? |_))*)";

    /// The words that make another number of the one before them: `5 million` is not 5. Any other word there is a unit, and changes nothing. One letter is `with_a_unit`'s to judge.
    const TIMES: &'static str = "kk mln bn hundred hundreds thousand thousands million millions billion billions trillion trillions dozen dozens \
        сотня сотни сотен тыс тысяча тысячи тысяч млн миллион миллиона миллионов млрд миллиард миллиарда миллиардов трлн триллион триллиона триллионов \
        десяток десятка десятков дюжина дюжины дюжин hundert tausend mio millionen mrd milliarde milliarden billionen dutzend \
        cientos mil millón millones billón billones docena docenas 十 百 千 万 萬 亿 億 百万 千万 مئة مائة ألف آلاف مليون ملايين مليار مليارات";

    /// The mark of the reply `text` to a task whose right answer is `expected`. Without one the judges say.
    pub fn mark(text: &str, expected: Option<&str>) -> Result<&'static str, regex::Error> {
        let Some(expected) = expected else { return Ok("pending") };
        let Some(value) = Self::line(text)? else { return Ok("format") };
        // A sign may be the whole answer, and without the markup nothing is left of `$` or of a quotation mark.
        let bare = value.trim_matches('`');
        let (given, key) = (Self::plain(value)?, Self::plain(expected)?);
        if !bare.is_empty() && bare == expected.trim().trim_matches('`') || !given.is_empty() && Self::same(&given, &key)? {
            return Ok("yes");
        }
        // Bold type that began before the word, or that nobody closed, leaves its signs at an edge of the value, and a formula stands in brackets of its own: `\(7\)`. An answer
        // that has them itself was met above, or is met with the end alone taken off: `**Result: ANSWER: **kwargs**`.
        let end = r"(?:[*_\s]|\\[)\]])+$";
        let begun = Regex::new(end)?.replace(value, "");
        let loose = Regex::new(&format!(r"^(?:[*\s]|_+\s|\\[(\[])+|{end}"))?.replace_all(&given, "");
        for one in [&begun, &loose] {
            let one = Self::plain(one)?;
            if !one.is_empty() && Self::same(&one, &key)? {
                return Ok("yes");
            }
        }
        // Nothing, bold type with nothing in it, and the request said again are no answer.
        Ok(if matches!(given.as_str(), "" | "**") || loose.eq_ignore_ascii_case("<value>") { "format" } else { "no" })
    }

    /// The value in the line of the answer. As it was asked for, in capitals at the beginning of its line, the line counts the last time it is written: some models add a few words
    /// under it. Written otherwise it counts as the last line of the reply only: `answer: 7` above that is a thought, and a reply that was cut off in its thoughts has no answer.
    fn line(text: &str) -> Result<Option<&str>, regex::Error> {
        let before = Self::BEFORE;
        let line = r"[[\W_]&&[^\n]]*?(?P<open>[*_]*)";
        let value = r"\s*(?P<shut>[*_]*)\s*[:：]\s*(?P<value>.+)$";
        let last = Regex::new(&format!(r"(?:(?P<bold>[*_]*)\bANSWER|(?:^|\n){line}{before}(?i:answer)){value}"))?;
        let asked = Regex::new(&format!("(?m)^{line}{before}ANSWER{value}"))?;
        // Some engines leave the reasoning in the reply, and some models never close it: the line that was asked for counts at the very end of theirs too.
        let (after, said) = (Unnamed::after(text), Unnamed::aloud(text));
        let end = after.trim_end().rsplit('\n').next().and_then(|end| asked.captures(end));
        let Some(found) = end.or_else(|| last.captures(said)).or_else(|| asked.captures_iter(said).last()) else {
            return Ok(None);
        };
        let named = |name: &str| found.name(name).map(|part| part.as_str().trim());
        let Some(value) = named("value") else { return Ok(None) };
        // Bold type that began right before the word is of the word alone, and ends by the colon, or of the whole line. A value may begin with signs of its own: `**kwargs`.
        let typed = named("open").or_else(|| named("bold")).filter(|open| !open.is_empty() && named("shut") == Some(""));
        let bare = typed.and_then(|open| {
            let (word, whole) = (value.strip_prefix(open), value.trim_end_matches('.').strip_suffix(open));
            word.filter(|rest| whole.is_none() || rest.starts_with(char::is_whitespace)).or(whole)
        });
        Ok(Some(bare.map_or(value, str::trim)))
    }

    /// `value` without its markup: quotation marks, `\boxed{…}`, and the stars around it or around a word of it. A sign inside it is no markup: `x>5` is not `x<5`. The minus of a
    /// printer is the one of a keyboard, and `50 %` is `50%`.
    fn plain(value: &str) -> Result<String, regex::Error> {
        let quotes = ['`', '$', '"', '\'', '«', '»', '“', '”', '„', '‘', '’'];
        let mut value =
            Regex::new(r"\\(?:boxed|text)\{([^}]*)\}")?.replace_all(value, "$1").replace(quotes, "").replace('−', "-");
        for stars in [3, 2, 1] {
            let typed = Regex::new(&format!(r"(^|[^\w*])\*{{{stars}}}([^\s*](?:[^*]*[^\s*])?)\*{{{stars}}}($|[^\w*])"))?;
            // Two words next to each other share the space between them, and the second is met the second time.
            for _ in 0..2 {
                value = typed.replace_all(&value, "$1$2$3").into_owned();
            }
        }
        // Match the whole group so 1,234,567 loses both separators without lookaround.
        let groups = Regex::new(r"\d(?:,\d{3}\b)+")?;
        let value = groups.replace_all(&value, |m: &Captures<'_>| m[0].replace(',', ""));
        let value = Regex::new(r"\s*([<>=≤≥%])\s*")?.replace_all(&value, "$1");
        Ok(value.trim().trim_end_matches('.').split_whitespace().collect::<Vec<_>>().join(" "))
    }

    fn same(given: &str, key: &str) -> Result<bool, regex::Error> {
        let (given, key) = (Self::inside(given), Self::inside(key));
        let (low, key) = (given.to_lowercase(), key.to_lowercase());
        Ok(low == key || Self::same_values(&low, &key) || Self::same_truths(&low, &key) || Self::with_a_unit(given, &key)?)
    }

    /// `value` out of the one pair of angle brackets the request shows it in.
    fn inside(value: &str) -> &str {
        let inner = value.strip_prefix('<').and_then(|value| value.strip_suffix('>'));
        inner.filter(|inner| !inner.is_empty() && !inner.contains(['<', '>'])).unwrap_or(value)
    }

    /// The same values in the same order, whether or not brackets and commas stand between them. Brackets on both sides have to be the same ones: `[1, 2]` has its ends, `(1, 2)` has not.
    fn same_values(given: &str, key: &str) -> bool {
        let brackets = |value: &str| value.chars().filter(|sign| "()[]".contains(*sign)).collect::<String>();
        let values = |value: &str| value.replace(['(', ')', '[', ']', ','], " ");
        let (own, right) = (brackets(given), brackets(key));
        let (given, key) = (values(given), values(key));
        // A bracket or a comma by itself is an answer of its own.
        !key.trim().is_empty()
            && (own.is_empty() || right.is_empty() || own == right)
            && given.split_whitespace().eq(key.split_whitespace())
    }

    /// A row of true and false: a lie is `l` in some tasks and `f` in the models' answers. One letter by itself is the letter of a choice.
    fn same_truths(given: &str, key: &str) -> bool {
        key.len() > 1
            && key.chars().all(|c| matches!(c, 't' | 'l'))
            && given.chars().all(|c| matches!(c, 't' | 'f'))
            && given.replace('f', "l") == key
    }

    /// The number `key` with a unit after it. A capital letter is one: `300K` are kelvins and `64B` are bytes, while `5k` are thousands.
    fn with_a_unit(given: &str, key: &str) -> Result<bool, regex::Error> {
        let unit = Regex::new(r"^(-?\d+)\s*([^\W\d_]+)$")?;
        let Some((_, [number, word])) = unit.captures(given).map(|found| found.extract()) else { return Ok(false) };
        let times = matches!(word, "k" | "к") || Self::TIMES.split_whitespace().any(|times| times == word.to_lowercase());
        Ok(number == key && !times)
    }
}
