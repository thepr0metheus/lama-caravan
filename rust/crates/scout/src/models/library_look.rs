//! A folder of this machine looked at before the operator names it the library (issue #119). The board asked for the folder with a Linux
//! path for its placeholder, let an empty box go on, and learnt that the folder was not there only from the refusal after its last
//! question. Now the scout says first whether the folder is there, and what it holds: the caravan's mark at its top, and how many models lie
//! in it. A share that does not answer is said as such within a few seconds, not waited for.
//!
//! The scout reads no package: the formats of one weight file the packages declare (#435) come with the question, as the controller
//! gathers them (`formats`). A controller of before says none, and the look counts by the library's own rule: GGUF, the folders that are
//! one model each — a pack of a format only a package names is then not counted, and the count is a hint, never a tally.

use crate::errors::AppError;
use crate::models::ModelFetcher;
use crate::models::files::SplitGguf;
use rules::{Coerce, LibraryMark, ModelFiles, TableFolders, WeightFormats};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// Where a named library would be on this machine: what `POST /api/llama-node/cache/off` reads models from, and what it refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryPlace {
    /// Not a full path.
    Relative,
    /// Nothing is there.
    Missing,
    /// Something is there, and it is no folder.
    File,
    /// A folder: the one place the cache off reads models from.
    Folder,
}

impl LibraryPlace {
    /// The place of `path`. A link is followed: one that leads nowhere is nothing there.
    pub fn of(path: &Path) -> Self {
        if !path.is_absolute() {
            Self::Relative
        } else if path.is_dir() {
            Self::Folder
        } else if path.exists() {
            Self::File
        } else {
            Self::Missing
        }
    }

    /// Its word in the scout's answer.
    pub fn word(self) -> &'static str {
        match self {
            Self::Relative => "relative",
            Self::Missing => "missing",
            Self::File => "file",
            Self::Folder => "folder",
        }
    }
}

/// The models a walk of a folder counted, within its bounds: a weight file once (a set in parts by its first part) and a folder that is
/// one model once, by `rules::ModelFiles` and the formats it was told (`rules::WeightFormats`), as the controller's library walk counts
/// them.
#[derive(Debug, Default)]
pub struct ModelCount {
    /// What was counted.
    pub models: u64,
    /// Whether the walk stopped at a bound before it had seen everything: then there are at least `models`.
    pub more: bool,
    seen: usize,
}

impl ModelCount {
    /// Entries a walk reads at most: a library holds hundreds; the top of a disk named by mistake holds more than a look should read.
    const MOST: usize = 5000;
    /// How deep it goes: the library keeps a model at `<model>/<author>/<file>`, a HF cache two levels below its runner's folder.
    const DEPTH: usize = 6;

    /// The models under `folder`, a file of one of `formats` one model.
    pub fn of(folder: &Path, splits: &SplitGguf, formats: &WeightFormats) -> Self {
        let mut count = Self::default();
        count.walk(folder, "", 0, splits, formats);
        count
    }

    fn walk(&mut self, folder: &Path, rel: &str, depth: usize, splits: &SplitGguf, formats: &WeightFormats) {
        let (mut folders, mut files) = (Vec::new(), Vec::new());
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            // What was read before the bound is still counted: "at least" says a number.
            if self.seen == Self::MOST {
                self.more = true;
                break;
            }
            self.seen += 1;
            let name = entry.file_name().to_string_lossy().into_owned();
            if ModelFiles::hidden(&name) {
                continue;
            }
            // A link to a folder is not walked through: it would count another folder's models twice.
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => folders.push(name),
                Ok(kind) if kind.is_symlink() && entry.path().is_dir() => {}
                _ => files.push(name),
            }
        }
        // A scout reads no package: it is told no folder of a table (#437), and reads each folder by its files.
        if !ModelFiles::folder_kind(rel, &files, &TableFolders::none()).is_empty() {
            self.models += 1;
            return;
        }
        self.models += files.iter().filter(|name| formats.holds(name) && !splits.later_part(name)).count() as u64;
        // The folders below the depth are not seen; a bound met in this very folder is not undone by having none.
        if depth == Self::DEPTH {
            self.more |= !folders.is_empty();
            return;
        }
        folders.sort();
        for name in folders {
            // The bound was met: the rest is not read.
            if self.more {
                return;
            }
            let inner = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            self.walk(&folder.join(&name), &inner, depth + 1, splits, formats);
        }
    }
}

/// The look.
pub struct LibraryLook {
    splits: Arc<SplitGguf>,
    wait: Duration,
}

