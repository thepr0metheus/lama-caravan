//! The messages people write on the machines' pages during group swaps (#746) and engine restarts (#767), as this controller keeps
//! them: in its memory alone, each by its number. The page gives the number (#772), so it can ask after a message whose answer was lost and
//! take back one that has not come yet. A message waits for its assembly's card beside the programs' requests: the rule of turns
//! reads it in the demand (`Demand::of_cell`), and no second rule moves a card for it. It holds no thread and no connection while it waits
//! (the lesson of issue #735): its page asks by the number what became of it, and one whose page asks no more is let go by the desk
//! (`page_talk.rs`).
//!
//! The answers under way to the pages are counted here too, by their assembly: one that answers a page keeps its card until the answer ends,
//! and its agent's pause counts from that end, as after a program's request. That an assembly is on its card, and that its answer began, are
//! checked and marked as one action, under the lock the rule's pass reads them by (`begin`, `take`): no pass falls between the two.
//!
//! A message is kept by its assembly's cell, not by its output: an output's id is made of the model's name, and a rename would lose it.
//! Nothing here outlives the controller's process: a number of before it is `unknown`, and its page gives the words back to whoever wrote them.

use super::demand::OutputDemand;
use super::message_end::{MessageEnd, RefusedWhy};
use super::message_number::MessageNumber;
use os::clock::Clock;
use rules::{AppError, Coerce};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Where a message stands.
enum MessageState {
    /// It waits for its assembly's card: what its page sent.
    Waiting(Value),
    /// Its assembly answers it.
    Running,
    /// It is over since `at`.
    Over { at: f64, end: MessageEnd },
}

/// One message.
struct PageMessage {
    /// A message admitted without a group must not be mistaken for a former member.
    outside: bool,
    cell: String,
    /// When it came.
    since: f64,
    /// How long it waited, once it waits no more.
    waited: Option<f64>,
    /// When its page last asked of it.
    seen: f64,
    /// What it is counted to take of the controller's memory: what its page sent, then its answer.
    bytes: usize,
    state: MessageState,
}

impl PageMessage {
    fn waits(&self) -> bool {
        matches!(self.state, MessageState::Waiting(_))
    }

    fn waited(&self, now: f64) -> f64 {
        self.waited.unwrap_or(now - self.since)
    }

    /// When it ended; none for one that waits or is being answered.
    fn over(&self) -> Option<f64> {
        if let MessageState::Over { at, .. } = self.state { Some(at) } else { None }
    }
}

/// A message that waits, as the desk weighs it.
pub struct WaitingMessage {
    pub(super) outside: bool,
    /// Its number.
    pub id: String,
    /// Its assembly.
    pub cell: String,
    /// When it came.
    pub since: f64,
    /// When its page last asked of it.
    pub seen: f64,
}

#[derive(Default)]
struct Kept {
    /// By their numbers.
    messages: BTreeMap<String, PageMessage>,
    /// The numbers taken back before their message came, and when: it waits for nobody when it does.
    taken_back: BTreeMap<String, f64>,
    /// By the assembly: its answers to the pages under way, and when the last one ended. What waits for it is counted from the messages.
    talks: BTreeMap<String, OutputDemand>,
}

impl Kept {
    fn knows(&self, id: &str) -> bool {
        self.messages.contains_key(id) || self.taken_back.contains_key(id)
    }

    fn end_waiting(&mut self, id: &str, end: MessageEnd, now: f64) {
        if self.messages.get(id).is_some_and(PageMessage::waits) {
            self.end(id, end, now);
        }
    }

    /// The message `id` is over: its end is kept for its page, and the ends past their bound are let go.
    fn end(&mut self, id: &str, end: MessageEnd, now: f64) {
        if let Some(message) = self.messages.get_mut(id) {
            message.waited = Some(message.waited(now));
            message.bytes = if let MessageEnd::Answered(answer) = &end { PageMessages::weight(answer) } else { 0 };
            message.state = MessageState::Over { at: now, end };
        }
        self.trim(now);
    }

