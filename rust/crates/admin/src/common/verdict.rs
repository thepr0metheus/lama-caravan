//! A rule's answer to «may it go there?», said before anything is carried (issue #454: an assembly dragged over an on-demand group;
//! issue #504: a part of a model dragged over a lane of its machine). The page lights the places that take it and says why the others do
//! not, with no request in flight — so the answer is the very rule the doing obeys, and its shape is one: the two drags read their
//! verdicts alike, by the same keys of the same refusals.

use rules::AppError;
use serde_json::{Map, Value, json};

/// The answer of a rule asked before the doing.
pub struct Verdict;

impl Verdict {
    /// `{may, error, key, params}` of a rule's answer: `may` whether the rule lets it; where it does not, its refusal as the doing answers
    /// it — the words, and the key a page says them by with its params, null where the words have none —; all three null where it does.
    /// What the rule hands over when it lets it (the fields a drop writes) is the caller's to say beside these.
    pub fn of<T>(said: &Result<T, AppError>) -> Map<String, Value> {
        let (may, error, key, params) = match said {
            Ok(_) => (true, Value::Null, Value::Null, Value::Null),
            Err(refusal) => {
                let words = refusal.said.as_ref();
                (false, json!(refusal.message), json!(words.map(|words| words.key)), json!(words.map(|words| &words.params)))
            }
        };
        let mut out = Map::new();
        out.insert("may".to_string(), json!(may));
        out.insert("error".to_string(), error);
        out.insert("key".to_string(), key);
        out.insert("params".to_string(), params);
        out
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verdict_says_the_refusal_the_doing_answers_and_nothing_where_it_is_let() {
        let let_through: Result<(), AppError> = Ok(());
        assert_eq!(Value::Object(Verdict::of(&let_through)), json!({"may": true, "error": null, "key": null, "params": null}));
        let keyed: Result<(), AppError> = Err(AppError::with_status("no room", 409).said("someKey", [("card", "GPU 0")]));
        assert_eq!(
            Value::Object(Verdict::of(&keyed)),
            json!({"may": false, "error": "no room", "key": "someKey", "params": {"card": "GPU 0"}})
        );
        let bare: Result<(), AppError> = Err(AppError::with_status("in this group already", 409));
        assert_eq!(
            Value::Object(Verdict::of(&bare)),
            json!({"may": false, "error": "in this group already", "key": null, "params": null}),
            "negative: a refusal the page has no words for says its words and no key"
        );
        let keys: Vec<String> = Verdict::of(&bare).keys().cloned().collect();
        assert_eq!(keys, ["may", "error", "key", "params"], "the order the answers have always kept");
    }
}
