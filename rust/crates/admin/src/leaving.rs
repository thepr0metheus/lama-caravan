//! What the controller does on its way out: what waits in memory for a file goes to it, so that the release started in this one's place, or
//! the container's next start, starts from it (issue #105). A delivery leaves this way (crate::release_watch), and so does a SIGTERM —
//! Docker's stop and restart, the NAS's shutdown. The controller is the container's first process, and the system gives the first process
//! no default for SIGTERM: it was not heard at all, and Docker killed the controller ten seconds later with nothing written. Now it is held
//! back in every thread and waited for in one of its own.

use crate::app::App;
use crate::fleet::machine_runs::MachineRuns;
use crate::monitoring::MonitorSampler;
use crate::store::run_journal::RunJournal;
use plumbing::Log;
use std::sync::Arc;
use std::time::Duration;

/// The way out of one controller.
pub struct Leaving<'app> {
    app: &'app App,
    /// When it began, by the clock that only goes forward.
    began: f64,
}

impl<'app> Leaving<'app> {
    /// The way out of `app`, which begins here, before anything is written.
    pub fn of(app: &'app App) -> Self {
        Self { app, began: app.clock.monotonic() }
    }

    /// How long it took till now, for the program started in this one's place (crate::hand_over). None where the journal of runs did not take the last word
    /// of this very controller: the file may end with the last word of the one before it, or with one of its own that is true no more, and nobody is to
    /// believe either.
    pub fn took(&self) -> Option<Duration> {
        let took = Duration::try_from_secs_f64(self.app.clock.monotonic() - self.began).ok()?;
        RunJournal::of(self.app).vouches().then_some(took)
    }

    /// Everything that waits in memory for a file: the admin document (written whether a change waits or not, when it differs from the
    /// file), the sessions' last sights, the renewed sign-ins their file did not take, the monitor's history; and last, for it waits for its disk no longer than 3 s, what the journal of
    /// runs says: when each machine was heard, for what ends before the next controller hears it ended by then (#737). A report that came
    /// meanwhile is in that journal, so the document goes to its file once more: the next controller counts the deaths of a machine's cells from
    /// what the document says of them, and would count one of the journal's again.
    pub fn save(&self) {
        self.app.save_admin();
        if let Err(error) = self.app.auth.save_seen() {
            Log::line(&format!("auth: the sessions' last sights not saved: {}", error.message));
        }
        self.app.agent_access.save_audit(None);
        self.app.vault.save_unsaved();
        MonitorSampler::of(self.app).persist_now();
        MachineRuns::of(self.app, self.app.now_whole()).leave();
        self.app.save_admin();
    }

    /// Holds SIGTERM back in the calling thread and in every thread it starts from then on: called first, before any other thread
    /// starts. A system that cannot hold it is said, and SIGTERM keeps its default.
    pub fn hold_the_word() -> bool {
        match os::Signals::hold_terminate() {
            Ok(()) => true,
            Err(error) => {
                Log::line(&format!("SIGTERM cannot be held back ({error}): a stop ends this controller with nothing written"));
                false
            }
        }
    }

    /// Waits for SIGTERM in a thread of its own; when it comes, what waits is written and the process ends.
    pub fn on_the_word(app: &Arc<App>) {
        Self::waiting(app, os::Signals::wait_terminate, || std::process::exit(0));
    }

