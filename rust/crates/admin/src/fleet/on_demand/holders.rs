//! What holds the cards of an on-demand group apart from its own assemblies, and the starts a group switched on refuses (issue #333, the
//! owner's decisions of 2026-11-30). A holder is an assembly of no group — or of another — that its machine's last report names running,
//! or on its way up (`AssemblyRuns::up`), on a card of the group. The caravan never stops one of a group switched off: «ждёт моей руки».
//! A group is switched on only while none holds its cards, and a group switched on starts nothing while one does; the operator stops it,
//! but for the one below the controller stops (issue #355). And while a group is switched on, an assembly of no group does not start on
//! its cards: the start is refused in words, which card and which group.
//!
//! Which cards a running assembly holds: those its start lands on, and those its machine's report finds its processes on (`computeApps` by
//! the node's pids) — both, for settings changed since a start land elsewhere than the run is. Where its start lands is read as every
//! start reads it (`GroupRules::placed_slot`): an assembly of another group of the machine — several groups a machine since issue #454 —
//! lands on the card its group put it on, not on the card of its settings, and holds no card of a neighbour it was moved off. Where
//! neither says, the cards it holds are not known, and it is a holder all the same: «не знаю» is no free card.
//!
//! A holder of the cards of a group switched on came there past the rule (issue #355): the group is switched on only while none holds
//! them, and nothing starts on them while it is on — but a machine that did not hear its controller, or whose scout is older than the
//! rule, starts what it kept. It takes no requests (`barred`, the mark of its output), and the operator hears which assembly stands on
//! which card of the group. Its stop is the operator's but for one case, the owner's exception to «ждёт моей руки» of 2026-12-01:
//! «разрешено останавливать чужую сборку только если она находится на видеокарте включённой группы; никогда не останавливать её на
//! другой карте или для выключенной группы». Where every fact puts it on the cards of a group switched on alone (`stopping`), the
//! controller stops it itself (`evict.rs`).

use super::OnDemandGroups;
use super::admission::{GroupRules, Kept};
use crate::app::App;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::machine_models::MachineOutputs;
use crate::fleet::server_cells::AssemblyRuns;
use crate::paths::HostIds;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// One assembly that holds cards of a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardHolder {
    /// Its cell's id.
    pub cell: String,
    /// What it answers to at its machine's entry; its id where the controller keeps no settings of it.
    pub name: String,
    /// The group's cards it holds; none where neither its settings nor its machine's report say which cards it runs on.
    pub cards: Option<Vec<u32>>,
    /// The output its machine's entry names it by (`MachineOutputs::output_id`).
    pub output: String,
    /// Why it takes no requests (issue #355): it holds cards of a group switched on, which it came onto past the rule. None while the
    /// group is off — it held the cards before the group took them, and waits for the operator's hand — or where its cards are not known.
    pub barred: Option<String>,
    /// Whether the controller stops it itself (issue #355, the owner's exception to #333): on the cards of a group switched on alone,
    /// by every fact the controller has of it (`GroupRules::stopping`). False — the operator stops it.
    pub stopping: bool,
}

impl CardHolder {
    /// As the API says it.
    pub fn json(&self) -> Value {
        json!({"cellId": self.cell, "name": self.name, "cards": self.cards, "barred": self.barred, "stopping": self.stopping})
    }

    /// In words: `GPU 1: cbb38981c «sierra-basalt»`.
    pub fn words(&self) -> String {
        let who = format!("{} «{}»", self.cell, self.name);
        match &self.cards {
            Some(cards) => format!("{}: {who}", OnDemandGroup::words_of(cards)),
            None => format!("{who}, on cards neither its settings nor its machine's report name"),
        }
    }

    /// Several, in words, one after another: for the journal.
    pub fn all_words(holders: &[Self]) -> String {
        holders.iter().map(Self::words).collect::<Vec<_>>().join("; ")
    }

