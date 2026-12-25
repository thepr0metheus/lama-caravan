//! What becomes of the models of an assembly that keeps no copies once it is stopped: they go when the library says that it has them, and nobody waits for its word.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use crate::starts::turn::tests::{CELL, MODEL, TurnRig};
use crate::tests::{Soon, StandIn};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// What the library says when it is asked whether it has the one model file.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Says {
    /// Nothing yet: whoever asks waits.
    Thinks,
    Has,
    Lost,
}

/// A library that serves the file of a start, and is asked about the copy of it later.
struct Library {
    says: Mutex<Says>,
    told: Condvar,
    asked: Mutex<usize>,
}

impl Library {
    /// It has the file, as long as the assembly starts.
    fn new() -> Arc<Self> {
        Arc::new(Self { says: Mutex::new(Says::Has), told: Condvar::new(), asked: Mutex::new(0) })
    }

    fn answer(&self, head: &str) -> Vec<u8> {
        if !head.contains("Range: bytes=0-0") || !head.contains(MODEL) {
            return TurnRig::model(head);
        }
        *self.asked.lock().unwrap() += 1;
        let waits =
            self.told.wait_timeout_while(self.says.lock().unwrap(), Duration::from_secs(20), |says| *says == Says::Thinks);
        match *waits.unwrap().0 {
            Says::Has => StandIn::has(b"GGUF model"),
            Says::Lost | Says::Thinks => StandIn::answer("404 Not Found", b""),
        }
    }

    fn says(&self, now: Says) {
        *self.says.lock().unwrap() = now;
        self.told.notify_all();
    }

    fn asked(&self) -> usize {
        *self.asked.lock().unwrap()
    }

    /// `act`, and then until the library was asked about the file once more.
    fn hears<T>(&self, act: impl FnOnce() -> T) -> T {
        let before = self.asked();
        let done = act();
        Soon::until("the question", || self.asked() > before);
        done
    }
}

/// A machine whose assembly runs, keeps no copies, and has its model here.
fn running(name: &str, library: &Arc<Library>) -> (TurnRig, PathBuf) {
    running_as(name, library, false)
}

/// The same; `keeps`: whether the assembly keeps its copies.
fn running_as(name: &str, library: &Arc<Library>, keeps: bool) -> (TurnRig, PathBuf) {
    let answers = Arc::clone(library);
    let rig = TurnRig::with_controller(name, move |head| answers.answer(head));
    let mut asked = rig.llama();
    asked["cacheModels"] = json!(keeps);
    assert_eq!(rig.start(&asked).unwrap()["ok"], true);
    assert_eq!(rig.settled()["phase"], "running", "{:?}", rig.settled());
    let copy = rig.path("cache").join(MODEL);
    assert!(copy.is_file());
    (rig, copy)
}

#[test]
fn a_stop_does_not_wait_for_the_library_and_its_model_goes_once_that_has_it() {
    let library = Library::new();
    let (rig, copy) = running("let-go", &library);
    library.says(Says::Thinks);
    let said: Value = library.hears(|| {
        let said = rig.cells().stop(Some(CELL));
        assert!(copy.is_file(), "the library was not heard yet: {said}");
        said
    });
    assert_eq!(said["ok"], true, "{said}");
    library.says(Says::Has);
    Soon::until("the copy gone", || !copy.exists());
}

#[test]
fn a_stop_leaves_the_model_the_library_has_no_more() {
    let library = Library::new();
    let (rig, copy) = running("let-go-last", &library);
    library.says(Says::Lost);
    library.hears(|| rig.cells().stop(Some(CELL)));
    std::thread::sleep(Duration::from_millis(200));
    assert!(copy.is_file(), "it is the last copy of the model");
}

/// The library has the model, and could bring it again: that is no reason to take it from an assembly that keeps its copies.
#[test]
fn a_stop_leaves_the_model_of_an_assembly_that_keeps_its_copies() {
    let library = Library::new();
    let (rig, copy) = running_as("let-go-kept", &library, true);
    let before = library.asked();
    assert_eq!(rig.cells().stop(Some(CELL))["ok"], true);
    std::thread::sleep(Duration::from_millis(300));
    assert!(copy.is_file());
    assert_eq!(library.asked(), before, "nobody asks about a copy that is not to go");
}

/// The assembly is started again while the library is asked about the model of the run before.
#[test]
fn a_model_somebody_took_up_again_stays() {
    let library = Library::new();
    let (rig, copy) = running("let-go-again", &library);
    library.says(Says::Thinks);
    library.hears(|| rig.cells().stop(Some(CELL)));
    let mut keeps = rig.llama();
    keeps["cacheModels"] = json!(true);
    assert_eq!(rig.start(&keeps).unwrap()["ok"], true);
    assert_eq!(rig.settled()["phase"], "running", "{:?}", rig.settled());
    library.says(Says::Has);
    std::thread::sleep(Duration::from_millis(300));
    assert!(copy.is_file(), "a running assembly reads it");
}
