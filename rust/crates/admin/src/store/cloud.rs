//! `cloud-providers.json`: what the cloud accounts are, the pools and what stands beside them. What opens an account is another document, the keys'
//! (`files::CredentialVault`).

use super::turn::{TurnedFile, WritersTurn};
use files::Look;
use rules::{AppError, PythonJson};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

/// The document as those who go by it see it, and its one door: changed in its writers' turn alone (issue #762). There is no other way to
/// write it: a copy read before a change and written after it took away what was saved in between, and both edits were told "saved".
pub struct CloudStore {
    file: TurnedFile,
}

impl CloudStore {
    /// The store of the file at `path`. A change of the pools may change the clients inside it — a pool deleted takes their cables away —,
    /// so `clients`, the turn of `agent-proxies.json`, is taken inside this one's, never around it.
    pub fn new(path: PathBuf, clients: Arc<WritersTurn>) -> Self {
        Self { file: TurnedFile::new(path, Some(clients)) }
    }

    /// The document in force, and why the file does not read when it does not. Read again only when the file changed: 502 blocks meant ~500 parses of a
    /// 99 KB file for one request. The file's own stamp says it, not a timer: an edit is seen by the very next call.
    pub fn look(&self) -> Look {
        self.file.look()
    }

    /// One change of the document, whole, in the writers' turn (`TurnedFile::change`): `edit` is given what the file holds now — read from
    /// the disk, for the last look may be of before —, and says the document it takes, or none to leave it as it is.
    pub fn change<R>(&self, edit: impl FnOnce(Option<&Value>) -> Result<(Option<Value>, R), AppError>) -> Result<R, AppError> {
        self.file.change(|held| {
            let (left, said) = edit(held.map(|held| &held.document))?;
            Ok((left.map(|document| Self::text(&document)), said))
        })
    }

    /// The file, for a settings import: it brings the document as it was exported.
    pub const fn file(&self) -> &TurnedFile {
        &self.file
    }

    /// The document as the file holds it: indented, UTF-8 as itself, with a trailing newline.
    fn text(document: &Value) -> String {
        let mut text = PythonJson::indented_letters(document);
        text.push('\n');
        text
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::TestFolder;
    use files::Unread;
    use serde_json::json;
    use std::path::Path;

    #[test]
    fn a_file_that_does_not_read_keeps_the_last_accounts_in_force_and_takes_no_change() {
        let folder = TestFolder::new("cloud-unread");
        let path = folder.path.join("cloud-providers.json");
        let store = CloudStore::new(path.clone(), TurnedFile::new(folder.path.join("agent-proxies.json"), None).turn());
        assert!(store.look().document.is_none() && store.look().unread.is_none(), "negative: no file is a first start");
        store.change(|held| Ok((Some(json!({"pools": [1]})), assert!(held.is_none())))).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\n  \"pools\": [\n    1\n  ]\n}\n");
        std::fs::write(&path, "{\"pools\": [").unwrap();
        let look = store.look();
        assert_eq!(look.document.as_deref(), Some(&json!({"pools": [1]})), "what the file said last");
        assert_eq!(look.unread.map(|unread| unread.file), Some("cloud-providers.json".to_string()));
        let refused = store.change(|_| Ok((Some(json!({"pools": []})), ()))).unwrap_err();
        assert_eq!((refused.status, refused.said.unwrap().key), (409, Unread::KEY));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"pools\": [", "the file is as the hand left it");
    }

    /// `text` without what is there for tests alone: every item under the mark, down to the line of its own column that closes it.
    fn program_of(text: &str) -> String {
        let (mut program, mut lines) = (Vec::new(), text.lines());
        while let Some(line) = lines.next() {
            if line.trim_start() != "#[cfg(test)]" {
                program.push(line);
                continue;
            }
            let margin = &line[..line.len() - line.trim_start().len()];
            for item in lines.by_ref() {
                let own = item.strip_prefix(margin).unwrap_or_default();
                if !own.is_empty() && !own.starts_with([' ', '#', '/']) && !own.ends_with(['{', '(', '[']) {
                    break;
                }
            }
        }
        program.join("\n")
    }

    #[test]
    fn a_program_goes_on_below_its_tests_and_among_them() {
        let text = "#[cfg(test)]\nmod tests;\n\nfn one() {\n    word();\n}\n\n#[cfg(test)]\n#[path = \"word.rs\"]\nmod cases {\n    fn own() {\n        word();\n    }\n}\n\n\
                    impl A {\n    #[cfg(test)]\n    fn own(\n        word: B,\n    ) {\n        word();\n    }\n\n    fn two() {\n        #[cfg(test)]\n        word();\n        \
                    word();\n    }\n}\n";
        assert_eq!(text.matches("word").count(), 7);
        let program = "\nfn one() {\n    word();\n}\n\n\nimpl A {\n\n    fn two() {\n        word();\n    }\n}";
        assert_eq!(program_of(text), program);
    }

    /// The crate's files under `folder`, tests aside, that say `word`, and how many times each does.
    fn who_says(word: &str, folder: &Path, found: &mut std::collections::BTreeMap<String, usize>) {
        for entry in std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.path()) {
            if entry.is_dir() {
                who_says(word, &entry, found);
                continue;
            }
            let name = entry.strip_prefix(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().to_string_lossy().into_owned();
            let text = if name.ends_with(".rs") { std::fs::read_to_string(&entry).unwrap() } else { String::new() };
            let times = program_of(&text).matches(word).count();
            if times > 0 && !name.ends_with("tests.rs") {
                found.insert(name, times);
            }
        }
    }

    #[test]
    fn nobody_but_the_store_is_given_the_pools_file_to_write() {
        let mut found = std::collections::BTreeMap::new();
        who_says("cloud_providers_file", Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &mut found);
        // The path itself, the store over it, the settings' export and preview, which read it, and the copy kept before a machine's change.
        let known = [("app.rs", 1), ("fleet/machine_rows.rs", 1), ("paths.rs", 2), ("settings.rs", 1)];
        let known: Vec<(String, usize)> = known.map(|(name, times)| (name.to_string(), times)).into();
        assert_eq!(
            found.into_iter().collect::<Vec<_>>(),
            known,
            "a new place that names the file changes it by `CloudData::change`"
        );
    }
}
