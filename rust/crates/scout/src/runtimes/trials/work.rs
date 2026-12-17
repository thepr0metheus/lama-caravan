//! One trial, on the job's thread (#223). Before the engine starts: the version installed whole, its model where the machine reads it
//! without a copy, a card with room or the processor (`TrialRoom`), room in the machine's memory for what a cell of its start holds
//! (`EngineRam`) — any of them missing refuses the trial in words, and nothing ran. Then the launcher's files from the controller, as a
//! cell's start takes them; the caches outside the library weighed; the engine started on a free port of the loopback, on the version's
//! folder, shown its card alone, inside a cell's memory scope; its health waited for; the one request of its job asked; its memory read
//! every turn of both waits; the engine stopped, its whole group; the caches weighed again, a model it downloaded by itself failing it.
//! What it said is the verdict.

use super::TrialParts;
use super::caches::TrialCaches;
use super::engine::{TrialEngine, TrialLog};
use super::gauge::TrialGauge;
use super::room::{PlaceNow, TrialPlace, TrialRoom};
use crate::machine::GpuProbe;
use crate::runtimes::engine_ram::{Held, RamRoom};
use crate::runtimes::installs::{EngineShelf, MarkState};
use crate::runtimes::job::{JobEnd, JobOutput, JobWork};
use crate::starts::StartRequest;
use crate::starts::assets::CellAssets;
use crate::starts::models_root::ModelsRoot;
use os::Signals;
use rules::{CellDoor, Coerce, TrialAsk, TrialCache, TrialFigures, TrialPlan, TrialState, TrialVerdict};
use serde_json::Value;
use std::collections::BTreeMap;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// A trial under way.
pub(super) struct TrialWork {
    pub(super) plan: TrialPlan,
    pub(super) parts: Arc<TrialParts>,
    /// Where its verdict goes when it ends: what the status says beside the job's lines.
    pub(super) verdict: Arc<Mutex<Option<Value>>>,
    /// Where it runs while it runs, said beside the job's lines too (#362): from the moment it chose its place to its end.
    pub(super) place: PlaceNow,
}

/// The engine while it is tried: its process, the gauge of its memory, its output's reader, its address, its memory's ceiling, and
/// whether it said that its bind was refused.
struct Running {
    engine: TrialEngine,
    gauge: TrialGauge,
    tail: TrialLog,
    address: SocketAddr,
    /// The hard ceiling of the memory scope the engine runs in, MiB; none where it runs in no scope of a figure.
    ceiling_mib: Option<f64>,
    /// Whether a line of its output said that its bind was refused, in the words of `BIND_REFUSED`.
    said_bind_refused: bool,
}

