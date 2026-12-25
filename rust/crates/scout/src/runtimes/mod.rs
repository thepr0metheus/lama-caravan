//! What the cells run on: the `llama.cpp` servers (its package's versions and the build of before), the vLLM venv, the PrismML runtime,
//! the engines installed from their packages, the homes of before that still stand (#422), and the long job that changes each.

pub mod build_flags;
pub mod builds;
pub mod homes_before;
pub mod installs;
pub mod job;
pub mod llama_servers;
pub mod prism;
mod prism_archive;
pub mod prism_versions;
pub mod versions;
pub mod vllm;

pub use job::BackgroundJob;
