//! A page of Artificial Analysis as a program reads it. The site is a Next.js app: what its server says of the models stands in the page's
//! scripts, in pieces of one text (`self.__next_f.push`), and in that text a model is a JSON object. The objects are taken out whole, by
//! their braces, and parsed as JSON, never guessed at with a pattern over numbers.

use regex::Regex;
use serde_json::Value;

/// The reading of a page's text, one for every reader of the site.
pub(super) struct AaPage;

impl AaPage {
    /// The decoded server payload: every `push([1,"…"])` string, joined as the app sees it.
    pub fn payload(html: &str) -> Result<String, String> {
        let run = Regex::new(r#"self\.__next_f\.push\(\[1,"(.*?)"\]\)\s*</script>"#).map_err(|error| error.to_string())?;
        let mut out = String::new();
        for caps in run.captures_iter(html) {
            let Some(said) = caps.get(1) else {
                continue;
            };
            let decoded: String =
                serde_json::from_str(&format!("\"{}\"", said.as_str())).map_err(|error| format!("payload: {error}"))?;
            out.push_str(&decoded);
        }
        if out.is_empty() {
            return Err("no server payload".to_string());
        }
        Ok(out)
    }

    /// Every object of the payload that starts as `start` says, parsed as JSON; it ends where its braces balance. What does not parse is left
    /// out — an absence, not a guess.
    pub fn objects(payload: &str, start: &Regex) -> Vec<Value> {
        let mut out = Vec::new();
        for found in start.find_iter(payload) {
            let slice = &payload[found.start()..];
            let Some(end) = Self::balanced(slice.as_bytes()) else {
                continue;
            };
            if let Ok(object) = serde_json::from_str::<Value>(&slice[..end]) {
                out.push(object);
            }
        }
        out
    }

    /// Where the object starting at the slice's first byte ends, strings and escapes respected;
    /// `None` when the braces never balance. Bytes, not chars: JSON's structural marks are ASCII,
    /// and a multi-byte letter's continuation bytes are never one of them.
    fn balanced(bytes: &[u8]) -> Option<usize> {
        let mut depth = 0i64;
        let mut in_string = false;
        let mut escaped = false;
        for (at, letter) in bytes.iter().enumerate() {
            if in_string {
                if escaped {
                    escaped = false;
                } else if *letter == b'\\' {
                    escaped = true;
                } else if *letter == b'"' {
                    in_string = false;
                }
                continue;
            }
            match letter {
                b'"' => in_string = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(at + 1);
                    }
                }
                _ => {}
            }
        }
        None
    }
}