impl Running {
    /// The words that say a bind was refused: the system's for EADDRINUSE, glibc's and macOS's alike, which Python's error says, and
    /// llama.cpp's own, which says none of the system's («couldn't bind HTTP server socket, hostname: …, port: …», b12774,
    /// `tools/server/server-http.cpp`). A server that words it otherwise is named by its end, its last lines saying why. The board,
    /// reading a cell's log, hears «failed to bind» too (`static/js/topology-nodes.js`) and names no engine that says it; the trial does
    /// not hear it.
    const BIND_REFUSED: [&'static str; 2] = ["address already in use", "couldn't bind"];

    /// Why the engine ended, where its scope's ceiling ended it: SIGKILL the trial did not send, inside a ceiling — the kernel killed it
    /// there, alone, and no neighbour (#223). None where it runs, ended otherwise, or ran under no ceiling.
    fn killed_at_ceiling(&mut self) -> Option<String> {
        let ceiling = self.ceiling_mib?;
        (self.engine.ended()? == -i64::from(Signals::KILL))
            .then(|| format!("the engine was killed at its memory ceiling of {:.1} GiB", ceiling / 1024.0))
    }

    /// Why the engine did not start, where it could not take its port (#475): it said that its bind was refused, and once its group is
    /// gone another process listens on the port. A listener alone is no reason (#582): an engine that ended by itself either never bound
    /// the port or let it go as it ended, so whoever listens there did not end it — in CI, a neighbouring test took such a port. The
    /// words alone are none either: a bind refused for a connection in TIME_WAIT says them, and nobody listens there. None where either
    /// is missing.
    fn port_taken(&mut self) -> Option<String> {
        let taken = self.said_bind_refused
            && self.engine.gone()
            && TcpStream::connect_timeout(&self.address, TrialWork::HEALTH_ASK).is_ok();
        taken.then(|| format!("port {} is in use by another process", self.address.port()))
    }

    /// Its new lines into the job's, each heard for the words of a refused bind; with `last`, what is left after its last line too.
    fn pour(&mut self, last: bool, out: &JobOutput<'_>) {
        for line in self.tail.lines(last) {
            let heard = line.to_lowercase();
            self.said_bind_refused |= Self::BIND_REFUSED.iter().any(|words| heard.contains(words));
            out.say(&line);
        }
    }

    /// One turn's look: its new lines into the job's, its memory read.
    fn look(&mut self, parts: &TrialParts, out: &JobOutput<'_>) {
        self.pour(false, out);
        self.gauge.read(parts.commands.as_ref(), self.engine.pid);
    }
}

/// What a trial stands on once it may start the engine.
struct Ready {
    /// The version's folder: the engine's home and where its line runs.
    folder: PathBuf,
    /// Where its line finds the model: the folder the model's file lies under here.
    root: Option<String>,
    place: TrialPlace,
    /// The room it found in the machine's memory: what sizes the scope it runs in.
    memory: RamRoom,
}

impl TrialWork {
    /// A turn of the waits: a health asked, the memory read, the output poured.
    const TURN: Duration = Duration::from_secs(1);
    const HEALTH_ASK: Duration = Duration::from_secs(2);
    /// The most of an answer a trial reads.
    const MOST_ANSWER: u64 = 16 << 20;

    fn now(&self) -> i64 {
        self.parts.clock.epoch() as i64
    }

    fn blank(&self) -> TrialVerdict {
        let plan = &self.plan;
        TrialVerdict {
            engine: plan.engine.clone(),
            version: plan.version.clone(),
            job: plan.job.clone(),
            model: plan.model.clone(),
            state: TrialState::Refused,
            why: String::new(),
            started_at: self.now(),
            ended_at: 0,
            on: None,
            figures: TrialFigures::default(),
            caches: Vec::new(),
            answer: String::new(),
            log: Vec::new(),
        }
    }

    /// What the trial stands on, or why it cannot start the engine: the version not installed whole, a model the machine would have to
    /// copy, no room on any card, no room in the machine's memory, no reading of what computes on the cards (#663).
    fn ready(&self) -> Result<Ready, String> {
        let plan = &self.plan;
        let folder = self.parts.shelf.folder(&plan.engine, &plan.version);
        let mark = EngineShelf::mark(&folder).flatten();
        let state = mark.as_ref().and_then(|mark| mark.get("state")).and_then(Value::as_str).and_then(MarkState::of);
        if state != Some(MarkState::Installed) {
            return Err(format!("{} is not installed whole on this machine: install it first", plan.tag()));
        }
        let mut held = Vec::new();
        for raw in &plan.start.files {
            let found = self.parts.models.held(raw, plan.start.in_place.get(raw)).ok_or_else(|| {
                format!(
                    "{raw} is not on this machine where the library has it: a trial reads its model where it lies and copies none"
                )
            })?;
            held.push(found.display().to_string());
        }
        let root =
            ModelsRoot::of(&plan.start.files, held.first().map(String::as_str), None, |_| false).word().map(str::to_string);
        let (cards, _) = GpuProbe::reading(self.parts.commands.as_ref(), self.parts.linux);
        let apps = GpuProbe::apps_read(self.parts.commands.as_ref()); // `apps` reads a probe that never answered as an empty list
        let place = TrialRoom::choose(&cards, apps.as_deref().unwrap_or(&[]), plan.need_mib, plan.devices, &plan.held_cards)?;
        if apps.is_none() && plan.need_mib.is_none() && matches!(place, TrialPlace::Card(_)) {
            return Err("nvidia-smi did not answer what computes on the cards, and the trial weighs its card by that".to_string());
        }
        let memory = self.parts.ram.room(plan.start.ram.as_ref(), Held::Trial)?;
        Ok(Ready { folder, root, place, memory })
    }

