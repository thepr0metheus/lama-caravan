//! One change at a time of whose copies a machine keeps (issue #763). What the document says of an assembly's group, and what the group's machine
//! was last told of the assembly's copies, change together, and the machine may take minutes to answer. The doors that change both — an add, a
//! removal, a group made or deleted, an assembly deleted or moved to another machine — wait for each other here, assembly by assembly: a word taken
//! back that is slow on its way is not passed by the word that takes the assembly in again. Before, they waited for each other by the lock every
//! pass of the switch takes (`OnDemandMemory::membership`), and one slow machine held up the groups of the whole fleet.
//!
//! A turn is taken before that lock, never under it: who holds the lock waits for no machine. A group has a turn too, for as long as an assembly
//! that leaves it stops (`OnDemandGroups::remove`): the switch passes such a group over, for its card is not free yet.

use std::collections::BTreeSet;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// The assemblies whose turn is taken now, and the groups one of whose assemblies stops as it leaves.
#[derive(Default)]
pub(super) struct Turns {
    taken: Mutex<BTreeSet<String>>,
    freed: Condvar,
}

impl Turns {
    /// The turn of every one of `names`, once all of them are free: none is held while another is waited for.
    pub(super) fn take(&self, names: &[String]) -> Turn<'_> {
        let busy = |taken: &mut BTreeSet<String>| names.iter().any(|name| taken.contains(name));
        let mut taken = self.freed.wait_while(self.taken(), busy).unwrap_or_else(PoisonError::into_inner);
        taken.extend(names.iter().cloned());
        Turn { turns: self, names: names.to_vec() }
    }

    /// The turn of `name` where it is free now: who only looks again a second later waits for nobody.
    pub(super) fn try_take(&self, name: &str) -> Option<Turn<'_>> {
        self.taken().insert(name.to_string()).then(|| Turn { turns: self, names: vec![name.to_string()] })
    }

    /// Whether the turn of `name` is taken now.
    pub(super) fn busy(&self, name: &str) -> bool {
        self.taken().contains(name)
    }

    fn taken(&self) -> MutexGuard<'_, BTreeSet<String>> {
        self.taken.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A turn taken, until it is dropped. The words to a machine about an assembly ask for it (`OnDemandGroups::ask_one`, `take_back`): none is sent out
/// of its turn.
pub(super) struct Turn<'turns> {
    turns: &'turns Turns,
    names: Vec<String>,
}

impl Turn<'_> {
    /// A removal has finished its stop. Only the shelf's word is outstanding, for the assembly alone.
    pub(super) fn give_back(&mut self, name: &str) {
        if let Some(at) = self.names.iter().position(|held| held == name) {
            self.turns.taken().remove(&self.names.swap_remove(at));
            self.turns.freed.notify_all();
        }
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let mut taken = self.turns.taken();
        for name in &self.names {
            taken.remove(name);
        }
        drop(taken);
        self.turns.freed.notify_all();
    }
}
