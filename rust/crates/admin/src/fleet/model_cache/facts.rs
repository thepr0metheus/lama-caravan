//! A scout's word on its model cache, cleaned for the machine's record: what the record keeps, and what a scout that says less is answered for by nothing.

use super::*;
use rules::KeptCopies;

/// A scout's word on its model cache, cleaned for the machine's record.
pub struct ModelCacheFacts;

impl ModelCacheFacts {
    pub(super) const FOLDERS: usize = 8;

    /// Only a cache confirmed to be this machine's can replace the last report.
    pub(super) fn read(scout: &ScoutCall<'_>) -> Option<Value> {
        let (said, checked) = scout.reading("/api/llama-node/cache", 10);
        if !Coerce::truthy(said.get("ok")) {
            return None;
        }
        let facts = Self::clean(Some(&said))?;
        scout.check_legacy(checked).ok()?;
        Some(facts)
    }

    /// The block as the record keeps it; `None` for a scout that keeps no cache.
    pub fn clean(raw: Option<&Value>) -> Option<Value> {
        let raw = raw.filter(|raw| raw.is_object())?;
        let keep = MachineModels::count(raw.get("keep")).filter(|keep| *keep != 0)?;
        let mut out = json!({
            "keep": keep,
            "managedBytes": MachineModels::count(raw.get("managedBytes")),
            "foreign": Self::foreign(raw.get("foreign")),
            "disk": Self::disk(raw.get("disk")),
        });
        Self::policy(raw, &mut out);
        if raw.get("budgetBytes").is_some() {
            Coerce::put(
                &mut out,
                "budgetBytes",
                json!(MachineModels::count(raw.get("budgetBytes")).filter(|budget| *budget != 0)),
            );
        }
        // The bound the machine's disk can give this shelf's limit (#164): the record carries the scout's number so that the
        // page shows the bound it refuses above, and counts none of its own. Unsaid when the disk did not say.
        if let Some(bound) = MachineModels::count(raw.get("budgetMaxBytes")).filter(|bound| *bound != 0) {
            Coerce::put(&mut out, "budgetMaxBytes", json!(bound));
        }
        for key in ["dir", "dirOwn"] {
            if let Some(folder) = raw.get(key).and_then(Value::as_str).map(Coerce::strip).filter(|folder| folder.starts_with('/'))
            {
                Coerce::put(&mut out, key, json!(folder.chars().take(500).collect::<String>()));
            }
        }
        // Said only by a scout that can turn its cache off: the board offers the switch to no other.
        if let Some(off) = raw.get("off").and_then(Value::as_bool) {
            Coerce::put(&mut out, "off", json!(off));
        }
        for said in ["through", "canThrough", "dirChosen", KeptCopies::RULE] {
            if let Some(word) = raw.get(said).and_then(Value::as_bool) {
                Coerce::put(&mut out, said, json!(word));
            }
        }
        if let Some(library) = raw.get("library").and_then(Value::as_str).map(Coerce::strip).filter(|said| said.starts_with('/'))
        {
            let library: String = library.chars().take(500).collect();
            Coerce::put(&mut out, "library", json!(library));
        }
        if let Some(work) = Self::work(raw.get("work")) {
            Coerce::put(&mut out, "work", work);
        }
        if let Some(data) = Self::engine_data(raw.get("engineData")) {
            Coerce::put(&mut out, "engineData", data);
        }
        if let Some(copies) = Self::copies(raw.get("copies"), raw.get("copiesMore")) {
            Coerce::put(&mut out, "copies", copies);
        }
        if let Some(moving) = Self::moving(raw.get("moving")) {
            Coerce::put(&mut out, "moving", moving);
        }
        if let Some(words) = raw.get("moveError").and_then(Value::as_str).map(Coerce::strip).filter(|words| !words.is_empty()) {
            Coerce::put(&mut out, "moveError", json!(words.chars().take(500).collect::<String>()));
        }
        Some(out)
    }

    /// Which library models this machine holds a copy of (issue #170): the library-relative names the scout read off its cache, and `more` with them when the
    /// cache holds more than one report carries — the flag travels with the names instead of the names being cut short in silence, because a name missing from
    /// a short list says nothing, and the board is told so rather than handed an absence nobody measured. One shape for both, so the page never reads an
    /// absence of a key as a second kind of answer. A name is a path inside the library; what does not read as one is left out rather than guessed at.
    /// Unsaid by a scout that keeps no cache: no key, and the board keeps the verdict it had before the machine could say.
    fn copies(raw: Option<&Value>, more: Option<&Value>) -> Option<Value> {
        let names: Vec<String> = raw?
            .as_array()?
            .iter()
            .filter_map(|name| name.as_str().map(Coerce::strip).filter(|name| !name.is_empty()))
            .map(|name| name.chars().take(500).collect())
            .collect();
        // absent-ok: a machine that holds no copy says an empty list; `more` is said only when it is true.
        let mut out = Map::new();
        out.insert("files".to_string(), json!(names));
        if Coerce::truthy(more) {
            out.insert("more".to_string(), json!(true));
        }
        Some(Value::Object(out))
    }

