//! A check across the end of its program (#790). A program that leaves for a new release leaves a sign in the file, and the next one goes on where it stopped.
//! One that ended in any other way leaves none: the check itself may have ended it, and would end the next one as well.
use super::seats::{Seat, Seats};
use super::{App, Book, Checks};
use crate::models::model_list::ModelList;
use plumbing::Log;
use serde_json::{Value, json};
use std::sync::atomic::Ordering;

impl Checks {
    /// The sign: the number of the check that is left to the next program. One of another number is a leftover. A release that does not know the sign takes
    /// none off, and may have begun a check of its own since.
    const HANDED: &'static str = "handed";

    /// Ends this program by `leave` for the release that comes in its place, and leaves the check at work to that one. A mark that is being written has its text by
    /// then, and none is written after it: a mark whose text is lost would have its task asked again.
    pub(crate) fn handing_over<R>(app: &App, leave: impl FnOnce() -> R) -> R {
        let _marks = app.checks.marks();
        if Self::status(app, Self::at_work)
            && Book::edit(&app.nominations, |book| {
                let run = &mut book["check"];
                run[Self::HANDED] = json!(Self::number(run));
                Ok(Value::Null)
            })
            .is_err()
        {
            Log::line("Could not leave the nomination check to the new release. It will not go on by itself");
        }
        leave()
    }

    /// What becomes of the check that was at work as the program before this one ended. The sign goes first of all: should this program fall over the very same check,
    /// the next one finds none. Until the file takes that, no check is at work here (`tick` asks again).
    pub(crate) fn recover(app: &App) {
        let (at_work, handed, signed) = Self::status(app, |run| {
            let sign = &run[Self::HANDED];
            (Self::at_work(run), sign.as_u64() == Some(Self::number(run)), !sign.is_null())
        });
        let settled = !(at_work || signed)
            || Book::edit(&app.nominations, |book| {
                let run = &mut book["check"];
                if let Some(fields) = run.as_object_mut() {
                    fields.shift_remove(Self::HANDED);
                }
                run["waiting"] = json!(false);
                if at_work && !handed {
                    run["state"] = json!("restarted");
                    run["queue"] = Value::Null;
                }
                Ok(Value::Null)
            })
            .is_ok();
        app.checks.resuming.store(settled && at_work && handed, Ordering::Release);
        if !app.checks.unsettled.swap(!settled, Ordering::AcqRel) && !settled {
            Log::line("Could not record what became of the nomination check as the program before this one ended");
        }
    }

    /// Whether the check that the program before left at work has not named its model yet: it waits for the word of its machines.
    pub(crate) fn is_resuming(&self) -> bool {
        self.resuming.load(Ordering::Acquire)
    }

    /// Whether the file has what became of the check of the program before. It is asked again where it did not take that, on a full disk.
    pub(super) fn recovered(app: &App) -> bool {
        if app.checks.unsettled.load(Ordering::Acquire) {
            Self::recover(app);
        }
        !app.checks.unsettled.load(Ordering::Acquire)
    }

    /// The check of the program before, once its machines are known. `seat` is the wish for its model, placed before a pass of the switch could hear them.
    pub(super) fn resumed(app: &App, seat: Option<Seat>) -> Seats<'_> {
        // Of an engine in no catalog, and of a number of passes that goes by the name in the model's header, nothing is known before the list of the models is read.
        ModelList::of(app).whole();
        let seats = Seats::holding(app, seat.or_else(|| Seats::again(app)));
        while Seats::reported(app).is_none() {
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        app.checks.resuming.store(false, Ordering::Release);
        seats
    }
}