impl LibraryLook {
    /// How long a look is waited for: a share that is gone can hang one for minutes, and its thread is left to it.
    const WAIT: Duration = Duration::from_secs(5);

    /// A look that counts a set in parts by `splits`.
    pub fn new(splits: Arc<SplitGguf>) -> Self {
        Self { splits, wait: Self::WAIT }
    }

    /// The same, waiting `wait` for the folder: a test's share that never answers.
    #[cfg(test)]
    fn waiting(splits: Arc<SplitGguf>, wait: Duration) -> Self {
        Self { splits, wait }
    }

    /// What the folder `said` names is, as the cache off would take it (`~` is the home): `{path, state}`, and for a folder `{marked,
    /// name, models, more}` too. `state` is a `LibraryPlace` word, or "silent" for a folder that did not answer within the wait.
    /// `formats`: the formats of one weight file the packages declare, as the controller says them, by commas (#435); none from a
    /// controller of before.
    pub fn answer(&self, said: Option<&str>, formats: Option<&str>) -> Result<Value, AppError> {
        let named = said.map(Coerce::strip).filter(|named| !named.is_empty());
        let Some(named) = named else {
            return Err(AppError::new("path is required: the folder to look at"));
        };
        let path = ModelFetcher::expanded(named);
        let shown = path.display().to_string();
        let (told, heard) = channel();
        let splits = Arc::clone(&self.splits);
        let formats = formats.map_or_else(WeightFormats::own, |words| WeightFormats::of(words.split(',')));
        std::thread::Builder::new()
            .name("library-look".to_string())
            .spawn(move || {
                // A send after the wait is over has nobody to tell.
                drop(told.send(Self::look(&path, &splits, &formats)));
            })
            .map_err(|error| AppError::with_status(format!("no thread to look at {shown} with: {error}"), 500))?;
        Ok(self.heard(&heard, &shown))
    }

    /// What the look of `shown` said within the wait, or that the folder is silent, with no count made up for it. An answer that is there
    /// already is the answer, however short the wait (#654).
    fn heard(&self, look: &Receiver<Value>, shown: &str) -> Value {
        look.recv_timeout(self.wait).unwrap_or_else(|_| json!({"path": shown, "state": "silent"}))
    }

    fn look(path: &Path, splits: &SplitGguf, formats: &WeightFormats) -> Value {
        let place = LibraryPlace::of(path);
        let mut out = json!({"path": path.display().to_string(), "state": place.word()});
        if place == LibraryPlace::Folder {
            let mark = path.join(LibraryMark::NAME);
            let count = ModelCount::of(path, splits, formats);
            Coerce::put(&mut out, "marked", json!(mark.is_file()));
            Coerce::put(&mut out, "name", json!(Self::named(&mark)));
            Coerce::put(&mut out, "models", json!(count.models));
            Coerce::put(&mut out, "more", json!(count.more));
        }
        out
    }

