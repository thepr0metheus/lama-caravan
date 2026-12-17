//! A package's table of models (`models.table`, #437; docs/engine-packages.md «Таблица моделей»): the words its model field takes, the
//! library folder each word reads and the files the package names in it, in one format for every package. Reading names no engine and
//! opens no file; what makes a folder whole is the table's rule (`whole_folder`). The cell's server reads the same file beside it.
//!
//! A key the format does not know is the package's own (Moonshine's `archs`, its rows' `path`): the format keeps it in `document` for
//! the package's readers. A key of a row written at the table's top is refused: it says one thing of every row, where each row says its
//! own (a table of before said its author once, for all its rows).

use crate::whole_folder::{WholeFolder, WholeRule};
use serde_json::Value;
use std::collections::BTreeSet;

/// A path the package names inside a folder of the library, with its size, and the checksum and dated source of the numbers where the
/// package gives them (`checksum {algorithm, value}`, `source`: the form Moonshine's table set out first, #352). The name may hold
/// folders: `F5TTS_v1_Base/model.safetensors`. The format reads the name and the size, which say whether a folder is whole; the checksum
/// and the source it keeps for the import of a set, which holds them to its own rule (admin `SourceSum`) and refuses a set in words
/// where one is missing: a row is never refused for them here (#518 adds them to tables of its own).
#[derive(Debug, Clone)]
pub struct TableFile {
    /// The path from the place's folder.
    pub name: String,
    /// The exact size, where the package says one.
    pub bytes: Option<u64>,
    /// The file's row as the package wrote it: its checksum and source are read from it (`SourceSum`).
    pub document: Value,
}

/// Where one part of a model lives in the library, and the rule that says it is whole.
#[derive(Debug, Clone)]
pub struct TablePlace {
    /// `<model>/<author>/<variant>`, from the library's root.
    pub folder: String,
    /// The repository of the hub, where the place is one: `author/name`.
    pub repo: Option<String>,
    /// The commit of the repository its files were read at, where the package pins one (`revision`, #518): 40 hex digits in small
    /// letters, as the hub names a commit. An import fetches the files at it, so the bytes it fetches are those the table's numbers were
    /// read from; a start reads the folder alone and never it.
    pub revision: Option<String>,
    /// The folder's last part.
    pub variant: String,
    /// The table's rule for a row's own folder; the files rule for a companion folder.
    pub rule: WholeRule,
    /// The files the package names in the folder: all it reads, for the files rule.
    pub files: Vec<TableFile>,
}

/// One word the model field takes: the model it names and the folders a start of it reads.
#[derive(Debug, Clone)]
pub struct TableModel {
    /// What the model field holds for it.
    pub word: String,
    /// The name a picker shows it by.
    pub label: String,
    /// The model's own folder.
    pub place: TablePlace,
    /// Other folders the model reads, each whole by its files.
    pub companions: Vec<TablePlace>,
    /// The row as the package wrote it, its own keys among them.
    pub document: Value,
}

/// What a model field's word names by its runner's table.
#[derive(Debug)]
pub enum TableChoice<'t> {
    /// A row of the table.
    Listed(&'t TableModel),
    /// A repository no row lists, in its folder by the library's rule, where the table takes one (`unlisted_variant`).
    Unlisted(Box<TableModel>),
    /// A directory of the operator's own, as the field says it (`/…`, `~/…`, `./…`), where the table takes a repository no row lists:
    /// the cell reads it as it is.
    Directory(String),
}

/// A package's table.
#[derive(Debug)]
pub struct ModelTable {
    /// The models' name, as a refusal says it: `Whisper`.
    pub name: String,
    /// What a row's word names, as a refusal says it: `size`.
    pub word_names: String,
    /// The rule of a row's own folder, with its lists.
    pub whole: WholeFolder,
    /// The word an empty model field takes.
    pub default: String,
    /// Whether the field's word is found in any case: `ES` is `es`.
    pub any_case: bool,
    /// The variant of a repository the operator names without a row; none where the field takes the table's words alone.
    pub unlisted_variant: Option<String>,
    /// The words, in the order a picker lists them.
    pub rows: Vec<TableModel>,
    /// The table as the package wrote it, its own keys among them.
    pub document: Value,
}

