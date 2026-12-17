//! What a copy says of its version's Python packages (#323): its wheels kept — and which packages they do not hold —, none to keep, or
//! nobody said which the version takes. A copy that does not hold them all is not `whole`, and says why in words: an install from it
//! still asks an index for the rest, and the copy does not keep the version whatever becomes of that index. A machine's scout says it
//! (2.67.0 or newer, `scout_made.rs`); a copy nobody said it of — saved before copies said it, by an older scout, or with no machine —
//! holds its wheels when a piece holds them, and says nothing of them else.

use super::inventory::{CopyPiece, PieceKind};
use rules::Coerce;
use serde_json::{Value, json};

/// A package the wheels do not hold, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WheelLeft {
    /// Its name.
    pub name: String,
    /// Why, as the scout that made the wheels said it.
    pub why: String,
}

/// What a copy says of its version's Python packages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopyWheels {
    /// A piece keeps them; `left`, the packages it does not hold.
    Held {
        /// The packages the wheels do not hold.
        left: Vec<WheelLeft>,
    },
    /// The version takes none, in words: the machine that made the copy has it installed whole, and it holds no venv.
    None(String),
    /// Nobody said which it takes, in words.
    Unsaid(String),
}

impl CopyWheels {
    /// The words of a copy nobody said its wheels of.
    pub const UNSAID: &'static str = "the copy does not say which Python packages the version takes: save it again with a machine that has the version installed whole";
    /// The states, by the words a scout and an inventory write them with.
    const STATES: [&'static str; 3] = ["held", "none", "unsaid"];

    /// What a copy of `pieces` says when nobody said more: its wheels held when a piece holds them, else nothing of them.
    pub fn of_pieces(pieces: &[CopyPiece]) -> Self {
        if Self::kept(pieces) { Self::Held { left: Vec::new() } } else { Self::Unsaid(Self::UNSAID.to_string()) }
    }

    fn kept(pieces: &[CopyPiece]) -> bool {
        pieces.iter().any(|piece| piece.kind == PieceKind::Wheels)
    }

    /// What `said` says — `{state, why, left: [{name, why}]}`, as a scout and an inventory write it —, or why it does not read.
    pub fn read(said: &Value) -> Result<Self, String> {
        let state =
            said.get("state").and_then(Value::as_str).ok_or_else(|| format!("no state: one of {}", Self::STATES.join(", ")))?;
        let why = Coerce::stripped(said.get("why"));
        match state {
            "held" => {
                let left = said.get("left").and_then(Value::as_array).ok_or("left: not a list")?;
                let left = left.iter().map(Self::left).collect::<Result<_, _>>()?;
                Ok(Self::Held { left })
            }
            "none" | "unsaid" if why.is_empty() => Err(format!("state {state} says no why")),
            "none" => Ok(Self::None(why)),
            "unsaid" => Ok(Self::Unsaid(why)),
            _ => Err(format!("state {state:?}: one of {}", Self::STATES.join(", "))),
        }
    }

    fn left(said: &Value) -> Result<WheelLeft, String> {
        let text = |name: &str| said.get(name).and_then(Value::as_str).map(str::to_string);
        match (text("name"), text("why")) {
            (Some(name), Some(why)) if !why.is_empty() => Ok(WheelLeft { name, why }),
            _ => Err(format!("left: {said} is no package with why")),
        }
    }

    /// What `said` says, of a copy of `pieces`: refused when it does not fit them (`fits`).
    pub fn read_of(said: &Value, pieces: &[CopyPiece]) -> Result<Self, String> {
        let wheels = Self::read(said)?;
        wheels.fits(pieces)?;
        Ok(wheels)
    }

    /// Whether it fits a copy of `pieces`: held exactly when a piece holds them; why not, in words.
    pub fn fits(&self, pieces: &[CopyPiece]) -> Result<(), String> {
        match (matches!(self, Self::Held { .. }), Self::kept(pieces)) {
            (true, false) => Err("its wheels are said held, and no piece holds them".to_string()),
            (false, true) => Err("a piece holds its wheels, and they are said not held".to_string()),
            _ => Ok(()),
        }
    }

    /// As it is written.
    pub fn json(&self) -> Value {
        match self {
            Self::Held { left } => {
                let left: Vec<Value> = left.iter().map(|one| json!({"name": one.name, "why": one.why})).collect();
                json!({"state": "held", "left": left})
            }
            Self::None(why) => json!({"state": "none", "why": why}),
            Self::Unsaid(why) => json!({"state": "unsaid", "why": why}),
        }
    }

    /// Why the copy does not hold its version's wheels, in words; none when it holds them all, or the version takes none.
    pub fn gap(&self) -> Option<String> {
        match self {
            Self::Held { left } if left.is_empty() => None,
            Self::Held { left } => {
                let named: Vec<String> = left.iter().map(|one| format!("{} ({})", one.name, one.why)).collect();
                Some(format!("its wheels hold no {}", named.join(", ")))
            }
            Self::None(_) => None,
            Self::Unsaid(why) => Some(why.clone()),
        }
    }
}
