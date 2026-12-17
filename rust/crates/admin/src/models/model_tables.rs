//! The packages' tables of models (`models.table`, #437; docs/engine-packages.md «Таблица моделей») over this controller's library: the
//! folder a table names and whose it is, what a cell's model field picks and the folders a start hands its scout, which words are whole
//! on this disk, and the rows the pickers, a trial and the clean-up read. One reading for every package, and no engine named: a runner's
//! table is the one its package declares. What a table says is `rules::model_table`, what makes a folder whole `rules::whole_folder`;
//! the files are read off the disk here (`DiskFolder`).
//!
//! It replaced a class for each table — whisper's sizes, NLLB's checkpoints, Moonshine's languages — and a kind of speech model that named
//! the three: a Moonshine language's folder was then no folder of the library's walk, and a runner of a closed set of words read no table.

mod disk;
#[cfg(test)]
mod tests;

pub use disk::DiskFolder;

use crate::common::artifacts::ModelArtifacts;
use crate::domain::build_fields::BuildFields;
use crate::domain::runner::{RunnerRegistry, RunnerRow};
use rules::model_table::{ModelTable, TableChoice, TableModel, TablePlace};
use rules::whole_folder::WholeRule;
use rules::{AppError, Coerce, StorePath, TableFolders};
use serde_json::{Map, Value, json};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// The tables of the registry's runners.
pub(crate) struct ModelTables<'a> {
    registry: &'a RunnerRegistry,
}

/// A folder of the library a table names: the runner whose table it is, and the word of its field that reads the folder.
pub(crate) struct TableFolder<'a> {
    /// The runner whose table names it.
    pub(crate) row: &'a RunnerRow,
    table: &'static ModelTable,
    model: &'static TableModel,
    place: &'static TablePlace,
}

/// What a cell's model field names, by its runner's table.
pub(crate) enum TablePick {
    /// A model of the library: a row of the table, or a repository no row lists.
    Library(Box<TableSelection>),
    /// A directory of the operator's own, as the field says it: the cell reads it as it is.
    Directory(String),
}

/// A model of a table whose runner's field names a file of its folder, not a word (`Runner::field_file`): a Qwen4-35B-A3B build by its
/// `.strata` file (#546). The library lists it by that file (#554).
pub(crate) struct FieldFile {
    /// The runner whose table names it.
    pub(crate) runner: &'static str,
    /// Its word of the table.
    pub(crate) word: &'static str,
    /// Its folder of the library, from the library's root.
    pub(crate) folder: &'static str,
    /// The file its runner's field names, from the library's root.
    pub(crate) path: String,
}

/// A model of the library a table names, with the runner it is for.
pub(crate) struct TableSelection {
    id: &'static str,
    table: &'static ModelTable,
    model: Cow<'static, TableModel>,
}

impl<'a> ModelTables<'a> {
    /// The kind of every folder a table names, in a row of the library's listings (`kind`), whatever runner's table it is: the row says the
    /// runner and the word beside it (`runner`, `word`). Until #438 the kind was the runner's id, a word of the same field as `safetensors`
    /// and `hf-cache`.
    pub(crate) const KIND: &'static str = "table";

    /// The tables of `registry`.
    pub(crate) fn new(registry: &'a RunnerRegistry) -> Self {
        Self { registry }
    }

    /// Every folder of every row of every table, its companions' among them, with its runner: the table of the library's folders each
    /// runner reads (`Runner::library_table`), its package's or the one it carries beside it (#529).
    fn places(&self) -> impl Iterator<Item = TableFolder<'a>> + 'a {
        self.registry.all().filter_map(|runner| Some((runner.row(), runner.library_table()?))).flat_map(|(row, table)| {
            table.rows.iter().flat_map(move |model| model.places().map(move |place| TableFolder { row, table, model, place }))
        })
    }

