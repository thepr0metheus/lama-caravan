//! How a package's model and model-file arguments are written in the line.

use super::super::{BuildFields, FolderRule, HubCache, MODELS_ROOT};
use super::{Hole, Said, Stand, StartLine};
use crate::models::model_tables::{ModelTables, TablePick};
use rules::{AppError, PyRepr, ShellWord};

impl StartLine {
    /// `{model}` reads the declared model field: a word of its package's table names a folder of the library (`ModelTables`, #437);
    /// other fields take the package's folder rule or the value of its closed set (`models.choices`).
    pub(super) fn model(&self, stand: Stand, config: &BuildFields) -> Result<Option<Said>, AppError> {
        let Some(field) = self.row.model_field else { return Ok(None) };
        if !self.row.model_choices.is_empty() {
            return self.hole(Hole::Field(field, None), stand, config);
        }
        if let Some(pick) = self.table_pick(config)? {
            let text = match pick {
                TablePick::Library(model) => Self::path(field, model.folder(), stand)?,
                TablePick::Directory(directory) => Self::word(field, &directory, stand)?,
            };
            return Ok(Some(Said { text, field: None }));
        }
        let picked = config.word_named(field);
        if picked.is_empty() {
            return Ok(None);
        }
        let folder = self.folder(field, &picked)?;
        Ok(Some(Said { text: Self::path(field, &folder, stand)?, field: None }))
    }

    /// The model `picked` in `field`, by the package's rule (`start.folder_rule`): the file itself, or the folder two steps above it.
    pub(super) fn folder(&self, field: &str, picked: &str) -> Result<String, AppError> {
        let picked = picked.trim_end_matches('/');
        if self.texts.folder_rule == FolderRule::Picked {
            return Ok(picked.to_string());
        }
        let mut folder = picked;
        for _ in 0..2 {
            folder = folder.rsplit_once('/').map_or("", |(head, _)| head);
        }
        if folder.is_empty() {
            return Err(AppError::new(format!(
                "{field} of a {} cell must be a file of a library model laid out as <model>/<author>/<variant>/<file>, not {}",
                self.display_name().unwrap_or(self.row.id), // absent-ok: unnamed starts use their package id in refusals
                PyRepr::of(picked)
            )));
        }
        Ok(folder.to_string())
    }

    /// Whether its model field takes the words of its package's table (#437): a runner of a closed set (`models.choices`) holds one of
    /// its words as it is, table or none.
    pub(super) fn tabled(&self) -> bool {
        self.row.table.is_some() && self.row.model_choices.is_empty()
    }

    /// What the model field names in `config` by its package's table; none for a runner whose field takes no word of a table (`tabled`).
    /// A refusal in the table's words for a word it does not take.
    pub(super) fn table_pick(&self, config: &BuildFields) -> Result<Option<TablePick>, AppError> {
        if !self.tabled() {
            return Ok(None);
        }
        ModelTables::choose(&self.row, config)
    }

    /// Whether a field's value is a path of the library: the model's field, but for one of a closed set or of a table, and the model's
    /// files.
    pub(super) fn is_path(&self, field: &str) -> bool {
        if self.row.model_field == Some(field) && self.tabled() {
            return false;
        }
        (self.row.model_field == Some(field) && self.row.model_choices.is_empty()) || self.row.model_files.contains(&field)
    }

    /// A path of the library as a text at `stand` says it: a place of the library under the root the scout exports (`MODELS_ROOT`), and
    /// a path from `/` as it is; a word of the shell quoted, a value of a variable in its double quotes.
    pub(super) fn path(field: &str, path: &str, stand: Stand) -> Result<String, AppError> {
        let path = path.trim_end_matches('/');
        // A saved home-relative path names the scout's home. Only expand the prefix, and quote the rest as a literal path.
        if let Some(rest) = path.strip_prefix("$HOME/").or_else(|| path.strip_prefix("${HOME}/")) {
            return Ok(match stand {
                Stand::Shell => format!("\"$HOME\"/{}", ShellWord::quote(rest)),
                Stand::Value => format!("$HOME/{}", Self::word(field, rest, stand)?),
            });
        }
        let (root, rest) = match path.strip_prefix(MODELS_ROOT) {
            Some(place) => (true, place),
            None => (!path.starts_with('/'), path),
        };
        Ok(match (stand, root) {
            (Stand::Shell, true) => format!("{MODELS_ROOT}{}", ShellWord::quote(rest)),
            (Stand::Shell, false) => ShellWord::quote(rest),
            (Stand::Value, true) => format!("{}/{}", HubCache::root(), Self::word(field, rest, stand)?),
            (Stand::Value, false) => Self::word(field, rest, stand)?,
        })
    }
}
