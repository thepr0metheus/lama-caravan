//! The moment from which this controller listens to its machines: the end of its start (`startup.rs`).
//!
//! Nobody listened to them since the controller before said its last word. How long that was is told to the journal of the assemblies' runs first
//! (issue #737), and then its file is read: by that length it is known whether that word still holds (`store/run_journal/memory.rs` `Known::BELIEVED`).

use super::machine_runs::MachineRuns;
use super::reports::FleetReads;
use crate::app::App;
use crate::store::run_journal::RunJournal;
use plumbing::{Log, Ticking};
use std::sync::Arc;
use std::time::Duration;

/// The beginning of it.
pub struct Listening;

impl Listening {
    /// From here on the machines are heard. The clock's forward side counts from the start of this program (main.rs).
    pub fn begin(app: &Arc<App>) {
        RunJournal::of(app).listens(Duration::from_secs_f64(app.clock.monotonic()));
        // The journal is in the hands of this one thread: read once, before the machines are asked below where the disk is quick, and told every second
        // what was said since. No report, no command and no reading of the board waits for its disk.
        let heard = Arc::clone(app);
        Ticking::in_background("run-journal", MachineRuns::WRITE_EVERY, move || {
            MachineRuns::of(&heard, heard.now_whole()).work();
        });
        // Every machine's report at once, rather than at its next heartbeat (a minute, by a scout's default): a record read from the file holds no
        // figure, and the board says it waits for one until it comes. One pull, on a thread of its own; while a board is watched its tick pulls again
        // (`BoardWatch`).
        let app = Arc::clone(app);
        let pull =
            std::thread::Builder::new().name("scouts-pull".to_string()).spawn(move || FleetReads::refresh_from_scouts(&app));
        if let Err(error) = pull {
            Log::line(&format!("[scouts-pull] not started: {error}"));
        }
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::domain::run_lines::{Gap, Silent};
    use crate::hand_over::HandOver;
    use crate::leaving::Leaving;
    use crate::tests::{HandClock, TestApp, TestFolder};
    use os::clock::Clock;
    use serde_json::json;

    /// Issue #737, the third review: what this program did till it listened is told to the journal before its file is read.
    #[test]
    fn the_start_of_a_program_counts_with_the_way_out_of_the_one_before() {
        let hears = |app: &App| {
            let report = json!({"host": {"id": "box", "name": "Box", "ip": "10.0.0.2"}, "llamaNodes": []});
            FleetReads::of(app).record(&report, false).unwrap();
        };
        let gap = Gap { from: 100_000, to: 100_010, silent: Silent::Caravan };
        for (start, gaps) in [(1_000, vec![]), (1_400, vec![gap])] {
            let folder = TestFolder::new("listening");
            // Each program counts from its own start.
            let clock = HandClock::at(0);
            clock.put(100_000);
            let app = TestApp::with_clock(&folder.path, &[], clock.clone());
            hears(&app);
            let way_out = Leaving::of(&app);
            clock.sleep(Duration::from_millis(1_700));
            way_out.save();
            let said = HandOver::of_parts(None, None, Vec::new(), way_out.took()).said();
            let clock = HandClock::at(0);
            clock.put(100_002);
            let app = TestApp::with_clock(&folder.path, &[(HandOver::VARIABLE, &said)], clock.clone());
            clock.sleep(Duration::from_millis(start));
            Listening::begin(&app);
            let late = std::time::Instant::now() + Duration::from_secs(10);
            while RunJournal::of(&app).unread() && std::time::Instant::now() < late {
                std::thread::yield_now();
            }
            clock.put(6);
            clock.sleep(Duration::from_millis(2_000 - start));
            hears(&app);
            assert_eq!(RunJournal::of(&app).read("box", 0).gaps, gaps, "1700 ms of the way out and {start} ms of the start");
        }
    }
}
