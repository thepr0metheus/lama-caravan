//! Whether each assembly of a group's machine outside the group may join it, said before any transfer (issue #454, the mock-ups of #453
//! the owner took on 2026-12-02): while an assembly is dragged over a group, the page knows whether dropping it there takes it in, and
//! why not, with no request in flight. The verdict is the add's own rules and its refusal of a machine with no folder for a group's files
//! (`GroupRules::admit`, issue #756), read over the list's reading of the document, never a second copy of them: what the list says, the
//! add answers — but for what the machine itself says when it is asked for the copies, which only the add does (issue #303): that they do
//! not fit, or that its disk is busy with something else for now. And but for a change of the fleet between the two readings.

use super::OnDemandGroups;
use super::admission::{GroupRules, Kept};
use super::demand::ProxyDemand;
use super::disk_look::Looked;
use super::placement::CardRoom;
use super::switch::GroupSwap;
use super::transfer::Admission;
use super::wishes::Wishes;
use crate::app::App;
use crate::common::verdict::Verdict;
use crate::domain::assembly::AssemblyFields;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::machine_cells::SlotModel;
use crate::fleet::model_cache::{ModelCache, ShelfNeed};
use crate::models::stores::StoreRegistry;
use crate::paths::HostIds;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Only a complete listing proves a file missing. Do not wait for a library or look at the local disk under the document lock, nor under that of the groups:
/// whoever changes them, and every machine's switch, waits for it (#793).
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct MissingFiles(BTreeSet<String>);

impl MissingFiles {
    /// Those of the machine `host`, of every machine where it names none. A file the disk has yet to answer about is not known to be missing.
    pub(super) fn of(app: &App, host: &str) -> Self {
        #[cfg(test)]
        app.on_demand.forbid_a_look("MissingFiles::of");
        let doubtful = Self::unlisted(app, host);
        if doubtful.is_empty() {
            return Self::default();
        }
        let look = move |app: &App| {
            let root = app.models_dir();
            Self(doubtful.into_iter().filter(|path| matches!(root.join(path).try_exists(), Ok(false))).collect())
        };
        match app.on_demand.disk.missing.take(app, host, look) {
            Looked::Seen(missing) => missing,
            Looked::UnderWay(_) | Looked::Broken => Self::default(),
        }
    }

    /// The files of the builds there that no library lists, each of them read to its end.
    fn unlisted(app: &App, host: &str) -> BTreeSet<String> {
        let stores = StoreRegistry::of(app);
        if !stores.all_were_read() {
            return BTreeSet::new();
        }
        let listed = stores.listed();
        let formats = app.runners.weight_formats();
        let paths: BTreeSet<String> = app.admin.read(|doc| {
            Kept::of(doc)
                .section("serverSlots")
                .into_iter()
                .flatten()
                .map(|(_, slot)| slot)
                .filter(|slot| host.is_empty() || HostIds::canonical(&Coerce::stripped(slot.get("hostId"))) == host)
                .map(|slot| SlotModel::path(app, slot))
                .collect()
        });
        let unlisted = paths.into_iter().filter(|path| {
            path.split('/').all(|part| !matches!(part, "" | "." | ".."))
                && formats.of_name(path).is_some()
                && !listed.contains_key(path)
        });
        unlisted.collect()
    }

    fn check(&self, app: &App, slot: &Value) -> Result<(), AppError> {
        if !self.0.is_empty() {
            let file = SlotModel::path(app, slot);
            if self.0.contains(&file) {
                let why = AppError::with_status(format!("no library has {file}"), 409);
                return Err(why.said("modelFileNotInLibrary", [("file", file)]));
            }
        }
        Ok(())
    }
}

impl GroupRules<'_, '_> {
    /// Each assembly of `group`'s machine outside the group — in no group, or in another —, in the order the document keeps them:
    /// `{cellId, may, error, key, params, cardFit}`. `may` whether POST /api/on-demand/group/add would take it now; where it would not,
    /// its refusal as the add answers it — the words, and the key a page says them by with its params, null where the words have none —;
    /// all three null where it would. `cardFit` the cards of the group that take it and why the others do not, as its row says them once
    /// it is in (issue #356): a stopped one joins whatever its size, and goes nowhere where none takes it.
    pub(super) fn admits(&self, group: &OnDemandGroup, fields: &AssemblyFields) -> Vec<Value> {
        // absent-ok: a machine of no record, or of no card, names none; `admit` says that refusal itself, for every assembly of it alike.
        let machine = self.kept.machine(&group.host).unwrap_or_default();
        let record = self.kept.section("hosts").and_then(|hosts| hosts.get(&group.host));
        let rooms = record.map_or_else(Vec::new, CardRoom::of_record);
        let slots = self.kept.section("serverSlots").into_iter().flatten();
        let outside = slots.filter(|(cell, _)| !group.cells.contains(cell) && self.kept.standing(group, cell).is_ok());
        outside
            .map(|(cell, slot)| {
                let fit = self.mover(cell, slot, &machine, &self.measurement(fields, slot)).fit(&rooms, group.cards()).json();
                // The verdict's own shape (`Verdict`), which a part of a model dragged over a lane says too (issue #504).
                let mut row = Map::new();
                row.insert("cellId".to_string(), json!(cell));
                row.extend(Verdict::of(&self.admit(group, cell).and_then(|()| self.missing.check(self.app, slot))));
                row.insert("cardFit".to_string(), fit);
                Value::Object(row)
            })
            .collect()
    }

