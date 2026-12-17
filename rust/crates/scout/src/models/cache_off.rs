//! A machine that keeps no copies of models (the owner, 2026-11-02: "turn caching off on the device, on its disk"): nothing of a model lands on its disk. The model comes through the controller as it is
//! read (`LibraryView`), and a machine that mounts the library may be told to read it from that folder instead; a start that cannot read its model the way chosen is refused in words, rather than brought here after all.
//! Where the library lies here is kept true by the caravan's mark (the owner, 2026-11-22: the library moved on its share, and the scout kept saying the folder it had left).

use crate::errors::AppError;
use crate::models::ModelFetcher;
use crate::state::ScoutState;
use rules::{Coerce, LibraryMark};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

/// What a look at the top of a folder found. Four answers, not two: a folder that did not answer is not a folder without the mark, and a share that hangs must not lose the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkSeen {
    /// The caravan's mark stands at its top: the folder is a library.
    Marked,
    /// The folder is there, and no mark stands at its top.
    Unmarked,
    /// No folder is there: nothing at the path, a link that leads nowhere, or something that is no folder.
    Gone,
    /// Nothing was said: no answer within the wait, or an error that is neither "there" nor "not there" (a share that fails, a folder that may not be read).
    Unknown,
}

impl MarkSeen {
    /// What the top of `folder` says, asked at once. A share that is gone can hang this for minutes: `LibraryFinder` asks it on a thread of its own.
    pub fn of(folder: &Path) -> Self {
        match std::fs::metadata(folder) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return Self::Gone,
            Err(error) => return Self::nothing_there(&error, Self::Gone),
        }
        match std::fs::metadata(folder.join(LibraryMark::NAME)) {
            Ok(meta) if meta.is_file() => Self::Marked,
            // A folder of that name is no mark.
            Ok(_) => Self::Unmarked,
            Err(error) => Self::nothing_there(&error, Self::Unmarked),
        }
    }

    /// `absent` for an error that says nothing stands at the path; any other error says nothing at all.
    fn nothing_there(error: &std::io::Error, absent: Self) -> Self {
        if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) { absent } else { Self::Unknown }
    }
}

/// What a look sends back: the folder it looked at, and what it found there.
type Looked = (PathBuf, MarkSeen);

/// The library on this machine, found by itself (the owner, 2026-11-02: "why ask for a folder?"): the controller leaves its mark at the top of a library, and a machine that
/// mounts it has the mark in one of its mounts. Exactly one is an answer. None, or two, are a question for the operator: guessing between two would read the wrong models.
/// A look at a share can hang for minutes: each is asked on a thread of its own and waited for a few seconds, and what has not answered by then is not known.
pub struct LibraryFinder {
    /// What the machine says of its mounts, as `/proc/mounts` says them, read at each look: a share may be mounted long after the scout started. `None`: it does not say.
    mounts: Box<dyn Fn() -> Option<String> + Send>,
    /// How the top of a folder is asked: `MarkSeen::of`, or a test's.
    look: fn(&Path) -> MarkSeen,
    /// How long a look is waited for.
    wait: Duration,
    /// The look at the library's own folder that did not answer within its wait. The next pass waits for it again rather than asking anew: a share that hangs holds one
    /// thread, not one more every pass.
    pending: Option<(PathBuf, Receiver<Looked>)>,
}