    /// The same with the wait and the end as parameters: a test says each.
    fn waiting(
        app: &Arc<App>,
        wait: impl FnOnce() -> std::io::Result<()> + Send + 'static,
        end: impl FnOnce() + Send + 'static,
    ) -> Option<std::thread::JoinHandle<()>> {
        let app = Arc::clone(app);
        let started = std::thread::Builder::new().name("told-to-leave".to_string()).spawn(move || match wait() {
            Ok(()) => {
                Log::line("SIGTERM: what waits in memory goes to its files, and this controller ends");
                Leaving::of(&app).save();
                end();
            }
            Err(error) => {
                Log::line(&format!("SIGTERM cannot be waited for ({error}): a stop ends this controller with nothing written"))
            }
        });
        match started {
            Ok(handle) => Some(handle),
            Err(error) => {
                Log::line(&format!("[told-to-leave] not started: {error}"));
                None
            }
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::fleet::reports::FleetReads;
    use os::clock::Clock;
    use serde_json::{Value, json};
    use std::sync::atomic::{AtomicBool, Ordering};

    /// A controller with a machine's report, a change of the operator's and a session seen, none of them in a file yet.
    fn waiting_app(folder: &crate::tests::TestFolder) -> Arc<App> {
        let clock = crate::tests::HandClock::at(1_000);
        let app = crate::tests::TestApp::with_clock(&folder.path, &[], clock.clone());
        app.admin.save().unwrap();
        FleetReads::of(&app).record(&json!({"host": {"id": "box", "name": "Box"}}), false).unwrap();
        app.admin.saving(|doc| doc.insert("hfFavorites".to_string(), json!(["a/b"])));
        app.auth.create_user("me", "password1", "", 1).unwrap();
        let token = app.auth.create_session(1, "ip", "ua", 1_000).unwrap();
        clock.pass(30);
        app.auth.validate_session(&token, app.now()).unwrap().unwrap();
        app
    }

    fn file(path: &std::path::Path) -> Value {
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    #[test]
    fn a_process_that_ends_leaves_what_waited_in_its_files() {
        let folder = crate::tests::TestFolder::new("leaving-save");
        let app = waiting_app(&folder);
        let admin = app.admin.store().path().to_path_buf();
        let auth = app.paths.auth_db.with_file_name("auth.json");
        assert_eq!(file(&admin)["hfFavorites"], json!([]), "negative: before the way out, the change is in memory only");
        assert_eq!(file(&auth)["sessions"][0]["lastSeen"], json!(1_000));
        Leaving::of(&app).save();
        assert_eq!((file(&admin)["hfFavorites"].clone(), app.admin.waiting()), (json!(["a/b"]), false), "the change that waited");
        assert_eq!(file(&admin)["topology"]["hosts"]["box"]["name"], "Box", "the machine first heard of");
        assert_eq!(file(&auth)["sessions"][0]["lastSeen"], json!(1_030), "the session's last sight");
        assert!(app.paths.monitor_history_file.exists(), "and the monitor's history");
    }

    /// Issue #737: how long nobody listened begins before the settings are written, whose disk may be slow, and is told by a clock nobody can put back.
    #[test]
    fn a_way_out_says_how_long_it_took_once_the_journal_of_runs_took_its_last_word() {
        let folder = crate::tests::TestFolder::new("leaving-took");
        let clock = crate::tests::HandClock::at(1_000);
        let app = crate::tests::TestApp::with_clock(&folder.path, &[], clock.clone());
        let way_out = Leaving::of(&app);
        clock.sleep(Duration::from_millis(1_500));
        assert_eq!(way_out.took(), None, "nobody vouches for anything yet");
        way_out.save();
        clock.sleep(Duration::from_millis(250));
        clock.put(-3_600);
        assert_eq!(way_out.took(), Some(Duration::from_millis(1_750)));
    }

    #[test]
    fn the_word_to_leave_writes_what_waited_and_then_ends() {
        let folder = crate::tests::TestFolder::new("leaving-word");
        let app = waiting_app(&folder);
        let ended = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&ended);
        Leaving::waiting(&app, || Ok(()), move || seen.store(true, Ordering::SeqCst)).unwrap().join().unwrap();
        assert!(ended.load(Ordering::SeqCst), "the process ends");
        assert_eq!(file(app.admin.store().path())["hfFavorites"], json!(["a/b"]), "after what waited was written");
        let never = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&never);
        Leaving::waiting(&app, || Err(std::io::Error::other("no")), move || seen.store(true, Ordering::SeqCst))
            .unwrap()
            .join()
            .unwrap();
        assert!(!never.load(Ordering::SeqCst), "negative: a word that cannot be waited for ends nothing");
    }
}
