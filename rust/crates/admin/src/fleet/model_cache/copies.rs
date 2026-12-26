//! What a machine's fast disk is asked to keep for an assembly that is not its own (issue #303, epic #299): the SSD cache of the machine an
//! on-demand group lives on is told to hold an assembly's copies when the assembly joins it, and to stop holding them when it leaves — deleting
//! nothing either way. The ask carries a start's own request, because which files an assembly reads is its start's answer, said on the machine
//! that runs it; the refusal is the shelf's own words, because the shelf is the one that knows its disk and its limit.

use super::ModelCache;
use crate::domain::host::HostRecord;
use crate::fleet::scout::ScoutCall;
use crate::store::base::Document;
use crate::store::topology::Topology;
use rules::{AppError, Coerce, GroupCopies};
use serde_json::{Value, json};

/// Whose files a start keeps on the machine's fast disk of the operator's choosing, and what the refusal says about them. The refusal is
/// one rule; only the sentence that names whose files these are, and what they need the disk for, differs — and it is worth saying, because
/// an operator who is told only that a folder is missing looks for it in the wrong place (issue #303).
pub enum ShelfNeed<'a> {
    /// Cells of this runner: its engine writes its files on the disk at every start.
    Runner(&'a str),
    /// An assembly of this on-demand group: its files live on the group's machine, so that a change of assemblies reads them there and not
    /// over the network.
    Group(&'a str),
}

impl ShelfNeed<'_> {
    /// The half of the refusal that names whose files these are, and what they need a folder for.
    fn owners(&self) -> String {
        match self {
            ShelfNeed::Runner(runner) => format!("a {runner} cell writes its files on the disk at every start"),
            ShelfNeed::Group(group) => {
                format!("an assembly of the on-demand group {group} keeps its files on its machine's disk")
            }
        }
    }

    /// The same words for a scout that says nothing of where those files would lie.
    fn unsaid(&self) -> String {
        match self {
            ShelfNeed::Runner(runner) => format!("where a {runner} cell would write its files"),
            ShelfNeed::Group(group) => format!("where an assembly of the on-demand group {group} would keep its files"),
        }
    }
}

impl ModelCache<'_> {
    /// The machine's SSD cache is asked to hold the copies of one assembly and bring them now, before its first start (issue #303). The
    /// request is the assembly's own start payload: which files it reads is its start's answer, said on the machine that runs it, and the
    /// shelf is asked for those — not for a list this controller keeps beside it. The shelf's refusal keeps the shelf's status, because the
    /// shelf is the one that knows its disk and its limit: 409 is «there is no place here», and the operator hears it as the shelf said it.
    /// The machine is asked to answer `within` so many seconds, though it still compares old copies to find the place (issue #763); the request
    /// itself waits `limit`.
    pub fn hold_work(&self, host_id: &str, mut request: Value, within: f64, limit: u64) -> Result<Value, AppError> {
        Coerce::put(&mut request, GroupCopies::ANSWER_WITHIN, json!(within));
        ScoutCall::of_host(self.app, host_id)?.post_as_said("/api/llama-node/cache/work/hold", &request, limit)
    }

    /// The machine's SSD cache stops holding the copies of `id` and deletes nothing: the files an assembly left there stay, ordinary copies
    /// of the shelf from this moment (issue #303). A machine that does not answer is said in the answer, not failed: the assembly already
    /// left the group, and the files on that disk are nobody's emergency.
    pub fn let_work_go(&self, host_id: &str, id: &str) -> Value {
        let said = |why: &str| json!({"ok": false, "hostId": host_id, "cellId": id, "error": why});
        match ScoutCall::of_host(self.app, host_id) {
            Ok(call) => match call.post("/api/llama-node/cache/work/let-go", &json!({"cellId": id}), 60) {
                Ok(answer) => answer,
                Err(failure) => ScoutCall::failed(json!({"hostId":host_id, "cellId":id}), &failure),
            },
            Err(failure) => said(&failure.message),
        }
    }

    /// Refuses a start whose files need a folder of the operator's choosing, when nobody chose one. `need` says whose files these are, and
    /// what they need the disk for: a runner's cells write theirs at every start (the owner, 2026-11-03: "do not let Strata start, and give
    /// a hint"), and an assembly of an on-demand group keeps its files on the group's machine, where its requests go when the cards are
    /// switched (issue #303). A scout that does not say where is not taken to have a folder.
    pub fn refuse_without_work(doc: &Document, host_id: &str, need: &ShelfNeed) -> Result<(), AppError> {
        let host = Topology::hosts_in(doc).and_then(|hosts| hosts.get(host_id)).unwrap_or(&Value::Null);
        let name = HostRecord::shown_name(doc, host_id);
        let machine = if name.is_empty() { "this machine".to_string() } else { name };
        let chosen = host
            .get("modelCache")
            .and_then(|cache| cache.get("work"))
            .and_then(|work| work.get("chosen"))
            .and_then(Value::as_bool);
        let words = match chosen {
            Some(true) => return Ok(()),
            Some(false) => format!(
                "{}, and no folder is chosen for them on {machine}: open the “Disk” tab of the machine's page and press “Choose disk”",
                need.owners()
            ),
            None => format!(
                "the scout of {machine} does not say {}: update the scout from the ⋯ menu of the machine's page, then choose a disk in its “Disk” tab",
                need.unsaid()
            ),
        };
        let refusal = AppError::with_status(words, 409);
        Err(match (need, chosen) {
            (ShelfNeed::Group(_), Some(false)) => refusal.said("onDemandJoinNoFolder", [("host", machine)]),
            (ShelfNeed::Runner(engine), Some(false)) => {
                refusal.said("cellStartNoFolder", [("engine", engine.to_string()), ("host", machine)])
            }
            _ => refusal,
        })
    }
}
