//! Why one row of a pool is fit or not now: `_candidate`, `_local_candidate` and `_reading` of `PoolSteps`.

use super::limits::Limits;
use super::{Blocked, PoolQuestion, PoolSteps};
use rules::{
    Carried, CloudProvider, EntryModels, MachineOutput, PoolRow, Reader, RequestKind, ResponsesPassthrough, RowKind, RowWork,
    Verdict, Wired,
};
use serde_json::{Map, Value, json};

/// Why one row is fit or not now, as one row of the pool's state.
pub(super) struct RowState {
    pub(super) step_id: String,
    pub(super) eligible: bool,
    pub(super) reason: &'static str,
    pub(super) said: Map<String, Value>,
    /// What is said of a row once its reason is known. The order of a row's fields is Python's: a refusal's JSON goes to the journal as text.
    after_reason: Map<String, Value>,
    pub(super) target: Option<MachineOutput>,
    pub(super) provider: Option<CloudProvider>,
    /// The row cannot read the request's pictures, and the board's reader reads them for it (`Sight::ReadFirst`).
    pub(super) read_first: bool,
}

impl RowState {
    fn of(step: &PoolRow, mut said: Map<String, Value>) -> Self {
        said.insert("eligible".to_string(), json!(false));
        Self {
            step_id: step.id.clone(),
            eligible: false,
            reason: "",
            said,
            after_reason: Map::new(),
            target: None,
            provider: None,
            read_first: false,
        }
    }

    pub(super) fn as_json(&self) -> Value {
        let mut out = self.said.clone();
        out.insert("eligible".to_string(), json!(self.eligible));
        out.insert("reason".to_string(), json!(self.reason));
        out.extend(self.after_reason.clone());
        Value::Object(out)
    }

    pub(super) fn fit(mut self, reason: &'static str) -> Self {
        self.eligible = true;
        self.reason = reason;
        self
    }

    pub(super) fn unfit(mut self, reason: &'static str) -> Self {
        self.eligible = false;
        self.reason = reason;
        self
    }

    pub(super) fn with(mut self, field: &str, value: Value) -> Self {
        self.said.insert(field.to_string(), value);
        self
    }

    pub(super) fn then(mut self, field: &str, value: Value) -> Self {
        self.after_reason.insert(field.to_string(), value);
        self
    }

    /// The row marked to have the request's pictures read for it first — said in the pool's state too, so the board can tell
    /// a row that reads from a row that is read for.
    fn read_for(self) -> Self {
        let mut row = self.then("readFirst", json!(true));
        row.read_first = true;
        row
    }
}

/// What one row is to the pictures a request carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sight {
    /// It reads them, or the request has none, or the row says nothing of its inputs: the request goes to it as it came.
    Sees,
    /// It said it cannot read them, and the board's reader reads them for it first.
    ReadFirst,
    /// It said it cannot read them, and nothing reads for it: no candidate for this request, for this reason.
    Blind(&'static str),
}

/// What kind of request a row is judged for.
#[derive(Debug, Clone, Copy)]
struct AskedWork {
    /// A client that speaks the Responses API.
    responses: bool,
    /// A chat's path: a subscription does nothing else.
    chat: bool,
}

/// What a request asks of every row: the kind of work its path names, what its body carries, how the limits are learned, and the moment. One
/// argument, because all are read for each row and passing them apart is how a row came to be judged by only one of them.
pub(super) struct Asked<'a> {
    work: AskedWork,
    carried: &'a Carried,
    pub(super) limits: Limits,
    pub(super) now: f64,
}

