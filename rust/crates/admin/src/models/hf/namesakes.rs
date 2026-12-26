//! The files of a repository that share one name (issue #772). A repository may keep `distilled/unet.gguf` beside `full/unet.gguf`. The
//! library had one place for both, `<model>/<author>/default/unet.gguf`: the second download wrote over the first, and one copy on the disk
//! stood for the two. Such a file lands in the folder it has in the repository, and a copy is told from its namesakes by what a check read in
//! it, by where it lies and by its size, never by its name alone.

use super::super::downloads::DownloadFile;
use crate::common::artifacts::ModelArtifacts;
use rules::Coerce;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// What is known of a copy besides its name.
#[derive(Debug, Clone, Default)]
pub struct CopyTraits {
    /// The folder it lies in, its own name alone.
    pub folder: String,
    /// Its size; 0 where nobody said it.
    pub size: i64,
    /// What a check read in it as it is now; empty where none did.
    pub sha256: String,
}

impl CopyTraits {
    /// The traits of the copy at `rel` under the models folder.
    pub fn at(rel: &str, size: i64, sha256: Option<String>) -> Self {
        // absent-ok: a path of one part lies in no folder.
        let folder = rel.rsplit('/').nth(1).unwrap_or_default().to_string();
        // absent-ok: a copy no check has read has no sum.
        let sha256 = sha256.unwrap_or_default();
        Self { folder, size, sha256 }
    }
}

/// Which of the files of its name a copy is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin<'listing> {
    /// The files it may be: more than one that are all sure are one content under several paths.
    pub files: Vec<&'listing Value>,
    /// Whether it is told. Unsure, it is one of `files`, or an older build of one, and nobody may say which.
    pub sure: bool,
}

impl<'listing> Origin<'listing> {
    /// The one file the copy is held against: of one content under several paths, the one whose folder it lies in, else the first. None for a
    /// copy that may be another file: a build of its namesake would be fetched over it.
    pub fn file(&self, folder: &str) -> Option<&'listing Value> {
        let own = self.files.iter().find(|file| Namesakes::text(file, Namesakes::FIELD) == folder);
        own.or_else(|| self.files.first()).filter(|_| self.sure).copied()
    }
}

/// The files of a listing by their names.
pub struct Namesakes<'listing> {
    named: BTreeMap<String, Vec<&'listing Value>>,
}

impl<'listing> Namesakes<'listing> {
    /// The field of a listing's row that says the folder it lands in. Only a file whose name the repository has more than once carries it;
    /// it is empty for the one at the repository's root, which has no folder and lands where it did.
    pub const FIELD: &'static str = "variant";

    /// The files of `rows` by name.
    pub fn of(rows: impl IntoIterator<Item = &'listing Value>) -> Self {
        let mut named: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
        for row in rows {
            named.entry(Self::text(row, "name")).or_default().push(row);
        }
        Self { named }
    }

    /// The files of one name; none for a name the repository has not.
    pub fn named(&self, name: &str) -> &[&'listing Value] {
        self.named.get(name).map_or(&[], Vec::as_slice)
    }

