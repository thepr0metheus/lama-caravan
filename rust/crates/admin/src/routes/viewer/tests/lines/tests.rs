//! What a machine names as the model of a run, where that is the first letters of a command's line and a made-up key stands among them (#772).

use super::Door;
use crate::config::shown::viewer::ViewerSight;
use crate::fleet::machine_runs::MachineRuns;
use crate::store::topology::Topology;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// A cell of the machine: the line it was started with, whether the caravan keeps a record of it, and whether nothing in the line says of the key that it
/// is one, so that an administrator reads it.
#[derive(Clone)]
struct Cell {
    line: String,
    kept: bool,
    read: bool,
}

/// A controller, and a machine that names each of its cells by the line it was started with.
struct Lines {
    door: Door,
    token: String,
    cells: BTreeMap<String, Cell>,
}

impl Lines {
    /// How long the made-up key is: well inside what a machine tells of a line, up to its end behind `HF_TOKEN=`, and longer than all of it.
    const LENGTHS: [usize; 3] = [24, 71, 100];
    /// The key is this said again and again: every piece of it of five letters holds it whole.
    const SIGN: &str = "Zq7";
    /// How many letters of a line a machine tells.
    const TOLD: usize = 80;
    /// Each line, and at which of the lengths an administrator reads the key in it.
    const LINES: [(&str, [bool; 3]); 28] = [
        ("HF_TOKEN={key} serve --port 1", [false; 3]),
        ("HF_TOKEN={key} serve", [false; 3]),
        ("HF_TOKEN={key}\tserve", [false; 3]),
        ("OPENAI_API_KEY={key} python serve.py", [false; 3]),
        ("OPENAI_API_KEY=\"{key}\" python serve.py", [false; 3]),
        ("export OPENAI_API_KEY={key}; python serve.py", [false; 3]),
        ("env OPENAI_API_KEY={key} python serve.py", [false; 3]),
        ("http://127.0.0.1/run?token={key} x", [false; 3]),
        ("/opt/dddddddddddddddddddddddd/serve?api_key={key} --port 1", [false; 3]),
        ("serve --api-key {key} --port 1", [false; 3]),
        ("serve --api-key={key} --port 1", [false; 3]),
        ("serve --api-key '{key}' --port 1", [false; 3]),
        ("bash -c \"HF_TOKEN={key} serve\"", [false; 3]),
        ("bash -c \"exec serve --api-key {key} --port 1\"", [false; 3]),
        ("HTTP_PROXY=http://me:{key}@proxy:3128 serve", [false; 3]),
        ("HTTP_PROXY=http://somebody:{key}@proxy:3128 serve", [false; 3]),
        ("HTTP_PROXY=http://somebody:{key}@proxy:3128", [false; 3]),
        ("serve --proxy http://somebody:{key}@proxy:3128 --port 1", [false; 3]),
        ("curl -H 'Authorization: Bearer {key}' http://x", [false; 3]),
        ("curl -H Authorization: Bearer {key} http://x", [false; 3]),
        ("serve sk-{key} --port 1", [false; 3]),
        ("sk-{key} serve", [false; 3]),
        // The value a cut line ends in is hidden whatever its name; of one told whole this name says no key.
        ("MY={key} serve", [true, true, false]),
        ("run --pw a/{key} --port 1", [true; 3]),
        ("{key} serve --port 1", [true; 3]),
        ("a/{key} serve --port 1", [true; 3]),
        ("\"/opt/my {key}/serve\" --port 1", [true; 3]),
        ("/opt/my {key}/serve --port 1", [true; 3]),
    ];

    fn key(length: usize) -> String {
        Self::SIGN.chars().cycle().take(length).collect()
    }

    fn new(name: &str) -> Self {
        let mut cells = BTreeMap::new();
        for (line, read) in Self::LINES {
            for (length, read) in Self::LENGTHS.into_iter().zip(read) {
                for kept in [false, true] {
                    let cell = Cell { line: line.replace("{key}", &Self::key(length)), kept, read };
                    cells.insert(format!("c0a0000{:02x}", cells.len()), cell);
                }
            }
        }
        let door = Door::new(name);
        door.app.admin.saving(|doc| {
            let config = json!({"RUNNER": "custom", "CELL_KIND": "command", "COMMAND": "serve --port 1"});
            for (id, _) in cells.iter().filter(|(_, cell)| cell.kept) {
                Topology::of(doc).put_slot(id, json!({"hostId": "box", "config": config}));
            }
        });
        let token = door.app.auth.fleet_token_ensure().unwrap();
        Self { door, token, cells }
    }

