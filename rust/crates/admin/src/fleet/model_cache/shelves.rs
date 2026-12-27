//! The machines' shelves as one answer to one question (issue #252): where, besides this controller's disk, does a library file lie, in whose
//! folder, and how much does the copy weigh. The operator found the copies of a 474 GiB quant only on that machine's own card, while `/models` —
//! the page he opens when he asks where a model is — said nothing of them.
//!
//! `ModelCache` asks a machine's scout when the board wants its cache; this asks nobody. It reads the record the scouts fill, so that a page of
//! several hundred rows does not set the fleet reporting (`copies_at` was written for the same reason for one path; this reads every shelf once
//! per request and answers all the paths of that request from it).

use super::*;
use std::collections::BTreeSet;

/// The two shelves a machine's report speaks of, in the order the machine page lists them.
const SHELVES: [&str; 2] = ["work", "cache"];

/// Which shelf of which machine: the four words every copy of that shelf repeats, so they travel once.
#[derive(Debug, Clone, Copy)]
struct Shelf<'a> {
    /// The machine's id, as the record keys it.
    host_id: &'a str,
    /// Its name, as the board names it.
    host: &'a str,
    /// Which of its shelves: "work" — the SSD cache of the engines, or "cache" — its model cache.
    word: &'static str,
    /// The shelf's folder: where its copies lie, a path inside the store joined to this.
    dir: &'a str,
}

/// One copy a machine says it holds: the library path it is a copy of, and what the machine says of it.
#[derive(Debug, Clone)]
struct Held {
    /// The machine's id, as the record keys it.
    host_id: String,
    /// Its name, as the board names it.
    host: String,
    /// Which of its shelves: "work" — the SSD cache of the engines, or "cache" — its model cache.
    word: &'static str,
    /// The shelf's folder: where the copy lies, its path inside the store joined to this.
    dir: String,
    /// The library path this copy is a copy of, as the store's listing names it.
    name: String,
    /// What it weighs, or `None` when this shelf names its copies and does not weigh them: the model cache says names, the SSD cache says both.
    bytes: Option<i64>,
    /// Whether the copy holds all the files its store's quant has, or `None` when the machine does not say.
    complete: Option<bool>,
    /// Whether a running cell reads the copy now, or `None` when the machine does not say.
    in_use: Option<bool>,
}

impl Held {
    /// One copy lying on `at`: a report says only what a shelf holds, so an answer that spans the fleet writes into every copy whose shelf it is.
    fn of(at: Shelf<'_>, name: String, bytes: Option<i64>, complete: Option<bool>, in_use: Option<bool>) -> Self {
        Self {
            host_id: at.host_id.to_string(),
            host: at.host.to_string(),
            word: at.word,
            dir: at.dir.to_string(),
            name,
            bytes,
            complete,
            in_use,
        }
    }

    fn to_json(&self) -> Value {
        json!({"hostId": self.host_id, "host": self.host, "shelf": self.word, "dir": self.dir, "name": self.name, "bytes": self.bytes,
            "complete": self.complete, "inUse": self.in_use})
    }
}

/// What the machines report of the library's files they keep.
#[derive(Debug, Default)]
pub struct MachineShelves {
    /// One row per machine that keeps a shelf, with its shelves and what lies on them.
    places: Vec<Value>,
    /// Every copy those shelves say, in the same order.
    held: Vec<Held>,
    /// Whether every keeper said all it holds. False when one cut its list short: another answer from "no machine holds this".
    said_all: bool,
    /// The machines whose SSD cache names what it keeps, be it nothing: a scout from before that word does not.
    listed: BTreeSet<String>,
}

