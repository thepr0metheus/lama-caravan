//! Which rows the next request of each pool would go through, for the state file: the board marks the first of them before that request comes
//! (issue #754).
//!
//! The order is the pool's own (`PoolSteps::order`); here every pool is asked for it, and says the word on each of its rows with it: why the
//! marked one is marked, at the same moment. The writer of the state file asks at each turn of its own: a file the board takes for fresh says
//! rows that are. The watch of the edited pools (`pool_watch.rs`) could not: it may wait for a provider's page, and a model that came onto its
//! card meanwhile would be told too late.

use crate::admission::Admission;
use crate::pool_steps::PoolQuestion;
use crate::proxy::Proxy;
use files::Settings;
use rules::{MachineOutput, Pool};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

#[cfg(test)]
mod tests;

/// Each pool's rows in the order its next request would go, as they were last counted.
#[derive(Debug, Default)]
pub struct NextRows {
    said: Map<String, Value>,
}

impl NextRows {
    /// The state file's field for them.
    pub const FIELD: &'static str = "nextRows";

    /// Counts every pool anew. Whether anything of any has moved.
    pub fn count(&mut self, proxy: &Proxy) -> bool {
        let settings = proxy.settings.current();
        let pools = settings.models.file_pools().iter();
        let counted = pools.map(|pool| (pool.id.clone(), Self::of(proxy, &settings, pool))).collect();
        let moved = self.said != counted;
        self.said = counted;
        moved
    }

    /// The request looked for is a chat with no picture, as the pools' watch has it. A pool of speech needs no other: of what a path decides
    /// there is only that a subscription does nothing but chats, and a pool with one does chats.
    fn of(proxy: &Proxy, settings: &Settings, pool: &Pool) -> Value {
        let free = |output: &MachineOutput| Admission::had_room(proxy, output, &settings.policy);
        let ask = PoolQuestion { settings, pool, body: b"", path: "", excluded: &BTreeSet::new(), free: &free, reads: false };
        proxy.pools.order(&ask, &Admission::turns_away).as_json()
    }

    /// What the state file carries to the board: a pool that is not there was not counted yet.
    pub fn snapshot(&self) -> Value {
        Value::Object(self.said.clone())
    }
}
