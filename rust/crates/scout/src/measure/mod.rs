//! The «Замерить» button of the hardware page (issue #109; the owner's choices, note 2629): short measurements of this machine's own links
//! while it is quiet — no request answered through its entry, no model loading. Each disk and array is read past the cache (the biggest
//! model file of the scout's on it, 5 s), the memory is copied by every core (2 s), the network pulls from the controller (5 s). A step that
//! cannot measure says why, and the machine getting busy stops what is left. One measurement at a time; its steps are answered as they go,
//! so that the page shows them. Each NVIDIA card no program computes on is copied to and from by the gauge the delivery builds beside the
//! scout (`gauges/card_bandwidth.c`), a second each way.

mod card;
mod disk;
mod job;
mod memory;
mod network;
mod plan;
mod step;
#[cfg(test)]
mod tests;

pub use job::{HardwareMeasure, Quiet};
pub use plan::{MeasurePlan, SystemDevices, Tools};
pub use step::{Gauge, Reading, Step};
