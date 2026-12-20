//! The one-off moves a document took, by name (`migrations`): a move that cannot tell a record it made from one written after it by its
//! content runs once, and its name stays in the list.

use super::base::Document;
use serde_json::{Value, json};

/// The document's list of the one-off moves it took.
pub struct MigrationMarks;

impl MigrationMarks {
    /// The document's field.
    const KEY: &'static str = "migrations";

    /// Whether `doc` took the move named `mark`.
    pub fn has(doc: &Document, mark: &str) -> bool {
        doc.get(Self::KEY).and_then(Value::as_array).is_some_and(|marks| marks.iter().any(|said| said.as_str() == Some(mark)))
    }

    /// Writes `mark` into `doc`'s list: each name once, in the order of the names, so two moves taken in either order leave one list.
    pub fn put(doc: &mut Document, mark: &str) {
        let said = doc.get(Self::KEY).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str);
        let mut marks: Vec<String> = said.map(str::to_string).collect();
        marks.push(mark.to_string());
        marks.sort();
        marks.dedup();
        doc.insert(Self::KEY.to_string(), json!(marks));
    }
}