    /// The same for a person, who knows an assembly by its name alone (#787): `GPU 1: «sierra-basalt»`.
    fn named(holders: &[Self]) -> String {
        let named = |holder: &Self| match &holder.cards {
            Some(cards) => format!("{}: «{}»", OnDemandGroup::words_of(cards), holder.name),
            None => format!("«{}»", holder.name),
        };
        holders.iter().map(named).collect::<Vec<_>>().join("; ")
    }
}

impl OnDemandGroups<'_> {
    /// The cards of the machine of `record` a start of the assembly `cell` lands on, its group's placement counted (`GroupRules::lands_on`): what
    /// the strip of a card goes by until the machine finds the run on one (issue #737).
    pub(crate) fn lands_on(app: &App, doc: &Document, record: &Value, cell: &str) -> Option<Vec<u32>> {
        GroupRules::of(app, doc).lands_on(cell, &Kept::cards_of(record))
    }

    /// The cards a machine's `record` finds the processes of its `node` on (`GroupRules::found_on`).
    pub(crate) fn found_on(record: &Value, node: &Value) -> Option<Vec<u32>> {
        GroupRules::found_on(record, node)
    }
}

impl Kept<'_> {
    /// The cards a machine's `record` names, by their numbers; none where it reported no card.
    pub(super) fn cards_of(record: &Value) -> Vec<u32> {
        let gpus = record.get("gpus").and_then(Value::as_array).into_iter().flatten();
        let mut cards: Vec<u32> = gpus.filter_map(|gpu| Coerce::strip(&Coerce::str_of(gpu.get("index"))).parse().ok()).collect();
        cards.sort_unstable();
        cards.dedup();
        cards
    }
}

impl GroupRules<'_, '_> {
    /// Readable neighbours on this machine keep their members and cards even while switched off.
    pub(super) fn other_groups<'a>(&'a self, group: &'a OnDemandGroup) -> impl Iterator<Item = &'a OnDemandGroup> {
        self.kept
            .readings()
            .iter()
            .filter_map(|(_, read)| read.as_ref().ok())
            .filter(move |other| other.id != group.id && other.host == group.host)
    }

    /// The assemblies apart from `group`'s own that hold its cards now, by its machine's last report, in the report's order. None for a
    /// machine with no report: nothing is known to run there.
    pub(super) fn holders(&self, group: &OnDemandGroup) -> Vec<CardHolder> {
        let Some(record) = self.kept.section("hosts").and_then(|hosts| hosts.get(&group.host)) else {
            return Vec::new();
        };
        // absent-ok: a machine that reported no card has none an assembly's settings could name; what its processes hold says the rest.
        let machine = self.kept.machine(&group.host).unwrap_or_default();
        let mut holders = Vec::new();
        for (cell, node) in AssemblyRuns::nodes(record) {
            if group.cells.contains(&cell) || !AssemblyRuns::up(node) {
                continue;
            }
            let slot = self.kept.slot(&cell);
            let set = self.lands_on(&cell, &machine);
            let found = Self::found_on(record, node);
            let here = self.kept.standing(group, &cell).is_ok();
            // Another group on this machine owns the stop, even when off or after a restart (#734).
            // Its process still occupies our card until the machine says it left.
            let member = self.other_groups(group).any(|other| other.cells.contains(&cell));
            let stopping = !member && Self::stopping(group, here, set.as_deref(), found.as_deref());
            let runs_on = match (set, found) {
                (None, None) => None,
                (set, found) => Some(set.into_iter().chain(found).flatten().collect::<BTreeSet<u32>>()),
            };
            let cards =
                runs_on.map(|runs_on| group.cards().iter().copied().filter(|card| runs_on.contains(card)).collect::<Vec<_>>());
            if cards.as_ref().is_some_and(Vec::is_empty) {
                continue;
            }
            let name = MachineOutputs::reported_name(record, &cell)
                .map(str::to_owned)
                .unwrap_or_else(|| slot.map_or_else(|| cell.clone(), |slot| self.name(&cell, slot)));
            let output = MachineOutputs::output_id(&group.host, &name);
            let barred = Self::barred(group, &cell, &name, cards.as_deref());
            holders.push(CardHolder { cell, name, cards, output, barred, stopping });
        }
        holders
    }