    /// Every name with its files.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[&'listing Value])> {
        self.named.iter().map(|(name, files)| (name.as_str(), files.as_slice()))
    }

    /// Whether a row of a listing is one of several files of its name.
    pub fn shares(row: &Value) -> bool {
        row.get(Self::FIELD).is_some()
    }

    /// What a check calls a file by: its name, or its path in the repository where the name is not its own.
    pub fn key(row: &Value) -> String {
        Self::text(row, if Self::shares(row) { "path" } else { "name" })
    }

    /// Says on each of `rows` whose name another of them has the folder it lands in: the last folder of its path, the whole path as one name
    /// where that folder is another's too. A folder tells a file only where no other of its name could land in it.
    pub fn mark<'rows>(rows: impl Iterator<Item = &'rows mut Value>) {
        let mut named: BTreeMap<String, Vec<&mut Value>> = BTreeMap::new();
        for row in rows {
            named.entry(Self::text(row, "name")).or_default().push(row);
        }
        for group in named.into_values().filter(|group| group.len() > 1) {
            let folders: Vec<Vec<String>> = group.iter().map(|row| Self::folders(row)).collect();
            // The one every file of this name landed in before: `default`, or the quant the name says, in whatever letters a disk may take for the same.
            let quants: Vec<String> = group.iter().map(|row| Self::text(row, "quant")).collect();
            let shared = |folder: &str| {
                let mut before = quants.iter().map(|quant| DownloadFile::shared_folder(quant)).chain([DownloadFile::NO_QUANT]);
                before.any(|other| other.eq_ignore_ascii_case(folder))
            };
            for (row, own) in group.into_iter().zip(&folders) {
                let alone = folders.iter().filter(|other| other.last() == own.last()).count() == 1;
                let folder = if alone { own.last().cloned().unwrap_or_default() } else { own.join("-") }; // absent-ok: the root has no folder
                // A name the library would not show, or that is no name, is no folder of its own either. The file then lands where it did, and a
                // download of two such files together is refused in words (`Landing`).
                let shown = DownloadFile::is_plain_name(&folder) && !ModelArtifacts::hidden(&folder);
                let told = shown && !shared(&folder);
                Coerce::put(row, Self::FIELD, json!(if told { folder } else { String::new() }));
            }
        }
    }

    /// Which of `files`, the files of its name, a copy is. The sum a check read decides, then the folder a namesake has for its own, then the
    /// size. The folder of the others (`default`, a quant) tells nothing: before issue #772 every one of them landed there.
    pub fn origin(files: &[&'listing Value], copy: &CopyTraits) -> Origin<'listing> {
        let mut contents: Vec<Vec<&Value>> = Vec::new();
        for file in files {
            let sum = Self::text(file, "oid");
            match contents.iter_mut().find(|same| !sum.is_empty() && same.iter().any(|other| Self::text(other, "oid") == sum)) {
                Some(same) => same.push(file),
                None => contents.push(vec![file]),
            }
        }
        let having = |wanted: &dyn Fn(&Value) -> bool| -> Vec<&Vec<&'listing Value>> {
            contents.iter().filter(|same| same.iter().any(|file| wanted(file))).collect()
        };
        let by_sum = having(&|file| !copy.sha256.is_empty() && Self::text(file, "oid") == copy.sha256);
        let by_folder = having(&|file| !copy.folder.is_empty() && Self::text(file, Self::FIELD) == copy.folder);
        let by_size = having(&|file| copy.size > 0 && Coerce::whole(file.get("size")) == copy.size);
        if let Some([one]) =
            [contents.iter().collect(), by_sum, by_folder, by_size.clone()].iter().map(Vec::as_slice).find(|told| told.len() == 1)
        {
            return Origin { files: (*one).clone(), sure: true };
        }
        let maybe = if by_size.is_empty() { contents.iter().collect() } else { by_size };
        Origin { files: maybe.into_iter().flatten().copied().collect(), sure: false }
    }

    fn folders(row: &Value) -> Vec<String> {
        let path = Self::text(row, "path");
        let mut parts: Vec<String> = path.split('/').filter(|part| !part.is_empty()).map(str::to_string).collect();
        parts.pop();
        parts
    }

    fn text(row: &Value, field: &str) -> String {
        Coerce::text(row.get(field))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER_CASES: &str = include_str!("../../../../../../scripts/fixtures/hf-dest-dir-cases.json");

    #[test]
    fn a_file_whose_name_another_has_says_the_folder_it_lands_in() {
        let table: Value = serde_json::from_str(FOLDER_CASES).unwrap();
        let cases = table["namesakes"].as_array().unwrap();
        assert!(cases.len() >= 5, "the table is read, not skipped");
        let quants = super::super::QuantRule::new().unwrap();
        for case in cases {
            let paths: Vec<&str> = case["paths"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
            let named = |path: &&str| {
                let name = path.rsplit('/').next().unwrap();
                json!({"path": path, "name": name, "quant": quants.of(name)})
            };
            let mut rows: Vec<Value> = paths.iter().map(named).collect();
            Namesakes::mark(rows.iter_mut());
            let said: Vec<Value> = rows.iter().map(|row| row.get(Namesakes::FIELD).cloned().unwrap_or(Value::Null)).collect();
            assert_eq!(json!(said), case["variants"], "{case}");
        }
    }

    #[test]
    fn a_check_calls_a_file_by_its_name_and_a_namesake_by_its_path() {
        let (own, shared) =
            (json!({"path": "q/x.gguf", "name": "x.gguf"}), json!({"path": "q/x.gguf", "name": "x.gguf", "variant": ""}));
        assert_eq!((Namesakes::key(&own), Namesakes::key(&shared)), ("x.gguf".to_string(), "q/x.gguf".to_string()));
        let rows = [own, shared];
        let named = Namesakes::of(&rows);
        assert_eq!((named.named("x.gguf").len(), named.named("y.gguf").len()), (2, 0));
    }
}