    /// The folders the tables name, each of the kind `table` (`KIND`): what a walk of the library is told (`rules::TableFolders`), so that
    /// it names such a folder one model, whatever it holds — a CTranslate2 folder, a recognizer's `.ort` files, a folder of weights in
    /// folders of their own. Whose it is, `at` says.
    pub(crate) fn folders(&self) -> TableFolders {
        TableFolders::of(self.places().map(|folder| (folder.place.folder.clone(), Self::KIND.to_string())))
    }

    /// Every model folder under `root`, as the library's walk names it (`ModelArtifacts::dirs`) told the folders the tables name.
    pub(crate) fn dirs(&self, root: &Path) -> Vec<(String, String)> {
        ModelArtifacts::dirs(root, &self.folders())
    }

    /// The table's folder at `path` of the library; none for a path no table names.
    pub(crate) fn at(&self, path: &str) -> Option<TableFolder<'a>> {
        self.places().find(|folder| folder.place.folder == path)
    }

    /// Whether a table's folder of the library holds the file at `path`, at any depth: such a file is a part of its folder's model and
    /// never one of its own — a Qwen4 build's PLE table is a GGUF (#529), and the clean-up weighs the folder whole.
    pub(crate) fn hold(&self, path: &str) -> bool {
        self.holding(path).is_some()
    }

    /// The table's folder of the library that holds the file at `path`, at any depth (`hold`): a saved cell that names the file — a
    /// Qwen4 build's `.strata` file, #546 — names the folder's model, whole.
    pub(crate) fn holding(&self, path: &str) -> Option<String> {
        self.places().find(|folder| StorePath::lies_in(path, &folder.place.folder)).map(|folder| folder.place.folder.clone())
    }

    /// The models of the tables whose runner's field names a file of the model's folder (`Runner::field_file`), each whose every folder
    /// is whole in the library at `root`, by its table's rule: what the library lists by that file (#554). A model of a folder short
    /// of a file, or of a file of another size, is none: a start of it would be refused.
    pub(crate) fn field_files(&self, root: &Path) -> Vec<FieldFile> {
        let mut out = Vec::new();
        for (runner, table) in self.registry.all().filter_map(|runner| Some((runner, runner.library_table()?))) {
            let id = runner.row().id;
            for model in &table.rows {
                let Some(path) = runner.field_file(model) else { continue };
                if TableSelection::listed(id, table, model).whole_in(root) {
                    out.push(FieldFile { runner: id, word: &model.word, folder: &model.place.folder, path });
                }
            }
        }
        out
    }

    /// The table that finds its model by a folder a rename from `from` to `to` would move or take: the folder lies in one of the paths,
    /// or a path lies in it — whether or not this library holds it.
    pub(crate) fn touched_by(&self, from: &str, to: &str) -> Option<&'static ModelTable> {
        let touches =
            |folder: &str| [from, to].iter().any(|path| StorePath::lies_in(folder, path) || StorePath::lies_in(path, folder));
        self.places().find(|folder| touches(&folder.place.folder)).map(|folder| folder.table)
    }

    /// The words of each runner's table whose folders are whole in the library at `root`, by the runner's id: what the cell form's
    /// picker says is here (`onDisk` of /api/state). A machine may hold more of its own.
    pub(crate) fn on_disk(&self, root: &Path) -> Map<String, Value> {
        let tabled = self.registry.all().filter(|runner| runner.row().table.is_some());
        tabled.map(|runner| (runner.row().id.to_string(), json!(Self::available(runner.row(), root)))).collect()
    }

    /// What the model field of `row` names in `config`, by its table; none for a runner of no table. A refusal in the table's words for
    /// a word it does not take (`ModelTable::choose`): no start runs a model the field does not name.
    pub(crate) fn choose(row: &RunnerRow, config: &BuildFields) -> Result<Option<TablePick>, AppError> {
        let (Some(asset), Some(field)) = (row.table, row.model_field) else { return Ok(None) };
        let table = asset.models;
        let said = config.word_named(field);
        let library = |model| TablePick::Library(Box::new(TableSelection { id: row.id, table, model }));
        let pick = match table.choose(field, &said).map_err(AppError::new)? {
            TableChoice::Listed(model) => library(Cow::Borrowed(model)),
            TableChoice::Unlisted(model) => library(Cow::Owned(*model)),
            TableChoice::Directory(directory) => TablePick::Directory(directory),
        };
        Ok(Some(pick))
    }

    /// The model of the library `config` picks for `row`; none where it picks a directory, or a word the table refuses.
    pub(crate) fn of(row: &RunnerRow, config: &BuildFields) -> Option<TableSelection> {
        match Self::choose(row, config).ok()?? {
            TablePick::Library(selection) => Some(*selection),
            TablePick::Directory(_) => None,
        }
    }

    /// The word the model field of `row` holds in `config`, as a cell is labelled by it: the table's word, the default's for an empty
    /// field, or the field's own where the table refuses it; none for a runner of no table.
    pub(crate) fn word(row: &RunnerRow, config: &BuildFields) -> Option<String> {
        let field = row.model_field?;
        row.table?;
        Some(match Self::choose(row, config) {
            Ok(Some(pick)) => pick.word().to_string(),
            _ => config.word_named(field),
        })
    }

    /// The table of `row` as a page reads it (`table` of a runner's row, #437): its name, its default, whether a word is read in any
    /// case, the variant of a repository no row lists where it takes one, and each word with its label, its folder and its repository.
    pub(crate) fn picker(row: &RunnerRow) -> Option<Value> {
        let table = row.table?.models;
        let rows: Vec<Value> = table
            .rows
            .iter()
            .map(|model| {
                let mut out = json!({"word": model.word, "label": model.label, "path": model.place.folder});
                if let Some(repo) = &model.place.repo {
                    Coerce::put(&mut out, "repo", json!(repo));
                }
                out
            })
            .collect();
        let mut out = json!({"name": table.name, "default": table.default, "anyCase": table.any_case, "rows": rows});
        if let Some(variant) = &table.unlisted_variant {
            Coerce::put(&mut out, "unlistedVariant", json!(variant));
        }
        Some(out)
    }

    /// The words of the table of `row` whose every folder is whole in the library at `root`.
    pub(crate) fn available(row: &RunnerRow, root: &Path) -> Vec<String> {
        let Some(asset) = row.table else { return Vec::new() };
        let whole = |model: &&'static TableModel| TableSelection::listed(row.id, asset.models, model).whole_in(root);
        asset.models.rows.iter().filter(whole).map(|model| model.word.clone()).collect()
    }

    /// The rows a trial of `row` picks its model from (#223, #351, #437): each word of its table whose folders are whole in the library,
    /// as a row of the library with its runner and its word; none for a runner of no table. The words of why there is none: a trial
    /// downloads none.
    pub(crate) fn trial_rows(row: &RunnerRow, root: &Path) -> Option<Result<Vec<Value>, String>> {
        let table = row.table?.models;
        let (mut rows, mut flaws) = (Vec::new(), Vec::new());
        for model in &table.rows {
            let selection = TableSelection::listed(row.id, table, model);
            let folder = root.join(selection.folder());
            match selection.offer(root) {
                Ok(Some(_)) => {
                    let (size, _) = ModelArtifacts::folder_weight(&folder);
                    let kind = row.artifacts.first();
                    rows.push(
                        json!({"path": selection.folder(), "kind": kind, "size": size, "runner": row.id, "word": model.word}),
                    );
                }
                Ok(None) => flaws.push(format!("{}: {} is missing", model.word, folder.display())),
                Err(error) => flaws.push(error.message),
            }
        }
        Some(if rows.is_empty() {
            let kinds = row.artifacts.join(", ");
            Err(format!("no trial model for {kinds} in the library: {}; a trial downloads none", flaws.join("; ")))
        } else {
            Ok(rows)
        })
    }
}