    /// Whether `cell` may join `group`: the rules of a join, and last the folder its files would lie in (#756), refused by the add's own
    /// function on the same record of the machine. The add and a new group are held to the rules first (`join`, `form`), and to the folder
    /// as they are written, after their machine was asked for the copies (`OnDemandGroups::let_in`, `create`). A move between two groups asks for none.
    fn admit(&self, group: &OnDemandGroup, cell: &str) -> Result<(), AppError> {
        self.admit_for(group, cell, Admission::Add)?;
        self.folder(group)
    }

    /// Whether the group's machine has a folder for the files of its assemblies.
    pub(super) fn folder(&self, group: &OnDemandGroup) -> Result<(), AppError> {
        let record = self.kept.section("hosts").and_then(|hosts| hosts.get(&group.host));
        record.ok_or_else(|| AppError::new("missing machine"))?;
        ModelCache::refuse_without_work(self.kept.doc(), &group.host, &ShelfNeed::Group(&group.id))
    }

    /// One row per source member, even where the slot is missing or has moved to a different machine.
    pub(super) fn transfers(
        &self,
        target: &OnDemandGroup,
        swaps: &BTreeMap<String, GroupSwap>,
        fields: &AssemblyFields,
    ) -> Vec<Value> {
        let mut rows = Vec::new();
        for (id, source) in self.kept.readings() {
            if id == &target.id {
                continue;
            }
            let Ok((host, cells)) = self.kept.membership(id, source) else { continue };
            if HostIds::canonical(&host) != HostIds::canonical(&target.host) {
                continue;
            }
            for cell in cells.iter() {
                let result = self.transfer(id, &target.id, cell, swaps, fields);
                let mut row = Verdict::of(&result);
                row.insert("cellId".to_string(), json!(cell));
                row.insert("fromGroupId".to_string(), json!(id));
                row.insert("expected".to_string(), json!(result.ok().map(|plan| plan.expected())));
                rows.push(Value::Object(row));
            }
        }
        rows
    }
}

impl OnDemandGroups<'_> {
    /// The groups of machine `host`, a canonical name, or of all; `missing` is looked for before anybody holds them (#793).
    pub(super) fn listing(&self, host: &str, missing: MissingFiles, transfers: bool) -> Result<Value, AppError> {
        let fields = AssemblyFields::read(&self.app.runners)?;
        // PageMessages::take checks the engine under its lock. Read the queue once, before taking the document it needs.
        let demand = ProxyDemand::of(self.app).read();
        let mut groups: Vec<Value> = self.app.admin.read(|doc| {
            let swaps = self.app.on_demand.swaps().clone();
            let mut rules = GroupRules::of(self.app, doc);
            rules.missing = missing;
            let groups = rules.kept.readings();
            let wanted = |group: &OnDemandGroup| host.is_empty() || group.host == host;
            let views = Self::showing_views(
                &rules,
                &fields,
                groups.iter().filter_map(|(_, read)| read.as_ref().ok()).filter(|group| wanted(group)),
            );
            groups
                .iter()
                .filter_map(|(id, read)| match read {
                    Ok(group) => views
                        .iter()
                        .find(|view| view.group.id == group.id)
                        .map(|view| Self::shown(&rules, &fields, view, &views, &swaps, demand.as_ref(), transfers)),
                    Err(why) => Some(rules.kept.unread(id, why)),
                })
                .collect()
        });
        // Their list is read with no document in the hand (#778).
        let checked = self.app.on_demand.wishes.as_saved();
        let stands = |cell: &&mut Value| cell["mark"] == "open" && checked.contains(&Coerce::text(cell.get("cellId")));
        for cell in groups.iter_mut().filter_map(|group| group.get_mut("cells")?.as_array_mut()).flatten().filter(stands) {
            Coerce::put(cell, "check", Wishes::said(None));
        }
        let mut list = json!({"ok": true, "groups": groups});
        if transfers {
            Coerce::put(&mut list, "transferVersion", json!(1));
        }
        Ok(list)
    }
}

impl Kept<'_> {
    /// A record that does not read, with its machine where it names one: the pages of the others go on (issue #754).
    fn unread(&self, id: &str, why: &str) -> Value {
        let record = self.section(OnDemandGroups::SECTION).and_then(|groups| groups.get(id));
        let host = HostIds::canonical(&Coerce::stripped(record.and_then(|record| record.get("hostId"))));
        let mut said = json!({"id": id, "unreadable": why});
        if !host.is_empty() {
            Coerce::put(&mut said, "hostId", json!(host));
        }
        said
    }
}
