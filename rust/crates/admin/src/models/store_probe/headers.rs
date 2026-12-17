//! The headers of the files the pass asked for, read in the child: headers only, never the tensors.
//!
//! A file of the models folder is read by the controller's own reader (`models/headers.rs`); a file of a library is read here, by the same
//! lines, because the controller must not open a file of a share (`models/library_headers.rs`). The child says what each file answered,
//! one by one, so a share that stops in the middle of a pass still gives what was read before it stopped.

use super::*;
use crate::models::headers::ModelHeader;

impl StoreProbeChild {
    /// The headers of the files the parent listed, one by one: only a header is read, never the tensors — which is what lets a whole file be
    /// told from one cut short without moving its bytes over the share (`GgufHeader`). Answering file by file, and not one answer for the
    /// chunk, is what lets a share that stops in the middle of a pass still give what was read before it stopped.
    ///
    /// `read` is `[[path, the size it was asked by, what the header said]]`; `silent` names the files whose header said nothing — an answer, and
    /// the pass keeps it, so the same junk file is not read again. `other` names the files that are no longer the ones that were listed
    /// (`[[path, the size the disk says]]`) and says nothing of their headers: the listing notices and asks again by the new size. `refused`
    /// names the paths that are not the store's, or are no longer there.
    pub(super) fn headers(&self) -> Value {
        let root = Path::new(&self.root);
        let (mut read, mut silent, mut other, mut refused) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for asked in self.args.get("files").and_then(Value::as_array).into_iter().flatten() {
            let (rel, size) = (Coerce::text(asked.get(0)), Coerce::whole(asked.get(1)));
            let Some(path) = Self::under(root, &rel) else {
                refused.push(json!([rel, "not a file of this store"]));
                continue;
            };
            // The file may have gone or been rewritten since the look that listed it; the header of a file that is no longer there is nobody's
            // fact, and the facts of a file that is no longer the one that was listed would be kept under a size no row shows: both are said,
            // and the next look asks again by the size it sees.
            let Ok(disk) = std::fs::metadata(&path) else {
                refused.push(json!([rel, "no file"]));
                continue;
            };
            if disk.size() as i64 != size {
                other.push(json!([rel, disk.size()]));
                continue;
            }
            let facts = ModelHeader::read(&path);
            if facts.is_empty() {
                silent.push(rel);
            } else {
                // The size the parent asked by is the one the answer carries back: it is the size its listing knows the file by, and the answer
                // is remembered under it.
                read.push(json!([rel, size, ModelHeader::runtime_meta(&facts)]));
            }
        }
        json!({"ok": true, "exists": true, "read": read, "silent": silent, "other": other, "refused": refused})
    }

    /// The file under the store's root a listed path means; none for a path that climbs out of it, or is absolute, or names nothing.
    fn under(root: &Path, rel: &str) -> Option<PathBuf> {
        if rel.is_empty() || rel.starts_with('/') {
            return None;
        }
        let parts: Vec<&str> = rel.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
        if parts.is_empty() || parts.contains(&"..") {
            return None;
        }
        Some(parts.iter().fold(root.to_path_buf(), |mut path, part| {
            path.push(part);
            path
        }))
    }
}