impl LibraryFinder {
    /// The kinds of file system a library can stand on. `autofs` is a share mounted on the first look, which this look is.
    const KINDS: [&'static str; 13] =
        ["nfs", "nfs4", "cifs", "smb3", "smbfs", "autofs", "ext4", "xfs", "btrfs", "zfs", "fuseblk", "exfat", "ntfs3"];
    /// How long a folder is looked at. A share that is gone can hang a look for minutes: its thread is left to it.
    const LOOK: Duration = Duration::from_secs(5);

    /// The finder of this machine: its mounts as `/proc/mounts` says them, each folder asked as it is.
    pub fn here() -> Self {
        Self::by(Box::new(|| std::fs::read_to_string("/proc/mounts").ok()), MarkSeen::of, Self::LOOK)
    }

    /// One that reads the mounts by `mounts`, asks a folder by `look`, and waits `wait` for it.
    fn by(mounts: Box<dyn Fn() -> Option<String> + Send>, look: fn(&Path) -> MarkSeen, wait: Duration) -> Self {
        Self { mounts, look, wait, pending: None }
    }

    /// A test's: the mounts `table` says, each folder asked by `look`, waited for `wait`.
    #[cfg(test)]
    pub fn of_table(table: &str, look: fn(&Path) -> MarkSeen, wait: Duration) -> Self {
        let table = table.to_string();
        Self::by(Box::new(move || Some(table.clone())), look, wait)
    }

    /// The folders in `table`, as `/proc/mounts` says them, that can hold a library. A space comes as `\\040`.
    fn mounted(table: &str) -> Vec<PathBuf> {
        let folders: BTreeSet<PathBuf> = table
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                let folder = words.nth(1)?;
                let kind = words.next()?;
                Self::KINDS.contains(&kind).then(|| PathBuf::from(folder.replace("\\040", " ")))
            })
            .collect();
        folders.into_iter().collect()
    }

    /// Asks the top of `folder` on a thread of its own; the answer goes to `told`.
    fn ask(&self, folder: PathBuf, told: Sender<Looked>) {
        let look = self.look;
        let asked = std::thread::Builder::new().name("library-look".to_string()).spawn(move || {
            let seen = look(&folder);
            // A send after the wait is over has nobody to tell.
            drop(told.send((folder, seen)));
        });
        // No thread for a look is a folder not looked at: no answer comes, and the wait says so; the next pass asks again.
        drop(asked);
    }

    /// Those of `folders` with the mark at their top, as far as the wait allows.
    fn marked(&self, folders: Vec<PathBuf>) -> Vec<PathBuf> {
        let (told, heard) = channel();
        let count = folders.len();
        for folder in folders {
            self.ask(folder, told.clone());
        }
        drop(told);
        let mut found = Vec::new();
        for _ in 0..count {
            // The first silence ends the look: what has not answered by now is a mount that does not answer.
            let Ok((folder, seen)) = heard.recv_timeout(self.wait) else {
                break;
            };
            if seen == MarkSeen::Marked {
                found.push(folder);
            }
        }
        found.sort();
        found
    }

    /// The one library among this machine's mounts; `None` for no library, for two, and for a machine that does not say its mounts.
    pub fn one(&self) -> Option<PathBuf> {
        let mut found = self.marked(Self::mounted(&(self.mounts)()?));
        if found.len() == 1 { found.pop() } else { None }
    }

    /// What `folder`, where the library lies, is now, as far as the wait allows. A look that did not answer in time is waited for again by the next one, not asked anew.
    pub fn still(&mut self, folder: &Path) -> MarkSeen {
        let heard = match self.pending.take() {
            Some((asked, heard)) if asked == folder => heard,
            _ => {
                let (told, heard) = channel();
                self.ask(folder.to_path_buf(), told);
                heard
            }
        };
        match heard.recv_timeout(self.wait) {
            Ok((_, seen)) => seen,
            Err(RecvTimeoutError::Timeout) => {
                self.pending = Some((folder.to_path_buf(), heard));
                MarkSeen::Unknown
            }
            // No thread looked: nothing is known, and the next pass asks again.
            Err(RecvTimeoutError::Disconnected) => MarkSeen::Unknown,
        }
    }

    /// Keeps where the library lies by `off` true to the mark, and says what changed in the words of the scout's log; `None` when nothing did. While nobody named it, it is
    /// looked for. When its folder is no library any more — no folder there, or no mark at its top — it is forgotten and looked for again: found, the report says the new
    /// folder; not found, it says none, never the folder left. A folder the operator named is held by his word, not by the mark: it stays while it is there, whether the
    /// mark stood at its top when he named it or not (#245: a share that mounts after the scout leaves a bare folder where the library lies, and another mount's mark is no
    /// reason to read another library — the choice he made is not the scout's to make again). A folder that did not answer stays: silence is not absence, and the next pass
    /// looks again. The switch and the way a model is read stay as they are.
    pub fn keep_true(&mut self, off: &CacheOff) -> Option<String> {
        let known = off.library();
        let why = match &known {
            None => "",
            Some(folder) => match self.still(folder) {
                MarkSeen::Marked | MarkSeen::Unknown => return None,
                MarkSeen::Unmarked if off.holds_by_word() => return None,
                MarkSeen::Unmarked => "no mark stands at its top",
                MarkSeen::Gone => "no folder is there",
            },
        };
        let found = self.one();
        // Nothing found where nothing was known writes nothing; and a folder the operator named while the scout looked is his, not written over.
        if found == known || !off.relocate(known.as_deref(), found.as_deref()) {
            return None;
        }
        let now = found.map_or_else(
            || "not one mount holds its mark (none, or more than one): where the library lies here is not known".to_string(),
            |found| format!("the library is at {}, by its mark", found.display()),
        );
        Some(match known {
            Some(known) => format!("[llama-node] {} is no library any more ({why}); {now}", known.display()),
            None => format!("[llama-node] {now}"),
        })
    }

    /// Whether `folder` carries the mark at its top now, looked at as a mount is: a share that is not mounted leaves the bare folder it
    /// mounts on, and one that does not answer within the look is not taken to be there.
    pub fn carries_mark(folder: &Path) -> bool {
        Self::by(Box::new(|| None), MarkSeen::of, Self::LOOK).still(folder) == MarkSeen::Marked
    }
}

