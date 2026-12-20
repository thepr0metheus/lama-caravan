//! An agent's catalog and its drafts of an assembly (issue #288, docs/agent-access.md): what it may plan with, and the plan the
//! controller makes of the IDs it names.

mod catalog;
mod draft;
mod draft_line;
mod draft_model;
mod drafts;
mod engine;
mod fleet_view;
mod kept;
mod live;
mod operations;
mod placement;

pub use catalog::{AgentCatalog, CatalogAsk};
pub use draft::{DraftAsk, DraftPlan};
pub use drafts::AgentDrafts;
pub use fleet_view::FleetView;
pub use kept::KeptAssembly;
pub use live::LiveAssembly;
pub use operations::{AgentOperations, OperationState};
