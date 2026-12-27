//! A run of a build with a number of passes that is not the build's own (#778): a check of the nominations started it (`nominations/variant.rs`),
//! and the saved settings say nothing of it. Its machine cannot tell it from a run of the build, for the cell is one and no scout says a line.
//! So it is kept here, in the build's slot, from before the machine is asked until that run is over; a controller that starts in the middle reads it.
//!
//! The record speaks of one run and not of the build. The first report that names the run binds it to the process, and it goes with that process: a
//! machine that rebooted brings the build up by its saved line, and nobody takes that run for a check's. A process that came in the place of one that
//! fell is the same run: the watchdog of a machine whose controller did not answer runs the line it ran. A machine that booted after the asking has no such
//! run, whether it had named one or not, and whether the one it names stands or fell (#787). It is `unsure`, below, and not over: a report that is late
//! puts the boot later than it was.
//!
//! The first reports after the asking may be older than it, as late as a machine that hangs sends them, and name the run of before (`Before`). The first
//! ones after a fall may name the process that fell. They are read without that word. Another process than the one named first is told from it by nothing
//! meanwhile: the late word of a run nobody had named may have been the first or be this one, or the machine rebooted and brought the build up by its
//! saved line. So the record goes over to that process and is `unsure`: the run has some number of passes, and nobody can say which. It serves nobody, is
//! no run its check asked for, and is over once it is stopped.
//!
//! In a machine's record the node of such a run says the number (`MARK`). Whoever keeps something of the build's own runs — what one took to get
//! ready, its peak, a file that did not load, the mark of its model, when it last stopped — reads the record without that node (`apart`). Once the run
//! is over the node says so instead (`StoppedRun`), and a report that is older than that is read without it.

mod before;
mod stopped;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;

use super::*;
use crate::domain::runner::CheckRun;
use crate::fleet::reports::HostReport;
use crate::fleet::scout::Unmet;
use before::Before;
use std::borrow::Cow;
use stopped::StoppedRun;

/// The process of a run, as a report names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Named {
    pid: Option<i64>,
    from: Option<i64>,
}

impl Named {
    /// Two starts of one process number are one while they are less than this apart, as in a machine's record (`HostReport::steady`).
    const ONE_PROCESS_SECONDS: i64 = 60;

    /// The process `node` names; none of a start that came to none yet, and of a run that ended.
    fn of(node: &Value) -> Option<Self> {
        Self::kept(node).filter(|_| Coerce::truthy(node.get("running")))
    }

    /// The process `said` keeps, of a run or of one that was; none where it names none.
    fn kept(said: &Value) -> Option<Self> {
        let number = |key: &str| said.get(key).and_then(Value::as_i64).filter(|said| *said > 0);
        Self::known(number("pid"), number("startedAt"))
    }

    /// The process of number `pid` that began at `from`; none where neither is known.
    fn known(pid: Option<i64>, from: Option<i64>) -> Option<Self> {
        (pid.is_some() || from.is_some()).then_some(Self { pid, from })
    }

    /// What is kept of `process`, null for what nobody named.
    fn json(process: Option<&Self>) -> Value {
        json!({"pid": process.and_then(|named| named.pid), "startedAt": process.and_then(|named| named.from)})
    }

    fn is(&self, other: &Self) -> bool {
        let apart = self.from.zip(other.from).map(|(one, two)| (one - two).abs());
        match self.pid.zip(other.pid) {
            Some((one, two)) => one == two && apart.is_none_or(|apart| apart < Self::ONE_PROCESS_SECONDS),
            None => apart.is_some_and(|apart| apart <= HostReport::STEADY_SECONDS),
        }
    }
}

/// What the slot of a build keeps of its run with other passes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VariantRun {
    /// The passes it was asked for with; 0 is one pass and no loop.
    pub(crate) run: CheckRun,
    /// This controller's moment of the asking.
    pub(crate) at: i64,
    /// The runs of the build before it.
    before: Before,
    /// Its process; none until a report names one.
    process: Option<Named>,
    /// When a report named that one first: a machine may not say when it began.
    named_at: Option<i64>,
    /// Whether that is not the first one named, and no watchdog put it there, or the machine booted since: with how many passes it runs nobody can say.
    pub(crate) unsure: bool,
    /// Since when no report names it; none while one does.
    missed: Option<i64>,
}

