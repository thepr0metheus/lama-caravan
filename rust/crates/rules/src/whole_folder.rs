//! What makes a folder of the library one whole model, by the rule a package's table of models names (`whole`, #437): a CTranslate2
//! folder, a transformers checkpoint, or the files the package lists. Nothing here opens a file: a reader says what it found of each name
//! (`FolderLook`), and the rule answers — over a folder of the library, a repository's listing on the hub, or a case of
//! `contract/nllb_folders.json`, whose cases the translator's server reads too (scripts/test_nllb_library.py).

use crate::model_table::{TableFile, TablePlace};
use serde_json::Value;

/// What a reader found at one name of a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoundFile {
    /// Nothing by that name.
    Absent,
    /// A file with bytes in it.
    Whole,
    /// Something by that name that is no file with bytes: an empty file, a folder, a link to nothing.
    Empty,
    /// A link: a folder of the library holds its files itself.
    Foreign,
}

/// A folder as a reader sees it, by the names a rule asks.
pub trait FolderLook {
    /// What lies at `name`, a path from the folder.
    fn file(&self, name: &str) -> FoundFile;
    /// The size of the whole file at `name`; none where the reader cannot say it.
    fn bytes(&self, name: &str) -> Option<u64>;
    /// The text of the file at `name`: the index of a sharded checkpoint.
    fn text(&self, name: &str) -> Option<String>;
}

/// The rule's word in a table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WholeRule {
    /// Every required file, exactly one vocabulary, and every other file of the table's lists whole where it lies.
    CTranslate2,
    /// Every required file, a tokenizer at least, and the first weights transformers would open, whole.
    Transformers,
    /// Every file the package lists for the place, of its size where the package says one.
    Files,
}

impl WholeRule {
    /// Every rule, in the order the format lists them.
    pub const ALL: [Self; 3] = [Self::CTranslate2, Self::Transformers, Self::Files];

    /// The word a table says the rule by.
    pub const fn word(self) -> &'static str {
        match self {
            Self::CTranslate2 => "ctranslate2",
            Self::Transformers => "transformers",
            Self::Files => "files",
        }
    }
}

/// A table's rule and the lists of names it reads (`required`, `vocabulary`, `tokenizer`, `optional`, `weights`).
#[derive(Debug, Clone)]
pub struct WholeFolder {
    /// The rule of a row's own folder. A companion folder is always held to its files (`TablePlace::rule`).
    pub rule: WholeRule,
    required: Vec<String>,
    vocabulary: Vec<String>,
    tokenizer: Vec<String>,
    optional: Vec<String>,
    /// The weights files in the order transformers reads them, each with the word of its format.
    weights: Vec<(String, String)>,
}

impl WholeFolder {
    /// What the index of a sharded weights file is called after it: `pytorch_model.bin.index.json`.
    const INDEX: &'static str = ".index.json";

    /// The rule a table names, with its lists; refused where the rule's lists are missing: a rule with no list would call any folder whole.
    pub(crate) fn read(table: &Value) -> Result<Self, String> {
        let word = table.get("whole").and_then(Value::as_str).unwrap_or_default(); // absent-ok: refused just below, by its word
        let rule = WholeRule::ALL.into_iter().find(|rule| rule.word() == word).ok_or_else(|| {
            let words: Vec<&str> = WholeRule::ALL.iter().map(|rule| rule.word()).collect();
            format!("whole must be one of {}, not {word:?}", words.join(", "))
        })?;
        let list = |key: &str| Self::names(table, key);
        let weights = match table.get("weights") {
            None => Vec::new(),
            Some(said) => said
                .as_object()
                .ok_or("weights must map a file name to the word of its format")?
                .iter()
                .map(|(name, word)| Ok((name.clone(), word.as_str().ok_or("a format of weights must be a word")?.to_string())))
                .collect::<Result<_, String>>()?,
        };
        let whole = Self {
            rule,
            required: list("required")?,
            vocabulary: list("vocabulary")?,
            tokenizer: list("tokenizer")?,
            optional: list("optional")?,
            weights,
        };
        let needs: &[(&str, bool)] = match rule {
            WholeRule::CTranslate2 => &[("required", !whole.required.is_empty()), ("vocabulary", !whole.vocabulary.is_empty())],
            WholeRule::Transformers => &[
                ("required", !whole.required.is_empty()),
                ("tokenizer", !whole.tokenizer.is_empty()),
                ("weights", !whole.weights.is_empty()),
            ],
            WholeRule::Files => &[],
        };
        match needs.iter().find(|(_, said)| !said) {
            Some((key, _)) => Err(format!("the rule {word} reads {key}: a nonempty list")),
            None => Ok(whole),
        }
    }

