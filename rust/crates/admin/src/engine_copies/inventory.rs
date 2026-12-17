//! The inventory of one version's copy (#225): which pieces it is — each a file of the store by its SHA-256, with its size and where it
//! came from —, the pins of the version it is a copy of, its licence, what it says of the version's Python packages (#323), who saved
//! it and when, and when its pieces were last checked whole. Written whole by a rename, read back strictly: an inventory that does not
//! read is said so, never taken for no copy.

use super::wheels::CopyWheels;
use rules::{Coerce, EnginePlan, EngineSource, PinForms};
use serde_json::{Map, Value, json};

/// What a piece of a copy is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceKind {
    /// The release archive a source pins (`source.archive`).
    Archive,
    /// A file a package names beside its source (`[[fetch]]`).
    Fetch,
    /// A repository's snapshot at the pinned commit, its submodules beside it, packed whole with its `.git`: a scout made it.
    Git,
    /// The wheels of the version: of its venvs as a machine installed it, or of a pip source's pins; a scout gathered them.
    Wheels,
}

impl PieceKind {
    /// The kinds, by the words an inventory writes them with.
    const ALL: [(&'static str, Self); 4] =
        [("archive", Self::Archive), ("fetch", Self::Fetch), ("git", Self::Git), ("wheels", Self::Wheels)];

    /// Its word.
    pub fn word(self) -> &'static str {
        Self::ALL.iter().find(|(_, kind)| *kind == self).map_or("", |(word, _)| word)
    }

    /// The kind a word says; none for a word that is none of them.
    pub fn of(word: &str) -> Option<Self> {
        Self::ALL.iter().find(|(said, _)| *said == word).map(|(_, kind)| *kind)
    }
}

/// One piece: a file of the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyPiece {
    /// What it is.
    pub kind: PieceKind,
    /// Its name where the version has it: the archive's name at its address, a fetched file's name in the version's folder, the name a
    /// scout made it under.
    pub name: String,
    /// Its author's address: of the archive, the file, the repository; none for wheels, which come of many.
    pub url: Option<String>,
    /// Its SHA-256: its file in the store, and the pin it was checked against.
    pub sha256: String,
    /// Its size.
    pub bytes: u64,
    /// What else is known of it: a snapshot's `commit`, the wheels' `python` and `count`, `madeOn` — the machine whose scout made it.
    pub facts: Map<String, Value>,
}

impl CopyPiece {
    /// The facts a piece may carry.
    const FACTS: [&'static str; 4] = ["commit", "python", "count", "madeOn"];

    fn json(&self) -> Value {
        let mut out =
            json!({"kind": self.kind.word(), "name": self.name, "url": self.url, "sha256": self.sha256, "bytes": self.bytes});
        for (name, value) in &self.facts {
            Coerce::put(&mut out, name, value.clone());
        }
        out
    }

    fn read(said: &Value, at: usize) -> Result<Self, String> {
        let place = format!("pieces[{}]", at + 1);
        let text = |name: &str| said.get(name).and_then(Value::as_str).filter(|word| !word.is_empty());
        let kind = text("kind").and_then(PieceKind::of).ok_or_else(|| format!("{place}.kind: no kind of piece"))?;
        let sha256 = text("sha256").filter(|sum| PinForms::sha256(sum)).ok_or_else(|| format!("{place}.sha256: no SHA-256"))?;
        let facts = Self::FACTS
            .iter()
            .filter_map(|name| said.get(*name).filter(|value| !value.is_null()).map(|value| ((*name).to_string(), value.clone())))
            .collect();
        Ok(Self {
            kind,
            name: text("name").ok_or_else(|| format!("{place}.name: none"))?.to_string(),
            url: text("url").map(str::to_string),
            sha256: sha256.to_string(),
            bytes: said.get("bytes").and_then(Value::as_u64).ok_or_else(|| format!("{place}.bytes: no size"))?,
            facts,
        })
    }

    /// The piece as an install is handed it (`{kind, name, sha256}`): the scout fetches it by its sum.
    pub fn handed(&self) -> Value {
        json!({"kind": self.kind.word(), "name": self.name, "sha256": self.sha256})
    }
}

/// When a copy's pieces were last read whole and hashed, and what came of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyChecked {
    /// When.
    pub at: i64,
    /// How: `saved` — hashed as they arrived —, or `checked` — read again from the store.
    pub how: &'static str,
    /// Why not whole; none when every piece's hash is its own.
    pub broken: Option<String>,
}

impl CopyChecked {
    /// The two ways a copy is checked.
    pub const HOW: [&'static str; 2] = ["saved", "checked"];

    fn json(&self) -> Value {
        json!({"at": self.at, "how": self.how, "ok": self.broken.is_none(), "broken": self.broken})
    }

    fn read(said: &Value) -> Result<Self, String> {
        let said_how = said.get("how").and_then(Value::as_str);
        let how = Self::HOW.iter().find(|word| Some(**word) == said_how).ok_or_else(|| format!("checked.how: {said_how:?}"))?;
        let at = said.get("at").and_then(Value::as_i64).ok_or("checked.at: no moment")?;
        Ok(Self { at, how, broken: said.get("broken").and_then(Value::as_str).map(str::to_string) })
    }
}

/// One version's copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyInventory {
    /// The engine.
    pub engine: String,
    /// Its version, as its plan names it.
    pub version: String,
    /// The plan's source, as the package pins it: a copy serves only the pins it was made of.
    pub source: Value,
    /// The licence its package said when it was saved.
    pub license: String,
    /// The pieces, in the order an install takes them.
    pub pieces: Vec<CopyPiece>,
    /// What it says of the version's Python packages.
    pub wheels: CopyWheels,
    /// Who saved it: the account of the session.
    pub saved_by: String,
    /// When.
    pub saved_at: i64,
    /// The last time its pieces were hashed.
    pub checked: CopyChecked,
}

