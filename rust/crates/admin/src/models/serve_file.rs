//! A model's file given to a scout, whole or a part of it: the copy of a cache and the reads of a machine that keeps none come here. The
//! bytes go as `web::FileStream` sends a file; what is decided here is which file a path may name. A scout that holds a copy and looks for
//! room asks the same door what the copy may do (`copyBytes`, issue #763): `MachineCopy` says it, beside the file or in place of it.

use super::checkpoints::ModelCheckpoints;
use super::model_list::ModelList;
use super::unpaired::MachineCopy;
use super::walk::Resolved;
use crate::web::{Exchange, FileStream};
use rules::{AppError, Coerce, CopiesProbe};
use std::fs::File;
use std::path::PathBuf;

impl ModelCheckpoints<'_> {
    /// The file of `rel` in a library, as this host reads it. Only what a look at the libraries found: `rel` is a key here, and leads nowhere else.
    /// `wait`: they are looked at first when the last look is old, or there was none since this controller started.
    fn in_a_library(&self, rel: &str, wait: bool) -> Option<PathBuf> {
        let models_dir = self.app.models_dir();
        let found = ModelList::locations(self.app, wait).locate(rel, &models_dir.to_string_lossy())?;
        found.in_library().then(|| PathBuf::from(found.path)).filter(|path| path.is_file())
    }

    /// Streams a model file to the requesting scout: of the models folder or of a library, so that a machine needs no mount of its own.
    pub fn serve_file(&self, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let rel = Coerce::strip(&h.parsed.param_or("path", "")).to_string();
        let empty_answer = |h: &mut Exchange<'_>, status: u16| h.start(status, &[("Content-Length", "0".to_string())]);
        if rel.is_empty() {
            empty_answer(h, 400);
            return Ok(());
        }
        let models_dir = self.app.models_dir();
        let base = std::fs::canonicalize(&models_dir).unwrap_or_else(|_| models_dir.clone());
        let target = Resolved::under(&base, &rel);
        if !target.starts_with(&base) {
            empty_answer(h, 403);
            return Ok(());
        }
        let copy = MachineCopy::asked(self.app, &h.parsed, &rel)?;
        // The libraries' lists name no file that lies there for a moment: they are read through for it.
        let wait = copy.is_some() && !CopiesProbe::is(&rel);
        let Some(target) = Some(target).filter(|target| target.is_file()).or_else(|| self.in_a_library(&rel, wait)) else {
            match copy {
                Some(copy) => h.send_json(&copy.alone(), 404),
                None => empty_answer(h, 404),
            }
            return Ok(());
        };
        // Opened once: what is said of the file and what is sent of it are of the same one.
        let opened = File::open(&target).and_then(|file| {
            let (lies, said) = match copy {
                Some(copy) => copy.heads(&file, &target)?,
                // absent-ok: who asks for the file alone is told nothing of a copy.
                None => (file.metadata()?, Vec::new()),
            };
            Ok((file, lies, said))
        });
        let (file, lies, said) = opened.map_err(|error| AppError::with_status(error.to_string(), 500))?;
        FileStream::send(h, file, &lies, &target, said)
    }
}