    fn names(table: &Value, key: &str) -> Result<Vec<String>, String> {
        let Some(said) = table.get(key) else { return Ok(Vec::new()) };
        let names = said.as_array().ok_or_else(|| format!("{key} must be a list of file names"))?;
        names
            .iter()
            .map(|name| name.as_str().map(str::to_string).ok_or_else(|| format!("{key} must be a list of file names")))
            .collect()
    }

    /// The names the folder of `place` loads first, or why it is no whole model: the names of its files by the place's rule.
    pub fn check(&self, place: &TablePlace, look: &impl FolderLook) -> Result<Vec<String>, String> {
        match place.rule {
            WholeRule::Files => Self::listed(&place.files, look),
            WholeRule::CTranslate2 => self.ctranslate2(look),
            WholeRule::Transformers => self.transformers(look),
        }
    }

    /// The words of what lies at `name` where it is not whole.
    fn whole(look: &impl FolderLook, name: &str) -> Result<(), String> {
        match look.file(name) {
            FoundFile::Whole => Ok(()),
            FoundFile::Absent => Err(format!("missing {name}")),
            FoundFile::Empty => Err(format!("empty {name}")),
            FoundFile::Foreign => Err(format!("{name} links outside its folder")),
        }
    }

    fn there(look: &impl FolderLook, name: &str) -> bool {
        look.file(name) != FoundFile::Absent
    }

    /// Names said as alternatives: `a or b`.
    fn either(names: &[String]) -> String {
        names.join(" or ")
    }

    /// Every required file, exactly one vocabulary, and each optional file the folder has, whole: the names the folder loads, in the
    /// table's order.
    fn ctranslate2(&self, look: &impl FolderLook) -> Result<Vec<String>, String> {
        for name in &self.required {
            Self::whole(look, name)?;
        }
        let vocabulary: Vec<&String> = self.vocabulary.iter().filter(|name| Self::there(look, name)).collect();
        let [one] = vocabulary.as_slice() else {
            return Err(match vocabulary.as_slice() {
                [] => format!("no vocabulary: {}", Self::either(&self.vocabulary)),
                many => {
                    format!("one vocabulary, not {}", many.iter().map(|name| name.as_str()).collect::<Vec<_>>().join(" and "))
                }
            });
        };
        let optional: Vec<&String> = self.optional.iter().filter(|name| Self::there(look, name)).collect();
        for name in std::iter::once(*one).chain(optional.iter().copied()) {
            Self::whole(look, name)?;
        }
        Ok(self.required.iter().chain(std::iter::once(*one)).chain(optional).cloned().collect())
    }