    /// The trial of an engine that may start: the verdict's state, reason, answer, figures and caches.
    fn tried(&self, ready: &Ready, out: &JobOutput<'_>, verdict: &mut TrialVerdict) {
        verdict.on = Some(ready.place.on());
        let assets = CellAssets {
            controller: self.parts.config.text("controllerUrl"),
            fields: self.parts.models.fields(),
            home: self.parts.home.clone(),
            http: &self.parts.http,
        };
        for (name, word) in assets.sync(&self.plan.start.command) {
            out.say(&format!("# the launcher's file {name}: {}", Coerce::text(Some(&word))));
        }
        let caches = TrialCaches::new(&self.parts.home, &self.parts.environment, self.parts.models.skipped());
        let before = caches.weigh();
        match self.run_engine(ready, out, &mut verdict.figures) {
            Ok(answer) => {
                verdict.state = TrialState::Passed;
                verdict.answer = answer;
            }
            Err(why) => {
                verdict.state = TrialState::Failed;
                verdict.why = why;
            }
        }
        verdict.caches = caches.grown(&before, &caches.weigh());
        verdict.caches.iter().for_each(|cache| out.say(&format!("# {}", cache.words())));
        let downloads: Vec<String> = verdict.caches.iter().filter(|cache| cache.download).map(TrialCache::words).collect();
        if !downloads.is_empty() && verdict.state == TrialState::Passed {
            verdict.state = TrialState::Failed;
            verdict.why = format!("the engine downloaded a model by itself: {}", downloads.join(", "));
        }
    }

    /// Prepares and launches the engine with a reserved port.
    fn launch(&self, ready: &Ready, out: &JobOutput<'_>) -> Result<Running, String> {
        let unavailable = |error| format!("no free port on the loopback: {error}");
        let reservation = TcpListener::bind((CellDoor::LISTEN, 0)).map_err(unavailable)?;
        let address = reservation.local_addr().map_err(unavailable)?;
        let port = address.port();
        let fill = |text: &str| text.replace(TrialPlan::PORT_MARK, &port.to_string());
        let line = fill(&self.plan.start.shell_line).replace(TrialPlan::HOME_MARK, &Self::quoted(&ready.folder));
        let mut environment: BTreeMap<String, String> = self.parts.environment.clone();
        environment.extend(self.plan.start.env.iter().map(|(name, value)| (name.clone(), fill(value))));
        environment.insert("PORT".to_string(), port.to_string());
        environment.insert("CUDA_VISIBLE_DEVICES".to_string(), ready.place.visible());
        // A cell's start hands its engine a scratch folder of its own; the trial's is emptied first and goes with the trial.
        drop(std::fs::remove_dir_all(&self.parts.scratch));
        std::fs::create_dir_all(&self.parts.scratch)
            .map_err(|error| format!("the trial's scratch folder {}: {error}", self.parts.scratch.display()))?;
        environment.insert(StartRequest::SCRATCH_ENV.to_string(), self.parts.scratch.display().to_string());
        if let Some(root) = &ready.root {
            environment.insert(ModelsRoot::VARIABLE.to_string(), root.clone());
        }
        out.say(&format!("$ {}", fill(&self.plan.start.command)));
        out.say(&format!("# {}", ready.memory.said));
        let (argv, ceiling_mib) = self.parts.ram.launched(&ready.memory, &["bash".to_string(), "-lc".to_string(), line]);
        if let Some(scope) =
            argv.iter().position(|word| word == "--").and_then(|end| argv.get(..end)).map(|words| words.join(" "))
        {
            out.say(&format!("# in a memory scope: {scope}"));
        }
        let engine = TrialEngine::start(
            &argv,
            &environment,
            &ready.folder,
            (&self.plan.tag(), &self.parts.scout_home),
            &self.parts.log,
            reservation,
        )
        .map_err(|error| format!("the engine did not start: {error}"))?;
        let card = match &ready.place {
            TrialPlace::Card(card) => Some((card.uuid.clone(), card.index)),
            TrialPlace::Cpu => None,
        };
        Ok(Running {
            engine,
            gauge: TrialGauge::new(card),
            tail: TrialLog::of(&self.parts.log),
            address,
            ceiling_mib,
            said_bind_refused: false,
        })
    }

