//! Moving models between stores without losing one on the way, and renaming one inside a store with whatever names it.

pub mod follow;
pub mod job;
pub mod mover;
pub mod planner;
pub mod runner;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
