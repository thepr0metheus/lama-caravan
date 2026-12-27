//! What a start takes of its machine's memory, in the figures its scout weighs the start by before it leases a port: what it reserves on
//! its card, what it promises of the machine's memory, and what its engine is told of both (#166, #189, #203, #327, #342, #580). One
//! reading for the request of a start (`ScoutStart::memory_part`) and for the question where a build can stand (`BuildPlaces`, #753), so
//! that a button and the refusal behind it are said by the same figures.

use super::train::Train;
use super::{CellRamPlan, PlannedCell};
use crate::app::App;
use crate::config::builder::FoundFiles;
use crate::domain::build_fields::BuildFields;
use rules::{AppError, Coerce, ScopeCeiling};
use serde_json::Value;

/// The three things a start says of memory to its machine's scout.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct StartMemory {
    /// What it reserves on the card it lands on (`Runner::vram_reservation`), so that a start the card cannot hold is refused before it
    /// is attempted. None for `llama.cpp`'s own server and its forks: their scout weighs the machine's memory alone.
    pub(crate) vram: Option<Value>,
    /// What it promises of the machine's memory: the runner's own figure (`CellRamPlan::promise`), sent so the scout holds the cell to it
    /// from its first byte (issue #166: `llama.cpp` keeps in memory the part of the model it does not put on a card, and the scout weighed
    /// nothing), and beside it the whole of what the start will hold (`ram.need`, issue #189) — the scout sizes the scope the assembly runs
    /// under by that, so a cell cannot be drawn at one size and squeezed at another.
    pub(crate) ram: Option<Value>,
    /// What the engine is told of what was weighed: the count the reservation counts on the card, which it would otherwise choose by
    /// itself at its start (#580, `Runner::card_env`), and what the scout sizes its scope by (#327, `Runner::need_env`).
    pub(crate) env: Vec<(String, String)>,
}

impl StartMemory {
    /// Of a start of `config` on the machine `host_id`, whose last report is `host`: no card there is a machine with no card, and the model
    /// whole is in its memory. The need's engine-sized parts read the machine's spare from the report, as the form reads it (issue #203 step
    /// A2.1), with `cell` set aside by its id as the form sets it aside. `placed`: the build as its placement weighs it, where the operator
    /// placed it. A start whose weighing leaves its engine no figure it takes is refused here, before the scout is asked (#342).
    pub(crate) fn of(
        app: &App,
        config: &BuildFields,
        found: &FoundFiles,
        (host_id, host): (&str, &Value),
        cell: &PlannedCell,
        placed: Option<&Train<'_>>,
    ) -> Result<Self, AppError> {
        let runner = app.runners.for_config(config);
        let gpus = Coerce::list(host.get("gpus"));
        let (vram, mut env) = if runner.row().command_path {
            (runner.vram_reservation(config, &gpus).filter(|said| Coerce::truthy(Some(said))), runner.card_env(config, &gpus))
        } else {
            (None, Vec::new())
        };
        let promise = CellRamPlan::promise(app, config, found, Some(host), Some(&gpus));
        let ram = match placed.filter(|_| runner.row().llama_config) {
            Some(train) => Some(train.launch_ram(promise)?),
            None => CellRamPlan::carried(app, config, found, promise, host_id, Some(host), cell),
        };
        if let Some(ram) = &ram {
            env.extend(runner.need_env(ram, ScopeCeiling::named_high_mib(config.as_map()))?);
        }
        Ok(Self { vram, ram, env })
    }
}
