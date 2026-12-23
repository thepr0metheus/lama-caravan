//! Paths and service fields shared by command builds and the migration.

use crate::domain::build_fields::BuildFields;
use serde_json::Value;

mod migration;
mod own;
mod projector;
mod service;

pub use migration::{LlamaArgs, LlamaFields, MovedFields, PythonGeneral, TrainedWindow};
pub use own::OwnSwitches;
pub use projector::ProjectorSwitch;
pub use service::LlamaServicePart;

/// What a GGUF's header says, where this controller reads it: `contextLength` and `architecture`; empty for a file it does not read.
pub trait ModelHeaders {
    /// The header of a cell's model at `model_path`.
    fn model_header(&self, config: &BuildFields, model_path: &str) -> Value;
}

/// The paths a command is built with.
#[derive(Debug, Clone, Default)]
pub struct ArgPaths<'paths> {
    /// The model's file, or its placeholder.
    pub model: &'paths str,
    /// The projector's.
    pub mmproj: &'paths str,
    /// The draft's.
    pub spec: &'paths str,
    /// Whether this host's own paths may appear.
    pub local_paths: bool,
    /// Whether the model is read over the network: no mapping then.
    pub over_network: bool,
    /// Where the header can be read, when `model` is a placeholder.
    pub header_path: &'paths str,
    /// The port, or its placeholder: a cell holds no port of its own, the scout leases one at the start and fills `{{PORT}}`
    /// (Papyrus `caravan-scout-port-lease`). Empty: the config's own `PORT` when it has one, else the placeholder.
    pub port: &'paths str,
}
