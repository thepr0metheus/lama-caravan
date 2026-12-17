//! How much of the machine a cell may be given when it starts or restarts here: the machine read at this launch's
//! own moment, less the footprint of this very cell's previous scope, less the neighbours' promises (issue #203,
//! step A1.1). Apart from `cell_process`: that one holds a child, this one asks the machine.

use crate::cells::ledger::{MemoryFigures, Promises};
use crate::process::cell_process::CellProcess;
use rules::ScopeBound;

impl CellProcess {
    /// How much of the machine the cell started here may be given: the machine's memory and what stands resident of it as this
    /// start reads it — at its own moment, not the scout's boot — less what the cell's own previous scope still holds of it,
    /// and less what the cell's neighbours promise now (issue #203, step A1.1; `rules::ScopeBound` says what it subtracts and
    /// what it leaves), the part of it still on its way up said apart (issue #316). The reading belongs after the old instance, and the order is the launch's own: `start`,
    /// `start_command` and `relaunch` reach here under their change-lock only while no process of this cell runs — the board
    /// stops first (`Cells::stop` waits for the process to end), the watchdog starts from a death its `status` pass reaped.
    /// Whatever of this cell the reading still finds is its own footprint, and comes off with `own_scope_mib`.
    pub(crate) fn bound(&self, others: Promises) -> ScopeBound {
        let memory = MemoryFigures::read(&self.parts.meminfo);
        ScopeBound {
            total_mib: memory.total,
            residents_mib: memory.residents_mib(),
            promised_mib: others.all_mib,
            own_scope_mib: self.old_scope_charge_mib(),
            coming_mib: Some(others.coming_mib),
        }
    }

    /// What the previous run of this very cell holds of the machine's memory at this moment, in MiB: the charge of the scope
    /// its marked processes still stand in (`memory.current`) — pages the kernel still counts as this cell's while they drain,
    /// the case the sierra read of step A1.1 caught: the cell was bounded against its own 45,5 GiB. `None` is absence, not a
    /// zero: no process of this cell stands in a scope of its own — a first start, or an old run whose memory is already off
    /// the machine and visible as that in the figures above, so there is nothing to subtract, and nothing to subtract twice.
    fn old_scope_charge_mib(&self) -> Option<f64> {
        let pids = self.parts.processes.tagged_cells().get(&self.cell)?.clone();
        pids.iter()
            .find_map(|pid| self.parts.processes.scope_of(*pid))
            .and_then(|scope| scope.memory())
            .map(|said| said.charge_mib())
    }
}
