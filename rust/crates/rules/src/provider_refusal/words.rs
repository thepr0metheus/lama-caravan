//! What a refusal says in its provider's own words.
//!
//! A refusal may hold what others wrote as well: a value of the request, beside the error about it, or an answer of the model that did not pass. A sign of a reason
//! there is none (issue #772): a conversation about a rate limit is no provider that is busy, and a program that is told so asks again for what is never taken.

use crate::coerce::Coerce;
use serde_json::{Value, json};

/// The provider's own words in one refusal, each string by itself.
pub(super) struct OwnWords(Vec<String>);

impl OwnWords {
    /// The fields that are the provider's own, in the order they are read: its sentences, what holds the like of them, and the short names it gives the reason. Any
    /// other is not read: FastAPI puts a value of the request in `input`, Groq an answer of the model in `failed_generation`.
    const FIELDS: [&'static str; 21] = [
        "message",
        "Message",
        "msg",
        "error_msg",
        "status_msg",
        "detail",
        "description",
        "error_description",
        "error",
        "errors",
        "details",
        "innererror",
        "metadata",
        "base_resp",
        "title",
        "code",
        "type",
        "status",
        "reason",
        "error_type",
        "provider_code",
    ];

    /// Where a sentence goes over to somebody else's words: vLLM lists its errors in one, as Python writes them, pydantic and Fireworks name a value after its
    /// field, OpenAI, AWS and Google within a sentence, and a reseller puts the whole answer of its provider there. `input` counts where a list names a field, after a
    /// comma or first: OpenAI's own «Invalid 'input': maximum context length is 8192 tokens» goes on.
    const GOES_OVER: [&'static str; 12] = [
        ", 'input':",
        "{'input':",
        ", \"input\":",
        ",\"input\":",
        "{\"input\":",
        "input_value=",
        ", value: ",
        "Invalid value: '",
        "Invalid value at '",
        "Value '",
        "'failed_generation':",
        "\"failed_generation\":",
    ];

    /// So many answers are read within the first one: a reseller tells that of its provider so, and that may be a reseller too. Each takes as much of the stack as
    /// `serde_json` goes deep, and a connection has a stack of its own size (`Listener::STACK` of the proxy).
    const WITHIN: usize = 4;
    /// So many letters of one string are read: as much as is kept of a whole refusal. A stream tells its failure in a line that may be far longer.
    const LETTERS: usize = 4096;
    /// And so many strings of one failure, the first: a long list says the same from its beginning.
    const STRINGS: usize = 100;

    /// Those of a failure that is not read: none.
    pub(super) fn none() -> Self {
        Self(Vec::new())
    }

    /// The words of `said`: a refusal as `read` reads it, or the error that a stream tells.
    pub(super) fn of(said: &Value) -> Self {
        let mut own = Self::none();
        own.gather(said, Self::WITHIN);
        own
    }

    /// The first thing that `find` finds in one of the strings.
    pub(super) fn find<T>(&self, find: impl Fn(&str) -> Option<T>) -> Option<T> {
        self.0.iter().find_map(|words| find(words))
    }

    /// The code of its provider that a gateway puts before the words, as OpenCode's own does: `Upstream request failed: [content_filter] …`.
    pub(super) fn label(words: &str) -> Option<String> {
        let (gateway, said) = words.split_once(": [")?;
        let (code, _) = said.split_once(']')?;
        (!gateway.contains([':', '\n'])).then(|| code.to_string())
    }

    /// Each string as the phrases of the signs are written.
    pub(super) fn in_small_letters(&self) -> Vec<String> {
        self.0.iter().map(|words| words.to_lowercase()).collect()
    }

    /// Takes the words of `said`, and of so many answers `within` it.
    fn gather(&mut self, said: &Value, within: usize) {
        match said {
            _ if self.0.len() >= Self::STRINGS => {}
            Value::String(text) => match Self::read(Coerce::first_letters(text, Self::LETTERS)) {
                Value::String(words) => {
                    // An answer told within another, as a reseller of a reseller tells it, has backslashes before its quotes.
                    let words = words.replace('\\', "");
                    let own =
                        Self::GOES_OVER.iter().fold(words.as_str(), |own, over| own.split_once(over).map_or(own, |(own, _)| own));
                    self.0.push(own.to_string());
                }
                nested if within > 0 => self.gather(&nested, within - 1),
                _ => {}
            },
            Value::Array(items) => items.iter().for_each(|item| self.gather(item, within)),
            Value::Object(fields) => {
                // A reseller's: the answer of its provider, whole. It is the one that refused, so it is asked first.
                said.pointer("/metadata/raw").into_iter().for_each(|raw| self.gather(raw, within));
                Self::FIELDS.iter().filter_map(|name| fields.get(*name)).for_each(|value| self.gather(value, within));
            }
            _ => {}
        }
    }

    /// `text` as the JSON it is, or the text itself when it is none. A refusal is kept by its first bytes (`UpstreamCall::ERROR_KEPT` of the proxy), and a JSON text
    /// that breaks off is read as far as it came.
    pub(super) fn read(text: &str) -> Value {
        let whole: Option<Value> = serde_json::from_str(text).ok();
        whole.or_else(|| Self::broken_off(text)).filter(|said| said.is_object() || said.is_array()).unwrap_or_else(|| json!(text))
    }

    /// A JSON text that broke off, closed where it did: with the half of a string that came, and without a field that has no value yet.
    fn broken_off(text: &str) -> Option<Value> {
        /// How many letters an escape that broke off may take: a sign past `\uffff` is written as two.
        const HALF_AN_ESCAPE: usize = 11;
        let start: String = text.chars().filter(|letter| !letter.is_whitespace()).take(3).collect();
        if !start.trim_start_matches('[').starts_with("{\"") {
            return None;
        }
        // What is open, the string that is, and up to where all is whole.
        let (mut open, mut string, mut escaped, mut whole) = (Vec::new(), None, false, 0);
        for (at, letter) in text.char_indices() {
            match letter {
                _ if escaped => escaped = false,
                '\\' if string.is_some() => escaped = true,
                '"' => string = if string.is_none() { Some(at + 1) } else { None },
                _ if string.is_some() => {}
                '{' | '[' => {
                    open.push(if letter == '{' { '}' } else { ']' });
                    whole = at + 1;
                }
                '}' | ']' => {
                    open.pop();
                    whole = at + 1;
                }
                ',' => whole = at,
                _ => {}
            }
        }
        let close: String = open.iter().rev().collect();
        let closed = |end: usize, quote: &str| serde_json::from_str(&format!("{}{quote}{close}", text.get(..end)?)).ok();
        let half = |start: usize| (start..=text.len()).rev().take(HALF_AN_ESCAPE + 1).find_map(|end| closed(end, "\""));
        string.and_then(half).or_else(|| closed(text.len(), "")).or_else(|| closed(whole, ""))
    }
}
