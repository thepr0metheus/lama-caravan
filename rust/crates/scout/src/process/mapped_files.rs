//! What a running cell holds of its model files by a map, and how much of that lies in memory, file by file (#502, #516).
//!
//! A model a server maps is read page by page, and a page it does not touch stays on the disk. llama.cpp reads its table of
//! n-grams that way on purpose (`--lazy-mode`), and leaves its tensors on the processor as pages of the file: the Qwen4 cell of
//! the GPU machine mapped 12 GiB of its two files and held none of it in memory (2026-12-06, `/proc/<pid>/smaps`, the analysis of #501),
//! and nothing the scout said could tell that cell from one that holds its model whole. These two figures can: what is mapped,
//! and how much of it is in memory now; the rest lives on the disk while the cell runs. Each file says its own (#516): a part of
//! a model is a file — a part of a split GGUF that holds the table of n-grams, Strata's Engram — and one sum over the cell said
//! not which of its files stays on the disk.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// What the processes of a cell map of one file, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct MappedFile {
    /// Every byte of the file the processes map (`Size` of each mapping).
    mapped: u64,
    /// Of those, the bytes in memory now (`Rss`): pages of the file the kernel holds, and may take back.
    resident: u64,
}

/// What the processes of a cell map of the files under its model's folders: each file they map, by its path as the kernel names
/// it. A file they do not map is not in it — never a file of nought.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MappedFiles {
    files: BTreeMap<String, MappedFile>,
}

impl MappedFiles {
    const KIB: u64 = 1024;

    /// What `smaps` of each of `pids` under `proc_root` says of the mappings of files that lie under one of `folders`, file by
    /// file. One file mapped by two processes of the cell — Strata's server and its engine — is said once, by the larger of the
    /// two; a file mapped in pieces by one process is the sum of its pieces. `None` where no process's `smaps` reads: another
    /// system, a process of another user, all of them gone — never an empty list, which would say «maps nothing» of a cell nobody
    /// looked at.
    pub fn read(proc_root: &Path, pids: &[i64], folders: &[PathBuf]) -> Option<Self> {
        let mut most = Self::default();
        let mut read_any = false;
        for pid in pids {
            let Ok(text) = fs::read_to_string(proc_root.join(pid.to_string()).join("smaps")) else {
                continue;
            };
            read_any = true;
            for (path, file) in Self::of_text(&text, folders) {
                let kept = most.files.entry(path).or_default();
                kept.mapped = kept.mapped.max(file.mapped);
                kept.resident = kept.resident.max(file.resident);
            }
        }
        read_any.then_some(most)
    }

    /// The files as a cell's view says them (#516): `[{path, mappedBytes, residentBytes}]` in the order of their paths; `[]` where
    /// the processes were looked at and map none of them.
    pub fn json(&self) -> Value {
        let files = self
            .files
            .iter()
            .map(|(path, file)| json!({"path": path, "mappedBytes": file.mapped, "residentBytes": file.resident}));
        Value::Array(files.collect())
    }

    /// One process's `smaps`, file by file: the sum of `Size` and `Rss` of its mappings of each file under one of `folders`.
    fn of_text(text: &str, folders: &[PathBuf]) -> BTreeMap<String, MappedFile> {
        let mut found: BTreeMap<String, MappedFile> = BTreeMap::new();
        let mut current: Option<String> = None;
        for line in text.lines() {
            let mut words = line.split_whitespace();
            let Some(first) = words.next() else {
                continue;
            };
            if let Some(key) = first.strip_suffix(':') {
                let Some(path) = &current else {
                    continue;
                };
                // absent-ok: a field of no number is a field this reader does not count.
                let kib = words.next().and_then(|said| said.parse::<u64>().ok()).unwrap_or(0);
                let file = found.entry(path.clone()).or_default();
                match key {
                    "Size" => file.mapped += kib * Self::KIB,
                    "Rss" => file.resident += kib * Self::KIB,
                    _ => {}
                }
                continue;
            }
            // A mapping's head: `start-end perms offset dev inode path`; the path is what is left after the inode, spaces and all.
            current = Self::path_of(line).filter(|path| folders.iter().any(|folder| Path::new(path).starts_with(folder)));
        }
        found
    }