impl VariantRun {
    /// The slot's field.
    pub(super) const FIELD: &'static str = "variantRun";
    /// The field of a node in a machine's record, which no scout says.
    const MARK: &'static str = "checkPasses";
    /// How long after the asking, or the start of its process, a report may be of before it: the machine is asked for 20 s at most, and the report is late.
    const YOUNG_SECONDS: i64 = 20 + Before::LATE_SECONDS;
    /// How long a run may be missed in the reports and be the same once it is back: a scout that starts again takes its cells over one by one.
    const BACK_SECONDS: i64 = 60;

    /// The run build `slot` keeps; none where its last one is by its saved line, or the record does not read.
    pub(crate) fn kept(slot: &Value) -> Option<Self> {
        let said = slot.get(Self::FIELD)?;
        let number = |key: &str| said.get(key).and_then(Value::as_i64);
        Some(Self {
            run: CheckRun::read(said.get("passes")?)?,
            at: number("at")?,
            before: Before::kept(said),
            process: Named::kept(said),
            named_at: number("namedAt"),
            unsure: Coerce::truthy(said.get("unsure")),
            missed: number("missedAt"),
        })
    }

    /// The run build `cell` keeps now.
    pub(crate) fn now(app: &App, cell: &str) -> Option<Self> {
        app.admin.read(|doc| Self::kept(Topology::slots_in(doc)?.get(cell)?))
    }

    /// Whether the machine is being asked for it, or took it and names no run yet.
    pub(crate) fn is_asked(&self) -> bool {
        self.process.is_none()
    }

    fn json(&self) -> Value {
        let mut said =
            json!({"passes": self.run.marker(), "at": self.at, "missedAt": self.missed, Before::FIELD: self.before.json()});
        Coerce::extend(&mut said, &Named::json(self.process.as_ref()));
        Coerce::put(&mut said, "namedAt", json!(self.named_at));
        Coerce::put(&mut said, "unsure", json!(self.unsure));
        said
    }

    /// The passes of the run `node` of a machine's record names, where it is a check's; none of a run of the build's own.
    pub(crate) fn marked(node: &Value) -> Option<CheckRun> {
        node.get(Self::MARK).and_then(CheckRun::read)
    }

    /// Whether a check's run of the build `node` names stopped since that word of its machine (`StoppedRun`): what the word says the machine has
    /// free is without the memory of that run.
    pub(crate) fn stopped_since(node: &Value) -> bool {
        StoppedRun::of(node).is_some()
    }