    /// The cards of `machine` a start of the assembly `cell` lands on; none where its settings do not say them, or no slot keeps it.
    fn lands_on(&self, cell: &str, machine: &[u32]) -> Option<Vec<u32>> {
        let slot = self.kept.slot(cell)?;
        self.placed(&self.placed_slot(cell, slot)).on(machine)
    }

    /// Why the holder `cell` «`name`» of `cards` of `group` takes no requests (issue #355): the group is on, and the cards it holds are
    /// known. A group switched on only while none held its cards, so the holder came on them since, past the rule. None otherwise. Who
    /// stops it is not said here but in `stopping`: these words are the mark of its output, and a mark that changed with every report of
    /// its machine's cards would rewrite the proxy's settings with it.
    fn barred(group: &OnDemandGroup, cell: &str, name: &str, cards: Option<&[u32]>) -> Option<String> {
        let cards = cards.filter(|cards| group.on && !cards.is_empty())?;
        Some(format!(
            "{cell} «{name}» runs on {}, which the on-demand group {} holds while it is on: it came there past the group's rule — its machine did not hear the controller, or its scout is older than the rule — and takes no requests until it is stopped or the group is switched off",
            OnDemandGroup::words_of(cards),
            group.id
        ))
    }

    /// Whether the controller stops a holder of `group`'s cards itself (issue #355, the owner's exception to #333 of 2026-12-01: only on
    /// a card of a group switched on, never on another card, never for a group switched off): only while the group is on, and where every
    /// fact puts the holder on the group's cards alone. `here`: the controller keeps it as an assembly of the group's machine, where a
    /// stop goes by its slot — a process of no slot, or of another machine's slot, is the operator's. `found`: the cards its machine's
    /// report finds its processes on, all of them the group's; none found — a start still loading, an `nvidia-smi` that did not answer — is
    /// not known to be on the group's cards. `set`: the cards its settings say its start lands on, all of them the group's where they
    /// say — one that runs on another card too, or would come back on one, is the operator's.
    fn stopping(group: &OnDemandGroup, here: bool, set: Option<&[u32]>, found: Option<&[u32]>) -> bool {
        let within = |cards: &[u32]| cards.iter().all(|card| group.cards().contains(card));
        let found = found.filter(|found| !found.is_empty());
        group.on && here && found.is_some_and(within) && set.is_none_or(within)
    }

    /// Whether `group` may take its cards now: none holds them apart from its own assemblies. The refusal in words otherwise, which cards
    /// and which assemblies — the owner's warning of 2026-11-30, «при попытке включить группу — предупреждение».
    pub(super) fn cards_clear(&self, group: &OnDemandGroup) -> Result<(), AppError> {
        self.cards_clear_but(group, None)
    }

    /// The same, `stopped` set aside: the assembly outside the group the operator stops to switch it on (issue #459). Before its stop, what
    /// would hold the cards still once it stopped is refused, and nothing is stopped for nothing; after it, its scout's word that it stopped
    /// stands where the machine's report was not read since (`ScoutStart::stop`).
    pub(super) fn cards_clear_but(&self, group: &OnDemandGroup, stopped: Option<&str>) -> Result<(), AppError> {
        let holders: Vec<CardHolder> =
            self.holders(group).into_iter().filter(|holder| Some(holder.cell.as_str()) != stopped).collect();
        if holders.is_empty() {
            return Ok(());
        }
        let (known, held) = (OnDemandGroup::words_of(group.cards()), CardHolder::named(&holders));
        let words = format!(
            "the on-demand group {known} cannot take its cards: {held} — an assembly outside the group holds them; stop it, then try again"
        );
        Err(AppError::with_status(words, 409).said("onDemandCardsHeld", [("group", known), ("held", held)]))
    }

