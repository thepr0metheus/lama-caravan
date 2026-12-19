//! What the controller's document tells the registry before the controller serves its first request (#322, #722). The two facts and their
//! readings live in their own modules, `engine_adds.rs` and `weight_endings.rs`; this says only which of them the registry is told, in
//! which order, and why the reading happens here rather than on the first page that asks.
//!
//! It happens here because until it has, the registry counts a weight file without the endings the operator said, and answers a runner of
//! a package added by link with the row of no package at all. The pages that write either fact tell the registry again in the same breath
//! as they save it, so the list a request reads is never older than the document. A document that cannot be read is not fatal: the first
//! page that reads the fact says so, as it did before (#322).
//!
//! The two readings are here and not in `App::new`, where the registry is made: `app.rs` stands at the 400-line ceiling of
//! `scripts/check_rust_contract.py`, and a third source of one rule is a reason to say the readings in one place of their own, not to
//! raise a ceiling the whole fleet counts on.

use super::engine_adds::EngineAdds;
use super::engine_ids::EngineIds;
use super::runner::RunnerRegistry;
use super::weight_endings::WeightEndings;
use crate::store::admin::AdminStore;

/// The registry, as the document is about to tell it.
pub struct ToldAtStart<'a> {
    admin: &'a AdminStore,
    runners: &'a RunnerRegistry,
}

impl<'a> ToldAtStart<'a> {
    /// The pair to tell.
    pub fn of(admin: &'a AdminStore, runners: &'a RunnerRegistry) -> Self {
        Self { admin, runners }
    }

    /// All startup readings: packages added by link first, then operator weight endings, then per-engine-ID weight formats (#719 step 4).
    pub fn read(&self) {
        drop(self.admin.read(|doc| EngineAdds::linked(doc, self.runners)));
        self.admin.read(|doc| WeightEndings::tell(doc, self.runners));
        self.admin.read(|doc| EngineIds::tell_formats(doc, self.runners));
    }
}
