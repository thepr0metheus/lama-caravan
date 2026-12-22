//! The versions of engines on this machine, each in a folder of its own, `~/engines/<id>/<version>`, with its mark (issue #222,
//! docs/engine-packages.md): what the scout lists in every report, and removes one by one, its folder and nothing else, never while a cell
//! or a trial runs on it. The scout installs none since 2.80.0 (#715): an agent installs a version by the words of the window «Поставить
//! движок» (#714) and writes its mark; the scout's install, its look at a repository before a package was added by link (#224) and the
//! caravan's copy of a version on the NAS (#225) are gone, their doors with them.

mod shelf;
#[cfg(test)]
mod tests;

pub use shelf::{EngineShelf, MarkState};

use crate::errors::{AppError, OsWords};
use crate::ticking::Ticking;
use rules::EngineFolder;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// A running cell, as a removal weighs it: its name, its model, the command lines of its processes.
#[derive(Debug, Clone)]
pub struct RunningCell {
    /// Its name, `c…`.
    pub id: String,
    /// Its model's file, for the words.
    pub model: String,
    /// The command lines of its process and of what that started.
    pub command_lines: Vec<String>,
}

impl RunningCell {
    /// The running cells of `views`, as the cells' table draws them: each by its name, its model's file, and the command lines of its
    /// process and of what that started, which `command_line` reads by pid.
    pub fn of_views(views: &[Value], command_line: impl Fn(i64) -> String) -> Vec<Self> {
        let running = views.iter().filter(|view| view.get("running") == Some(&Value::Bool(true)));
        running
            .map(|view| {
                let pid = view.get("pid").and_then(Value::as_i64).into_iter();
                let children = view.get("pids").and_then(Value::as_array).into_iter().flatten();
                let pids: Vec<i64> = pid.chain(children.filter_map(Value::as_i64)).collect();
                let model = view.get("modelPath").and_then(Value::as_str).map(Path::new).and_then(Path::file_name);
                Self {
                    id: rules::Coerce::text(view.get("id")),
                    model: model.map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
                    command_lines: pids.into_iter().map(&command_line).collect(),
                }
            })
            .collect()
    }

    /// Whether a command line of it names the folder or a path inside it — a server started from it, its venv's Python, a library
    /// path in a `--flag=…` or a `PATH`-like list: such a cell runs on the version.
    pub fn runs_in(&self, folder: &Path) -> bool {
        let folder = folder.display().to_string();
        let inside = format!("{folder}/");
        self.command_lines.iter().any(|line| {
            line.split(|letter: char| letter.is_whitespace() || matches!(letter, '=' | ':' | '"' | '\'' | ','))
                .any(|word| word == folder || word.starts_with(&inside))
        })
    }
}

/// The versions of this machine.
pub struct EngineInstalls {
    shelf: Arc<EngineShelf>,
    /// Held through a removal: two requests never act on one folder at once.
    acting: Mutex<()>,
}

impl EngineInstalls {
    /// The versions under `root`, `~/engines`.
    pub fn new(root: &Path) -> Self {
        Self { shelf: Arc::new(EngineShelf::new(root.to_path_buf())), acting: Mutex::new(()) }
    }

    /// Removes the folder of `engine`'s `version` and nothing else. Refused: words that name no folder (400), no such version here (404),
    /// a folder that is not the installer's, its trial running (`trying`, the tag of the trial that runs), a cell of `running` on it (409,
    /// by its name).
    pub fn uninstall(
        &self,
        engine: &str,
        version: &str,
        running: &[RunningCell],
        trying: Option<&str>,
    ) -> Result<Value, AppError> {
        if !EngineFolder::holds(engine) || !EngineFolder::holds(version) {
            return Err(AppError::new(format!("engine and version name an install: {engine:?}, {version:?}")));
        }
        let tag = format!("{engine}@{version}");
        let _acting = self.acting.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = self.shelf.folder(engine, version);
        if EngineShelf::mark(&folder).is_none() {
            return Err(if folder.exists() {
                AppError::with_status(format!("{} is not the installer's: it is not removed here", folder.display()), 409)
            } else {
                AppError::with_status(format!("no install of {tag} on this machine"), 404)
            });
        }
        if trying == Some(tag.as_str()) {
            return Err(AppError::with_status(format!("the trial of {tag} is running: it ends first"), 409));
        }
        if let Some(cell) = running.iter().find(|cell| cell.runs_in(&folder)) {
            let model = if cell.model.is_empty() { String::new() } else { format!(" ({})", cell.model) };
            return Err(AppError::with_status(format!("the cell {}{model} runs on {tag}: stop it first", cell.id), 409));
        }
        fs::remove_dir_all(&folder).map_err(|error| Self::unwritable(&folder, &error))?;
        self.look();
        Ok(
            json!({"ok": true, "engine": engine, "version": version, "removed": folder.display().to_string(), "installed": self.installed()}),
        )
    }

    fn unwritable(folder: &Path, error: &std::io::Error) -> AppError {
        AppError::with_status(format!("{}: {}", folder.display(), OsWords::of(error)), 500)
    }

    /// How often the watch looks again: the sizes of the folders move while their cells write beside them.
    pub const LOOK_EVERY: Duration = Duration::from_secs(300);

    /// Its watch, on a thread of its own: the folders looked at again every `every` (`LOOK_EVERY`). The first look was the scout's
    /// start's (`Scout::new`), before its first report, so the watch's first pass looks at nothing.
    pub fn watch(installs: &Arc<Self>, every: Duration) {
        let installs = Arc::clone(installs);
        let mut started = true;
        Ticking::in_background("engine-installs", every, move || {
            if !std::mem::take(&mut started) {
                installs.look();
            }
        });
    }

    /// Looks at the folders again.
    pub fn look(&self) {
        self.shelf.look();
    }

    /// What the report says of the versions: every one with a mark, `null` before the first look.
    pub fn installed(&self) -> Value {
        self.shelf.listing()
    }

    /// The shelf: what a trial reads a version's folder and its mark off.
    pub fn shelf(&self) -> Arc<EngineShelf> {
        Arc::clone(&self.shelf)
    }
}