    /// The file a mapping's head names; `None` for memory of no file (`[heap]`, an anonymous map) and a head that does not read.
    fn path_of(head: &str) -> Option<String> {
        let mut rest = head;
        for _ in 0..5 {
            rest = rest.trim_start().split_once(char::is_whitespace)?.1;
        }
        let path = rest.trim();
        // A file deleted under its map is still the file it was: the kernel says so after its name.
        let path = path.strip_suffix(" (deleted)").unwrap_or(path);
        path.starts_with('/').then(|| path.to_string())
    }

    /// The folders a cell's model files lie in, as the kernel names them in a map: each named file's folder, a named folder
    /// itself, with links followed. A path that is not there names no folder. The folder and not the file, because a model in
    /// parts is named by its first part and mapped in all of them, and a process maps only what it opened: the folder of its
    /// model holds nothing else it maps.
    pub fn folders_of(named: &[String]) -> Vec<PathBuf> {
        let mut folders: Vec<PathBuf> = named
            .iter()
            .filter_map(|path| fs::canonicalize(path).ok())
            .filter_map(|real| if real.is_dir() { Some(real) } else { real.parent().map(Path::to_path_buf) })
            .collect();
        folders.sort();
        folders.dedup();
        folders
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::tests::TestFolder;

    /// The two files of the GPU machine's Qwen4 cell as its `smaps` showed them on 2026-12-06 (#501), in small numbers: the first part
    /// mapped in two pieces with little in memory, the second — its table of n-grams — mapped whole and none of it in memory;
    /// beside them a library of the program and the cell's own heap, which are no model files.
    const SMAPS: &str = "\
7f0000000000-7f0004e20000 r--s 00000000 09:7f 1234 /mnt/nvme/m/Qwen4-00001-of-00002.gguf
Size:              80000 kB
Rss:                 100 kB
Pss:                 100 kB
7f0005000000-7f0005100000 r--s 04e20000 09:7f 1234 /mnt/nvme/m/Qwen4-00001-of-00002.gguf
Size:               1024 kB
Rss:                  24 kB
7f1000000000-7f1100000000 r--s 00000000 09:7f 1235 /mnt/nvme/m/Qwen4-00002-of-00002.gguf
Size:            4194304 kB
Rss:                   0 kB
7f2000000000-7f2000100000 r-xp 00000000 08:02 99 /home/sierra/engines/server/libggml-cuda.so
Size:               1024 kB
Rss:                1024 kB
55d000000000-55d000400000 rw-p 00000000 00:00 0                          [heap]
Size:               4096 kB
Rss:                4096 kB
";

    /// The folder the two files lie in.
    const MODEL: &str = "/mnt/nvme/m";

    /// A `/proc` of the test's own, `pid`'s `smaps` in it saying `text`.
    fn proc_with(proc_root: &TestFolder, pid: i64, text: &str) {
        let at = proc_root.path.join(pid.to_string());
        fs::create_dir_all(&at).unwrap();
        fs::write(at.join("smaps"), text).unwrap();
    }

    /// Issue #516, the first word of its acceptance: a cell whose model is two files says two sets of figures, each file its own —
    /// what is mapped of it and how much of that is in memory — where it said one sum for the whole cell (#502).
    #[test]
    fn a_cell_of_two_files_says_each_file_by_its_own_figures() {
        let proc_root = TestFolder::new("mapped-files");
        proc_with(&proc_root, 100, SMAPS);
        let said = MappedFiles::read(&proc_root.path, &[100], &[PathBuf::from(MODEL)]).unwrap();
        assert_eq!(
            said.json(),
            json!([
                {"path": "/mnt/nvme/m/Qwen4-00001-of-00002.gguf", "mappedBytes": (80000 + 1024) * 1024, "residentBytes": (100 + 24) * 1024},
                {"path": "/mnt/nvme/m/Qwen4-00002-of-00002.gguf", "mappedBytes": 4_194_304_u64 * 1024, "residentBytes": 0},
            ]),
            "the first part's two pieces summed, the table of n-grams mapped whole and none of it in memory; the library of the engine and \
             the heap are not the model's"
        );
    }

    /// The second: a file the cell does not map is not said at all, never as a file of nought; a cell that maps none of its files
    /// says an empty list, and a cell nobody could look at says no list.
    #[test]
    fn a_file_the_cell_does_not_map_is_not_said_as_nought() {
        let proc_root = TestFolder::new("mapped-none");
        let folders = [PathBuf::from(MODEL)];
        // Negative: no `smaps` reads — another system, a process gone — and the answer is no answer, not «maps nothing».
        assert_eq!(MappedFiles::read(&proc_root.path, &[100], &folders), None);
        assert_eq!(MappedFiles::read(&proc_root.path, &[], &folders), None, "no process, no look");
        // The first part alone mapped: the second, which lies in the same folder, is no entry of nought.
        let first: String = SMAPS.lines().take(7).map(|line| format!("{line}\n")).collect();
        proc_with(&proc_root, 100, &first);
        let one = MappedFiles::read(&proc_root.path, &[100], &folders).unwrap().json();
        assert_eq!(one.as_array().map(Vec::len), Some(1), "one file mapped, one said: {one}");
        assert_eq!(one[0]["path"], "/mnt/nvme/m/Qwen4-00001-of-00002.gguf");
        // A process that reads its model with no map (`--load-mode none`): it was looked at, and maps none of it.
        assert_eq!(MappedFiles::read(&proc_root.path, &[100], &[PathBuf::from("/elsewhere")]).unwrap().json(), json!([]));
    }

    /// The third: the server and its engine both map the same files — Strata's do — and each file is said once, by the larger word
    /// of the two, whichever process said it first.
    #[test]
    fn one_file_of_two_processes_is_said_once_by_the_larger() {
        let proc_root = TestFolder::new("mapped-twice");
        proc_with(&proc_root, 100, SMAPS);
        // The engine touched more of the table and less of the first part than the server did.
        let engine = SMAPS
            .replace("Rss:                   0 kB", "Rss:                2048 kB")
            .replace("Rss:                 100 kB", "Rss:                  10 kB");
        proc_with(&proc_root, 101, &engine);
        let both = MappedFiles::read(&proc_root.path, &[100, 101], &[PathBuf::from(MODEL)]).unwrap();
        assert_eq!(
            both.json(),
            json!([
                {"path": "/mnt/nvme/m/Qwen4-00001-of-00002.gguf", "mappedBytes": (80000 + 1024) * 1024, "residentBytes": (100 + 24) * 1024},
                {"path": "/mnt/nvme/m/Qwen4-00002-of-00002.gguf", "mappedBytes": 4_194_304_u64 * 1024, "residentBytes": 2048 * 1024},
            ]),
            "each file mapped once, and in memory what the process that touched it most holds — not the sum, not the last word"
        );
    }

    #[test]
    fn a_part_deleted_under_its_map_is_said_by_its_name() {
        let proc_root = TestFolder::new("mapped-deleted");
        let deleted = "\
7f3000000000-7f3000001000 r--p 00000000 09:7f 77 /mnt/nvme/m/old name.gguf (deleted)
Size:                  4 kB
Rss:                   4 kB
";
        proc_with(&proc_root, 100, deleted);
        let said = MappedFiles::read(&proc_root.path, &[100], &[PathBuf::from(MODEL)]).unwrap();
        assert_eq!(
            said.json(),
            json!([{"path": "/mnt/nvme/m/old name.gguf", "mappedBytes": 4096, "residentBytes": 4096}]),
            "a file deleted under its map still weighs what it maps, under the name it had, spaces and all"
        );
    }

    #[test]
    fn the_folders_of_a_cell_are_where_its_named_files_lie() {
        let place = TestFolder::new("mapped-folders");
        let model = place.path.join("m/Qwen4-00001-of-00002.gguf");
        fs::create_dir_all(model.parent().unwrap()).unwrap();
        fs::write(&model, b"GGUF").unwrap();
        let pack = place.path.join("pack");
        fs::create_dir_all(&pack).unwrap();
        let named =
            [model.display().to_string(), pack.display().to_string(), model.display().to_string(), "/no/such/file".to_string()];
        let real = |path: &Path| fs::canonicalize(path).unwrap();
        let mut expected = vec![real(&place.path.join("m")), real(&pack)];
        expected.sort();
        assert_eq!(
            MappedFiles::folders_of(&named),
            expected,
            "a file's folder, a folder itself, each once, and nothing for what is not there"
        );
    }
}
