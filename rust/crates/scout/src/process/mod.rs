//! A cell's process on this machine and the log it writes: how it is started or adopted, how it stops, and what its log says when it dies.

mod bound;
pub mod cell_process;
mod held;
pub mod host;
mod launcher;
pub mod log;
pub mod mapped_files;
pub mod scope;
mod scope_memory;
#[cfg(test)]
mod tests;

pub use cell_process::{CellProcess, ProcessParts};
pub use host::{CellScope, HostProcesses};
pub use log::{CellLog, FileTimes, LogPatterns};
pub use mapped_files::MappedFiles;
pub use scope::MemoryScope;
pub use scope_memory::ScopeMemory;
