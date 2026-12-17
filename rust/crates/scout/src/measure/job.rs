//! The measurement as a job: one at a time, its steps run in turn on a thread of its own, each answered as it goes.

use super::plan::{MeasurePlan, SystemDevices, Tools};
use super::step::{Gauge, Reading, Step};
use crate::commands::Commands;
use crate::errors::AppError;
use crate::http_client::HttpClient;
use os::clock::Clock;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Whether the machine is quiet enough to be measured: none, or why not (a request answered, a model loading, the scout's own work).
pub type Quiet = Arc<dyn Fn() -> Option<String> + Send + Sync>;

/// Where a step stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
    Waiting,
    Running,
    Done,
    Skipped,
}

impl Turn {
    fn word(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Running => "running",
            Self::Done => "done",
            Self::Skipped => "skipped",
        }
    }
}

/// A step as it goes: its words, where it stands, its reading or why it has none.
struct StepRecord {
    said: Map<String, Value>,
    turn: Turn,
    reading: Option<Reading>,
    reason: Option<String>,
}

impl StepRecord {
    fn view(&self) -> Value {
        let mut out = self.said.clone();
        out.insert("state".to_string(), json!(self.turn.word()));
        if let Some(reading) = &self.reading {
            out.insert("bytes".to_string(), json!(reading.bytes));
            out.insert("took".to_string(), json!(Self::round(reading.took)));
            if let Some(gbs) = reading.gbs() {
                out.insert("gbs".to_string(), json!(Self::round(gbs)));
            }
            out.extend(reading.said.clone());
        }
        if let Some(reason) = &self.reason {
            out.insert("reason".to_string(), json!(reason));
        }
        Value::Object(out)
    }

    fn round(value: f64) -> f64 {
        (value * 1000.0).round() / 1000.0
    }
}

/// The last measurement: under way or done, and when.
#[derive(Default)]
struct Record {
    running: bool,
    started_at: Option<f64>,
    finished_at: Option<f64>,
    steps: Vec<StepRecord>,
}

/// The measurement of this machine's links.
pub struct HardwareMeasure {
    clock: Arc<dyn Clock>,
    http: Arc<HttpClient>,
    commands: Arc<dyn Commands>,
    /// Where the delivery lays the card gauge: beside the scout, in its release's folder.
    card_gauge: PathBuf,
    record: Arc<Mutex<Record>>,
}

impl HardwareMeasure {
    /// None measured yet; the card gauge looked for at `card_gauge`.
    pub fn new(clock: Arc<dyn Clock>, http: Arc<HttpClient>, commands: Arc<dyn Commands>, card_gauge: PathBuf) -> Self {
        Self { clock, http, commands, card_gauge, record: Arc::new(Mutex::new(Record::default())) }
    }

    fn record_of(record: &Mutex<Record>) -> MutexGuard<'_, Record> {
        record.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `{ok, state: idle | running | done, startedAt, finishedAt, steps}`: the last measurement, each step where it stands.
    pub fn status(&self) -> Value {
        let record = Self::record_of(&self.record);
        let state = if record.running {
            "running"
        } else if record.started_at.is_some() {
            "done"
        } else {
            "idle"
        };
        let mut out = Map::new();
        out.insert("ok".to_string(), json!(true));
        out.insert("state".to_string(), json!(state));
        if let Some(at) = record.started_at {
            out.insert("startedAt".to_string(), json!(at));
        }
        if let Some(at) = record.finished_at {
            out.insert("finishedAt".to_string(), json!(at));
        }
        out.insert("steps".to_string(), Value::Array(record.steps.iter().map(StepRecord::view).collect()));
        Value::Object(out)
    }