    /// Every file the folder reads must be whole: its config, its tokenizer's config, the tokenizers it has — one at least — and an
    /// optional file it has. Its weights are the first file transformers meets in the table's order, each weights file before its index:
    /// the file whole, or the index whole with every shard it names. Whatever lies beside it, a file transformers meets first and cannot
    /// read is no checkpoint: a whole pytorch_model.bin does not save a safetensors index short of a shard, because transformers reads
    /// that index and fails.
    fn transformers(&self, look: &impl FolderLook) -> Result<Vec<String>, String> {
        for name in &self.required {
            Self::whole(look, name)?;
        }
        let tokenizers: Vec<&String> = self.tokenizer.iter().filter(|name| Self::there(look, name)).collect();
        if tokenizers.is_empty() {
            return Err(format!("no tokenizer: {}", Self::either(&self.tokenizer)));
        }
        for name in tokenizers.into_iter().chain(self.optional.iter().filter(|name| Self::there(look, name))) {
            Self::whole(look, name)?;
        }
        for (name, _) in &self.weights {
            if Self::there(look, name) {
                Self::whole(look, name)?;
                return Ok(vec![name.clone()]);
            }
            let index = format!("{name}{}", Self::INDEX);
            if Self::there(look, &index) {
                Self::whole(look, &index)?;
                let named = look
                    .text(&index)
                    .and_then(|text| Self::shards_of(&text))
                    .ok_or_else(|| format!("{index} names no shards"))?;
                for shard in &named {
                    Self::whole(look, shard)?;
                }
                return Ok(std::iter::once(index).chain(named).collect());
            }
        }
        let weights: Vec<String> = self.weights.iter().map(|(name, _)| name.clone()).collect();
        Err(format!("no weights: {}", Self::either(&weights)))
    }

    /// Every file the package lists, whole, and of its size where it says one.
    fn listed(files: &[TableFile], look: &impl FolderLook) -> Result<Vec<String>, String> {
        for file in files {
            let name = &file.name;
            match (look.file(name), file.bytes) {
                (FoundFile::Absent, _) => return Err(format!("{name} is missing")),
                (FoundFile::Foreign, _) => return Err(format!("{name} links outside its folder")),
                (FoundFile::Whole, Some(bytes)) if look.bytes(name) != Some(bytes) => {
                    return Err(format!("{name} must be a file of {bytes} bytes"));
                }
                (FoundFile::Empty, Some(bytes)) => return Err(format!("{name} must be a file of {bytes} bytes")),
                (FoundFile::Empty, None) => return Err(format!("empty {name}")),
                (FoundFile::Whole, _) => {}
            }
        }
        Ok(files.iter().map(|file| file.name.clone()).collect())
    }

    /// Whether the folder of `place` reads `name` beside the names it loads first (`check`): the names of the rule's lists, or the
    /// package's files of the place. What /hf downloads of a repository the table lists.
    pub fn reads(&self, place: &TablePlace, name: &str, loads: &[String]) -> bool {
        match place.rule {
            WholeRule::Files => place.files.iter().any(|file| file.name == name),
            WholeRule::CTranslate2 | WholeRule::Transformers => {
                [&self.required, &self.vocabulary, &self.tokenizer, &self.optional]
                    .into_iter()
                    .flatten()
                    .any(|listed| listed == name)
                    || loads.iter().any(|loaded| loaded == name)
            }
        }
    }

    /// The word of the format the folder's weights are in: CTranslate2's own, or the table's word for the weights file transformers
    /// loads, or is the index of. None for a folder of listed files: the package names no format of them.
    pub fn format(&self, loads: &[String]) -> Option<&str> {
        match self.rule {
            WholeRule::CTranslate2 => Some("CTranslate2"),
            WholeRule::Transformers => {
                let first = loads.first()?;
                let weights = self.weights.iter().find(|(name, _)| first == name || *first == format!("{name}{}", Self::INDEX));
                weights.map(|(_, word)| word.as_str())
            }
            WholeRule::Files => None,
        }
    }

    /// The shards an index's text names: the files of its `weight_map`, each once, in the order of their names. None for a text that is
    /// no index, an index that names no file, or one that names a file outside its own folder.
    pub fn shards_of(text: &str) -> Option<Vec<String>> {
        let doc: Value = serde_json::from_str(text).ok()?;
        let mut names: Vec<String> = Vec::new();
        for said in doc.get("weight_map")?.as_object()?.values() {
            let name = said.as_str()?;
            if name.is_empty() || name.contains(['/', '\\']) || matches!(name, "." | "..") {
                return None;
            }
            if !names.iter().any(|held| held == name) {
                names.push(name.to_string());
            }
        }
        names.sort();
        (!names.is_empty()).then_some(names)
    }
}

#[cfg(test)]
mod tests;
