//! A folder made a library: the mark that everyone knows it by is written into it, once.

use super::{MARKER_NAME, StoreProbeChild};
use rules::{Coerce, PythonJson};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;

impl StoreProbeChild {
    /// Marks the folder as a library, or says why not; `found`: the mark it has already, which is kept as it is.
    pub(super) fn claim(&self, found: Option<Value>, mounted: bool) -> Value {
        // Whatever the operator agreed to: the machine whose folder that is deletes copies.
        if let Some(copies) = self.folder_of_copies() {
            return json!({"ok": true, "exists": true, "refused": "copies", "folder": copies.to_string_lossy()});
        }
        if let Some(found) = found {
            return json!({"ok": true, "exists": true, "adopted": true, "marker": found});
        }
        if !mounted && !Coerce::truthy(self.args.get("force")) {
            return json!({"ok": true, "exists": true, "refused": "not-a-mount"});
        }
        let doc = json!({"id": self.args.get("id"), "name": Coerce::text(self.args.get("name")), "role": "library", "createdAt": self.now, "tool": "lama-caravan"});
        let mark = self.mark_path();
        let temporary = mark.with_file_name(format!("{MARKER_NAME}.tmp"));
        let text = PythonJson::indented(&doc) + "\n";
        let written = std::fs::File::create(&temporary).and_then(|mut file| {
            use std::io::Write;
            file.write_all(text.as_bytes())?;
            file.sync_all()
        });
        if let Err(error) = written.and_then(|()| std::fs::rename(&temporary, &mark)) {
            return json!({"ok": true, "exists": true, "refused": "not-writable", "error": error.to_string()});
        }
        // A library's mark is what everyone reads: it stays readable by them.
        drop(std::fs::set_permissions(&mark, std::fs::Permissions::from_mode(0o644)));
        json!({"ok": true, "exists": true, "adopted": false, "marker": doc})
    }
}