    /// No end is kept longer than `KEPT_SECONDS`, and no more of them than their bound: the oldest go first, and never the newest.
    fn trim(&mut self, now: f64) {
        let kept = |at: f64| now - at <= PageMessages::KEPT_SECONDS;
        self.messages.retain(|_, message| message.over().is_none_or(kept));
        self.talks.retain(|_, talks| talks.running > 0 || talks.last_done.is_some_and(kept));
        self.taken_back.retain(|_, at| kept(*at));
        while self.taken_back.len() > PageMessages::KEPT_ENDS {
            let oldest = self.taken_back.iter().min_by(|left, right| left.1.total_cmp(right.1)).map(|(id, _)| id.clone());
            oldest.and_then(|id| self.taken_back.remove(&id));
        }
        let ends = self.messages.iter().filter_map(|(id, message)| Some((message.over()?, id.clone(), message.bytes)));
        let mut ends: Vec<(f64, String, usize)> = ends.collect();
        ends.sort_by(|left, right| right.0.total_cmp(&left.0));
        let mut held = 0;
        for (at, (_, id, bytes)) in ends.iter().enumerate() {
            held += bytes;
            if at > 0 && (at >= PageMessages::KEPT_ENDS || held > PageMessages::MOST_BYTES) {
                self.messages.remove(id);
            }
        }
    }
}

/// The messages and the answers under way.
#[derive(Default)]
pub struct PageMessages {
    kept: Mutex<Kept>,
    #[cfg(test)]
    pub(super) before_demand: std::sync::OnceLock<std::sync::mpsc::Sender<()>>,
}

impl PageMessages {
    /// How many messages may wait or be answered at once: one operator with a few pages open, and a bound on the threads of the answers.
    pub const UNDER_WAY: usize = 32;
    /// How many ends are kept for their pages, and how many numbers taken back before their message came.
    pub const KEPT_ENDS: usize = 64;
    /// What the messages under way may take of memory together, and what the ends may: more than one message can be, its pictures and all
    /// (`TalkAsk::MAX_TOTAL`).
    pub const MOST_BYTES: usize = 64 << 20;
    /// How long an end is kept: a laptop asleep over lunch still hears it.
    const KEPT_SECONDS: f64 = 3_600.0;

    fn kept(&self) -> MutexGuard<'_, Kept> {
        #[cfg(test)]
        crate::tests::DocumentHeld::forbid("PageMessages.kept");
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What a value takes of memory, near enough for a bound: its letters.
    fn weight(value: &Value) -> usize {
        match value {
            Value::String(text) => text.len(),
            Value::Array(items) => items.iter().map(Self::weight).sum(),
            Value::Object(fields) => fields.iter().map(|(name, item)| name.len() + Self::weight(item)).sum(),
            Value::Null | Value::Bool(_) | Value::Number(_) => 0,
        }
    }

    /// Whether the message `id` came already, or was taken back before it came: there is nothing to queue.
    pub fn knows(&self, id: &str) -> bool {
        self.kept().knows(id)
    }

    /// A message to `cell` waits from `now` on: its number. Refused, 503, past the bound of those under way.
    #[cfg(test)]
    pub fn keep(&self, cell: &str, body: Value, now: f64) -> Result<String, AppError> {
        let id = MessageNumber::drawn()?;
        self.queue(&id, cell, body, now, false)?;
        Ok(id)
    }

