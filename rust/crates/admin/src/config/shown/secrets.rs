//! What gives a secret away in the words the controller shows: the name its value stands under, and the letters a key begins with (#670, #772).
//! One vocabulary for a launch line and for the settings an account that may only read is told.

use serde_json::Value;
use std::ops::Range;

/// The signs of a secret.
pub struct SecretSigns;

impl SecretSigns {
    /// The words of a name that say a secret, each compared whole: `--auth` says one, `AUTHOR` and `MONKEY` do not.
    const WORDS: [&'static str; 14] = [
        "key",
        "keys",
        "pass",
        "pwd",
        "auth",
        "authorization",
        "cookie",
        "cookies",
        "bearer",
        "credential",
        "credentials",
        "secrets",
        "passwords",
        "jwt",
    ];
    /// Those told at the end of names written together as well: `PGPASSWORD`, `HFTOKEN`. `tokens` and `tokenizer` count words and cut them.
    const ENDS: [&'static str; 6] = ["token", "secret", "password", "passwd", "passphrase", "apikey"];
    /// An option whose letters say no words: the short `--hf-token` of `llama-server`.
    const SHORT: &'static str = "-hft";
    /// The last word of a name that says where a secret lies, not what it is: its value is a path.
    const PLACES: [&'static str; 4] = ["file", "path", "dir", "folder"];
    /// How a key begins, whatever its name: Hugging Face, OpenAI and those after it, an agent of this caravan, GitHub, GitLab.
    const BEGINS: [&'static str; 5] = ["hf_", "sk-", "lcv1_", "ghp_", "glpat-"];
    /// So many letters after such a beginning are a key: fewer are a word that begins alike.
    const LETTERS: usize = 4;

    /// The words of a name, in small letters: cut at whatever is no letter, and with `capitals` before a capital inside too (`privateKey`).
    fn words(name: &str, capitals: bool) -> Vec<String> {
        let mut words = Vec::new();
        let mut word = String::new();
        let mut small = false;
        for letter in name.chars() {
            if !letter.is_ascii_alphabetic() || (capitals && small && letter.is_ascii_uppercase()) {
                words.push(std::mem::take(&mut word));
            }
            if letter.is_ascii_alphabetic() {
                word.push(letter.to_ascii_lowercase());
            }
            small = letter.is_ascii_lowercase();
        }
        words.push(word);
        words.retain(|word| !word.is_empty());
        words
    }

    /// Whether what stands under `name` is a secret: the name of a variable, of an option, of a field or of a header. A capital may begin a word or be
    /// nobody's care (`Api_kEY`), so the name is read both ways.
    pub fn names(name: &str) -> bool {
        name == Self::SHORT || [false, true].into_iter().any(|capitals| Self::say(&Self::words(name, capitals)))
    }

    /// Whether a word anywhere in `said` names a secret.
    pub fn among(said: &Value) -> bool {
        match said {
            Value::String(word) => Self::names(word),
            Value::Array(rows) => rows.iter().any(Self::among),
            Value::Object(fields) => fields.values().any(Self::among),
            Value::Null | Value::Bool(_) | Value::Number(_) => false,
        }
    }

    fn say(words: &[String]) -> bool {
        let says = |word: &String| Self::WORDS.contains(&word.as_str()) || Self::ENDS.iter().any(|end| word.ends_with(end));
        // `PWD` alone is the folder a shell stands in.
        let folder = matches!(words, [only] if only == "pwd");
        let place = words.last().is_some_and(|last| Self::PLACES.contains(&last.as_str()));
        !folder && !place && words.iter().any(says)
    }

    /// `text` with `mask` in the place of each part that is a secret by itself: a key told by its first letters, the password of an address,
    /// the value of a name that says one. `None` where it has none.
    pub fn covered(text: &str, mask: &str) -> Option<String> {
        let values = Self::named(text).filter_map(|(name, end)| Self::value(text, name, end));
        let mut spots: Vec<Range<usize>> = Self::keys(text).chain(Self::passwords(text)).chain(values).collect();
        spots.sort_unstable_by_key(|spot| (spot.start, spot.end));
        let mut out = String::with_capacity(text.len());
        let mut told = 0;
        for spot in &spots {
            if spot.start >= told {
                out.push_str(&text[told..spot.start]);
                out.push_str(mask);
            }
            told = told.max(spot.end);
        }
        out.push_str(&text[told..]);
        (!spots.is_empty()).then_some(out)
    }

    /// Whether `word` begins as a key does.
    pub(super) fn is_key(word: &str) -> bool {
        Self::keys(word).any(|spot| spot.start == 0)
    }

    /// What may be the beginning of a password at the end of `word`: what follows the name in an address that has no `@` yet (`http://user:passw`).
    pub(super) fn begun_password(word: &str) -> Option<&str> {
        let (name, rest) = word.split_once("//")?.1.split_once(':')?;
        (!name.contains(['@', '/', '?', '#']) && !rest.contains('@')).then_some(rest)
    }

    /// Whether a name may hold `letter`.
    pub(super) fn name_letter(letter: char) -> bool {
        letter.is_ascii_alphanumeric() || matches!(letter, '_' | '-')
    }

    /// How long the run at the start of `text` is whose letters all pass.
    fn run(text: &str, passes: impl Fn(char) -> bool) -> usize {
        text.find(|letter: char| !passes(letter)).unwrap_or(text.len())
    }

    /// The keys told by how they begin.
    fn keys(text: &str) -> impl Iterator<Item = Range<usize>> {
        Self::BEGINS.into_iter().flat_map(move |begin| {
            text.match_indices(begin).filter_map(move |(at, _)| {
                let first = !text[..at].ends_with(Self::name_letter);
                let length = Self::run(&text[at..], Self::name_letter);
                (first && length >= begin.len() + Self::LETTERS).then_some(at..at + length)
            })
        })
    }

    /// The passwords of the addresses: `http://user:password@host`. An address's own part ends at its first `/`, `?` or `#`: an `@` after those
    /// stands in a path.
    fn passwords(text: &str) -> impl Iterator<Item = Range<usize>> {
        text.match_indices("//").filter_map(move |(at, slashes)| {
            let start = at + slashes.len();
            let own =
                Self::run(&text[start..], |letter| !letter.is_whitespace() && !matches!(letter, '/' | '?' | '#' | '"' | '\''));
            let end = start + text[start..start + own].rfind('@')?;
            let password = start + text[start..end].find(':')? + 1;
            (password < end).then_some(password..end)
        })
    }

    /// Where each name that says a secret begins and ends.
    fn named(text: &str) -> impl Iterator<Item = (usize, usize)> {
        let mut at = 0;
        std::iter::from_fn(move || {
            loop {
                at += Self::run(&text[at..], |letter| !Self::name_letter(letter));
                let start = at;
                at += Self::run(&text[at..], Self::name_letter);
                if start == at {
                    return None;
                }
                if Self::names(&text[start..at]) {
                    return Some((start, at));
                }
            }
        })
    }

    /// The value of the name that stands at `name..end`: `?token=…&`, `{"api_key": "…"}`, `X-Api-Key: …`.
    fn value(text: &str, name: usize, end: usize) -> Option<Range<usize>> {
        let escaped = usize::from(text[end..].starts_with("\\\"") || text[end..].starts_with("\\'"));
        let after = end + escaped + usize::from(text[end + escaped..].starts_with(['"', '\'']));
        let sign = after + Self::run(&text[after..], |letter| letter == ' ');
        let signs = |letter: char| matches!(letter, '=' | ':');
        let told = text[sign..].chars().next().filter(|letter| signs(*letter))?;
        // `/run/token:/token` is a path and where it is seen, `http://auth:8080` a machine and its port.
        if told == ':' && text[..name].ends_with(['/', '.']) {
            return None;
        }
        let past = sign + Self::run(&text[sign..], signs);
        let start = past + Self::run(&text[past..], |letter| letter == ' ');
        let opens = start + Self::run(&text[start..], |letter| letter == '\\');
        if let Some(quote @ ('"' | '\'')) = text[opens..].chars().next() {
            return Self::quoted(text, opens, quote);
        }
        let first = text[start..].chars().next()?;
        if first == '[' {
            let inner = start + 1;
            return Some(inner..inner + Self::run(&text[inner..], |letter| letter != ']')).filter(|list| !list.is_empty());
        }
        // The names inside braces are judged each by itself.
        if first == '{' {
            return None;
        }
        // A header's value and a row of YAML go to the end of the line: `Authorization: Bearer …` is two words of one value.
        let whole = told == ':' && start > past;
        let length = Self::run(&text[start..], |letter| match letter {
            '"' | '\'' | '\n' => false,
            _ => whole || (!letter.is_whitespace() && !matches!(letter, '&' | ',' | ';' | ')' | '}' | ']')),
        });
        (length > 0).then_some(start..start + length)
    }

    /// What stands in the quotes that open at `start`; to the end of the text where nothing closes them.
    fn quoted(text: &str, start: usize, quote: char) -> Option<Range<usize>> {
        let inner = start + quote.len_utf8();
        let length = Self::run(&text[inner..], |letter| letter != quote);
        (length > 0).then_some(inner..inner + length)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::SecretSigns;

    #[test]
    fn a_name_says_a_secret_by_its_words_read_apart() {
        let secrets = "HF_TOKEN HUGGING_FACE_HUB_TOKEN hf_token GH_TOKEN TOKEN HF_TOKEN_2 DB_PASSWORD PGPASSWORD SMTP_PASS PASS MYSQL_PWD SUDO_PASSWD \
                       KEY_PASSPHRASE CLIENT_SECRET AWS_SECRET_ACCESS_KEY AWS_ACCESS_KEY_ID SSH_PRIVATE_KEY OPENAI_KEY KEY API_KEYS APIKEY MYAPIKEY \
                       --api-key --api_key --hf-token -hft --auth --admin-api-key apiKey Api_kEY authToken privateKey Authorization X-Api-Key Cookie \
                       Set-Cookie GOOGLE_CREDENTIALS";
        let open = "HF_TOKEN_PATH DB_PASSWORD_FILE API_KEY_FILE --api-key-file --ssl-key-file --max-tokens MAX_TOKENS --tokenizer TOKENIZERS_PARALLELISM \
                    CUDA_VISIBLE_DEVICES LABEL MONKEY BYPASS PWD OLDPWD PASSES AUTHOR --served-model-name -hf --port keyboard X-Request-Id Api_kEY_file \
                    keyPath";
        for name in secrets.split_whitespace() {
            assert!(SecretSigns::names(name), "{name}");
        }
        for name in open.split_whitespace() {
            assert!(!SecretSigns::names(name), "negative: {name}");
        }
        assert!(!SecretSigns::names(""), "negative: no name, no secret");
    }

    #[test]
    fn a_word_gives_up_its_keys_and_keeps_the_rest() {
        for (word, said) in [
            ("hf_AbCdEf123", "*"),
            ("Bearer sk-fake-123", "Bearer *"),
            ("lcv1_abcd.ghp_wxyz", "*.*"),
            ("http://me:pa55@proxy:3128/x", "http://me:*@proxy:3128/x"),
            ("postgres://me:p@55@db/base?x=1", "postgres://me:*@db/base?x=1"),
            ("https://host/v1?token=abc&size=2", "https://host/v1?token=*&size=2"),
            (r#"{"api_key": "abc", "size": 2}"#, r#"{"api_key": "*", "size": 2}"#),
            (r#"{\"api_key\":\"abc\",\"size\":2}"#, r#"{\"api_key\":\"*",\"size\":2}"#),
            (r#"{"api_keys": ["a", "b"], "size": 2}"#, r#"{"api_keys": [*], "size": 2}"#),
            ("Authorization: Bearer abc def", "Authorization: *"),
            ("X-Api-Key:abc", "X-Api-Key:*"),
            ("token=[a,b],c", "token=[*],c"),
        ] {
            assert_eq!(SecretSigns::covered(word, "*").as_deref(), Some(said), "{word}");
        }
        for word in [
            "http://proxy:3128",
            "http://me@proxy:3128",
            "http://me:@proxy",
            "http://host:80/a:b@c",
            "https://host/?at=a:b@c",
            "http://auth:8080/x",
            "/run/token:/token",
            "server.key:/etc/server.key",
            "task-force",
            "risk-model-a",
            "sk-ai",
            r#"{"enable_thinking": false}"#,
            r#"{"key": {"size": 1}}"#,
            "token=",
            "ёж",
            "",
        ] {
            assert_eq!(SecretSigns::covered(word, "*"), None, "negative: {word}");
        }
    }
}