/// Whose word says where the library lies on this machine, and whether the caravan's mark stood at its top when the folder was taken. The two answers are not
/// one: a folder the scout found is the scout's own find, kept while the mark stands at it; a folder the operator named is his choice, kept while the folder is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// The scout found this folder itself: the one mount of this machine that carries the mark.
    ByMark,
    /// The operator named this folder, and its mark stood at its top.
    NamedMarked,
    /// The operator named this folder, and no mark stood at its top: his word alone holds it, and the board says so.
    NamedUnmarked,
}

impl Held {
    /// The word the state keeps for this holder.
    fn word(self) -> &'static str {
        match self {
            Self::ByMark => "mark",
            Self::NamedMarked => "named",
            Self::NamedUnmarked => "namedUnmarked",
        }
    }

    /// A word the state says back, `None` for any other.
    fn read(said: &str) -> Option<Self> {
        match said {
            "mark" => Some(Self::ByMark),
            "named" => Some(Self::NamedMarked),
            "namedUnmarked" => Some(Self::NamedUnmarked),
            _ => None,
        }
    }

    /// Whether it is the operator who named this folder: while the folder is there, his word holds it, not the mark.
    fn named_by_operator(self) -> bool {
        !matches!(self, Self::ByMark)
    }
}

/// The setting. It lives in `state.json`, as the cache's folder does: the board changes it over HTTP.
pub struct CacheOff {
    state: Arc<ScoutState>,
}

impl CacheOff {
    const OFF: &'static str = "cacheOff";
    const LIBRARY: &'static str = "libraryHere";
    /// Whose word holds the library's folder, and how the mark stood when it was taken: one of `Held`'s words.
    const HELD: &'static str = "libraryHeld";
    /// That a scout before #245 was named a library's folder with no mark at its top: the same fact, in a word that says only half of it. Read, never written again.
    const UNMARKED: &'static str = "libraryUnmarked";
    const FROM_FOLDER: &'static str = "cacheOffFromFolder";

    /// The setting in this state.
    pub fn new(state: Arc<ScoutState>) -> Self {
        Self { state }
    }

    /// Where the view of the library stands on this machine: beside the scout's state.
    pub fn view_folder(&self) -> PathBuf {
        self.state.folder().join("library-view")
    }

    /// Whether this machine keeps no copies.
    pub fn is_off(&self) -> bool {
        self.state.get(Self::OFF) == Some(Value::Bool(true))
    }

    /// Whether a model is read from the folder where the library is mounted, and not through the controller. Only the operator's word makes it so: the default is the long way (the owner, 2026-11-02).
    pub fn from_folder(&self) -> bool {
        self.state.get(Self::FROM_FOLDER) == Some(Value::Bool(true))
    }

    /// Reads from the folder, or through the controller.
    pub fn choose(&self, from_folder: bool) {
        self.state.change(|doc| doc.insert(Self::FROM_FOLDER.to_string(), json!(from_folder)));
    }

    /// Where the library lies on this machine, when it is known.
    pub fn library(&self) -> Option<PathBuf> {
        self.state.read(Self::library_in)
    }