    /// `record` of a machine without the runs that are a check's, as whoever keeps something of the builds' own runs reads it.
    pub(crate) fn apart(record: &Value) -> Cow<'_, Value> {
        let marked = |(_, node): &(String, &Value)| Self::marked(node).is_some();
        let checked: Vec<String> = AssemblyRuns::nodes(record).into_iter().filter(marked).map(|(cell, _)| cell).collect();
        let mut rest = Cow::Borrowed(record);
        for cell in &checked {
            AssemblyRuns::say(rest.to_mut(), cell, None);
        }
        rest
    }

    /// Asks the machine of build `cell` for a run with `passes` passes, by `ask`. The record is on the disk before that: a controller that is stopped
    /// in the middle leaves no run nobody can tell from the build's own. A machine that refused started nothing, and the slot says what it said before;
    /// one that did not answer may have started it, and its reports say so (`follow`).
    pub(crate) fn asked(
        app: &App,
        cell: &str,
        run: CheckRun,
        ask: impl FnOnce() -> Result<Value, Unmet>,
    ) -> Result<Value, AppError> {
        let (at, before) = (app.now_whole(), Before::now(app, cell));
        let run = Self { run, at, before, process: None, named_at: None, unsure: false, missed: None };
        let kept = Self::put(app, cell, Some(run));
        if let Err(error) = app.admin.save() {
            Self::put(app, cell, kept);
            return Err(AppError::with_status(format!("could not save the start of {cell}: {error}"), 500));
        }
        let said = ask();
        let refused = match &said {
            Ok(said) => !Coerce::truthy(said.get("ok")),
            Err(unmet) => !unmet.silent,
        };
        if refused {
            Self::put(app, cell, kept);
        }
        said.map_err(|unmet| unmet.refusal)
    }

    /// The machine of build `cell` said that this run stopped, the one kept as it was asked to. A check may have asked for the next one while it answered,
    /// and the record of that one stays.
    pub(crate) fn stopped(&self, app: &App, cell: &str) {
        Self::settle(app, cell, |run| run.at == self.at, false);
    }

    /// The machine of build `cell` is about to be asked for a start by its saved line: a fall it says from now on may be of that one.
    pub(crate) fn followed(app: &App, cell: &str) {
        Self::settle(app, cell, |_| false, true);
    }

    /// The machine of build `cell` took such a start, or makes one by itself.
    pub(crate) fn over(app: &App, cell: &str) {
        Self::settle(app, cell, |_| true, true);
    }

    /// Settles what is kept of the last check's run of build `cell`: whether that run is `over`, and whether the machine is asked for the `next` one.
    fn settle(app: &App, cell: &str, over: impl Fn(&Self) -> bool, next: bool) {
        let kept = app.admin.read(|doc| {
            let slot = Topology::slots_in(doc)?.get(cell)?;
            let record = Topology::hosts_in(doc).and_then(|hosts| hosts.get(&Self::host_of(slot)));
            let stopped = record.and_then(|record| AssemblyRuns::node(record, cell)).and_then(StoppedRun::of);
            Some(Self::kept(slot).is_some_and(|run| over(&run)) || stopped.is_some())
        });
        // Asked first: a change with nothing in it has the whole document printed again.
        if kept != Some(true) {
            return;
        }
        let now = app.now_whole();
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let Some(slot) = topology.find_slot(cell) else { return };
            let (host, run) = (Self::host_of(slot), Self::kept(slot).filter(&over));
            if run.is_some() {
                Self::write(slot, None);
            }
            let Some(record) = topology.hosts().get_mut(&host) else { return };
            if let Some(run) = run {
                StoppedRun::put(record, cell, &run, now);
            }
            if next {
                StoppedRun::followed(record, cell);
            }
        });
    }

    /// The machine of build `slot`, as the records of the machines are kept.
    fn host_of(slot: &Value) -> String {
        HostIds::canonical(&Coerce::stripped(slot.get("hostId")))
    }

    /// Writes `run`, asked of the machine now, or puts back the one that was kept before a start the machine refused: what the slot kept.
    fn put(app: &App, cell: &str, run: Option<Self>) -> Option<Self> {
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let slot = topology.find_slot(cell)?;
            let (host, before) = (Self::host_of(slot), Self::kept(slot));
            Self::write(slot, run.as_ref());
            if run.is_some_and(|run| run.is_asked())
                && let Some(record) = topology.hosts().get_mut(&host)
            {
                StoppedRun::followed(record, cell);
            }
            before
        })
    }

    fn write(slot: &mut Value, run: Option<&Self>) {
        match run {
            Some(run) => Coerce::put(slot, Self::FIELD, run.json()),
            None => drop(Coerce::take(slot, Self::FIELD)),
        }
    }

    /// When the machine that sent `said`, heard at `now`, booted, by this controller's clock: later than it did where the report is late. None where its scout
    /// does not say how long it is up (before 2.93.0).
    fn booted(said: &Value, now: i64) -> Option<i64> {
        said.get("uptimeSec").and_then(Value::as_i64).map(|up| now - up)
    }

    /// Follows the runs with other passes of machine `host` by its `report`, read out of what it sent, `said`, and heard at `now` after `previous`: those it
    /// names are marked in it, and the record of a run that is over goes.
    pub(crate) fn follow(
        topology: &mut Topology,
        host: &str,
        (previous, report): (&Value, &mut Value),
        (said, now): (&Value, i64),
    ) {
        StoppedRun::sift(previous, report, now);
        let booted = Self::booted(said, now);
        let host = HostIds::canonical(host);
        let here = |slot: &Value| Self::host_of(slot) == host;
        let runs = topology.slots().iter().filter(|(_, slot)| here(slot));
        let runs: Vec<(String, Self)> = runs.filter_map(|(cell, slot)| Some((cell.clone(), Self::kept(slot)?))).collect();
        for (cell, was) in runs {
            let (before, node) = (AssemblyRuns::node(previous, &cell), AssemblyRuns::node(report, &cell));
            if node.is_some_and(|node| was.is_past(node, now)) {
                // The cell is as the report before this one had it.
                AssemblyRuns::say(report, &cell, before);
                continue;
            }
            let (is, named) = was.heard((before, node), booted, now);
            if named {
                Self::mark(report, &cell, was.run);
            }
            if is.as_ref() != Some(&was)
                && let Some(slot) = topology.find_slot(&cell)
            {
                Self::write(slot, is.as_ref());
            }
        }
    }

    /// The record once a report, heard at `now` from a machine that booted at `booted`, says `node` of its cell, and `before` was said of it by the one before;
    /// none where the run is over. And whether `node` is of this run.
    fn heard(&self, (before, node): (Option<&Value>, Option<&Value>), booted: Option<i64>, now: i64) -> (Option<Self>, bool) {
        let ours = node.filter(|node| self.is_run(before, node, now));
        if let Some(node) = ours {
            // One that fell, or is brought back and has no process yet, is known by the process it had.
            let process = Named::of(node).or(self.process);
            let mut run = Self { process, missed: None, ..self.clone() };
            run.unsure |= booted.is_some_and(|at| at > self.at);
            if process.is_some_and(|is| self.process.is_none_or(|was| !was.is(&is))) {
                run.named_at = Some(now);
                if let Some(was) = self.process {
                    run.unsure |= AssemblyRuns::falls(node) <= 0;
                    run.before.add(was);
                }
            }
            return (Some(run), true);
        }
        let another = node.is_some_and(|node| AssemblyRuns::up(node) && Named::of(node).is_some());
        let (since, most) = match self.process {
            None => (self.at, Self::YOUNG_SECONDS),
            Some(_) if another => return (None, false),
            Some(_) => (self.missed.unwrap_or(now), Self::BACK_SECONDS),
        };
        let missed = self.process.map(|_| since);
        ((now <= since + most).then(|| Self { missed, ..self.clone() }), false)
    }

    /// Whether a report heard at `now` may be of before this run, or of before its process: its watchdog puts another there however long after the asking,
    /// and the one that fell may be named still. Of a machine that does not say when a process began, its first word of that one is gone by.
    fn is_young(&self, now: i64) -> bool {
        let began = self.process.and_then(|named| named.from).or(self.named_at).unwrap_or(self.at);
        now <= began.max(self.at) + Self::YOUNG_SECONDS
    }

    /// Whether process `is` is said to have begun before the asking. One that did is said to have begun after it where the report is late.
    fn is_older(&self, is: Named) -> bool {
        is.from.is_some_and(|from| from < self.at - HostReport::STEADY_SECONDS)
    }

    /// Whether `node`, heard at `now`, says a run before this one, in a report that came late.
    fn is_past(&self, node: &Value, now: i64) -> bool {
        let older = || AssemblyRuns::up(node) && Named::of(node).is_some_and(|is| self.is_older(is));
        self.is_young(now) && (self.before.says(node) || older())
    }

    /// Whether `node`, said of its cell after `before` and heard at `now`, is of this run: on its way, up or fallen. One nobody is sure of is over with its
    /// stop alone: its record may have gone over to a run that was no more.
    fn is_run(&self, before: Option<&Value>, node: &Value, now: i64) -> bool {
        let marked = before.is_some_and(|before| Self::marked(before).is_some());
        if AssemblyRuns::failed(node) {
            // The failure of a start before it may still be said while the machine takes this one.
            return self.process.is_some() || marked || AssemblyRuns::newly_failed(before, node);
        }
        if !AssemblyRuns::up(node) {
            return false;
        }
        let Some(is) = Named::of(node) else { return true };
        match self.process {
            None => !self.is_older(is),
            Some(was) => was.is(&is) || AssemblyRuns::falls(node) > 0 || self.unsure || self.is_young(now),
        }
    }

    fn mark(report: &mut Value, cell: &str, run: CheckRun) {
        let put = |node: &mut Value| {
            if ServerCells::node_cell(node).as_deref() == Some(cell) {
                Coerce::put(node, Self::MARK, run.marker());
            }
        };
        report.get_mut("llamaNodes").and_then(Value::as_array_mut).into_iter().flatten().for_each(put);
        report.get_mut("llamaNode").into_iter().for_each(put);
    }
}