    /// The engine started, healthy and asked, then stopped: what it answered, or why the trial fails.
    fn run_engine(&self, ready: &Ready, out: &JobOutput<'_>, figures: &mut TrialFigures) -> Result<String, String> {
        let mut running = self.launch(ready, out)?;
        let health = self.healthy(&mut running, out, figures);
        let failed_to_start = health.is_err();
        let answered = health.and_then(|()| self.asked(&mut running, out, figures));
        // Read before the stop: the stop's own SIGKILL is not the ceiling's.
        let killed_at_ceiling = answered.as_ref().err().and_then(|_| running.killed_at_ceiling());
        running.gauge.read(self.parts.commands.as_ref(), running.engine.pid);
        out.say(&running.engine.stop());
        // Its last lines before the verdict: an engine that could not bind its port says so as it ends.
        running.pour(true, out);
        let port_taken = if failed_to_start { running.port_taken() } else { None };
        let answered = answered.map_err(|why| killed_at_ceiling.or(port_taken).unwrap_or(why));
        running.gauge.into_figures(figures);
        // What the engine made from its model is the trial's, and goes with it; a folder that will not go is said, and the next trial
        // empties it.
        if let Err(error) = std::fs::remove_dir_all(&self.parts.scratch) {
            out.say(&format!("# the trial's scratch folder {} stays: {error}", self.parts.scratch.display()));
        }
        answered
    }

    /// A path inside the double quotes the start line gives the version's folder.
    fn quoted(folder: &std::path::Path) -> String {
        let text = folder.display().to_string();
        text.chars().fold(String::with_capacity(text.len()), |mut out, letter| {
            if matches!(letter, '\\' | '"' | '$' | '`') {
                out.push('\\');
            }
            out.push(letter);
            out
        })
    }

    /// Its health waited for, turn by turn, up to the plan's limit: refused when the engine ends first or never answers.
    fn healthy(&self, running: &mut Running, out: &JobOutput<'_>, figures: &mut TrialFigures) -> Result<(), String> {
        let (clock, path) = (&self.parts.clock, &self.plan.start.health_path);
        let url = format!("http://{}{path}", running.address);
        let begun = clock.monotonic();
        loop {
            running.look(&self.parts, out);
            if let Some(code) = running.engine.ended() {
                return Err(format!("the engine ended before it answered its health: {}", Self::code_words(code)));
            }
            let answers = self.parts.http.answer("GET", &url, &[], &[], Self::HEALTH_ASK);
            if answers.is_ok_and(|answer| (200..300).contains(&answer.head.status)) {
                let seconds = Coerce::rounded(clock.monotonic() - begun, 1);
                figures.health_seconds = Some(seconds);
                out.say(&format!("healthy on {path} after {seconds} s"));
                return Ok(());
            }
            if clock.monotonic() - begun >= self.plan.health_seconds as f64 {
                return Err(format!("the engine did not answer its health on {path} in {} s", self.plan.health_seconds));
            }
            std::thread::sleep(Self::TURN);
        }
    }