    /// The library `doc` says: a full path, or none.
    fn library_in(doc: &Map<String, Value>) -> Option<PathBuf> {
        doc.get(Self::LIBRARY)?.as_str().filter(|path| path.starts_with('/')).map(PathBuf::from)
    }

    /// Whose word says where the library lies, `None` when the state does not say: no folder is known, or one a scout of before #245 took without
    /// keeping how — then only the mark speaks for it. A `libraryUnmarked` of that scout is still read: it is his word, and the weaker case of it.
    fn held(&self) -> Option<Held> {
        match self.state.get(Self::HELD) {
            Some(Value::String(said)) => Held::read(&said),
            _ if self.state.get(Self::UNMARKED) == Some(Value::Bool(true)) => Some(Held::NamedUnmarked),
            _ => None,
        }
    }

    /// Whether it is the operator who named the folder the scout knows: while that folder is there, his word holds it, not the mark (#245).
    fn holds_by_word(&self) -> bool {
        self.held().is_some_and(Held::named_by_operator)
    }

    /// Writes into `doc` where the library lies and whose word says so; `None` forgets both. The word a scout of before #245 kept is dropped as the new one is
    /// written: the two would say the same fact twice, and then disagree.
    fn place(doc: &mut Map<String, Value>, library: Option<(Held, &Path)>) {
        let Some((held, library)) = library else {
            doc.remove(Self::LIBRARY);
            doc.remove(Self::HELD);
            doc.remove(Self::UNMARKED);
            return;
        };
        doc.insert(Self::LIBRARY.to_string(), json!(library.display().to_string()));
        doc.insert(Self::HELD.to_string(), json!(held.word()));
        doc.remove(Self::UNMARKED);
    }

    /// Keeps the switch, and the library when it is named: the operator's word, with whether the mark stood at its top as he named it. The top is asked at once, as
    /// `set_off` asked the folder's place a moment before.
    pub fn set(&self, off: bool, library: Option<&Path>) {
        let named = library.map(|library| {
            let held = if MarkSeen::of(library) == MarkSeen::Marked { Held::NamedMarked } else { Held::NamedUnmarked };
            (held, library)
        });
        self.state.change(|doc| {
            doc.insert(Self::OFF.to_string(), json!(off));
            if let Some((held, library)) = named {
                Self::place(doc, Some((held, library)));
            }
        });
    }

    /// Where the library lies, moved from `was` to `found` — a folder its mark names, or `None` for not known — only while it is still `was`: a folder the operator named
    /// while the scout looked is his, and stays. Whether it moved. The switch and the way a model is read do not change. A folder the scout found himself is the scout's
    /// find: his word about the one before went with it.
    pub fn relocate(&self, was: Option<&Path>, found: Option<&Path>) -> bool {
        self.state.change(|doc| {
            let still = Self::library_in(doc).as_deref() == was;
            if still {
                Self::place(doc, found.map(|found| (Held::ByMark, found)));
            }
            still
        })
    }

    /// What the scout says of it: the board offers the switch only to a scout that says this.
    pub fn facts(&self) -> Map<String, Value> {
        let mut out = Map::new();
        out.insert("off".to_string(), json!(self.is_off()));
        out.insert("through".to_string(), json!(self.is_off() && !self.from_folder()));
        if let Some(library) = self.library() {
            out.insert("library".to_string(), json!(library.display().to_string()));
        }
        out
    }