impl TableFolder<'_> {
    /// The word of its runner's field that reads it.
    pub(crate) fn word(&self) -> &str {
        &self.model.word
    }

    /// The rule that says it is whole: its table's, for a row's own folder; the files rule for a companion.
    pub(crate) fn rule(&self) -> WholeRule {
        self.place.rule
    }

    /// The format of its weights as a row of the library says it: CTranslate2's own, or a transformers checkpoint's weights where the
    /// folder is whole; none for a folder of listed files, and for a checkpoint that is not whole, which loads nothing.
    pub(crate) fn format(&self, root: &Path) -> Option<String> {
        let loads = match self.place.rule {
            WholeRule::Files => return None,
            WholeRule::CTranslate2 => Vec::new(),
            WholeRule::Transformers => {
                self.table.whole.check(self.place, &DiskFolder::at(&root.join(&self.place.folder))).ok()?
            }
        };
        self.table.whole.format(&loads).map(str::to_string)
    }
}

impl TablePick {
    /// What the field holds for it: the table's word, a repository, or the directory as the field says it.
    pub(crate) fn word(&self) -> &str {
        match self {
            Self::Library(selection) => selection.word(),
            Self::Directory(directory) => directory,
        }
    }
}

impl TableSelection {
    fn listed(id: &'static str, table: &'static ModelTable, model: &'static TableModel) -> Self {
        Self { id, table, model: Cow::Borrowed(model) }
    }