impl PoolSteps {
    /// The providers a Responses request may go to as it is: the subscription speaks it, and so does api.openai.com. The rest take chat requests only.
    const RESPONSES_TYPES: [&'static str; 1] = ["openai"];

    fn output_row(&self, ask: &PoolQuestion<'_>, step: &PoolRow, output: &str, asked: &Asked<'_>) -> RowState {
        let now = asked.now;
        let mut said = Map::new();
        said.insert("stepId".to_string(), json!(step.id));
        said.insert("kind".to_string(), json!("output"));
        said.insert("output".to_string(), json!(output));
        let row = RowState::of(step, said);
        if !step.enabled {
            return row.unfit("disabled");
        }
        if ask.excluded.contains(&format!("row:{}", step.id)) {
            return row.unfit("tried");
        }
        if step.deleted {
            return row.unfit("model_deleted");
        }
        let Some(machine) = ask.settings.models.output(output).and_then(|found| found.machine.clone()) else {
            return row.unfit("output_missing");
        };
        // An assembly of an on-demand group stands still while another has the card, and its requests wait for its turn (issue #302):
        // neither a stop nor what the traffic said of it before refuses its row — the group's controller holds it, not its health.
        let on_demand = machine.on_demand.is_some();
        if machine.stopped && !on_demand {
            return row.unfit("stopped");
        }
        let mut probing = false;
        if !on_demand && self.health.is_dead(output, now) {
            if !self.health.probe_due(output, now) {
                return row.unfit("unavailable");
            }
            // The verdict is fresh, but this request may be the output's probe: one re-check per turn instead of a refusal for the
            // whole quarantine, which outlived a restarted cell that was already loaded (issue #209).
            probing = true;
        }
        let mut row = match self.sight(ask, step, asked.carried) {
            Sight::Blind(reason) => return row.unfit(reason),
            Sight::ReadFirst => row.read_for(),
            Sight::Sees => row,
        };
        let free = (ask.free)(&machine);
        row.target = Some(machine);
        if probing {
            return row.fit("probe");
        }
        row.fit(if free { "ready" } else { "busy" })
    }

    fn account_row(&self, ask: &PoolQuestion<'_>, step: &PoolRow, account: &str, model: &str, asked: &Asked<'_>) -> RowState {
        let now = asked.now;
        let mut said = Map::new();
        said.insert("stepId".to_string(), json!(step.id));
        said.insert("kind".to_string(), json!("account"));
        said.insert("accountId".to_string(), json!(account));
        said.insert("model".to_string(), json!(model));
        let row = RowState::of(step, said);
        if !step.enabled {
            return row.unfit("disabled");
        }
        if ask.excluded.contains(&format!("row:{}", step.id)) {
            return row.unfit("tried");
        }
        let models = &ask.settings.models;
        let Some(provider) = models.provider(account).filter(|provider| models.has_credential(&provider.credential_account_id))
        else {
            return row.unfit("credential_missing");
        };
        if (asked.work.responses && !provider.subscription && !Self::RESPONSES_TYPES.contains(&provider.kind.as_str()))
            || (provider.subscription && !asked.work.chat)
        {
            return row.unfit("format_unsupported");
        }
        let owner = provider.usage_account_id.clone();
        let row = row.with("usageAccountId", json!(owner));
        // absent-ok: an account never reset has a reset of 0.
        let reset_at = ask.settings.resets.get(&owner).copied().unwrap_or(0.0);
        // A look weighs the reset itself: it leaves the noting of it to a request.
        let look = asked.limits == Limits::Last;
        if !look {
            self.note_reset(&owner, reset_at);
        }
        if ask.excluded.contains(&owner) {
            return row.unfit("upstream_refused");
        }
        let holds = |blocked: &&Blocked| blocked.until > now && !(look && blocked.lifted_by(reset_at));
        if let Some(blocked) = self.memory().blocked.get(&owner).filter(holds) {
            return row.then("resetAt", json!(blocked.until)).unfit(blocked.reason);
        }
        if models.catalogue().lists(&provider.credential_account_id, model) == Some(false) {
            return row.unfit("model_unavailable");
        }
        let row = match self.sight(ask, step, asked.carried) {
            Sight::Blind(reason) => return row.unfit(reason),
            Sight::ReadFirst => row.read_for(),
            Sight::Sees => row,
        };
        self.by_account(ask, row, provider, model, reset_at, asked)
    }

    /// Nobody could connect to the row's provider: a request that goes there waits in vain, so the row is asked last (issue #772).
    pub(super) const UNREACHED: &'static str = "unreached";
    /// The row's provider failed a request before the first byte of an answer, less than half a minute ago or while another request asks it again: the row is
    /// asked last, or every request would wait for the same failure (issue #787).
    pub(super) const FAILING: &'static str = "failing";

    /// A row that may serve, by what its account is: a subscription by its windows, a key ready now. Either is the pool's last resort while its
    /// provider takes no connection, and while it rests after a failure of its own.
    fn by_account(
        &self,
        ask: &PoolQuestion<'_>,
        row: RowState,
        provider: CloudProvider,
        model: &str,
        reset_at: f64,
        asked: &Asked<'_>,
    ) -> RowState {
        let row = if provider.subscription {
            self.subscription_row(ask, row, &provider, model, reset_at, asked)
        } else {
            row.fit("ready")
        };
        let rests = || self.health.rests(&EntryModels::account_place(&provider.account_id, model), asked.now);
        let mut row = match row.eligible {
            true if self.unreached.holds(&provider) => row.fit(Self::UNREACHED),
            true if rests() => row.fit(Self::FAILING),
            _ => row,
        };
        row.provider = Some(provider);
        row
    }

    /// What this row is to the pictures the request carries. Only a picture is asked, because this rule decides images: audio
    /// keeps its own rule. A row that says nothing of its inputs is no refusal — the absence of a promise is not a promise
    /// that it cannot read.
    ///
    /// Whether the row can take the picture is asked with `Wired::Nothing`: the question is the row's own promise, not the
    /// wiring's. What reads for a row that cannot was decided by the entry, which asked the board's wiring through
    /// `EntryModels::wired` — the only place that fills a promise — and said it as `reads`. A row that reads the picture
    /// itself is never given a caption.
    fn sight(&self, ask: &PoolQuestion<'_>, step: &PoolRow, carried: &Carried) -> Sight {
        if carried.count("image") == 0 {
            return Sight::Sees;
        }
        match ask.settings.models.row_kind(step) {
            RowKind::Said(kind)
                if matches!(carried.verdict(kind.takes(), &Wired::Nothing), Verdict::Reading(_, Reader::Nothing)) =>
            {
                if ask.reads { Sight::ReadFirst } else { Sight::Blind("media_unsupported") }
            }
            _ => Sight::Sees,
        }
    }

    /// Every row of the pool judged now, the accounts' limits learned as `limits` says.
    pub(super) fn rows(&self, ask: &PoolQuestion<'_>, limits: Limits, now: f64) -> Vec<RowState> {
        let carried = Carried::of_body(ask.body);
        let asked = Asked {
            work: AskedWork {
                responses: (!ask.path.is_empty() || !ask.body.is_empty()) && ResponsesPassthrough::is_request(ask.path, ask.body),
                chat: ask.path.is_empty() || RequestKind::is_chat(ask.path),
            },
            carried: &carried,
            limits,
            now,
        };
        ask.pool
            .rows
            .iter()
            .map(|step| match &step.work {
                RowWork::Open => {
                    let mut said = Map::new();
                    said.insert("stepId".to_string(), json!(step.id));
                    said.insert("kind".to_string(), json!("open"));
                    RowState::of(step, said).unfit("not_connected")
                }
                RowWork::Output(output) => self.output_row(ask, step, output, &asked),
                RowWork::Account { account, model } => self.account_row(ask, step, account, model, &asked),
            })
            .collect()
    }
}