    /// The library's name its mark gives, or "" for a mark with none, one that is no JSON, or none at all.
    fn named(mark: &Path) -> String {
        let said = std::fs::read(mark).ok().and_then(|raw| serde_json::from_slice::<Value>(&raw).ok());
        Coerce::stripped(said.as_ref().and_then(|doc| doc.get("name")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("caravan-library-look-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn splits() -> Arc<SplitGguf> {
        Arc::new(SplitGguf::new().unwrap())
    }

    fn put(root: &Path, rel: &str) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"GGUF").unwrap();
    }

    #[test]
    fn a_library_s_models_are_counted_as_its_walk_counts_them() {
        let root = folder("count");
        put(&root, "Qwen3-8B/unsloth/Qwen3-8B-Q4_K_M.gguf");
        put(&root, "Qwen3-8B/unsloth/Qwen3-8B-Q8_0.gguf");
        for part in 1..=3 {
            put(&root, &format!("Big/author/Big-Q4-{part:05}-of-00003.gguf"));
        }
        put(&root, "Gemma/author/gemma.pack");
        put(&root, "Vision/author/checkpoint/model-00001.safetensors");
        put(&root, "Vision/author/checkpoint/model-00002.safetensors");
        put(&root, "whisper/models--openai--whisper/snapshots/s/model.bin");
        put(&root, "notes/readme.txt");
        put(&root, ".hidden/secret.gguf");
        put(&root, "#recycle/old.gguf");
        put(&root, "Qwen3-8B/unsloth/._Qwen3-8B-Q4_K_M.gguf");
        let count = ModelCount::of(&root, &splits(), &WeightFormats::of(["pack"]));
        assert_eq!(
            (count.models, count.more),
            (6, false),
            "two quants, a set in three parts once, a pack of a format told, a checkpoint folder once, a whisper cache once; nothing \
             hidden, no notes"
        );
        let untold = ModelCount::of(&root, &splits(), &WeightFormats::own());
        assert_eq!(
            untold.models, 5,
            "negative (#435): told no format, the pack is no model of the library — the scout names none"
        );
        let empty = folder("empty");
        let count = ModelCount::of(&empty, &splits(), &WeightFormats::own());
        assert_eq!((count.models, count.more), (0, false), "an empty folder holds none, and that is all there is");
        for gone in [root, empty] {
            fs::remove_dir_all(gone).unwrap();
        }
    }

    #[test]
    fn a_walk_stops_at_its_bounds_and_says_there_is_more() {
        let root = folder("bounds");
        let mut deep = String::new();
        for level in 0..=ModelCount::DEPTH {
            deep.push_str(&format!("level{level}/"));
        }
        put(&root, &format!("{deep}far.gguf"));
        put(&root, "near.gguf");
        let count = ModelCount::of(&root, &splits(), &WeightFormats::own());
        assert_eq!(
            (count.models, count.more),
            (1, true),
            "a model below the depth is not counted, and the count says it may be more"
        );
        let from = ModelCount::of(&root.join("level0"), &splits(), &WeightFormats::own());
        assert_eq!(
            (from.models, from.more),
            (1, false),
            "boundary: from one level down the same model is within the depth, and there is no more"
        );
        let wide = folder("wide");
        for at in 0..=ModelCount::MOST {
            fs::write(wide.join(format!("m{at}.gguf")), b"GGUF").unwrap();
        }
        let count = ModelCount::of(&wide, &splits(), &WeightFormats::own());
        assert_eq!(
            (count.models, count.more),
            (ModelCount::MOST as u64, true),
            "a folder of more entries than a look reads: what was read is counted, and it says there are at least that many"
        );
        for gone in [root, wide] {
            fs::remove_dir_all(gone).unwrap();
        }
    }

    #[test]
    fn a_bound_met_at_the_deepest_level_still_says_there_is_more() {
        let root = folder("deepest");
        // One folder a level down to the deepest the walk reads, each of them one entry read on the way.
        let deepest = (0..ModelCount::DEPTH).fold(root.clone(), |path, level| path.join(format!("level{level}")));
        fs::create_dir_all(&deepest).unwrap();
        for at in 0..=ModelCount::MOST {
            fs::write(deepest.join(format!("m{at}.gguf")), b"GGUF").unwrap();
        }
        let count = ModelCount::of(&root, &splits(), &WeightFormats::own());
        assert_eq!(
            (count.models, count.more),
            ((ModelCount::MOST - ModelCount::DEPTH) as u64, true),
            "the bound met in a folder with nothing below it: what was read is counted, and it is still at least that many"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_folder_is_said_with_its_mark_and_its_models() {
        let root = folder("answer");
        put(&root, "Model/author/m.gguf");
        let look = LibraryLook::new(splits());
        let said = look.answer(Some(&format!("  {}  ", root.display())), None).unwrap();
        assert_eq!(
            said,
            json!({"path": root.display().to_string(), "state": "folder", "marked": false, "name": "", "models": 1, "more": false}),
            "a folder with no mark: there, and what it holds"
        );
        fs::write(root.join(LibraryMark::NAME), r#"{"id": "s1", "name": "Main", "role": "library"}"#).unwrap();
        let said = look.answer(Some(root.to_str().unwrap()), None).unwrap();
        assert_eq!(
            (said["marked"].clone(), said["name"].clone()),
            (json!(true), json!("Main")),
            "the caravan's mark, and the name it gives"
        );
        fs::write(root.join(LibraryMark::NAME), "not json").unwrap();
        let said = look.answer(Some(root.to_str().unwrap()), None).unwrap();
        assert_eq!(
            (said["marked"].clone(), said["name"].clone()),
            (json!(true), json!("")),
            "a mark that says no name is still the mark"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    /// Issue #435: the formats of one weight file come with the question, by commas, as the controller gathers them from its packages;
    /// a controller of before says none, and the look counts by the library's own rule.
    #[test]
    fn a_look_counts_the_formats_the_controller_tells_and_none_else() {
        let root = folder("told");
        put(&root, "Model/author/m.gguf");
        put(&root, "Pack/author/IQ1/p.pack");
        put(&root, "Tile/author/IQ1/t.TILE");
        let look = LibraryLook::new(splits());
        let models = |formats: Option<&str>| look.answer(Some(root.to_str().unwrap()), formats).unwrap()["models"].clone();
        assert_eq!(models(Some("pack,tile")), json!(3), "the formats told, a name in any case");
        assert_eq!(models(Some("pack")), json!(2));
        assert_eq!(models(None), json!(1), "negative: a controller of before tells none — GGUF alone");
        assert_eq!(models(Some("")), json!(1), "negative: told an empty list — GGUF alone");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn what_is_no_folder_is_said_as_what_it_is() {
        let root = folder("places");
        put(&root, "file.gguf");
        let look = LibraryLook::new(splits());
        let state = |said: &str| look.answer(Some(said), None).unwrap()["state"].clone();
        assert_eq!(state(root.join("nothing").to_str().unwrap()), json!("missing"));
        assert_eq!(state(root.join("file.gguf").to_str().unwrap()), json!("file"));
        assert_eq!(state("models/library"), json!("relative"));
        std::os::unix::fs::symlink(root.join("nowhere"), root.join("dangling")).unwrap();
        assert_eq!(
            state(root.join("dangling").to_str().unwrap()),
            json!("missing"),
            "a link that leads nowhere is nothing there"
        );
        let none = look.answer(Some(root.join("nothing").to_str().unwrap()), None).unwrap();
        assert!(none.get("models").is_none() && none.get("marked").is_none(), "nothing there holds no count: none is made up");
        for empty in [None, Some(""), Some("   ")] {
            assert_eq!(look.answer(empty, None).unwrap_err().status, 400, "{empty:?}: no folder named is a refusal, not a look");
        }
        fs::remove_dir_all(&root).unwrap();
    }

    /// A folder of one model whose look does not end by itself, and its mark: the look reads the mark last, and this one is a pipe, read
    /// once somebody writes to it. A folder of many files is no such folder: it was read before its look was waited for (#654).
    fn hung(name: &str) -> (PathBuf, PathBuf) {
        let root = folder(name);
        put(&root, "Model/author/m.gguf");
        let mark = root.join(LibraryMark::NAME);
        assert!(std::process::Command::new("mkfifo").arg(&mark).status().unwrap().success(), "no pipe at {}", mark.display());
        (root, mark)
    }

    #[test]
    fn a_folder_that_does_not_answer_in_time_is_said_silent() {
        let (silent, unwritten) = hung("silent");
        let impatient = LibraryLook::waiting(splits(), Duration::from_millis(50));
        assert_eq!(
            impatient.answer(Some(silent.to_str().unwrap()), None).unwrap(),
            json!({"path": silent.display().to_string(), "state": "silent"}),
            "a look slower than the wait is said silent, with no count and no mark made up"
        );
        let (late, mark) = hung("late");
        let patient = LibraryLook::waiting(splits(), Duration::from_secs(60));
        let said = std::thread::scope(|scope| {
            let look = scope.spawn(|| patient.answer(Some(late.to_str().unwrap()), None).unwrap());
            fs::write(&mark, r#"{"name": "Main"}"#).unwrap();
            look.join().unwrap()
        });
        assert_eq!(
            (said["state"].clone(), said["name"].clone(), said["models"].clone()),
            (json!("folder"), json!("Main"), json!(1)),
            "negative: a folder that answers within the wait is said whole"
        );
        // The first look is still at its mark: written to, its thread ends before the folder goes.
        fs::write(unwritten, "{}").unwrap();
        for gone in [silent, late] {
            fs::remove_dir_all(gone).unwrap();
        }
    }

    /// The rule of the wait, with no folder and no speed of a disk in it (#654).
    #[test]
    fn an_answer_that_is_there_already_is_said_though_nothing_is_waited() {
        let look = LibraryLook::waiting(splits(), Duration::ZERO);
        let (told, heard) = channel();
        let answer = json!({"path": "/models", "state": "folder", "marked": false, "name": "", "models": 2000, "more": false});
        told.send(answer.clone()).unwrap();
        assert_eq!(look.heard(&heard, "/models"), answer, "the wait is over, and the answer is there: it is the answer");
        assert_eq!(
            look.heard(&heard, "/models"),
            json!({"path": "/models", "state": "silent"}),
            "negative: no answer there, and none is made up"
        );
    }

    #[test]
    fn the_place_is_what_the_cache_off_refuses() {
        assert_eq!(LibraryPlace::of(Path::new("relative/path")), LibraryPlace::Relative);
        assert_eq!(LibraryPlace::of(Path::new("/")), LibraryPlace::Folder);
        assert_eq!(LibraryPlace::of(Path::new("/no/such/folder/for/sure")), LibraryPlace::Missing);
    }
}
