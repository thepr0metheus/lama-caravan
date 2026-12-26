//! The desk of the messages people write on the machines' pages during a group swap (#746) or an engine restart (#767): it takes a message
//! and says its number, says by the number what became of it, and takes it back. Once a second, right after the rule's own pass, it looks at
//! every message that waits (`pass`): one whose assembly is on its card and answers goes to it, the way a page's talk with a cell always went
//! (`CellTalk`: the machine's scout, then the cell); one that can get no answer ends with why. It moves no card: the messages are in the
//! demand the rule reads (`Demand::of_cell`), and the rule brings their assemblies as it does for programs.
//!
//! What is counted while it runs is every answer of such an assembly to a page, the message's and that of the door of before
//! (`/api/cell-talk`, `at_once`): the rule stops no assembly that answers one. Outside a group an answer counts only while it is in flight.

use super::failures::StartFailure;
use super::message_end::{MessageEnd, RefusedWhy};
use super::message_number::MessageNumber;
use super::page_messages::{PageMessages, Talking, WaitingMessage};
use super::silence::Silence;
use super::switch::OnDemandSwitch;
use super::view::{CellView, GroupView};
use crate::app::App;
use crate::fleet::cell_talk::{CellTalk, RunningCell};
use crate::fleet::engine_moves::EngineMoves;
use crate::fleet::server_cells::VariantRun;
use crate::proxies::config::ProxiesConfig;
use crate::store::topology::Topology;
use plumbing::log::Log;
use rules::{AppError, Coerce, OnDemandState, Policy};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::thread::JoinHandle;

/// What the desk holds its waiting messages to, read once for a pass.
struct Desk {
    now: f64,
    views: Vec<GroupView>,
    /// How many seconds a message may wait: as many as a program's request (`queueLimitSec`). None is no limit.
    limit: Option<i64>,
    /// Whether an assembly on its card answers its health, by its cell: each is asked once a pass, however many messages wait for it.
    healthy: BTreeMap<String, bool>,
}

impl Desk {
    fn wait(&self, message: &WaitingMessage) -> Result<bool, (RefusedWhy, Value)> {
        if let Some(limit) = self.limit.filter(|limit| self.now - message.since >= *limit as f64) {
            let why = AppError::with_status(format!("the model's queue waited its limit of {limit} s"), 503);
            return Err((RefusedWhy::Limit(limit), why.answer()));
        }
        Ok(false)
    }

    /// The assembly `cell` in its group.
    fn member<'desk>(views: &'desk [GroupView], cell: &str) -> Option<(&'desk GroupView, &'desk CellView)> {
        views.iter().find_map(|view| Some((view, view.cell(cell)?)))
    }
}

/// The desk.
pub struct PageTalk<'app> {
    app: &'app App,
}

impl<'app> PageTalk<'app> {
    /// A message whose page asked nothing of it for this long is let go: nobody is there for its answer. A hidden tab asks once a minute or
    /// less often, so this is a few of its turns.
    const LEFT_AFTER: f64 = 300.0;