impl ModelTable {
    /// The keys of a row: none of them says anything at the table's top.
    const ROW_KEYS: [&'static str; 9] =
        ["word", "label", "repo", "revision", "model", "author", "variant", "files", "companions"];
    /// The folders of the hub's own cache that a repository's files lie in under its `author/name`.
    const CACHE_PARTS: [&'static str; 4] = ["snapshots", ".no_exist", "blobs", "refs"];

    /// The table, or the words of why it does not read.
    pub fn read(source: &str) -> Result<Self, String> {
        let document: Value = serde_json::from_str(source).map_err(|error| error.to_string())?;
        let top = document.as_object().ok_or("a table of models is a JSON object")?;
        if let Some(key) = Self::ROW_KEYS.iter().find(|key| top.contains_key(**key)) {
            return Err(format!("{key} is a key of each row, not of the table"));
        }
        let whole = WholeFolder::read(&document)?;
        let any_case = match document.get("any_case") {
            None => false,
            Some(said) => said.as_bool().ok_or("any_case must be true or false")?,
        };
        let unlisted_variant = match document.get("unlisted_variant") {
            None => None,
            Some(said) => Some(
                said.as_str().filter(|word| TablePlace::component(word)).ok_or("unlisted_variant must be one folder's name")?,
            ),
        };
        let said = document
            .get("rows")
            .and_then(Value::as_array)
            .filter(|rows| !rows.is_empty())
            .ok_or("rows must be a nonempty list")?;
        let rows: Vec<TableModel> = said.iter().map(|row| TableModel::read(row, whole.rule)).collect::<Result<_, _>>()?;
        let table = Self {
            name: Self::text(&document, "name")?.to_string(),
            word_names: Self::text(&document, "word_names")?.to_string(),
            default: Self::text(&document, "default")?.to_string(),
            whole,
            any_case,
            unlisted_variant: unlisted_variant.map(str::to_string),
            rows,
            document,
        };
        table.distinct()?;
        Ok(table)
    }

    /// Each word and each row's own folder once, and the default one of the words.
    fn distinct(&self) -> Result<(), String> {
        let words: BTreeSet<String> = self.rows.iter().map(|row| row.word.to_lowercase()).collect();
        if words.len() != self.rows.len() {
            return Err("a word twice, in some case: each row's word is its own".to_string());
        }
        let folders: BTreeSet<&str> = self.rows.iter().map(|row| row.place.folder.as_str()).collect();
        if folders.len() != self.rows.len() {
            return Err("a folder twice: each row's own folder is its own".to_string());
        }
        if !self.rows.iter().any(|row| row.word == self.default) {
            return Err(format!("default {:?} is no row's word", self.default));
        }
        Ok(())
    }

    fn text<'a>(value: &'a Value, field: &str) -> Result<&'a str, String> {
        value
            .get(field)
            .and_then(Value::as_str)
            .filter(|word| !word.trim().is_empty())
            .ok_or_else(|| format!("{field} must be nonempty text"))
    }

    /// The row the field's word names, the default's for an empty field; in any case where the table says so.
    pub fn pick(&self, word: &str) -> Option<&TableModel> {
        let word = if word.is_empty() { self.default.as_str() } else { word };
        let exact = self.rows.iter().find(|row| row.word == word);
        exact.or_else(|| self.any_case.then(|| self.rows.iter().find(|row| row.word.eq_ignore_ascii_case(word))).flatten())
    }

    /// What the word `said` of the model field `field` names: a row; a repository no row lists, or a directory of the operator's own,
    /// where the table takes them. A cell saved by a picker of before names its repository inside the hub's cache (#319): read as that
    /// repository. The refusal says the word in the table's own words (`name`, `word_names`, the default): no start runs a model the
    /// field does not name.
    pub fn choose(&self, field: &str, said: &str) -> Result<TableChoice<'_>, String> {
        if let Some(model) = self.pick(said) {
            return Ok(TableChoice::Listed(model));
        }
        if self.unlisted_variant.is_none() {
            return Err(format!("Unsupported {} {}: {said}", self.name, self.word_names));
        }
        if said.starts_with(['/', '~', '.']) {
            return Ok(TableChoice::Directory(said.to_string()));
        }
        let repo = Self::repo_in_cache_path(said).unwrap_or(said);
        if let Some(model) = self.pick(repo) {
            return Ok(TableChoice::Listed(model));
        }
        self.unlisted(repo).map(|model| TableChoice::Unlisted(Box::new(model))).ok_or_else(|| {
            format!(
                "{field} {repo}: neither a Hugging Face repository (author/name) nor a directory (/…, ~/…, ./…) — write the repository, as {}",
                self.default
            )
        })
    }

    /// The model of a repository `author/name` no row lists, where the table takes one (`unlisted_variant`): its folder by the library's
    /// rule, its word the repository. None for a table that takes none, and for a word that names no folder of the library.
    pub fn unlisted(&self, repo: &str) -> Option<TableModel> {
        let variant = self.unlisted_variant.as_deref()?;
        let (author, name) = repo.split_once('/')?;
        let folder = TablePlace::folder(name, author, variant)?;
        let place = TablePlace {
            folder,
            repo: Some(repo.to_string()),
            revision: None,
            variant: variant.to_string(),
            rule: self.whole.rule,
            files: Vec::new(),
        };
        Some(TableModel { word: repo.to_string(), label: repo.to_string(), place, companions: Vec::new(), document: Value::Null })
    }

    /// The repository a model field names where it names one inside the hub's cache, as a picker of before stored a cell's model (#319):
    /// `facebook/nllb-200-distilled-600M/snapshots/a3e7…` is `facebook/nllb-200-distilled-600M`. None for any other word: a third part
    /// that is no folder of that cache keeps the word what it was.
    pub fn repo_in_cache_path(said: &str) -> Option<&str> {
        let mut parts = said.splitn(4, '/');
        let (author, name, inside) = (parts.next()?, parts.next()?, parts.next()?);
        Self::CACHE_PARTS.contains(&inside).then(|| said.get(..author.len() + 1 + name.len())).flatten()
    }
}