    /// The message `id` waits for `cell` from `now` on, unless it is known already: a copy of it may have come meanwhile.
    pub(super) fn queue(&self, id: &str, cell: &str, body: Value, now: f64, outside: bool) -> Result<(), AppError> {
        let bytes = Self::weight(&body);
        let mut kept = self.kept();
        if kept.knows(id) {
            return Ok(());
        }
        let under_way = kept.messages.values().filter(|message| message.over().is_none());
        let (count, held) = under_way.fold((0, 0), |(count, held), message| (count + 1, held + message.bytes));
        if count >= Self::UNDER_WAY || held + bytes > Self::MOST_BYTES {
            let words =
                format!("{count} messages of the machines' pages wait or are being answered already: take one back, or wait");
            return Err(AppError::with_status(words, 503).said("pageTalkFull", [("count", count.to_string())]));
        }
        let state = MessageState::Waiting(body);
        kept.messages.insert(
            id.to_string(),
            PageMessage { outside, cell: cell.to_string(), since: now, waited: None, seen: now, bytes, state },
        );
        Ok(())
    }

    /// The messages that wait, the longest first.
    pub fn waiting(&self) -> Vec<WaitingMessage> {
        let kept = self.kept();
        let waiting = kept.messages.iter().filter(|(_, message)| message.waits()).map(|(id, message)| WaitingMessage {
            id: id.clone(),
            outside: message.outside,
            cell: message.cell.clone(),
            since: message.since,
            seen: message.seen,
        });
        let mut waiting: Vec<WaitingMessage> = waiting.collect();
        waiting.sort_by(|left, right| left.since.total_cmp(&right.since));
        waiting
    }

    /// The message `id` ends as `end` says, if it still waits: an answer under way goes on, and an end stays what it was.
    pub fn end_waiting(&self, id: &str, end: MessageEnd, now: f64) {
        self.kept().end_waiting(id, end, now);
    }

    /// The message `id` is taken back, if it still waits; one that has not come yet will not wait when it does. Both under one hold of the
    /// lock, or a message that came between the two would wait on. What became of it, either way.
    pub fn cancel(&self, id: &str, now: f64) -> Value {
        let mut kept = self.kept();
        if kept.knows(id) {
            kept.end_waiting(id, MessageEnd::Cancelled, now);
        } else if MessageNumber::is(id) {
            kept.taken_back.insert(id.to_string(), now);
            kept.trim(now);
        }
        drop(kept);
        self.said(id, now)
    }

    /// What became of the message `id`: `{id, cellId, state, waitedSeconds}`, with the `answer` of one that is done, and the `reason` and the
    /// words of one refused; `{id, state}` alone for one taken back before it came, `cancelled`, and for a number this controller does not know,
    /// `unknown`. Its page asks, so its page is there.
    pub fn said(&self, id: &str, now: f64) -> Value {
        let mut kept = self.kept();
        let never_came = if kept.taken_back.contains_key(id) { "cancelled" } else { "unknown" };
        let Some(message) = kept.messages.get_mut(id) else {
            return json!({"id": id, "state": never_came});
        };
        message.seen = now;
        let state = match &message.state {
            MessageState::Waiting(_) => "waiting",
            MessageState::Running => "running",
            MessageState::Over { end: MessageEnd::Answered(_), .. } => "done",
            MessageState::Over { end: MessageEnd::Refused(..), .. } => "refused",
            MessageState::Over { end: MessageEnd::Cancelled, .. } => "cancelled",
        };
        let waited = Coerce::rounded(message.waited(now), 1);
        let mut said = json!({"id": id, "cellId": message.cell, "state": state, "waitedSeconds": waited});
        match &message.state {
            MessageState::Over { end: MessageEnd::Answered(answer), .. } => Coerce::put(&mut said, "answer", answer.clone()),
            MessageState::Over { end: MessageEnd::Refused(why, error), .. } => {
                Coerce::put(&mut said, "reason", json!(why.code()));
                if let RefusedWhy::Limit(seconds) = why {
                    Coerce::put(&mut said, "limitSeconds", json!(seconds));
                }
                Coerce::extend(&mut said, error);
            }
            _ => {}
        }
        said
    }

