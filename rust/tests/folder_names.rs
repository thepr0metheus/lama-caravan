//! Whose the name of a test's folder is. Two tests that give one name have one folder: each empties it as it begins and takes it away as it ends, so
//! either of them fails now and then, when they meet. Nine names stood so in the controller's tests, most of them made by helpers (#772).

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

/// The names of this run, each with the test that gave it first. They outlive the folders: the second test is stopped when the first has long ended too.
/// The halves of the controller's tests (`scripts/check_test_halves.py`) are two runs, and a name both of them give is told by a run of the whole.
static GIVEN: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// The name of a test's folder.
pub(crate) struct FolderName;

impl FolderName {
    /// Takes `name` for the test that asks, now and whenever it asks again, and stops every other one. A test is known by its thread, which libtest calls
    /// by the test's name. A run on one thread has no such names, and a thread that a test began has none either: there nothing is asked.
    pub(crate) fn take(name: &str) {
        let thread = std::thread::current();
        let Some(test) = thread.name().filter(|test| *test != "main") else { return };
        let mut given = GIVEN.lock().unwrap_or_else(PoisonError::into_inner);
        let first = given.entry(name.to_string()).or_insert_with(|| test.to_string()).clone();
        drop(given);
        assert!(first == test, "the folder `{name}` is of the test `{first}`: give the folder of `{test}` a name of its own");
    }
}
