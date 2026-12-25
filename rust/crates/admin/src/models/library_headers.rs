//! The library files whose header nobody has read yet — read once, behind the answer that showed them (issue #173).
//!
//! Why a pass of its own. A file of the models folder is read by whoever lists it (`models/headers.rs`), and its answer goes stale and is read
//! again together with the rest (`GgufHeader::FACTS_FORMAT`). A file of a library is not: this process does not open a file of a share, because
//! a dead NFS server makes `stat()` wait for minutes and a page must not wait with it — that is why a store's look is a child with a deadline
//! (`models/store_probe.rs`). So a library's file had its header read at one moment only: the mover's, of the local copy on its way out. Every
//! file that had lain in the library longer — which is all of them, on the day the header learned to tell a whole file from one cut short
//! (issue #155) — said nothing about its tensors, and stayed «не проверено» until somebody moved it again.
//!
//! So the listing asks for the reading it cannot do itself, and the store's child does it: headers only, never the data, in chunks, one pass at
//! a time, on a thread of its own. Until the pass reaches a file the row says honestly that nobody has read it; after, the row says what the
//! header says, or why the header cannot say.

use super::memory::LibraryFacts;
use crate::app::App;
use plumbing::Log;
use rules::Coerce;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

/// What the pass remembers between one answer and the next: whether one is under way, and until when a store whose share refused is left alone.
#[derive(Default)]
pub struct LibraryPass {
    running: Mutex<bool>,
    cooled: Mutex<BTreeMap<String, f64>>,
}

/// The libraries' headers that have not been read.
pub struct LibraryHeaders<'app> {
    app: &'app App,
}

impl<'app> LibraryHeaders<'app> {
    /// Files of one store a child reads at a time: its own deadline covers a chunk, not a library.
    const CHUNK: usize = 25;
    /// Files of one store one pass reads, however long the library: the pass goes on behind the answers that follow it.
    const PER_PASS: usize = 100;
    /// How long a store that refused is left alone, so a share that is down is not asked again on every page, and a file the child could not
    /// get through is not read at from head to tail every few seconds.
    const COOLDOWN: f64 = 300.0;

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The reading the page never waits for: behind the answer that listed the libraries, the child reads what of their files has not been read.
    /// `looks` is what `StoreRegistry::library_files` made of them; the pass takes the stores whose look came back and asks for the rest.
    pub fn read_behind(&self, looks: &[Value]) {
        // A pass answers when the share answers, and that is what a test of the rows cannot stand: it would remember, under the test's own
        // assertions, the headers whose absence those assertions look at. A test that wants the pass calls `read` itself and waits for it —
        // the same pass, in the test's own thread (`StoreProbe` does the same with its child: `cfg!(test)` answers in the process).
        if cfg!(test) {
            return;
        }
        let work: Vec<(String, String, Vec<Value>)> = self.work(looks);
        if work.is_empty() {
            return;
        }
        let mut running = self.app.library_pass.running.lock().unwrap_or_else(PoisonError::into_inner);
        if *running {
            return;
        }
        let Some(app) = self.app.shared() else {
            return;
        };
        *running = true;
        let started = std::thread::Builder::new().name("library-headers".to_string()).spawn(move || {
            let headers = LibraryHeaders::of(&app);
            // A pass that died halfway must not hold the flag: the next answer would wait for a pass that is no more.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| headers.read(work)));
            if result.is_err() {
                Log::line("[library-headers] the pass ended early");
            }
            *app.library_pass.running.lock().unwrap_or_else(PoisonError::into_inner) = false;
        });
        if started.is_err() {
            *running = false;
        }
    }