impl TableModel {
    fn read(row: &Value, rule: WholeRule) -> Result<Self, String> {
        let word = ModelTable::text(row, "word")?.to_string();
        let label = ModelTable::text(row, "label")?.to_string();
        let place = TablePlace::read(row, rule).map_err(|why| format!("{word}: {why}"))?;
        let companions = match row.get("companions") {
            None => Vec::new(),
            Some(said) => said
                .as_array()
                .ok_or_else(|| format!("{word}: companions must be a list of places"))?
                .iter()
                .map(|place| TablePlace::read(place, WholeRule::Files).map_err(|why| format!("{word}: a companion: {why}")))
                .collect::<Result<_, _>>()?,
        };
        Ok(Self { word, label, place, companions, document: row.clone() })
    }

    /// Every folder a start of the model reads, its own first.
    pub fn places(&self) -> impl Iterator<Item = &TablePlace> {
        std::iter::once(&self.place).chain(&self.companions)
    }
}

impl TablePlace {
    fn read(said: &Value, rule: WholeRule) -> Result<Self, String> {
        let (model, author, repo) = match said.get("repo") {
            Some(_) if said.get("model").is_some() || said.get("author").is_some() => {
                return Err("a place says repo, or model and author: not both".to_string());
            }
            Some(_) => {
                let repo = ModelTable::text(said, "repo")?;
                let (author, model) = repo.split_once('/').ok_or("repo must be author/name")?;
                (model, author, Some(repo.to_string()))
            }
            None => (ModelTable::text(said, "model")?, ModelTable::text(said, "author")?, None),
        };
        let revision = match said.get("revision") {
            None => None,
            Some(_) if repo.is_none() => {
                return Err("revision pins a repository: a place of a model and an author names none".to_string());
            }
            Some(commit) => Some(
                commit
                    .as_str()
                    .filter(|commit| Self::commit(commit))
                    .ok_or("revision must be a commit of the hub: 40 hex digits in small letters")?
                    .to_string(),
            ),
        };
        let variant = ModelTable::text(said, "variant")?;
        let folder = Self::folder(model, author, variant).ok_or("a part of the folder is no folder's name")?;
        let files = match said.get("files") {
            None if rule == WholeRule::Files => return Err("files must list what the folder holds".to_string()),
            None => Vec::new(),
            Some(files) => files
                .as_array()
                .filter(|files| !files.is_empty())
                .ok_or("files must be a nonempty list")?
                .iter()
                .map(TableFile::read)
                .collect::<Result<Vec<_>, _>>()?,
        };
        let names: BTreeSet<&str> = files.iter().map(|file| file.name.as_str()).collect();
        if names.len() != files.len() {
            return Err("a file twice in one folder".to_string());
        }
        Ok(Self { folder, repo, revision, variant: variant.to_string(), rule, files })
    }

    /// A commit as the hub names one: 40 hex digits in small letters.
    fn commit(word: &str) -> bool {
        word.len() == 40 && word.bytes().all(|letter| matches!(letter, b'0'..=b'9' | b'a'..=b'f'))
    }

    /// The folder of the library `<model>/<author>/<variant>`, when each part is a folder's name.
    pub fn folder(model: &str, author: &str, variant: &str) -> Option<String> {
        [model, author, variant].into_iter().all(Self::component).then(|| format!("{model}/{author}/{variant}"))
    }

    /// One folder's name as the hub spells a part of an id: a letter or a digit first, then letters, digits, `.`, `_` and `-`.
    fn component(word: &str) -> bool {
        word.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
            && word.bytes().all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, b'.' | b'_' | b'-'))
    }
}

impl TableFile {
    fn read(said: &Value) -> Result<Self, String> {
        let name = ModelTable::text(said, "name")?.to_string();
        if name.starts_with('/')
            || name.contains(['\\', '\0'])
            || name.split('/').any(|part| part.is_empty() || matches!(part, "." | ".."))
        {
            return Err(format!("{name:?} is no path inside its folder"));
        }
        let bytes = match said.get("bytes") {
            None => None,
            Some(size) => Some(
                size.as_u64()
                    .filter(|bytes| *bytes > 0)
                    .ok_or_else(|| format!("{name}: bytes must be a positive whole number"))?,
            ),
        };
        Ok(Self { name, bytes, document: said.clone() })
    }
}

#[cfg(test)]
mod tests;
