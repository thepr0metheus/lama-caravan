//! What the report establishes about a run and its physical cards.
use super::admission::GroupRules;
use super::view::CellView;
use crate::fleet::server_cells::AssemblyRuns;
use serde_json::Value;

/// The evidence used both for transfer admission and for the panel. Only a complete report establishes absence.
pub(super) enum ReportedRun {
    Unknown,
    Stopped,
    Starting,
    /// Physical GPUs identified by the machine, if it could enumerate processes.
    Running(Option<Vec<u32>>),
}

impl ReportedRun {
    pub(super) fn of(record: &Value, cell: &str) -> Self {
        let Some(reported) = record.get("llamaNodes").and_then(Value::as_array) else { return Self::Unknown };
        let nodes = AssemblyRuns::nodes(record);
        // With no cells the scout's first_view is an anonymous idle row, copied into the empty list by HostReport.
        if nodes.len() != reported.len() {
            if let [only] = reported.as_slice()
                && nodes.is_empty()
                && only["phase"] == "idle"
                && only["running"] == false
                && only["id"].is_null()
                && only["port"].is_null()
                && only["pid"].is_null()
                && only.get("pids").is_none_or(|pids| pids.as_array().is_some_and(Vec::is_empty))
            {
                return Self::Stopped;
            }
            return Self::Unknown;
        }
        let mut mine = nodes.into_iter().filter(|(id, _)| id == cell);
        let Some((_, node)) = mine.next() else { return Self::Stopped };
        if mine.next().is_some() {
            return Self::Unknown;
        }
        let found = GroupRules::found_on(record, node);
        match (node.get("running").and_then(Value::as_bool), node.get("phase").and_then(Value::as_str)) {
            // The scout reports an empty phase for a stopped CellProcess.
            (Some(false), Some("" | "idle" | "stopped" | "error")) if found.is_none() => Self::Stopped,
            (Some(true), Some("running")) => Self::Running(found),
            (Some(false), _) if AssemblyRuns::up(node) => Self::Starting,
            _ => Self::Unknown,
        }
    }

    /// A pair is ordered by its primary device, not by the order of the machine's process list.
    pub(super) fn card(&self, cell: &CellView) -> Option<u32> {
        match self {
            Self::Running(None) => cell.card,
            Self::Running(Some(seen)) => match cell.mover.pair {
                Some([primary, _]) => seen.contains(&primary).then_some(primary),
                None if seen.len() == 1 => seen.first().copied(),
                None => None,
            },
            _ => None,
        }
    }
}