    /// The stores to read and what to ask of each: the files the rows say nobody has read the header of — `[[path, size]]`, as the child takes
    /// them. The row's own word is what is asked by (`StoreRegistry::unchecked`), so the pass and the page never disagree about what is left.
    /// A store whose share refused is not asked until its time is up.
    fn work(&self, looks: &[Value]) -> Vec<(String, String, Vec<Value>)> {
        let now = self.app.now();
        let mut out = Vec::new();
        for look in looks {
            let (id, root) = (Coerce::text(look.get("id")), Coerce::text(look.get("path")));
            if look.get("state").and_then(Value::as_str) != Some("ok") || root.is_empty() || self.cooled(&id, now) {
                continue;
            }
            let lacking: Vec<Value> = look
                .get("files")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|row| row.get("unchecked").and_then(Value::as_str) == Some("unread"))
                .take(Self::PER_PASS)
                .map(|row| json!([Coerce::text(row.get("path")), row.get("size")]))
                .collect();
            if !lacking.is_empty() {
                out.push((id, root, lacking));
            }
        }
        out
    }

    /// One pass, chunk by chunk, store by store: what a child answered is kept at once, so a share that stops later still leaves what it gave.
    /// Answers the reading of a pass, for the log and the tests: how many files spoke, how many said nothing, how many the listing had
    /// out of date, and where the pass stopped.
    pub fn read(&self, work: Vec<(String, String, Vec<Value>)>) -> Value {
        let (mut read, mut silent, mut changed, mut stopped) = (0, 0, 0, 0);
        for (id, root, lacking) in work {
            for chunk in lacking.chunks(Self::CHUNK) {
                let said = self.app.store_memory.probe().headers(&root, chunk);
                if said.get("read").and_then(Value::as_array).is_none() {
                    // The share refused the whole chunk — the store's word, not the files'. It is left alone for a while, and said once.
                    self.cool(&id);
                    Log::line(&format!("library headers: {id} stopped ({})", Self::refusal(&said)));
                    stopped += 1;
                    break;
                }
                let spoken = Self::spoken(&id, &said);
                let quiet = Self::quiet(&id, chunk, &said);
                read += spoken.len();
                silent += quiet.len();
                changed += said.get("other").and_then(Value::as_array).map_or(0, Vec::len); // absent-ok: no word about changed files: none changed
                let mut kept = spoken;
                kept.extend(quiet);
                if kept.is_empty() {
                    // Nothing to keep: a chunk the share read as all-nothing would otherwise rewrite the memory for the sake of nothing.
                    continue;
                }
                if let Err(error) = self.app.library_meta.remember_many(&kept) {
                    Log::line(&format!("library headers: not kept ({error}); the next pass reads them again"));
                }
            }
        }
        json!({"read": read, "silent": silent, "changed": changed, "stopped": stopped})
    }

    /// What the child said of the files whose header spoke, in the shape the memory keeps.
    fn spoken(store: &str, said: &Value) -> Vec<LibraryFacts> {
        said.get("read")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|one| {
                Some(LibraryFacts {
                    store: store.to_string(),
                    rel: Coerce::text(one.get(0)),
                    size: Coerce::whole(one.get(1)),
                    meta: one.get(2).and_then(Value::as_object)?.clone(),
                })
            })
            .collect()
    }

    /// The files whose header said nothing, kept as having said nothing: asked once, and not again until their size moves. Their size is the
    /// one the pass asked by — the child names a silent file by that path and carries no size of its own.
    fn quiet(store: &str, chunk: &[Value], said: &Value) -> Vec<LibraryFacts> {
        said.get("silent")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|asked| {
                let rel = Coerce::text(Some(asked));
                LibraryFacts {
                    store: store.to_string(),
                    size: Coerce::whole(chunk.iter().find(|one| Coerce::text(one.get(0)) == rel).and_then(|one| one.get(1))),
                    rel,
                    meta: serde_json::Map::new(),
                }
            })
            .collect()
    }

    /// Why the whole chunk was refused, in the share's own words when it has any.
    fn refusal(said: &Value) -> String {
        match said.get("error").and_then(Value::as_str) {
            Some(words) if !words.is_empty() => words.to_string(),
            // absent-ok: a refusal with no words is said as a refusal: the pass stopped, and that is what is known.
            _ => "the store said nothing".to_string(),
        }
    }

    fn cooled(&self, id: &str, now: f64) -> bool {
        let cooled = self.app.library_pass.cooled.lock().unwrap_or_else(PoisonError::into_inner);
        cooled.get(id).is_some_and(|until| *until > now)
    }

    fn cool(&self, id: &str) {
        let mut cooled = self.app.library_pass.cooled.lock().unwrap_or_else(PoisonError::into_inner);
        cooled.insert(id.to_string(), self.app.now() + Self::COOLDOWN);
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{TestApp, TestFolder, gguf_with};

    /// A library's folder: one GGUF, and one file that is no GGUF at all.
    fn library(name: &str) -> (TestFolder, String, i64) {
        let root = TestFolder::new(name);
        let bytes = gguf_with(&[("general.architecture", "qwen")]);
        let size = bytes.len() as i64;
        std::fs::create_dir_all(root.path.join("Qwen/unsloth/Q4")).unwrap();
        std::fs::write(root.path.join("Qwen/unsloth/Q4/q.gguf"), &bytes).unwrap();
        std::fs::write(root.path.join("junk.gguf"), b"not a model at all, and long enough").unwrap();
        let at = root.path.to_string_lossy().into_owned();
        (root, at, size)
    }

    /// A look of the library `id`, its rows saying what the registry says of them.
    fn look(id: &str, root: &str, files: Value) -> Value {
        json!({"id": id, "state": "ok", "path": root, "files": files})
    }

    #[test]
    fn the_pass_reads_what_the_rows_say_they_have_not_read_and_keeps_it_once() {
        let folder = TestFolder::new("library-headers-pass");
        let app = TestApp::over(&folder.path, &[]);
        let (_root, at, size) = library("library-headers-read");
        let headers = LibraryHeaders::of(&app);
        let junk = std::fs::metadata(format!("{at}/junk.gguf")).unwrap().len() as i64;
        let said = headers.read(vec![(
            "lib-a".to_string(),
            at.clone(),
            vec![json!(["Qwen/unsloth/Q4/q.gguf", size]), json!(["junk.gguf", junk]), json!(["gone.gguf", 1])],
        )]);
        assert_eq!(said, json!({"read": 1, "silent": 1, "changed": 0, "stopped": 0}));
        let meta = app.library_meta.lookup("lib-a", "Qwen/unsloth/Q4/q.gguf", size).unwrap();
        assert_eq!(
            (&meta["architecture"], &meta["fits"]),
            (&json!("qwen"), &json!(true)),
            "the row now shows what the header said"
        );
        assert_eq!(
            app.library_meta.lookup("lib-a", "junk.gguf", junk),
            Some(serde_json::Map::new()),
            "a header that said nothing is kept as having said nothing: the same junk file is not read again"
        );
        assert_eq!(app.library_meta.lookup("lib-a", "gone.gguf", 1), None, "a file the child could not open is nobody's fact");
        assert_eq!(
            LibraryHeaders::of(&app).read(Vec::new()),
            json!({"read": 0, "silent": 0, "changed": 0, "stopped": 0}),
            "nothing asked, nothing done"
        );
    }

    #[test]
    fn the_pass_asks_only_the_files_a_row_said_it_has_not_read() {
        let folder = TestFolder::new("library-headers-work");
        let app = TestApp::over(&folder.path, &[]);
        let headers = LibraryHeaders::of(&app);
        let looks = [
            look(
                "lib-a",
                "/mnt/lib",
                json!([
                    {"path": "a.gguf", "size": 1, "unchecked": "unread"},
                    {"path": "b.gguf", "size": 2, "unchecked": "noheader"},
                    {"path": "c.gguf", "size": 3},
                    {"path": "d.gguf", "size": 4, "unchecked": "unread"},
                    {"path": "whisper", "kind": "whisper", "size": 5}
                ]),
            ),
            json!({"id": "lib-down", "state": "unreachable", "path": "/mnt/down", "files": [{"path": "e.gguf", "unchecked": "unread"}]}),
            json!({"id": "lib-noroot", "state": "ok", "path": "", "files": [{"path": "f.gguf", "unchecked": "unread"}]}),
        ];
        let work = headers.work(&looks);
        assert_eq!(work.len(), 1, "a store that is not there, and a store with no root, are not asked: {work:?}");
        let (id, root, asked) = &work[0];
        assert_eq!((id.as_str(), root.as_str()), ("lib-a", "/mnt/lib"));
        assert_eq!(
            asked,
            &vec![json!(["a.gguf", 1]), json!(["d.gguf", 4])],
            "the two the rows say they have not read, in the order of the listing, at the sizes the listing shows — a header that said \
             nothing was read, and a model folder carries no word at all, so nothing of it is asked"
        );

        headers.cool("lib-a");
        assert!(headers.work(&looks).is_empty(), "a store whose share refused is left alone for a while");
    }

    #[test]
    fn a_share_that_refused_stops_the_pass_and_is_left_alone() {
        let folder = TestFolder::new("library-headers-refused");
        let app = TestApp::over(&folder.path, &[]);
        let (_root, at, size) = library("library-headers-refused-share");
        std::fs::write(
            std::path::Path::new(&at).join(crate::models::store_probe::StoreProbe::SAYS),
            json!({"ok": false, "error": "the share is down"}).to_string(),
        )
        .unwrap();
        let headers = LibraryHeaders::of(&app);
        let looks = [look("lib-a", &at, json!([{"path": "Qwen/unsloth/Q4/q.gguf", "size": size, "unchecked": "unread"}]))];
        let work = headers.work(&looks);
        assert_eq!(work.len(), 1, "the pass tries a store it has not yet been refused by");
        assert_eq!(headers.read(work), json!({"read": 0, "silent": 0, "changed": 0, "stopped": 1}));
        assert!(app.library_meta.lookup("lib-a", "Qwen/unsloth/Q4/q.gguf", size).is_none(), "a refusal makes nothing up");
        assert!(headers.work(&looks).is_empty(), "and the same share is not asked again for a while");
    }
}