impl CopyInventory {
    /// The version of the inventories this program writes and reads.
    pub const FORMAT: i64 = 1;

    /// A copy of `plan` with `pieces`, saved by `by` at `now`: hashed as they arrived. Its wheels as its pieces say them, when nobody
    /// says more (`CopyWheels::of_pieces`).
    pub fn of(plan: &EnginePlan, license: &str, pieces: Vec<CopyPiece>, by: &str, now: i64) -> Self {
        Self {
            engine: plan.engine.clone(),
            version: plan.version().to_string(),
            source: plan.source.json(),
            license: license.to_string(),
            wheels: CopyWheels::of_pieces(&pieces),
            pieces,
            saved_by: by.to_string(),
            saved_at: now,
            checked: CopyChecked { at: now, how: "saved", broken: None },
        }
    }

    /// `engine@version`.
    pub fn tag(&self) -> String {
        format!("{}@{}", self.engine, self.version)
    }

    /// What its pieces take, every one counted: two pieces of one hash are one file of the store, which `CopyStore::used` counts once.
    pub fn bytes(&self) -> u64 {
        self.pieces.iter().map(|piece| piece.bytes).sum()
    }

    /// Whether this copy serves `plan`: made of the same pinned source, holding the source's piece — the archive at its pin, a repository's
    /// snapshot, a pip source's wheels — and every file beside the source at its pin. A copy of other pins serves nothing of this plan: it
    /// is not handed, and the scout asks the authors.
    pub fn serves(&self, plan: &EnginePlan) -> bool {
        let has = |kind: PieceKind, sum: Option<&str>| {
            self.pieces.iter().any(|piece| piece.kind == kind && sum.is_none_or(|sum| piece.sha256 == sum))
        };
        let source = match &plan.source {
            EngineSource::Archive { sha256, .. } => has(PieceKind::Archive, Some(sha256)),
            EngineSource::Git { .. } => has(PieceKind::Git, None),
            EngineSource::Pip { .. } => has(PieceKind::Wheels, None),
        };
        self.source == plan.source.json() && source && plan.fetch.iter().all(|file| has(PieceKind::Fetch, Some(&file.sha256)))
    }

    /// The copy as an install is handed it: `{pieces: [{kind, name, sha256}]}`.
    pub fn handed(&self) -> Value {
        json!({"pieces": self.pieces.iter().map(CopyPiece::handed).collect::<Vec<_>>()})
    }

    /// As it is written.
    pub fn json(&self) -> Value {
        json!({
            "format": Self::FORMAT, "engine": self.engine, "version": self.version, "source": self.source, "license": self.license,
            "pieces": self.pieces.iter().map(CopyPiece::json).collect::<Vec<_>>(), "wheels": self.wheels.json(),
            "savedBy": self.saved_by, "savedAt": self.saved_at, "checked": self.checked.json(),
        })
    }

    /// The inventory `said` is, or why it is none.
    pub fn read(said: &Value) -> Result<Self, String> {
        let fields: &Map<String, Value> = said.as_object().ok_or("not an object")?;
        if fields.get("format").and_then(Value::as_i64) != Some(Self::FORMAT) {
            return Err(format!("format {}: this controller reads {}", Coerce::text(fields.get("format")), Self::FORMAT));
        }
        let text = |name: &str| fields.get(name).and_then(Value::as_str).filter(|word| !word.is_empty()).map(str::to_string);
        let pieces = fields.get("pieces").and_then(Value::as_array).ok_or("pieces: not a list")?;
        let pieces: Vec<CopyPiece> =
            pieces.iter().enumerate().map(|(at, piece)| CopyPiece::read(piece, at)).collect::<Result<_, _>>()?;
        // An inventory written before copies said their wheels (#323) says what its pieces say.
        let wheels = match fields.get("wheels") {
            Some(said) => CopyWheels::read_of(said, &pieces).map_err(|why| format!("wheels: {why}"))?,
            None => CopyWheels::of_pieces(&pieces),
        };
        Ok(Self {
            engine: text("engine").ok_or("engine: none")?,
            version: text("version").ok_or("version: none")?,
            source: fields.get("source").filter(|source| source.is_object()).cloned().ok_or("source: none")?,
            license: text("license").ok_or("license: none")?,
            pieces,
            wheels,
            saved_by: text("savedBy").ok_or("savedBy: none")?,
            saved_at: fields.get("savedAt").and_then(Value::as_i64).ok_or("savedAt: no moment")?,
            checked: CopyChecked::read(fields.get("checked").ok_or("checked: none")?)?,
        })
    }
}
