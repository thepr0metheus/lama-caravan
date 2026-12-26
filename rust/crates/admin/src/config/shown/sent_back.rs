//! What is shown in the place of a hidden key is not that key: a save that says it back would write it over the one that is kept (#772).

use super::ShownLine;
use super::viewer::ViewerSight;
use rules::AppError;
use serde_json::Value;

/// A mark that came back as a value: an agent saved the line it had read with dots, a person put a shown line into a field.
pub struct SentBack;

impl SentBack {
    /// What a page writes behind its word for `ViewerSight::MARK` (`HiddenWords.SIGN`, static/js/hidden-words.js). That word is of the reader's language;
    /// this letter, which nobody sees, says in every language that a field holds no value.
    pub const SIGN: &'static str = "\u{2063}";
    const MARKS: [&'static str; 3] = [ViewerSight::MARK, ShownLine::MASK, Self::SIGN];

    /// Refuses `body`, what somebody saves, where any word of it holds a mark: nothing of it is kept, and the refusal names the field.
    pub fn refuse(body: &Value) -> Result<(), AppError> {
        let Some(field) = Self::field("", body) else { return Ok(()) };
        if field == "note" {
            return Err(AppError::new("Remove the hidden value marker from the note.")
                .said("noteHiddenMark", std::iter::empty::<(&str, &str)>()));
        }
        let words = format!("{field} holds a mark in the place of a hidden key: read the record again and send the key itself");
        Err(AppError::new(words).said("hiddenSentBack", [("field", field)]))
    }

    /// The path of the first field under `path` that holds a mark: `config.ENV`.
    fn field(path: &str, said: &Value) -> Option<String> {
        match said {
            Value::String(word) => Self::MARKS.iter().any(|mark| word.contains(mark)).then(|| path.to_string()),
            Value::Array(rows) => rows.iter().find_map(|row| Self::field(path, row)),
            Value::Object(fields) => {
                let under = |name: &str| if path.is_empty() { name.to_string() } else { format!("{path}.{name}") };
                fields.iter().find_map(|(name, said)| Self::field(&under(name), said))
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => None,
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::SentBack;
    use serde_json::json;

    #[test]
    fn a_mark_in_a_word_is_refused_by_the_path_of_its_field() {
        for mark in ["‹hidden›", "••••", "скрыто\u{2063}"] {
            for (body, field) in [
                (json!({"config": {"PORT": 1, "ENV": format!("HF_TOKEN={mark}\nDEVICE=cuda")}}), "config.ENV"),
                (json!({"commands": {"E1": {"words": ["--api-key", mark]}}}), "commands.E1.words"),
                (json!({"rows": [{"note": null}, {"note": format!("{mark}9")}]}), "rows.note"),
                (json!(mark), ""),
            ] {
                let refusal = SentBack::refuse(&body).expect_err(field);
                assert_eq!(refusal.status, 400);
                assert_eq!(refusal.answer()["key"], json!("hiddenSentBack"), "{mark}, {body}");
                assert_eq!(refusal.answer()["params"], json!({"field": field}), "{mark}, {body}");
            }
        }
    }

    #[test]
    fn a_note_calls_for_an_edit_of_the_text() {
        let why = SentBack::refuse(&json!({"cellId":"c1","note":"a ‹hidden› line"})).expect_err("mark");
        assert_eq!(why.answer()["key"], "noteHiddenMark");
    }

    #[test]
    fn a_word_that_only_looks_like_a_mark_is_a_value() {
        for word in ["hidden", "скрыто", "<hidden>", "•••", "* * * *", "‹", ""] {
            assert_eq!(
                SentBack::refuse(&json!({"config": {"API_KEY": word}, "size": 4, "on": true})).err(),
                None,
                "negative: {word}"
            );
        }
    }
}