    /// The machine reports its cells in `phase`, each by the first letters of its line in the place of a model.
    fn report(&self, phase: &str) {
        let node = |(place, (id, cell)): (usize, (&String, &Cell))| {
            let told: String = cell.line.chars().take(Self::TOLD).collect();
            json!({"id": id, "running": phase == "running", "port": 22_000 + place, "pid": 4_000 + place, "uptimeSec": 50, "phase": phase,
                   "lastError": "", "crashed": phase == "error", "modelPath": told})
        };
        let nodes: Vec<Value> = self.cells.iter().enumerate().map(node).collect();
        self.door.hears(&self.token, &nodes);
    }

    /// Where the answers `cookie` gets hold letters of a key: the line, whether its cell has a record, and the field.
    fn found(&self, cookie: &str) -> BTreeSet<(&str, bool, String)> {
        let mut found = BTreeSet::new();
        for target in ["/api/topology", "/api/machine-runs?hostId=box", "/api/system-monitor"] {
            let (status, said) = self.door.get(cookie, target);
            assert_eq!(status, 200, "{target}: {said}");
            self.walk(&said, None, "", &mut found);
        }
        found
    }

    fn walk<'cells>(
        &'cells self,
        said: &Value,
        cell: Option<&'cells Cell>,
        name: &str,
        found: &mut BTreeSet<(&'cells str, bool, String)>,
    ) {
        match said {
            Value::Object(row) => {
                let id = ["cellId", "id"].into_iter().find_map(|key| self.cells.get(row.get(key)?.as_str()?));
                row.iter().for_each(|(name, said)| self.walk(said, id.or(cell), name, found));
            }
            Value::Array(rows) => rows.iter().for_each(|row| self.walk(row, cell, name, found)),
            word if word.as_str().is_some_and(|word| word.contains(Self::SIGN)) => {
                let cell = cell.unwrap();
                found.insert((cell.line.as_str(), cell.kept, name.to_string()));
            }
            _ => {}
        }
    }
}

#[test]
fn no_letter_of_a_key_in_a_line_reaches_a_viewer_and_an_administrator_reads_dots() {
    let lines = Lines::new("viewer-lines");
    let (admin, viewer) = (lines.door.sign_in("admin"), lines.door.sign_in("viewer"));
    for phase in ["loading", "error", "running"] {
        lines.report(phase);
        assert_eq!(lines.found(&viewer), BTreeSet::new(), "{phase}: a viewer");
        let mut told = BTreeSet::new();
        for cell in lines.cells.values().filter(|cell| cell.read) {
            // The machine's own words stand in its record. The board and the strip name a build the caravan keeps by its record.
            let named: &[&str] = match (cell.kept, phase) {
                (true, _) => &["modelPath"],
                (false, "running") => &["modelPath", "model", "name"],
                (false, _) => &["modelPath", "model"],
            };
            told.extend(named.iter().map(|name| (cell.line.as_str(), cell.kept, (*name).to_string())));
        }
        assert_eq!(lines.found(&admin), told, "{phase}: an administrator");
    }
}