impl MachineShelves {
    /// Read off the record: no machine is asked, no scout is woken. A machine that reports no cache is not in the answer — nothing was asked of
    /// it, so it is not said to hold nothing.
    pub fn read(app: &App) -> Self {
        let mut out = Self { said_all: true, ..Default::default() };
        let now = app.now_whole();
        for (host_id, mut host) in ModelCache::of(app).keepers() {
            // Whether the machine answers is the record's moment of its last report, as the board reads it — never a stored word: `state` is
            // computed on every read and not kept (`HostRecord::COMPUTED`), so a `brief` of the raw record reads no `state`, finds it not
            // "online", and calls every machine offline (issue #252, seen on the live board the day the route shipped).
            let (state, _) = HostRecord::liveness(&host, now, app.paths.host_report_ttl);
            Coerce::put(&mut host, "state", json!(state));
            let cache = match host.get("modelCache") {
                Some(cache) if cache.is_object() => cache,
                _ => continue,
            };
            if cache.get("work").is_some_and(|work| work.get("inventory").is_some()) {
                out.listed.insert(host_id.clone());
            }
            let host_name = HostRecord::brief(&host);
            let name = host_name.get("name").and_then(Value::as_str).map(Coerce::strip).filter(|name| !name.is_empty());
            let name = name.map_or_else(|| host_id.clone(), |name| name.to_string());
            let mut shelves = Vec::new();
            for word in SHELVES {
                // A shelf with no folder to name — none said, or one the operator never chose — is no place: its copies have nowhere to lie, so
                // neither the shelf nor its copies are said, and its shortness says nothing about a list this answer never carries.
                if let Some((shelf, copies, cut)) = Self::shelf(cache, word, &host_id, &name) {
                    out.said_all &= !cut;
                    out.held.extend(copies);
                    shelves.push(shelf);
                }
            }
            // A machine whose scout reports a cache but says no folder for either shelf has no place to name: no row is drawn for it, rather than
            // a place of no copies.
            if shelves.is_empty() {
                continue;
            }
            out.places.push(
                json!({"hostId": host_id, "host": name, "online": host_name.get("online"), "waiting": host_name.get("waiting"),
                    "shelves": shelves}),
            );
        }
        out
    }

    /// One shelf of one machine: the row the pages draw, the copies it says, and whether it said only some of them. `None` when this machine's
    /// report does not speak of the shelf, names no folder for it, or names an SSD cache its operator never chose — there is then no place for a
    /// library file to lie in, and naming the folder would say there is.
    fn shelf(cache: &Value, word: &'static str, host_id: &str, host: &str) -> Option<(Value, Vec<Held>, bool)> {
        let said = if word == "work" { cache.get("work")? } else { cache };
        // The SSD cache of a machine whose operator never chose its folder keeps nothing: the scout measures nothing there and refuses a start
        // that needs it. Its folder is a setting, not a place a model lies in — the machine's page is where a folder is chosen. (`facts.rs`
        // keeps `work` only when the scout said `chosen`, so a shelf that reached here has said one of the two.)
        if word == "work" && !Coerce::truthy(said.get("chosen")) {
            return None;
        }
        let dir = said.get("dir").and_then(Value::as_str).map(Coerce::strip).filter(|dir| dir.starts_with('/'))?;
        let mut shelf = Map::new();
        shelf.insert("word".to_string(), json!(word));
        shelf.insert("dir".to_string(), json!(dir));
        for field in ["bytes", "modelsBytes", "madeBytes", "budgetBytes"] {
            if let Some(bytes) = said.get(field) {
                shelf.insert(field.to_string(), bytes.clone());
            }
        }
        for field in ["budgetChosen", "rotational"] {
            if let Some(said) = said.get(field).and_then(Value::as_bool) {
                shelf.insert(field.to_string(), json!(said));
            }
        }
        if let Some(disk) = said.get("disk").filter(|disk| disk.is_object()) {
            shelf.insert("disk".to_string(), disk.clone());
        }
        let at = Shelf { host_id, host, word, dir };
        let (copies, cut) = Self::copies_of(said, at);
        shelf.insert("copies".to_string(), json!(copies.iter().map(Held::to_json).collect::<Vec<_>>()));
        // absent-ok: said only when the report is short, so that a full list carries no flag and reads as the whole shelf.
        if cut {
            shelf.insert("copiesMore".to_string(), json!(true));
        }
        if word == "work" {
            // What the cells made on this shelf (issue #252): the shelf summed it, and an operator looking for what eats a disk he can see had a
            // number and no name. Said as the scout named the folders; unsaid by a scout that names none.
            if let Some(made) = said.get("made").filter(|made| made.is_array()) {
                shelf.insert("made".to_string(), made.clone());
            }
            if Coerce::truthy(said.get("madeMore")) {
                shelf.insert("madeMore".to_string(), json!(true));
            }
        }
        Some((Value::Object(shelf), copies, cut))
    }

