//! The machine's memory an engine of the scout's own may take, outside any cell: a trial of an engine (#223) and each step of an engine's
//! install (#321). Both are weighed by the very rules a cell's start is weighed by, not by a copy of them: what a cell of the same start
//! would promise (`MemoryLedger::short`, `ScopeBound::weigh`, issue #203), and — where nothing is promised, which is every install step and
//! most trials — the room of a cell of no promise (issue #316): a cell's plain shares where the machine has that much free beside what
//! runs there and the cells still loading, else what is free less the reserve the bound keeps (`rules::ScopeCeiling::of_bound`), and a
//! refusal with less than a GiB free (`ScopeSizing::refusal`). The engine runs inside that scope (`MemoryScope::wrap`); what grows past it
//! is killed alone. A trial or a build started beside Basalt (44 of its machine's 62 GB) without a look would wake the kernel's OOM
//! killer, which takes the largest process: the assembly. One rule for a cell, a trial and an install step: the trial's own copy of it
//! (decided 2026-11-30, #223) held only the trial, and a cell's start of the same engine still killed the Basalt beside it (#316).

use crate::cells::ledger::{MemoryFigures, MemoryLedger};
use crate::cells::table::CellTable;
use rules::{Coerce, NeedFit, ScopeBound, ScopeCeiling, ScopeSizing};
use serde_json::{Map, Value};
use std::sync::Arc;

/// What is held in the machine's memory outside the cells, as its words name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// A trial of an engine (#223).
    Trial,
    /// One step of an engine's install (#321).
    InstallStep,
}

impl Held {
    /// Its name as a refusal says it: «no room for this trial».
    fn object(self) -> &'static str {
        match self {
            Self::Trial => "this trial",
            Self::InstallStep => "this install step",
        }
    }

    /// Its name as the subject of a sentence: «the trial needs».
    fn subject(self) -> &'static str {
        match self {
            Self::Trial => "the trial",
            Self::InstallStep => "the install step",
        }
    }

    /// What its start promises when it promises nothing: a trial, by its engine's runner; an install step, never anything.
    fn no_promise(self) -> &'static str {
        match self {
            Self::Trial => "the engine's runner promises nothing",
            Self::InstallStep => "an install step promises nothing",
        }
    }
}

/// What an engine outside the cells weighs the machine's memory with: the cells of this scout, their promises, the kernel's word, the
/// scope they run in.
pub struct EngineRam {
    /// The cells.
    pub table: Arc<CellTable>,
}

/// The room an engine found in the machine's memory: the scope a cell of its need runs in, and how it was weighed.
pub struct RamRoom {
    /// What the scope is sized by: the need of its start, none for an install step.
    sizing: ScopeSizing,
    /// The machine as the trial's start read it.
    bound: ScopeBound,
    /// The scope's hard ceiling, MiB, where the rule draws one.
    top_mib: Option<f64>,
    /// How it was weighed, in words, for the trial's lines.
    pub said: String,
}

impl EngineRam {
    /// Nobody's name in the ledger: a trial or an install is no cell, and every cell of the machine is its neighbour.
    const NO_CELL: &'static str = "";

    /// The room for `held` whose start promises `ram` (none where nothing is promised), or the refusal in words: «the machine's memory
    /// has no room for this trial: …».
    pub fn room(&self, ram: Option<&Map<String, Value>>, held: Held) -> Result<RamRoom, String> {
        let refused = format!("the machine's memory has no room for {}", held.object());
        let meminfo = self.table.meminfo();
        let ledger = MemoryLedger::new(&self.table, meminfo);
        let want = ram.map(|ram| Value::Object(ram.clone()));
        if let Some(refusal) = want.as_ref().and_then(|want| ledger.short(Self::NO_CELL, want)) {
            return Err(format!("{refused}: {}", Coerce::text(refusal.get("error"))));
        }
        let figures = MemoryFigures::read(meminfo);
        let promises = ledger.promises(Self::NO_CELL);
        let bound = ScopeBound {
            total_mib: figures.total,
            residents_mib: figures.residents_mib(),
            promised_mib: promises.all_mib,
            own_scope_mib: None,
            coming_mib: Some(promises.coming_mib),
        };
        let promised = want.as_ref().and_then(|want| want.get("reserveMiB")).and_then(Coerce::float);
        // absent-ok: a start that promises nothing, or says no figure, promises nought, as a cell's start reads it (`promised_ram`).
        let promised = promised.map_or(0.0, |mib| mib.trunc().max(0.0));
        let sizing = ScopeSizing::carried(want.as_ref().and_then(|want| want.get("need")), promised, &Map::new());
        if let Some(words) = sizing.refusal(&bound) {
            return Err(format!("{refused}: {words}"));
        }
        let ceiling = sizing.ceiling(&bound);
        let said = Self::said(bound.weigh(&sizing.need), ceiling.as_ref(), held);
        Ok(RamRoom { sizing, bound, top_mib: ceiling.map(|ceiling| ceiling.top_mib), said })
    }

    /// How the need stood beside the machine's bound, and the scope it got, in words.
    fn said(fit: NeedFit, ceiling: Option<&ScopeCeiling>, held: Held) -> String {
        let gib = |mib: f64| mib / 1024.0;
        match (fit, ceiling) {
            (NeedFit::Fits { need_mib, room_mib, bound_mib }, _) => format!(
                "memory: {} needs {:.1} GiB with its room, and the machine has {:.1} GiB beside its residents and promises",
                held.subject(),
                gib(need_mib + room_mib),
                gib(bound_mib)
            ),
            (NeedFit::Above { .. }, _) => "memory: above the machine's bound".to_string(),
            (NeedFit::NeedUnweighed, Some(ceiling)) => match ceiling.held_free_words() {
                Some(words) => format!("memory: {words}"),
                None => format!(
                    "memory: {}, and a cell's plain scope of {:.1} GiB stands under what the machine has free",
                    held.no_promise(),
                    gib(ceiling.top_mib)
                ),
            },
            (NeedFit::MachineUnsaid | NeedFit::NeedUnweighed, _) => {
                format!("memory: the machine does not say its memory, and {} is not weighed", held.subject())
            }
        }
    }

    /// `argv` as it is launched — inside the memory scope its room holds it in, where this machine makes one — and the hard ceiling of
    /// that scope, MiB; none where it runs in no scope, or in one the rule draws no figure for.
    pub fn launched(&self, room: &RamRoom, argv: &[String]) -> (Vec<String>, Option<f64>) {
        let wrapped = self.table.scope().wrap(argv, &room.sizing, &room.bound);
        let scoped = wrapped.len() != argv.len();
        (wrapped, room.top_mib.filter(|_| scoped))
    }
}