    /// The desk of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn messages(&self) -> &'app Arc<PageMessages> {
        &self.app.on_demand.pages
    }

    /// A running build can receive a message even when its restart ended between the direct request and this one. A message that came already —
    /// its page or its browser sends it once more — or was taken back before it came is not weighed again: the page hears what became of it.
    pub fn ask(&self, mut body: Value) -> Result<Value, AppError> {
        let id = MessageNumber::out_of(&mut body)?;
        if self.messages().knows(&id) {
            return Ok(self.said(&id));
        }
        let cell = CellTalk::of(self.app).check(&body)?;
        let mut desk = self.desk();
        let outside = match Desk::member(&desk.views, &cell) {
            Some((view, _)) if view.group.on => false,
            Some((view, _)) => return Err(AppError::with_status(view.group.off_words(), 409)),
            None if EngineMoves::of(self.app).held(&cell) || self.running(&cell).is_some() => true,
            None => {
                return Err(AppError::with_status(format!("{cell} is in no on-demand group: write to it while it runs"), 409));
            }
        };
        self.messages().queue(&id, &cell, body, desk.now, outside)?;
        let message = WaitingMessage { id, cell, outside, since: desk.now, seen: desk.now };
        // Its answer comes on a thread of its own; the page asks for it by the number.
        drop(self.deal(&message, &mut desk));
        Ok(self.said(&message.id))
    }

    /// What became of the message `id` (`PageMessages::said`).
    pub fn said(&self, id: &str) -> Value {
        self.messages().said(id, self.app.now())
    }

    /// `{id}`: the message is taken back, if it still waits. What became of it, either way.
    pub fn cancel(&self, body: &Value) -> Result<Value, AppError> {
        let id = Coerce::stripped(body.get("id"));
        if id.is_empty() {
            return Err(AppError::new("id is required"));
        }
        Ok(self.messages().cancel(&id, self.app.now()))
    }

    /// The door of before, `/api/cell-talk`: the answer of a running cell, waited for here. That of an assembly of a group switched on is
    /// counted while it runs (`hold`).
    pub fn at_once(&self, body: Value) -> Result<Value, AppError> {
        let _answer = match CellTalk::named(&Coerce::text(body.get("cellId"))) {
            Ok(cell) => self.hold(&cell)?,
            // A body that names no cell is the talk's to refuse, in its own words.
            Err(_) => None,
        };
        CellTalk::of(self.app).talk(body)
    }

    /// Check the hold on both sides of registration. A drain sees the answer or the caller receives a queue referral.
    pub fn hold(&self, cell: &str) -> Result<Option<Talking>, AppError> {
        let moves = EngineMoves::of(self.app);
        moves.check_talk(cell)?;
        let views = GroupView::all(self.app);
        let member = Desk::member(&views, cell).filter(|(view, _)| view.group.on);
        if member.is_none() && self.runs_for_a_check(cell) {
            return Err(Self::stopped());
        }
        let open = || member.is_none_or(|(view, member)| self.state(view, member) == OnDemandState::Open);
        let answer = self.register(cell, open)?;
        let Some((view, member)) = member else { return Ok(answer.map(Talking::direct)) };
        if answer.is_some() {
            return Ok(answer);
        }
        if let OnDemandState::Silent(words) = self.state(view, member) {
            return Err(AppError::with_status(words, 503));
        }
        let group = &view.group.id;
        let words = format!("{cell} is not on its card now: the on-demand group {group} gives the card by turns");
        Err(AppError::with_status(words, 409).said("cellTalkNotOnCard", [("cell", cell), ("group", group)]))
    }

    /// If the restart won the race, undo the registration without starting the group's cooldown.
    pub(super) fn register(&self, cell: &str, open: impl FnOnce() -> bool) -> Result<Option<Talking>, AppError> {
        let answer = self.messages().begin(&self.app.clock, cell, open);
        if let Err(why) = EngineMoves::of(self.app).check_talk(cell) {
            drop(answer.map(Talking::direct));
            return Err(why);
        }
        Ok(answer)
    }

    /// One look at every message that waits, after the rule's pass. The threads of the answers it started, which nobody need wait for.
    pub fn pass(&self) -> Vec<JoinHandle<()>> {
        self.messages().let_go(self.app.now());
        let waiting = self.messages().waiting();
        if waiting.is_empty() {
            return Vec::new();
        }
        let mut desk = self.desk();
        waiting.iter().filter_map(|message| self.deal(message, &mut desk)).collect()
    }

    fn desk(&self) -> Desk {
        let policy = ProxiesConfig::of(self.app).read_payload();
        Desk {
            now: self.app.now(),
            views: GroupView::all(self.app),
            limit: Policy::read(policy.get("policy")).queue.limit(),
            healthy: BTreeMap::new(),
        }
    }

    /// One waiting message: it goes, and this is the thread of its answer; or it ends with why it gets none; or it waits on.
    fn deal(&self, message: &WaitingMessage, desk: &mut Desk) -> Option<JoinHandle<()>> {
        match self.weigh(message, desk) {
            Ok(true) => self.go(message, desk),
            Ok(false) => None,
            Err((why, error)) => {
                let (cell, code, waited) = (&message.cell, why.code(), desk.now - message.since);
                Log::line(&format!(
                    "[on-demand] a page's message to {cell} ends after {waited:.0} s, {code}: {}",
                    Coerce::text(error.get("error"))
                ));
                self.messages().end_waiting(&message.id, MessageEnd::Refused(why, error), desk.now);
                None
            }
        }
    }

    /// Whether the message goes now, or why it never will. The order is the proxy's own for a program's request (`proxy/src/admission.rs`):
    /// a failed start, a group switched off and a silent machine are heard first, then the card is looked at, then the wait's limit.
    fn weigh(&self, message: &WaitingMessage, desk: &mut Desk) -> Result<bool, (RefusedWhy, Value)> {
        let refused = |why: RefusedWhy, words: String| Err((why, AppError::with_status(words, 503).answer()));
        if desk.now - message.seen >= Self::LEFT_AFTER {
            return refused(RefusedWhy::Left, format!("its page asked nothing of it for {} s: it is closed", Self::LEFT_AFTER));
        }
        let present = self
            .app
            .admin
            .read(|doc| Topology::slots_in(doc).and_then(|slots| slots.get(&message.cell)).is_some_and(Value::is_object));
        if !present {
            return refused(RefusedWhy::Deleted, format!("{} is deleted", message.cell));
        }
        let moves = EngineMoves::of(self.app);
        if moves.held(&message.cell) {
            return desk.wait(message);
        }
        let Some((view, cell)) = Desk::member(&desk.views, &message.cell) else {
            if !message.outside {
                return refused(RefusedWhy::Removed, format!("{} is in no on-demand group any more", message.cell));
            }
            if let Some(failure) = moves.failed_talk(&message.cell) {
                return Err((RefusedWhy::Failed, failure));
            }
            // Its restart holds nobody while the machine is silent (`EngineMoves::silence`), and its last report says nothing of the build now.
            if let Some(silence) = self.silence(&message.cell, desk.now) {
                return refused(RefusedWhy::Silent, silence.words());
            }
            let Some(run) = self.running(&message.cell) else {
                return Err((RefusedWhy::Failed, Self::stopped().answer()));
            };
            let ready = run.node.get("ready").is_some_and(Value::is_object);
            return if self.answers(&message.cell, ready, &mut desk.healthy) { Ok(true) } else { desk.wait(message) };
        };
        match self.state(view, cell) {
            OnDemandState::Off(words) => return refused(RefusedWhy::Off, words),
            OnDemandState::Silent(words) => return refused(RefusedWhy::Silent, words),
            OnDemandState::Failed(words) => {
                let error = AppError::with_status(words, 503);
                let swap = self.app.on_demand.swap_of(&view.group.id);
                // A person stopped it (#755): the page has words of its own for that, and none for what an engine says.
                let failure = swap.failed.get(&cell.cell);
                if let Some(answer) = failure.and_then(StartFailure::keyed) {
                    return Err((RefusedWhy::Failed, answer));
                }
                let stopped = failure.is_some_and(StartFailure::stopped);
                let said = if stopped { error.said("onDemandWhyStopped", std::iter::empty::<(&str, &str)>()) } else { error };
                return Err((RefusedWhy::Failed, said.answer()));
            }
            OnDemandState::Open if self.answers(&cell.cell, cell.ready, &mut desk.healthy) => return Ok(true),
            OnDemandState::Open | OnDemandState::Held => {}
        }
        desk.wait(message)
    }

    /// The silence of the machine of a build in no group: a group says its own (`state`).
    fn silence(&self, cell: &str, now: f64) -> Option<Silence> {
        self.app.admin.read(|doc| {
            let host = Coerce::stripped(Topology::slots_in(doc)?.get(cell)?.get("hostId"));
            Silence::of_host(self.app, doc, &host, now)
        })
    }

    fn stopped() -> AppError {
        AppError::with_status("The build was stopped", 503).said("cellTalkStopped", std::iter::empty::<(&str, &str)>())
    }

    /// Cell `cell` where the build itself runs there: one that runs with the passes of a check is about to stop, and answers no person (#778).
    fn running(&self, cell: &str) -> Option<RunningCell> {
        self.app.admin.read(|doc| RunningCell::for_people(doc, cell).ok())
    }

    fn runs_for_a_check(&self, cell: &str) -> bool {
        let run = self.app.admin.read(|doc| RunningCell::in_doc(doc, cell).ok());
        run.is_some_and(|run| VariantRun::marked(&run.node).is_some())
    }

    /// What a program's request of the assembly would find now.
    fn state(&self, view: &GroupView, cell: &CellView) -> OnDemandState {
        OnDemandSwitch::state_of(view, self.app.on_demand.swaps().get(&view.group.id), cell, self.app.now())
    }

    fn on_card(&self, message: &WaitingMessage, member: Option<(&GroupView, &CellView)>) -> bool {
        if EngineMoves::of(self.app).held(&message.cell) {
            return false;
        }
        match member {
            Some((view, cell)) => self.state(view, cell) == OnDemandState::Open,
            None => message.outside && self.running(&message.cell).is_some(),
        }
    }

    /// Whether an assembly on its card answers yet. The rule gives one started by hand its card from its first second, and it loads there for
    /// minutes. Its machine says when it got ready, but for a run its scout did not start itself (`ready`): that one's health is asked. One
    /// its machine does not report up yet cannot be asked, and answers no.
    fn answers(&self, cell: &str, ready: bool, healthy: &mut BTreeMap<String, bool>) -> bool {
        ready || *healthy.entry(cell.to_string()).or_insert_with(|| CellTalk::of(self.app).answers(cell))
    }

    /// The message goes, if its assembly is still on its card: the answer comes on a thread of its own.
    fn go(&self, message: &WaitingMessage, desk: &Desk) -> Option<JoinHandle<()>> {
        let member = Desk::member(&desk.views, &message.cell);
        let app = self.app.shared()?;
        let (body, talking) = self.messages().take(&self.app.clock, &message.id, || self.on_card(message, member))?;
        let talking = if member.is_none() { talking.direct() } else { talking };
        let waited = desk.now - message.since;
        Log::line(&format!("[on-demand] a page's message goes to {} after {waited:.0} s", message.cell));
        let answer = std::thread::Builder::new().name("page-answer".to_string()).spawn(move || {
            talking.end(match CellTalk::of(&app).talk(body) {
                Ok(answer) => MessageEnd::Answered(answer),
                Err(why) => MessageEnd::Refused(RefusedWhy::Cell, why.answer()),
            });
        });
        answer.map_err(|error| Log::line(&format!("[on-demand] no thread for the answer to a page: {error}"))).ok()
    }
}