    /// The copies one shelf says (its absence is the shelf naming nothing — see the two `absent-ok` lines below): the SSD cache names its
    /// folders and weighs them, the model cache names its files and does not weigh them
    /// (`bytes: null` — the machine did not weigh this, which is not the same as weighing nothing). With `true` when the report says it carries
    /// only some: the model cache says it inside its `copies` word, the way the record keeps it (`facts.rs`); the SSD cache names every folder
    /// it keeps, so it never says this.
    fn copies_of(said: &Value, at: Shelf<'_>) -> (Vec<Held>, bool) {
        let cut = at.word != "work" && Coerce::truthy(said.get("copies").and_then(|copies| copies.get("more")));
        let rows = match at.word {
            "work" => said
                .get("inventory")
                .and_then(Value::as_array)
                .map(|rows| {
                    rows.iter()
                        .filter_map(|row| {
                            let name = Coerce::stripped(row.get("name"));
                            if name.is_empty() {
                                return None;
                            }
                            Some(Held::of(
                                at,
                                name,
                                row.get("bytes").and_then(Value::as_i64),
                                row.get("complete").and_then(Value::as_bool),
                                row.get("inUse").and_then(Value::as_bool),
                            ))
                        })
                        .collect::<Vec<_>>()
                })
                // absent-ok: a shelf whose folder was never chosen says no `inventory`; its own bytes say whether it is empty, not this list.
                .unwrap_or_default(),
            _ => said
                .get("copies")
                .and_then(|copies| copies.get("files"))
                .and_then(Value::as_array)
                .map(|rows| {
                    rows.iter()
                        .filter_map(Value::as_str)
                        .map(Coerce::strip)
                        .filter(|name| !name.is_empty())
                        .map(|name| Held::of(at, name.to_string(), None, None, None))
                        .collect::<Vec<_>>()
                })
                // absent-ok: a cache that is off, and a scout older than this word, both name no files: nothing of the library lies here.
                .unwrap_or_default(),
        };
        (rows, cut)
    }

    /// The block the pages draw: one row per machine that keeps a shelf, each with its shelves.
    pub fn places(&self) -> Value {
        json!(&self.places)
    }

    /// Whether the SSD cache of machine `host_id` names what it keeps, and no whole copy of `rel` is there (issue #787): the models of an on-demand group
    /// start from that shelf alone. One that names nothing is not said to lack anything.
    pub fn lacks(&self, host_id: &str, rel: &str) -> bool {
        let mut whole =
            self.held.iter().filter(|copy| copy.host_id == host_id && copy.word == "work" && copy.complete != Some(false));
        self.listed.contains(host_id) && !whole.any(|copy| StorePath::lies_in(rel, &copy.name))
    }

    /// Which machines say they hold `rel`, a path inside the store, by the one rule of what a copy is a copy of (`StorePath::lies_in`): the row
    /// of a part of a split quant and the rename that follows that path read the same rule, so the two cannot part.
    pub fn holds(&self, rel: &str) -> (Vec<Value>, bool) {
        let rows = self.held.iter().filter(|copy| StorePath::lies_in(rel, &copy.name)).map(Held::to_json).collect();
        (rows, self.said_all)
    }
}

/// Where the library's files lie on the machines, as one request's rows are drawn: the shelves read once, the rows asked once each.
pub struct ShelfReader {
    shelves: MachineShelves,
}

impl ShelfReader {
    /// The shelves of `app`, ready to answer for rows.
    pub fn of(app: &App) -> Self {
        Self { shelves: MachineShelves::read(app) }
    }

    /// The words a model row gains: where else its file lies. No words at all for a row of another library — a machine's shelf keeps a copy of
    /// what this controller's library holds, and answering for a file it never copies would be a guess about the shelf — and none when no
    /// machine on this board keeps a cache. An empty `alsoOn` there would read as «the machines were asked and none holds it», which is another
    /// fact from «nobody was asked».
    pub fn words(&self, row: &Value) -> Map<String, Value> {
        if row.get("store").is_some() {
            return Map::new();
        }
        self.words_for_path(&Coerce::stripped(row.get("path")))
    }

    /// Where a file of this controller's library lies, given its path inside the library.
    pub fn words_for_path(&self, rel: &str) -> Map<String, Value> {
        if rel.is_empty() || self.silent() {
            return Map::new();
        }
        let (rows, said_all) = self.shelves.holds(rel);
        let mut out = Map::new();
        out.insert("alsoOn".to_string(), json!(rows));
        if !said_all {
            out.insert("alsoCut".to_string(), json!(true));
        }
        out
    }

    /// The places themselves, for the page that draws the shelves.
    pub fn places(&self) -> Value {
        self.shelves.places()
    }

    /// Whether no machine on this board says it keeps a cache: then no row has a copy anywhere, and a caller may leave its rows untouched
    /// rather than copy every one of them to add nothing.
    pub fn silent(&self) -> bool {
        self.shelves.places.is_empty()
    }
}