    /// What the pages ask of each assembly: the messages that wait for it, its answers under way, and when the last one ended.
    pub fn demand(&self) -> BTreeMap<String, OutputDemand> {
        #[cfg(test)]
        if let Some(listing) = self.before_demand.get() {
            assert!(listing.send(()).is_ok());
        }
        let kept = self.kept();
        let mut demand = kept.talks.clone();
        for message in kept.messages.values().filter(|message| message.waits()) {
            let asked = demand.entry(message.cell.clone()).or_default();
            asked.waiting += 1;
            asked.waiting_since = Some(asked.waiting_since.map_or(message.since, |since| since.min(message.since)));
        }
        demand
    }

    /// An answer of `cell` to a page begins, where `open` says the assembly is on its card: the check and the mark are one action.
    pub fn begin(self: &Arc<Self>, clock: &Arc<dyn Clock>, cell: &str, open: impl FnOnce() -> bool) -> Option<Talking> {
        let mut kept = self.kept();
        open().then(|| self.talking(&mut kept, clock, cell, None))
    }

    /// The message `id` goes to its assembly, where `open` says the assembly is on its card: what its page sent, which this list lets go, and
    /// the answer that began. None for a message that waits no more, and where `open` says no.
    pub fn take(self: &Arc<Self>, clock: &Arc<dyn Clock>, id: &str, open: impl FnOnce() -> bool) -> Option<(Value, Talking)> {
        let mut kept = self.kept();
        let message = kept.messages.get_mut(id).filter(|message| message.waits())?;
        if !open() {
            return None;
        }
        message.waited = Some(message.waited(clock.epoch()));
        let cell = message.cell.clone();
        let MessageState::Waiting(body) = std::mem::replace(&mut message.state, MessageState::Running) else {
            return None;
        };
        Some((body, self.talking(&mut kept, clock, &cell, Some(id))))
    }

    fn talking(self: &Arc<Self>, kept: &mut Kept, clock: &Arc<dyn Clock>, cell: &str, message: Option<&str>) -> Talking {
        kept.talks.entry(cell.to_string()).or_default().running += 1;
        let broken = || {
            MessageEnd::Refused(RefusedWhy::Cell, AppError::with_status("the answer broke off in the controller", 500).answer())
        };
        Talking {
            direct: false,
            list: Arc::clone(self),
            clock: Arc::clone(clock),
            cell: cell.to_string(),
            message: message.map(|id| (id.to_string(), broken())),
        }
    }

    /// The ends whose time is over are let go.
    pub fn let_go(&self, now: f64) {
        self.kept().trim(now);
    }
}

/// An answer of an assembly to a page under way. Dropped, however its thread ended, it says the answer over: its message has its end, the
/// card is the rule's again, and the pause of the assembly's agent counts from that moment.
pub struct Talking {
    direct: bool,
    list: Arc<PageMessages>,
    clock: Arc<dyn Clock>,
    cell: String,
    /// The message it answers, and how that ends: broken off, until its answer is said. None at the door of before, which hands its answer over
    /// itself.
    message: Option<(String, MessageEnd)>,
}

impl Talking {
    /// No group needs a cooldown after this answer.
    pub(super) fn direct(mut self) -> Self {
        self.direct = true;
        self
    }

    /// The answer is over, and this is the end of its message.
    pub fn end(mut self, end: MessageEnd) {
        if let Some((_, said)) = &mut self.message {
            *said = end;
        }
    }
}

impl Drop for Talking {
    fn drop(&mut self) {
        let now = self.clock.epoch();
        let mut kept = self.list.kept();
        if let Some(talks) = kept.talks.get_mut(&self.cell) {
            talks.running -= 1;
            if !self.direct {
                talks.last_done = Some(now)
            } else if talks.running == 0 && talks.last_done.is_none() {
                kept.talks.remove(&self.cell);
            }
        }
        if let Some((id, end)) = self.message.take() {
            kept.end(&id, end, now);
        }
    }
}