    /// What its runner's field holds for it.
    pub(crate) fn word(&self) -> &str {
        &self.model.word
    }

    /// Its own folder, from the library's root.
    pub(crate) fn folder(&self) -> &str {
        &self.model.place.folder
    }

    /// Every folder a start of it reads, its own first.
    pub(crate) fn places(&self) -> impl Iterator<Item = &str> {
        self.model.places().map(|place| place.folder.as_str())
    }

    /// Whether every folder it reads is whole in the library at `root` (`offer`): a word the picker says is here, a model the library
    /// lists by the file its runner's field names.
    fn whole_in(&self, root: &Path) -> bool {
        self.offer(root).is_ok_and(|paths| paths.is_some())
    }

    /// Every folder it reads, each whole, for a start to hand its scout: (its folder of the library, its path here). None where this
    /// library lacks one of them: the cell then reads its machine's own, or refuses in words that name the download — no cache of before
    /// stands in (#436). A refusal (409) for a folder that is here and a start cannot read.
    pub(crate) fn offer(&self, root: &Path) -> Result<Option<Vec<(String, PathBuf)>>, AppError> {
        let mut paths = Vec::new();
        for place in self.model.places() {
            match self.offer_place(root, place)? {
                Some(path) => paths.push((place.folder.clone(), path)),
                None => return Ok(None),
            }
        }
        Ok(Some(paths))
    }

    fn offer_place(&self, root: &Path, place: &TablePlace) -> Result<Option<PathBuf>, AppError> {
        let folder = root.join(&place.folder);
        if std::fs::symlink_metadata(&folder).is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound) {
            return Ok(None);
        }
        let read = DiskFolder::in_library(root, &place.folder).and_then(|look| self.table.whole.check(place, &look));
        match read {
            Ok(_) => Ok(Some(folder)),
            Err(why) => Err(AppError::with_status(self.refusal(place, &folder, &why), 409)),
        }
    }

    /// Why a start cannot read `folder`, in the words of its place's rule: a CTranslate2 folder and a checkpoint name the download to
    /// check, a folder of listed files the file that is not whole.
    fn refusal(&self, place: &TablePlace, folder: &Path, why: &str) -> String {
        let (name, shown) = (&self.table.name, folder.display());
        match place.rule {
            WholeRule::CTranslate2 => {
                format!("{name} model folder is incomplete or conflicting: {shown}. Check the CTranslate2 download in /hf.")
            }
            WholeRule::Transformers => {
                format!("{name} checkpoint {shown} cannot be read: {why}. Download {} again in /hf.", self.word())
            }
            WholeRule::Files => format!("{} {}: library folder {shown}: {why}", self.id, self.word()),
        }
    }
}