    /// The model read from the library on this machine: `raw` is its path inside the library, and the controller's `hint` says what it weighs. A file of another size is another
    /// file, and is not read.
    pub fn read_from_library(&self, raw: &str, hint: Option<&Value>) -> Result<PathBuf, AppError> {
        let refused = |words: String| AppError::with_status(words, 409);
        let Some(library) = self.library() else {
            return Err(refused(format!(
                "the model cache is off on this machine, and where the library lies here is not known (none was named, or its folder is no library any more): {raw} cannot be read"
            )));
        };
        let inside = Path::new(raw);
        if inside.is_absolute() || inside.components().any(|part| matches!(part, std::path::Component::ParentDir)) {
            return Err(refused(format!("the model cache is off on this machine, and {raw} is no path inside its library")));
        }
        let said = hint.filter(|hint| hint.is_object());
        let asked = json!({
            "path": library.join(inside).display().to_string(),
            "size": said.and_then(|hint| hint.get("size")),
            "dir": said.map(|hint| Coerce::truthy(hint.get("dir"))),
        });
        ModelFetcher::in_place(raw, Some(&asked)).ok_or_else(|| {
            refused(format!(
                "the model cache is off on this machine, and its library {} has no {raw} of that size: copy it there, or turn the cache on",
                library.display()
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn setting(name: &str) -> (CacheOff, PathBuf) {
        let folder = std::env::temp_dir().join(format!("caravan-cache-off-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&folder));
        fs::create_dir_all(folder.join("library/model/author")).unwrap();
        fs::write(folder.join("library/model/author/m.gguf"), b"GGUF model").unwrap();
        let state = Arc::new(ScoutState::load(&folder.join("state.json"), 0));
        (CacheOff::new(state), folder)
    }

    #[test]
    fn a_mount_table_is_read_for_the_folders_a_library_can_be() {
        let table = "proc /proc proc rw 0 0\n\
                     tmpfs /run tmpfs rw 0 0\n\
                     /dev/sda2 / ext4 rw 0 0\n\
                     /dev/loop1 /snap/core squashfs ro 0 0\n\
                     systemd-1 /mnt/lib autofs rw 0 0\n\
                     nas:/volume1/lib /mnt/lib nfs4 rw 0 0\n\
                     nas:/share /mnt/my\\040share cifs rw 0 0\n\
                     half-a-line\n";
        let folders = LibraryFinder::mounted(table);
        assert_eq!(
            folders,
            [PathBuf::from("/"), PathBuf::from("/mnt/lib"), PathBuf::from("/mnt/my share")],
            "one share under two kinds is one folder"
        );
    }

    #[test]
    fn one_mark_is_the_library_and_none_or_two_are_a_question() {
        let (_, folder) = setting("finder");
        let (first, second, plain) = (folder.join("first"), folder.join("second"), folder.join("plain"));
        for inner in [&first, &second, &plain] {
            fs::create_dir_all(inner).unwrap();
        }
        let table =
            format!("a {} nfs4 rw 0 0\nb {} nfs4 rw 0 0\nc {} nfs4 rw 0 0\n", first.display(), second.display(), plain.display());
        let wait = Duration::from_secs(5);
        let finder = LibraryFinder::of_table(&table, MarkSeen::of, wait);
        assert_eq!(finder.one(), None, "no mark");
        fs::write(first.join(LibraryMark::NAME), "{}").unwrap();
        assert_eq!(finder.one(), Some(first.clone()), "the mounts are read at each look");
        fs::write(second.join(LibraryMark::NAME), "{}").unwrap();
        assert_eq!(finder.one(), None, "two: which one is the operator's to say");
        fs::remove_file(second.join(LibraryMark::NAME)).unwrap();
        fs::create_dir(plain.join(LibraryMark::NAME)).unwrap();
        assert_eq!(finder.one(), Some(first.clone()), "a folder of that name is no mark");
        assert_eq!(LibraryFinder::of_table("", MarkSeen::of, wait).one(), None, "no mounts");
        assert_eq!(
            LibraryFinder::by(Box::new(|| None), MarkSeen::of, wait).one(),
            None,
            "a machine that does not say its mounts"
        );
        fs::remove_dir_all(folder).unwrap();
    }

    /// A folder with the caravan's mark at its top.
    fn marked(folder: &Path) -> PathBuf {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join(LibraryMark::NAME), r#"{"id": "s1", "name": "Library", "role": "library"}"#).unwrap();
        folder.to_path_buf()
    }

    /// A finder of these mounts, each folder asked as it is.
    fn mounts(folders: &[&Path]) -> LibraryFinder {
        let table: String = folders.iter().map(|folder| format!("sierra:/share {} nfs4 rw 0 0\n", folder.display())).collect();
        LibraryFinder::of_table(&table, MarkSeen::of, Duration::from_secs(5))
    }

    /// What a scout of before #245 left in its state: the folder, and the word that its mark did not stand at its top, with nothing of whose word it was.
    #[test]
    fn a_folder_an_older_scout_took_without_its_mark_is_still_held_by_the_operators_word() {
        let (off, folder) = setting("older-state");
        let (nas, local) = (folder.join("nas"), marked(&folder.join("local")));
        fs::create_dir_all(&nas).unwrap();
        off.state.change(|doc| {
            doc.insert("cacheOff".to_string(), json!(true));
            doc.insert("libraryHere".to_string(), json!(nas.display().to_string()));
            doc.insert("libraryUnmarked".to_string(), json!(true));
        });
        assert_eq!(off.held(), Some(Held::NamedUnmarked), "the old word is read as his, and as the weaker case of it");
        assert_eq!(mounts(&[&nas, &local]).keep_true(&off), None, "and it holds the folder the same way");
        assert_eq!(off.library(), Some(nas.clone()));
        fs::remove_dir_all(&nas).unwrap();
        mounts(&[&local]).keep_true(&off).unwrap();
        assert_eq!(off.held(), Some(Held::ByMark), "gone: the mark found another, and whose word it is now is said in full");
        assert_eq!(off.state.get("libraryUnmarked"), None, "the old word goes as soon as the new one can say all of it");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_look_says_the_mark_the_folder_and_what_is_no_folder() {
        let (_, folder) = setting("seen");
        let library = marked(&folder.join("marked"));
        assert_eq!(MarkSeen::of(&library), MarkSeen::Marked);
        assert_eq!(MarkSeen::of(&folder.join("library")), MarkSeen::Unmarked, "a folder of models with no mark at its top");
        fs::create_dir(folder.join("library").join(LibraryMark::NAME)).unwrap();
        assert_eq!(MarkSeen::of(&folder.join("library")), MarkSeen::Unmarked, "a folder of that name is no mark");
        assert_eq!(MarkSeen::of(&folder.join("none")), MarkSeen::Gone, "nothing there");
        fs::write(folder.join("plain.txt"), b"text").unwrap();
        assert_eq!(MarkSeen::of(&folder.join("plain.txt")), MarkSeen::Gone, "a file is no folder");
        assert_eq!(MarkSeen::of(&folder.join("plain.txt/inner")), MarkSeen::Gone, "nothing stands under a file");
        std::os::unix::fs::symlink(folder.join("nowhere"), folder.join("dangling")).unwrap();
        assert_eq!(MarkSeen::of(&folder.join("dangling")), MarkSeen::Gone, "a link that leads nowhere");
        std::os::unix::fs::symlink(&library, folder.join("link")).unwrap();
        assert_eq!(MarkSeen::of(&folder.join("link")), MarkSeen::Marked, "a link to a library is followed");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_folder_the_scout_found_is_no_library_without_its_mark_and_the_operator_named_stays_while_it_is_there() {
        let (off, folder) = setting("unmarked");
        let (found, other) = (marked(&folder.join("found")), marked(&folder.join("other")));
        off.set(true, None);
        assert!(off.relocate(None, Some(&found)), "the scout found it by its mark");
        assert_eq!(off.held(), Some(Held::ByMark), "the scout's find, not the operator's word");
        fs::remove_file(found.join(LibraryMark::NAME)).unwrap();
        let words = mounts(&[&found, &other]).keep_true(&off).unwrap();
        assert_eq!(off.library(), Some(other.clone()), "its mark gone, it is no library; the mark stands elsewhere");
        assert!(words.contains("no mark stands at its top") && words.contains(&other.display().to_string()), "{words}");
        assert_eq!(off.held(), Some(Held::ByMark), "and the find that came instead is the scout's, too");
        let plain = folder.join("library");
        off.set(true, Some(&plain));
        assert_eq!(off.held(), Some(Held::NamedUnmarked), "named with no mark at its top");
        assert_eq!(mounts(&[&other]).keep_true(&off), None, "the operator's word holds it, not the mark");
        assert_eq!(off.library(), Some(plain.clone()));
        fs::remove_dir_all(&plain).unwrap();
        mounts(&[&other]).keep_true(&off).unwrap();
        assert_eq!(off.library(), Some(other.clone()), "gone, it is no library, whoever named it");
        assert_eq!(off.held(), Some(Held::ByMark), "the mark found it: the mark holds it");
        fs::remove_dir_all(folder).unwrap();
    }

    /// The late share of #245: the operator named the library on the share, the share mounts after the scout starts, and one other mount holds its mark.
    #[test]
    fn a_folder_the_operator_named_waits_for_its_share_and_is_not_swapped_for_another_mark() {
        let (off, folder) = setting("late-share");
        let (nas, local) = (marked(&folder.join("nas")), marked(&folder.join("local")));
        off.set(true, Some(&nas));
        assert_eq!(off.held(), Some(Held::NamedMarked), "his word, with its mark at the top");
        // The machine rebooted and the share mounted after the scout: a bare folder stands where the library lies.
        fs::remove_file(nas.join(LibraryMark::NAME)).unwrap();
        let mut finder = mounts(&[&nas, &local]);
        assert_eq!(finder.keep_true(&off), None, "his folder stands: the scout does not choose another library in his place");
        assert_eq!(off.library(), Some(nas.clone()), "and it stays, though the mark stands on the local disk");
        // The share comes up: its mark is where he said it is, and nothing was ever moved.
        fs::write(nas.join(LibraryMark::NAME), "{}").unwrap();
        assert_eq!(finder.keep_true(&off), None, "the mark at his folder: nothing to say");
        assert_eq!(off.library(), Some(nas.clone()));
        // Negative pin: his word holds the folder he named, not the mount under it. One that is no longer there is no library.
        fs::remove_dir_all(&nas).unwrap();
        let words = mounts(&[&nas, &local]).keep_true(&off).unwrap();
        assert_eq!(off.library(), Some(local), "gone is not late: the mark that stands says where the library is now");
        assert!(words.contains("no folder is there"), "{words}");
        fs::remove_dir_all(folder).unwrap();
    }

    /// A look that hangs as a share that is gone does, until a file `go` stands in the folder; each look writes a line to `asked` in the folder first.
    /// A path that is no full path is said nothing of: a broken copy of the rule must not write into the folder the tests run in.
    fn hanging(folder: &Path) -> MarkSeen {
        if !folder.is_absolute() {
            return MarkSeen::Unknown;
        }
        let asked = fs::OpenOptions::new().create(true).append(true).open(folder.join("asked"));
        drop(asked.and_then(|mut asked| std::io::Write::write_all(&mut asked, b"asked\n")));
        for _ in 0..3000 {
            if folder.join("go").exists() {
                return MarkSeen::of(folder);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        MarkSeen::Unknown
    }

    #[test]
    fn a_library_that_does_not_answer_stays_and_is_asked_once() {
        let (off, folder) = setting("silent");
        let library = folder.join("library");
        off.set(true, Some(&library));
        let asked = || fs::read_to_string(library.join("asked")).unwrap_or_default().lines().count();
        let mut finder = LibraryFinder::of_table("", hanging, Duration::from_secs(1));
        assert_eq!(finder.still(&library), MarkSeen::Unknown, "a look slower than the wait says nothing");
        assert_eq!(finder.keep_true(&off), None, "silence is not absence: the library stays");
        assert_eq!(off.library(), Some(library.clone()));
        for _ in 0..200 {
            if asked() > 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(asked(), 1, "the look that hangs is waited for again, not asked anew");
        fs::write(library.join("go"), b"").unwrap();
        // A loaded machine may take longer than the wait to let a look go on: each pass that hears nothing waits for the same look again.
        let mut answer = || (0..10).map(|_| finder.still(&library)).find(|seen| *seen != MarkSeen::Unknown);
        assert_eq!(answer(), Some(MarkSeen::Unmarked), "the look that hung answers in the end, and that answer is read");
        assert_eq!(asked(), 1, "it was that one look");
        assert_eq!(answer(), Some(MarkSeen::Unmarked));
        assert_eq!(asked(), 2, "one look answered: the next pass asks anew");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_look_that_hangs_is_let_go_once_the_library_is_another_folder() {
        let (_, folder) = setting("silent-other");
        let (silent, other) = (folder.join("library"), marked(&folder.join("other")));
        fs::write(other.join("go"), b"").unwrap();
        let mut finder = LibraryFinder::of_table("", hanging, Duration::from_millis(300));
        assert_eq!(finder.still(&silent), MarkSeen::Unknown, "a look that hangs");
        let answered = (0..10).map(|_| finder.still(&other)).find(|seen| *seen != MarkSeen::Unknown);
        assert_eq!(answered, Some(MarkSeen::Marked), "another folder is asked anew, not answered by the look at the one before");
        fs::write(silent.join("go"), b"").unwrap();
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_folder_the_operator_named_while_the_scout_looked_is_not_written_over() {
        let (off, folder) = setting("named-meanwhile");
        let (was, named, found) = (folder.join("was"), folder.join("library"), marked(&folder.join("found")));
        assert!(off.relocate(None, Some(&was)));
        off.set(true, Some(&named));
        assert!(
            !off.relocate(Some(&was), Some(&found)),
            "the scout looked at the folder it knew; the operator named another meanwhile"
        );
        assert_eq!(off.library(), Some(named.clone()));
        assert_eq!(off.held(), Some(Held::NamedUnmarked), "his word, as he said it");
        assert!(!off.relocate(Some(&was), None), "nor forgotten");
        assert_eq!(off.library(), Some(named));
        assert!(off.relocate(Some(&folder.join("library")), None));
        assert_eq!((off.library(), off.held()), (None, None), "forgotten: where it lies, and whose word said it");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_folder_carries_the_mark_only_with_the_mark_s_file_at_its_top() {
        let (_, folder) = setting("carries");
        let library = folder.join("library");
        assert!(!LibraryFinder::carries_mark(&library), "a bare folder: a share not mounted leaves just that");
        fs::write(library.join(LibraryMark::NAME), "{}").unwrap();
        assert!(LibraryFinder::carries_mark(&library));
        assert!(!LibraryFinder::carries_mark(&folder.join("nowhere")), "nothing there");
        assert!(!LibraryFinder::carries_mark(&library.join("model")), "the mark of a library is at its top, not below it");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn it_is_on_until_turned_off_and_says_so() {
        let (off, folder) = setting("says");
        assert!(!off.is_off());
        assert_eq!(
            off.facts(),
            Map::from_iter([("off".to_string(), json!(false)), ("through".to_string(), json!(false))]),
            "on, and no library named"
        );
        off.set(true, None);
        assert_eq!(off.facts()["through"], json!(true), "off: through the controller, for nobody named a folder");
        off.choose(true);
        assert_eq!(off.facts()["through"], json!(false), "the operator's word: from the folder");
        off.choose(false);
        off.set(true, Some(&folder.join("library")));
        assert!(off.is_off());
        assert_eq!(off.facts()["library"], json!(folder.join("library").display().to_string()));
        off.set(false, None);
        assert!(!off.is_off());
        assert!(off.library().is_some(), "turned on again, the library is still known");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_model_is_read_where_the_library_lies_and_nowhere_else() {
        let (off, folder) = setting("reads");
        let library = folder.join("library");
        assert_eq!(off.read_from_library("model/author/m.gguf", None).unwrap_err().status, 409, "no library named");
        off.set(true, Some(&library));
        let right = json!({"path": "/data/models/model/author/m.gguf", "size": 10});
        assert_eq!(off.read_from_library("model/author/m.gguf", Some(&right)).unwrap(), library.join("model/author/m.gguf"));
        assert_eq!(
            off.read_from_library("model/author/m.gguf", None).unwrap(),
            library.join("model/author/m.gguf"),
            "no size said: nothing to differ from"
        );
        let other = json!({"path": "/data/models/model/author/m.gguf", "size": 11});
        assert!(
            off.read_from_library("model/author/m.gguf", Some(&other)).unwrap_err().message.contains("of that size"),
            "another file of that name is not read"
        );
        assert_eq!(off.read_from_library("model/none.gguf", None).unwrap_err().status, 409);
        for outside in ["../state.json", "/etc/passwd", "model/../../state.json"] {
            assert!(off.read_from_library(outside, None).unwrap_err().message.contains("no path inside"), "{outside}");
        }
        let dir = json!({"path": "/data/models/model/author", "dir": true});
        assert_eq!(
            off.read_from_library("model/author", Some(&dir)).unwrap(),
            library.join("model/author"),
            "a model that is a folder"
        );
        fs::remove_dir_all(folder).unwrap();
    }
}