    /// A folder's files on their way (2026-11-03): which folder, where to, how far. Unsaid or unreadable, no move is said.
    fn moving(raw: Option<&Value>) -> Option<Value> {
        let raw = raw.filter(|raw| raw.is_object())?;
        let what = raw.get("what").and_then(Value::as_str).filter(|what| ["cache", "work"].contains(what))?;
        let to = raw.get("to").and_then(Value::as_str).map(Coerce::strip).filter(|to| to.starts_with('/'))?;
        let (done, total) = (MachineModels::count(raw.get("doneBytes"))?, MachineModels::count(raw.get("totalBytes"))?);
        Some(json!({"what": what, "to": to.chars().take(500).collect::<String>(), "doneBytes": done, "totalBytes": total}))
    }

    /// The copies the shelf keeps for the assemblies of the machine's on-demand groups (issue #303): the whole of the shelf's word — how
    /// many assemblies it holds files for — and a page's worth of the assemblies themselves, `heldMore` saying the list was cut short. The
    /// count is the shelf's word and not what a log of twenty starts remembers, which is the reason this exists beside the log. A shelf that
    /// is never asked to hold says no number, and no number is said as a null: not as zero, which a page would read as «asked, and nothing to
    /// hold». A scout of before says nothing of held copies: no key, and the board says nothing of them.
    fn held(raw: Option<&Value>) -> Option<Value> {
        let raw = raw.filter(|raw| raw.is_object())?;
        let mut said = Map::new();
        let Some(count) = raw.get("assemblies").and_then(Value::as_u64) else {
            said.insert("assemblies".to_string(), Value::Null);
            return Some(Value::Object(said));
        };
        let rows: Vec<Value> = raw
            .get("cells")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|row| {
                let cell = Coerce::stripped(row.get("cell"));
                let files = row.get("files").and_then(Value::as_array)?;
                (!cell.is_empty()).then(|| {
                    let files: Vec<&str> = files.iter().filter_map(Value::as_str).collect();
                    json!({"cell": cell, "files": files})
                })
            })
            .take(Self::FOLDERS)
            .collect();
        said.insert("assemblies".to_string(), json!(count));
        said.insert("cells".to_string(), json!(rows));
        if (count as usize) > rows.len() {
            said.insert("heldMore".to_string(), json!(true));
        }
        Some(Value::Object(said))
    }

    /// Match one measurement to each listed path. A malformed extension must not hide the legacy row.
    fn file_facts(row: &Value, files: &[Value]) -> Option<Vec<Value>> {
        let facts = row.get("fileFacts")?.as_array()?;
        if facts.len() != files.len() {
            return None;
        }
        let mut names: std::collections::BTreeSet<_> = files.iter().filter_map(Value::as_str).collect();
        facts
            .iter()
            .map(|fact| {
                let file = fact.get("file")?.as_str()?;
                if !names.remove(file) {
                    return None;
                }
                let bytes = fact.get("bytes")?.as_u64()?;
                let used = fact.get("inUse")?.as_bool()?;
                let last = fact.get("lastRun")?.as_i64();
                Some(json!({"file":file,"bytes":bytes,"inUse":used,"lastRun":last}))
            })
            .collect()
    }

    fn inventory(raw: &Value, out: &mut Value) {
        if let Some(rows) = raw.get("inventory").and_then(Value::as_array) {
            let inventory: Vec<Value> = rows
                .iter()
                .filter_map(|row| {
                    let name = row.get("name")?.as_str()?.chars().take(500).collect::<String>();
                    let bytes = MachineModels::count(row.get("bytes"))?;
                    let files = row.get("files")?.as_array()?;
                    if files.iter().any(|file| file.as_str().is_none()) {
                        return None;
                    }
                    let mut group = json!({"name": name, "bytes": bytes, "files": files,
                    "completeFiles": MachineModels::count(row.get("completeFiles")),
                    "totalFiles": MachineModels::count(row.get("totalFiles")),
                    "progressParts": row.get("progressParts").and_then(Value::as_f64).filter(|value| value.is_finite() && *value >= 0.0),
                    "complete": row.get("complete").and_then(Value::as_bool),
                    "loading": row.get("loading").and_then(Value::as_bool),
                    "inUse": row.get("inUse").and_then(Value::as_bool),
                    "held": row.get("held").and_then(Value::as_bool)});
                    if let Some(facts) = Self::file_facts(row, files) {
                        Coerce::put(&mut group, "fileFacts", json!(facts));
                    }
                    Some(group)
                })
                .collect();
            Coerce::put(out, "inventory", json!(inventory));
        }
    }

    fn policy(raw: &Value, out: &mut Value) {
        Self::inventory(raw, out);
        for key in ["modelsBytes", "madeBytes"] {
            if let Some(bytes) = MachineModels::count(raw.get(key)) {
                Coerce::put(out, key, json!(bytes));
            }
        }
        if let Some(bytes) = raw.get("reserveBytes").and_then(Value::as_u64).filter(|bytes| *bytes > 0) {
            Coerce::put(out, "reserveBytes", json!(bytes));
        }
    }

    /// The SSD cache, said only by a scout that keeps it apart (2026-11-03): the folder and whether the operator chose it; what lies in it — the copies of the models and what
    /// the cells made from them — and its limit over the copies; its disk, and whether that disk spins. What a scout does not say is left out, not made up.
    fn work(raw: Option<&Value>) -> Option<Value> {
        let raw = raw.filter(|raw| raw.is_object())?;
        let folder = raw.get("dir").and_then(Value::as_str).map(Coerce::strip).filter(|folder| folder.starts_with('/'))?;
        let folder: String = folder.chars().take(500).collect();
        let chosen = raw.get("chosen").and_then(Value::as_bool)?;
        let mut out = json!({"dir": folder, "chosen": chosen, "bytes": MachineModels::count(raw.get("bytes"))});
        for key in ["modelsBytes", "madeBytes", "budgetBytes", "budgetMaxBytes"] {
            if let Some(bytes) = MachineModels::count(raw.get(key)) {
                Coerce::put(&mut out, key, json!(bytes));
            }
        }
        for key in ["budgetChosen", "rotational"] {
            if let Some(word) = raw.get(key).and_then(Value::as_bool) {
                Coerce::put(&mut out, key, json!(word));
            }
        }
        if raw.get("disk").is_some() {
            Coerce::put(&mut out, "disk", Self::disk(raw.get("disk")));
        }
        if let Some(models) = Self::folders(raw.get("models")) {
            Coerce::put(&mut out, "models", json!(models));
        }
        Self::inventory(raw, &mut out);
        // The copies this shelf keeps for the assemblies of the machine's on-demand group (issue #303), as `held` reads them.
        if let Some(held) = Self::held(raw.get("held")) {
            Coerce::put(&mut out, "held", held);
        }
        // What the cells made on this shelf, folder by folder (issue #252): the shelf said one sum for all of them, so an operator looking for
        // what eats the disk of a shelf he can see had a number and no name. The scout caps this list at the same eight and says `madeMore` when
        // it cut it short; a scout that names no folders says neither key, which is not an empty list.
        if let Some(made) = Self::folders(raw.get("made")) {
            Coerce::put(&mut out, "made", json!(made));
            if Coerce::truthy(raw.get("madeMore")) {
                Coerce::put(&mut out, "madeMore", json!(true));
            }
        }
        Some(out)
    }

    /// The folders a shelf names: their names and what they weigh, in the scout's order, at most `FOLDERS` of them — the record's answer is a
    /// page's worth, not a disk's worth. `None` when the scout named no folders at all, so that the record says nothing rather than naming an
    /// empty shelf; a row without a name or without a weight is dropped, not drawn as «0 bytes».
    fn folders(raw: Option<&Value>) -> Option<Vec<Value>> {
        Some(
            raw.and_then(Value::as_array)?
                .iter()
                .filter_map(|row| {
                    let name: String = Coerce::stripped(row.get("name")).chars().take(300).collect();
                    let bytes = MachineModels::count(row.get("bytes"))?;
                    (!name.is_empty()).then(|| json!({"name": name, "bytes": bytes}))
                })
                .take(Self::FOLDERS)
                .collect(),
        )
    }

    /// The engine's own data folders the operator named (issue #258): each folder with whether it stands and what it weighs — a folder that is gone is named as gone,
    /// never weighed as zero — and the totals over the folders that stand, said only when folders are named. A scout from before the folders says no block at all.
    fn engine_data(raw: Option<&Value>) -> Option<Value> {
        let raw = raw.filter(|raw| raw.is_object())?;
        let dirs: Vec<Value> = raw
            .get("dirs")
            .and_then(Value::as_array)?
            .iter()
            .filter_map(|row| {
                let dir = row.get("dir")?.as_str().map(Coerce::strip).filter(|dir| dir.starts_with('/'))?;
                let exists = row.get("exists")?.as_bool()?;
                let mut out = json!({"dir": dir.chars().take(500).collect::<String>(), "exists": exists});
                for key in ["bytes", "files"] {
                    if let Some(count) = MachineModels::count(row.get(key)) {
                        Coerce::put(&mut out, key, json!(count));
                    }
                }
                if row.get("disk").is_some() {
                    Coerce::put(&mut out, "disk", Self::disk(row.get("disk")));
                }
                Some(out)
            })
            .collect();
        let mut out = json!({"dirs": dirs});
        for key in ["bytes", "files"] {
            if let Some(count) = MachineModels::count(raw.get(key)) {
                Coerce::put(&mut out, key, json!(count));
            }
        }
        Some(out)
    }

    /// The files of the cache folder that the scout did not download.
    fn foreign(raw: Option<&Value>) -> Value {
        let Some(raw) = raw.filter(|raw| raw.is_object()) else {
            return Value::Null;
        };
        let (Some(files), Some(size)) = (MachineModels::count(raw.get("files")), MachineModels::count(raw.get("bytes"))) else {
            return Value::Null;
        };
        let mut folders = Vec::new();
        for row in raw.get("folders").and_then(Value::as_array).into_iter().flatten() {
            let name: String = Coerce::stripped(row.get("folder")).chars().take(200).collect();
            let name = Coerce::strip(&name);
            if let (false, Some(count), Some(bytes)) =
                (name.is_empty(), MachineModels::count(row.get("files")), MachineModels::count(row.get("bytes")))
            {
                folders.push(json!({"folder": name, "files": count, "bytes": bytes}));
            }
            if folders.len() == Self::FOLDERS {
                break;
            }
        }
        json!({"files": files, "bytes": size, "folders": folders})
    }

    /// A shelf's disk: its size and what is free on it, and since scout 2.72.0 (#502) which disk it is — the folder its file system
    /// is mounted on, and the block device under it by its name in the machine's list of disks and arrays. A name the scout did
    /// not say, or said as no name, is left out: a scout before #502, a network share and a Mac name none, and the page then
    /// says it does not know the disk rather than drawing a disk of no name.
    fn disk(raw: Option<&Value>) -> Value {
        let Some(raw) = raw.filter(|raw| raw.is_object()) else {
            return Value::Null;
        };
        let (Some(total), Some(free)) =
            (MachineModels::count(raw.get("totalBytes")).filter(|total| *total != 0), MachineModels::count(raw.get("freeBytes")))
        else {
            return Value::Null;
        };
        let mut out = json!({"totalBytes": total, "freeBytes": free});
        let mount = raw.get("mount").and_then(Value::as_str).map(Coerce::strip).filter(|mount| mount.starts_with('/'));
        if let Some(mount) = mount {
            Coerce::put(&mut out, "mount", json!(mount.chars().take(500).collect::<String>()));
        }
        // A device is a name in `/sys/block`, never a path: one with a slash in it is no name of a disk the list can hold.
        let device = raw.get("device").and_then(Value::as_str).map(Coerce::strip);
        if let Some(device) = device.filter(|device| !device.is_empty() && !device.contains('/')) {
            Coerce::put(&mut out, "device", json!(device.chars().take(100).collect::<String>()));
            if let Some(rows) = raw.get("drives").and_then(Value::as_array).filter(|rows| !rows.is_empty() && rows.len() <= 128)
                && let Some(drives) = rows.iter().map(Self::drive).collect::<Option<Vec<_>>>()
            {
                Coerce::put(&mut out, "drives", Value::Array(drives));
            }
        }
        out
    }

    /// Keep a missing reading missing. Losing an entire member would make the volume look healthier.
    fn drive(raw: &Value) -> Option<Value> {
        let name = raw.get("name")?.as_str().filter(|s| !s.is_empty() && s.len() <= 100 && !s.contains('/'))?;
        let mut out = json!({"name":name});
        for key in ["model", "serial"] {
            if let Some(text) = raw.get(key).and_then(Value::as_str) {
                Coerce::put(&mut out, key, json!(text.chars().take(128).collect::<String>()));
            }
        }
        for key in [
            "percent_used",
            "avail_spare",
            "spare_thresh",
            "media_errors",
            "num_err_log_entries",
            "unsafe_shutdowns",
            "total_data_written",
            "total_data_read",
            "wctemp",
            "cctemp",
            "hours",
            "warnings",
            "badSectors",
        ] {
            if let Some(n) = raw.get(key).and_then(Value::as_u64) {
                let valid = match key {
                    "percent_used" => n <= 255,
                    "avail_spare" | "spare_thresh" => n <= 100,
                    "wctemp" | "cctemp" => (1..65535).contains(&n),
                    _ => true,
                };
                if valid {
                    Coerce::put(&mut out, key, json!(n));
                }
            }
        }
        if let Some(k) = raw.get("temperature").and_then(Value::as_f64).filter(|k| *k > 0.0 && *k < 65535.0) {
            Coerce::put(&mut out, "temperature", json!(k));
        }
        Some(out)
    }
}