    /// The groups of machine `host` switched on, in the order they were made: each holds its cards for its own assemblies (#317, #333), and
    /// the start of another assembly is refused on them (`lets_start`). A record that does not read holds nothing here: the list says it,
    /// with why.
    fn holding(&self, host: &str) -> Vec<OnDemandGroup> {
        self.of_machine(host).into_iter().filter(|group| group.on).collect()
    }

    /// Every group of machine `host` that reads, in the order they were made.
    fn of_machine(&self, host: &str) -> Vec<OnDemandGroup> {
        self.kept.groups().into_iter().filter_map(|(_, read)| read.ok()).filter(|group| group.host == host).collect()
    }

    fn check_booking(&self, group: &OnDemandGroup, cell: &str, slot: &Value) -> Result<(), AppError> {
        let swap = self.app.on_demand.swap_of(&group.id);
        let machine = self.kept.machine(&group.host)?;
        let refused = |words: &str, key: &'static str| {
            let name = self.name(cell, slot);
            let words = format!("{name} {words}");
            Err(AppError::with_status(words, 409).said(key, [("cell", name), ("cards", OnDemandGroup::words_of(group.cards()))]))
        };
        let Some(boards) = self.placed(slot).on(&machine) else {
            return refused("has no card of its group yet", "onDemandStartUnbooked");
        };
        let report = self.kept.section("hosts").and_then(|rows| rows.get(&group.host));
        let last = report.and_then(|row| row.get("lastSeen")).and_then(Value::as_f64);
        if boards.len() == 2 && !super::view::GroupView::current_report(self.app, last, self.app.now()) {
            return refused("needs a fresh report before starting on two cards", "onDemandStartUnreported");
        }
        // A pair takes the whole group. A newer report can contradict an otherwise current booking between ticks.
        if boards.len() == 2 {
            let occupied = report.is_some_and(|record| {
                AssemblyRuns::nodes(record)
                    .into_iter()
                    .any(|(id, node)| id != cell && group.cells.contains(&id) && AssemblyRuns::up(node))
            });
            if occupied || !self.holders(group).is_empty() {
                return refused("needs both group GPUs free before starting", "onDemandStartPair");
            }
        }
        let asked = boards.first().copied();
        // A fallen one its machine starts again is in no lane: the card is its by the group's «yes» (#755).
        // The engine owns the saved placement until its restart ends. A stopped report can clear
        // the live lane, and after a controller restart there may be no lane to consult at all.
        let restart = || {
            let reserved = crate::fleet::engine_moves::EngineMoves::restarting(self.kept.doc(), &group.id);
            if !reserved.iter().any(|id| id == cell) {
                return None;
            }
            let saved = self.placed_slot(cell, self.kept.standing(group, cell).ok()?.slot);
            let cards = self.placed(&saved).on(&machine)?;
            cards.first().copied().filter(|_| cards == boards)
        };
        let booked = swap.booked(cell).or_else(|| self.app.on_demand.by_hand.given(&group.host, cell)).or_else(restart);
        if booked.is_none() || booked != asked || boards.iter().any(|n| !group.cards().contains(n)) {
            return refused("must wait for its group's card reservation", "onDemandStartUnbooked");
        }
        self.fits(slot, group, cell, &machine)
    }

    /// Whether the assembly `cell` of `slot` may start now (issue #333): not while it is an assembly of a group switched off — that group
    /// gives its assemblies the cards itself once it is on —, nor where a group switched on holds a card its start lands on (`holding`),
    /// nor where its settings do not say its card on a machine of such a group. The refusal in words otherwise. A person reads it: the
    /// assembly is said by its name and a group, which has none, by its cards; their codes stand on no page (#787).
    pub(super) fn lets_start(&self, cell: &str, slot: &Value) -> Result<(), AppError> {
        let host = HostIds::canonical(&Coerce::stripped(slot.get("hostId")));
        let mine = |group: &OnDemandGroup| group.cells.iter().any(|other| other == cell);
        // A card is one group's at most, and an assembly of a group lands on its group's cards alone (`cards_free`, `fits`): the start
        // of an assembly of a group switched off meets no card of another group, and is refused for its own group first.
        if let Some(own) = self.of_machine(&host).into_iter().find(|group| mine(group) && !group.on) {
            let (name, known) = (self.name(cell, slot), OnDemandGroup::words_of(own.cards()));
            let words = format!(
                "{name} is in the on-demand group {known}, which is off: switch the group on, and it puts its assemblies on its cards itself"
            );
            return Err(AppError::with_status(words, 409).said("onDemandStartGroupOff", [("cell", name), ("group", known)]));
        }
        if let Some(group) = self.holding(&host).into_iter().find(|g| mine(g) && g.cards().len() == 2) {
            self.check_booking(&group, cell, slot)?;
        }
        for group in self.holding(&host).iter().filter(|group| !mine(group)) {
            // absent-ok: a machine that reported no card has no group either: a group is made of its machine's cards.
            let machine = self.kept.machine(&host).unwrap_or_default();
            let (name, holds) = (self.name(cell, slot), OnDemandGroup::words_of(group.cards()));
            let refused = |words: String, key: &'static str, cards: String| {
                Err(AppError::with_status(words, 409)
                    .said(key, [("cell", name.clone()), ("cards", cards), ("group", holds.clone())]))
            };
            match self.placed(slot).on(&machine) {
                None => {
                    let words = format!(
                        "which card {name} starts on its settings do not say, and an on-demand group holds {holds} of {host} while it is on: pin it to a card outside the group, or switch the group off first"
                    );
                    return refused(words, "onDemandStartUnsaid", holds.clone());
                }
                Some(lands) => {
                    let shared: Vec<u32> = lands.into_iter().filter(|card| group.cards().contains(card)).collect();
                    if !shared.is_empty() {
                        let cards = OnDemandGroup::words_of(&shared);
                        let words = format!(
                            "{name} would start on {cards}, which the on-demand group {holds} holds while it is on: run it on another card, or switch the group off first"
                        );
                        return refused(words, "onDemandStartHeld", cards);
                    }
                }
            }
        }
        Ok(())
    }

    /// The cards machine `record`'s report finds the processes of `node` on: its `pid` and `pids` among the processes each card lists
    /// (`computeApps`, by the card's uuid). None where it names no process, or none of them on a card: a start still loading holds no
    /// memory yet, and an `nvidia-smi` that did not answer lists nothing — neither is a run on no card.
    pub(super) fn found_on(record: &Value, node: &Value) -> Option<Vec<u32>> {
        let pids: BTreeSet<i64> = node
            .get("pids")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .chain(node.get("pid"))
            .filter_map(Value::as_i64)
            .collect();
        let cards = record.get("gpus").and_then(Value::as_array).into_iter().flatten();
        let card_of = |uuid: &str| {
            let card = cards.clone().find(|card| Coerce::truthy(card.get("uuid")) && Coerce::text(card.get("uuid")) == uuid)?;
            Coerce::strip(&Coerce::str_of(card.get("index"))).parse::<u32>().ok()
        };
        let apps = record.get("computeApps").and_then(Value::as_array).into_iter().flatten();
        let found: BTreeSet<u32> = apps
            .filter(|app| app.get("pid").and_then(Value::as_i64).is_some_and(|pid| pids.contains(&pid)))
            .filter_map(|app| card_of(&Coerce::text(app.get("gpuUuid"))))
            .collect();
        (!found.is_empty()).then(|| found.into_iter().collect())
    }
}