    /// The one request of its job, its memory read while it is answered: what the answer says, or why it is no answer of the job.
    fn asked(&self, running: &mut Running, out: &JobOutput<'_>, figures: &mut TrialFigures) -> Result<String, String> {
        let job = &self.plan.job;
        let ask =
            TrialAsk::of(job, self.plan.talk_model.as_deref()).ok_or_else(|| format!("no trial request is made for {job}"))?;
        out.say(&format!("asking {} of a {job} engine, {} bytes", ask.path, ask.body.len()));
        let clock = &self.parts.clock;
        let begun = clock.monotonic();
        let address = running.address;
        let answered = std::thread::scope(|scope| {
            let asking = scope.spawn(|| self.post(address, &ask));
            // A quarter of a turn to see the answer come, a whole turn between the readings of the memory: `nvidia-smi` takes its time.
            for quarter in 0u32.. {
                if asking.is_finished() {
                    break;
                }
                if quarter % 4 == 0 {
                    running.look(&self.parts, out);
                }
                std::thread::sleep(Self::TURN / 4);
            }
            asking.join()
        });
        let (status, kind, body) = answered.map_err(|_| "the request's thread ended with no answer".to_string())??;
        figures.ask_seconds = Some(Coerce::rounded(clock.monotonic() - begun, 2));
        let said = ask.read(status, &kind, &body)?;
        out.say(&format!("answered: {said}"));
        Ok(said)
    }

    /// The request, answered whole: its status, its type, its body.
    fn post(&self, address: SocketAddr, ask: &TrialAsk) -> Result<(u16, String, Vec<u8>), String> {
        let url = format!("http://{address}{}", ask.path);
        let fields = [("Content-Type", ask.content_type.clone())];
        let wait = Duration::from_secs(self.plan.ask_seconds);
        let answer = self
            .parts
            .http
            .answer("POST", &url, &fields, &ask.body, wait)
            .map_err(|error| format!("the engine gave no answer to {} in {} s: {error}", ask.path, self.plan.ask_seconds))?;
        let (status, kind) = (answer.head.status, answer.head.headers.get("Content-Type").unwrap_or_default()); // absent-ok: an answer of no type is read by its bytes.
        let body = answer.text(Self::MOST_ANSWER).map_err(|error| format!("the answer to {} broke off: {error}", ask.path))?;
        Ok((status, kind, body))
    }

    /// How a process ended, in words: its code, or the signal that ended it by name.
    fn code_words(code: i64) -> String {
        if code >= 0 {
            return format!("exit code {code}");
        }
        let number = i32::try_from(-code).unwrap_or(0); // absent-ok: no signal has a number past i32; 0 names none.
        Signals::name(number).map_or_else(|| format!("signal {}", -code), |name| format!("signal {name}"))
    }
}

impl JobWork for TrialWork {
    fn work(self: Box<Self>, out: &JobOutput<'_>) -> JobEnd {
        let mut verdict = self.blank();
        out.say(&format!("trying {} on {} ({}): its health, then one request", self.plan.tag(), self.plan.model, self.plan.job));
        // How the controller chose the model, said first and again by the verdict's line: the verdict keeps a trial's last lines (#315).
        let chosen = Some(&self.plan.choice).filter(|words| !words.is_empty()).map(|words| format!("# the model: {words}"));
        chosen.iter().for_each(|line| out.say(line));
        match self.ready() {
            Ok(ready) => {
                // Said from the choice on, before the launcher's files are fetched: the card is the trial's from now (#362).
                self.place.chose(ready.place.on());
                self.tried(&ready, out, &mut verdict);
            }
            Err(why) => verdict.why = why,
        }
        verdict.ended_at = self.now();
        let words = match verdict.state {
            TrialState::Passed => format!("the trial of {} passed", self.plan.tag()),
            _ => format!("the trial of {} {}: {}", self.plan.tag(), verdict.state.word(), verdict.why),
        };
        chosen.iter().for_each(|line| out.say(line));
        out.say(&words);
        verdict.log = out.last_lines(TrialVerdict::LOG_LINES);
        *self.verdict.lock().unwrap_or_else(PoisonError::into_inner) = Some(verdict.json());
        // From here the verdict says where it ran. The job's `running` goes false once this returns: a status read in between says no
        // place, which the controller takes for a card not known — a group held off a moment longer, never let onto the trial's card.
        self.place.ended();
        match verdict.state {
            TrialState::Passed => JobEnd::ran(0),
            _ => JobEnd::failed(1, verdict.why),
        }
    }
}