/// A path stays a path to everybody, with letters in it that begin a key or say a value.
#[test]
fn a_path_a_machine_names_is_told_whole() {
    let door = Door::new("viewer-paths");
    let token = door.app.auth.fleet_token_ensure().unwrap();
    let (admin, viewer) = (door.sign_in("admin"), door.sign_in("viewer"));
    let long = format!("/srv/models/maker/{}.gguf", "n".repeat(57));
    assert_eq!(long.chars().count(), Lines::TOLD, "the condition: as long as what a machine tells of a line");
    let (strange, kept) = ("c0a000001", "c0a000002");
    door.app.admin.saving(|doc| {
        let config = json!({"RUNNER": "llama-server", "MODEL_FILE": "my maker/a b.gguf"});
        Topology::of(doc).put_slot(kept, json!({"hostId": "box", "config": config}));
    });
    let named = |cookie: &str, cell: &str, path: &str| {
        let node = json!({"id": cell, "running": true, "port": 22_000, "pid": 4_000, "phase": "running", "modelPath": path});
        door.hears(&token, &[node]);
        let board = door.get(cookie, "/api/topology").1;
        let rows = board["nodes"].as_array().unwrap().iter().flat_map(|node| node["servers"].as_array().unwrap());
        let row = rows.clone().find(|row| row["cellId"] == *cell).unwrap();
        ["model", "modelPath"].map(|name| row[name].as_str().unwrap().to_string())
    };
    for path in [
        "maker/hf_long_name.gguf",
        "maker/hf_long_name",
        "/srv/models/maker/Name-7B.v2",
        "/srv/models/maker/model-Q4=x.gguf",
        "model-Q4=x.gguf",
        "whisper-large-v3",
        long.as_str(),
    ] {
        let model = path.rsplit('/').next().unwrap();
        for cookie in [&admin, &viewer] {
            assert_eq!(named(cookie, strange, path), [model, path], "{path}");
        }
        assert_eq!(named(&viewer, kept, path)[1], path, "{path}: the file of a run is its machine's to name");
    }
    // A space may stand in a line too. The record of a build tells its path apart from one, and with none a viewer is not told it.
    let spaced = "/srv/models/my maker/a b.gguf";
    for cookie in [&admin, &viewer] {
        assert_eq!(named(cookie, kept, spaced), ["a b.gguf", "my maker/a b.gguf"]);
    }
    let command = "run --path alpha/beta";
    assert_eq!(named(&admin, strange, command), [command; 2]);
    assert_eq!(named(&admin, strange, spaced), [spaced; 2]);
    assert_eq!(named(&viewer, strange, spaced), [ViewerSight::MARK; 2], "negative: nobody knows it is no line");
}

/// The journal of an older release holds the names of its runs as that release wrote them: a line whole, or a piece of one. Its lines stay as they are.
#[test]
fn a_run_of_an_older_journal_is_told_without_its_key() {
    let door = Door::new("viewer-old-journal");
    let now = door.app.now_whole();
    door.app.admin.saving(|doc| {
        let host = json!({"id": "box", "name": "Box", "ip": "127.0.0.1", "lastSeen": now, "firstSeen": 100, "llamaNodes": []});
        Topology::of(doc).hosts().insert("box".to_string(), host);
    });
    let key = Lines::key(24);
    let runs = [
        (false, format!("serve --api-key {key} --port 1"), "serve --api-key •••• --port 1".to_string()),
        (false, format!("OPENAI_API_KEY={key}"), "OPENAI_API_KEY=••••".to_string()),
        (false, format!("sk-{key}"), "••••".to_string()),
        // Cut out of `run --pw a/…`: an administrator reads what no sign tells from a name, and a viewer does not.
        (false, key.clone(), key.clone()),
        (true, "My voice server".to_string(), "My voice server".to_string()),
    ];
    let row = |(place, (kept, name, _)): (usize, &(bool, String, String))| {
        let from = now - 1_000 + 100 * i64::try_from(place).unwrap();
        json!({"at": from + 50, "kind": "run", "hostId": "box", "id": place, "cellId": format!("c0a00000{place}"), "name": name, "kept": kept,
               "cards": [0], "found": true, "pid": 40 + place, "from": from, "to": from + 50, "heard": true, "uncounted": null})
    };
    let since = json!({"at": now - 90_000, "kind": "since"});
    let old: String = std::iter::once(since).chain(runs.iter().enumerate().map(row)).map(|row| format!("{row}\n")).collect();
    let path = &door.app.paths.run_journal_file;
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, &old).unwrap();
    MachineRuns::of(&door.app, now).work();
    let names = |cookie: &str| {
        let day = door.get(cookie, "/api/machine-runs?hostId=box").1;
        assert_eq!(day["failed"], json!(false), "the condition: the journal is read: {day}");
        day["runs"].as_array().unwrap().iter().map(|run| run["name"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(names(&door.sign_in("admin")), runs.clone().map(|(_, _, dots)| dots));
    let mark = ViewerSight::MARK;
    assert_eq!(names(&door.sign_in("viewer")), [mark, mark, mark, mark, "My voice server"]);
    assert!(std::fs::read_to_string(path).unwrap().starts_with(&old), "the lines of before stay as they were written");
}