    /// A measurement as `plan` lays it out, while `quiet` says the machine may be measured. Refused while one runs, and while the machine
    /// is busy.
    pub fn start(&self, plan: &MeasurePlan<'_>, quiet: Quiet) -> Result<Value, AppError> {
        // Looked for at each start: a new release of the scout may have brought it.
        let tools = Tools {
            clock: Arc::clone(&self.clock),
            http: Arc::clone(&self.http),
            commands: Arc::clone(&self.commands),
            card_gauge: self.card_gauge.is_file().then(|| self.card_gauge.clone()),
        };
        let steps = plan.steps(&SystemDevices, &tools);
        self.begin(steps, quiet)
    }

    /// These steps, in turn, on a thread of their own.
    pub(super) fn begin(&self, steps: Vec<Step>, quiet: Quiet) -> Result<Value, AppError> {
        let gauges: Vec<Option<Box<dyn Gauge>>>;
        {
            let mut record = Self::record_of(&self.record);
            if record.running {
                return Err(AppError::with_status("a measurement runs already: wait for its end", 409));
            }
            if let Some(reason) = quiet() {
                return Err(AppError::with_status(format!("the machine is busy: {reason}. Measure it once it is quiet"), 409));
            }
            let mut records = Vec::new();
            let mut kept = Vec::new();
            for step in steps {
                let (turn, reason, gauge) = match step.gauge {
                    Ok(gauge) => (Turn::Waiting, None, Some(gauge)),
                    Err(reason) => (Turn::Skipped, Some(reason), None),
                };
                records.push(StepRecord { said: step.said, turn, reading: None, reason });
                kept.push(gauge);
            }
            *record = Record { running: true, started_at: Some(self.clock.epoch()), finished_at: None, steps: records };
            gauges = kept;
        }
        let (record, clock) = (Arc::clone(&self.record), Arc::clone(&self.clock));
        let spawned = std::thread::Builder::new()
            .name("hardware-measure".to_string())
            .spawn(move || Self::run(&record, gauges, &quiet, clock.as_ref()));
        if let Err(error) = spawned {
            Self::stop_waiting(&mut Self::record_of(&self.record), 0, &format!("not started: {error}"));
            Self::finish(&self.record, self.clock.as_ref());
            return Err(AppError::with_status(format!("the measurement did not start: {error}"), 500));
        }
        Ok(self.status())
    }

    /// The steps in turn. Before each, the machine is asked whether it is still quiet: once it is not, what is left is skipped with why.
    fn run(record: &Mutex<Record>, gauges: Vec<Option<Box<dyn Gauge>>>, quiet: &Quiet, clock: &dyn Clock) {
        for (index, gauge) in gauges.into_iter().enumerate() {
            let Some(gauge) = gauge else { continue };
            if let Some(reason) = quiet() {
                Self::stop_waiting(&mut Self::record_of(record), index, &format!("the machine got busy: {reason}"));
                break;
            }
            Self::turn(record, index, Turn::Running, None, None);
            // A gauge that breaks off is a step skipped, not a measurement left running for ever.
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| gauge.read()))
                .unwrap_or_else(|_| Err("its gauge broke off".to_string()));
            match outcome {
                Ok(reading) => Self::turn(record, index, Turn::Done, Some(reading), None),
                Err(reason) => Self::turn(record, index, Turn::Skipped, None, Some(reason)),
            }
        }
        Self::finish(record, clock);
    }

    fn turn(record: &Mutex<Record>, index: usize, turn: Turn, reading: Option<Reading>, reason: Option<String>) {
        if let Some(step) = Self::record_of(record).steps.get_mut(index) {
            step.turn = turn;
            step.reading = reading;
            step.reason = reason;
        }
    }

    /// Every step from `from` still waiting, skipped with `reason`.
    fn stop_waiting(record: &mut Record, from: usize, reason: &str) {
        for step in record.steps.iter_mut().skip(from).filter(|step| step.turn == Turn::Waiting) {
            step.turn = Turn::Skipped;
            step.reason = Some(reason.to_string());
        }
    }

    fn finish(record: &Mutex<Record>, clock: &dyn Clock) {
        let mut record = Self::record_of(record);
        record.running = false;
        record.finished_at = Some(clock.epoch());
    }
}
