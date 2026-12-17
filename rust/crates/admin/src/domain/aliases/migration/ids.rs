//! The ready aliases onto `u-<uuid>` IDs (#651 step 7, plan #627 «Предложение владельца»): the 96 aliases the dictionary seeded keep their
//! dictionary key as ID (`context`, `cache-ram`) until this move gives each a new ID, so that a caravan shows one kind of ID, and the
//! values that name an alias by its ID follow it.
//!
//! The move runs last at a start, after the moves that still read the dictionary key (`AliasesMove`, `LaunchSetsMigration`, the move of
//! the builds onto their values). It keeps a copy of `admin.json` first and writes the IDs it gave to `aliasIdsMoved` (new ID → old ID).
//! That section is the journal of the move and the bridge of the code that still reads a build's fields by an alias's old meaning
//! (`LegacyFields`): `AliasMeaning` is the one rule that finds the meaning of an alias.

use super::{AliasIdMint, AliasesMove};
use crate::app::App;
use crate::domain::assembly::AssemblyFields;
use crate::fleet::server_cells::RunMeasure;
use crate::store::admin::AdminStore;
use crate::store::base::Document;
use rules::{AliasRole, AppError};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// What an alias meant before the IDs moved: the key the dictionary gave it, which the frozen table of field pairs
/// (`LegacyFields`) still names.
pub struct AliasMeaning;

impl AliasMeaning {
    /// The meaning of alias `id` that holds `role`, moved from `was`: its role; else the ID it was moved from; else its ID, which is its
    /// own where no move gave it one (an alias a person made means nothing the table knows).
    pub fn of<'a>(id: &'a str, role: Option<AliasRole>, was: Option<&'a str>) -> &'a str {
        role.map(AliasRole::id).or(was).unwrap_or(id)
    }

    /// The same for alias `id` of `doc`, by its row and the journal of the move.
    pub fn in_doc<'a>(doc: &'a Document, id: &'a str) -> &'a str {
        // absent-ok: a row without a known role holds none.
        let role = doc.get("paramEntries").and_then(|rows| rows.get(id)).and_then(|row| row.get("role")).and_then(Value::as_str);
        Self::of(id, role.and_then(AliasRole::from_id), IdsMoved::was(doc, id))
    }

    /// The alias of `doc` whose meaning is `meaning`: the one that holds that role, the one moved from that key, or the one that has it
    /// for its ID; none where no alias means it.
    pub fn alias_of(doc: &Document, meaning: &str) -> Option<String> {
        let rows = doc.get("paramEntries").and_then(Value::as_object)?;
        rows.keys().find(|id| Self::in_doc(doc, id) == meaning).cloned()
    }
}

/// The journal of the move in the document.
pub struct IdsMoved;

impl IdsMoved {
    /// The section: new ID → old ID.
    pub const KEY: &'static str = "aliasIdsMoved";

    /// The ID alias `id` was moved from; none where no move gave it its ID.
    pub fn was<'a>(doc: &'a Document, id: &str) -> Option<&'a str> {
        doc.get(Self::KEY).and_then(|journal| journal.get(id)).and_then(Value::as_str)
    }
}

/// What the move does to a build once its values name the new IDs: `(the build after, the build before)`. A measurement of a run is kept
/// with a print of the settings it weighed by, and the values are among them by alias ID (`AssemblyFields::with_values`), so the print
/// of a run that was this build's must be made again, or the run reads as that of another build (`RunMeasure::carried`).
pub type Carry<'a> = &'a dyn Fn(&mut Value, &Value);

/// The move.
pub struct AliasIdsMove;

impl AliasIdsMove {
    /// What the copy of the file before the move is called after the file's own name.
    const COPY_SUFFIX: &'static str = "bak-before-alias-ids";
    /// The new IDs' mark (`AliasIdMint`): what a person's alias has had since #648.
    const MARK: &'static str = "u-";
    /// How many IDs the mint is asked for before the move gives up.
    const DRAWS: usize = 8;

    /// The IDs the move changes, in the order of `paramEntries`.
    fn old_ids(doc: &Document) -> Vec<String> {
        doc.get("paramEntries")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(id, _)| !id.starts_with(Self::MARK))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Whether an alias of `doc` has an ID the move changes, and the aliases themselves are of the new shape: while a row of the old
    /// shape waits for `AliasesMove`, its dictionary key is what that move reads.
    pub fn pending(doc: &Document) -> bool {
        !AliasesMove::pending(doc) && !Self::old_ids(doc).is_empty()
    }

    /// `values` with every key of `renames` named by its new ID, the order kept.
    fn rekey(values: &mut Map<String, Value>, renames: &BTreeMap<String, String>) {
        if !values.keys().any(|key| renames.contains_key(key)) {
            return;
        }
        let rows = std::mem::take(values);
        for (key, value) in rows {
            values.insert(renames.get(&key).cloned().unwrap_or(key), value);
        }
    }

    /// The `values` of `holder`, when it has them.
    fn rekey_values(holder: &mut Value, key: &str, renames: &BTreeMap<String, String>) {
        if let Some(values) = holder.get_mut(key).and_then(Value::as_object_mut) {
            Self::rekey(values, renames);
        }
    }

    /// A new ID that no alias of `doc` and no ID given so far has.
    fn fresh(doc: &Document, mint: &AliasIdMint, given: &BTreeMap<String, String>) -> Result<String, AppError> {
        for _ in 0..Self::DRAWS {
            let id = mint.next(doc)?;
            if !given.values().any(|taken| *taken == id) {
                return Ok(id);
            }
        }
        Err(AppError::with_status("no free id for a moved alias", 500))
    }

    /// Gives every alias with an old ID a new one, and writes the new ID wherever a value names the old: the aliases' own rows
    /// (`paramEntries`), the favorites (`paramFavorites`), the values and the seed of the launch sets (`launchSets`), the values of the
    /// saved builds (`topology.serverSlots`, whose last measured run is kept with its print made again, `carry`) and of the agents' drafts (`agentDrafts`). `runnerPresets` holds fields, not aliases.
    /// Returns `(old ID, new ID)` in the order of `paramEntries`; none where nothing waits. The document changes whole or not at all.
    pub fn apply(doc: &mut Document, mint: &AliasIdMint, carry: Carry<'_>) -> Result<Vec<(String, String)>, AppError> {
        if !Self::pending(doc) {
            return Ok(Vec::new());
        }
        let mut next = doc.clone();
        let mut renames = BTreeMap::new();
        for old in Self::old_ids(&next) {
            renames.insert(old, Self::fresh(&next, mint, &renames)?);
        }
        let Some(rows) = next.get_mut("paramEntries").and_then(Value::as_object_mut) else {
            return Ok(Vec::new());
        };
        let before = std::mem::take(rows);
        let mut moves = Vec::new();
        for (key, mut row) in before {
            let Some(new) = renames.get(&key) else {
                rows.insert(key, row);
                continue;
            };
            if let Some(id) = row.get_mut("id") {
                *id = json!(new);
            }
            rows.insert(new.clone(), row);
            moves.push((key, new.clone()));
        }
        if let Some(favorites) = next.get_mut("paramFavorites").and_then(Value::as_array_mut) {
            for id in favorites {
                if let Some(new) = id.as_str().and_then(|old| renames.get(old)) {
                    *id = json!(new);
                }
            }
        }
        for set in next.get_mut("launchSets").and_then(Value::as_object_mut).into_iter().flat_map(|sets| sets.values_mut()) {
            Self::rekey_values(set, "values", &renames);
            Self::rekey_values(set, "seed", &renames);
        }
        let slots = next.get_mut("topology").and_then(|topology| topology.get_mut("serverSlots")).and_then(Value::as_object_mut);
        for slot in slots.into_iter().flat_map(|slots| slots.values_mut()) {
            let before = slot.clone();
            Self::rekey_values(slot, "values", &renames);
            if *slot != before {
                carry(slot, &before);
            }
        }
        for draft in next.get_mut("agentDrafts").and_then(Value::as_object_mut).into_iter().flat_map(|drafts| drafts.values_mut())
        {
            Self::rekey_values(draft, "values", &renames);
        }
        let journal = next.entry(IdsMoved::KEY).or_insert_with(|| json!({}));
        if let Some(journal) = journal.as_object_mut() {
            for (old, new) in &moves {
                journal.insert(new.clone(), json!(old));
            }
        }
        *doc = next;
        Ok(moves)
    }

    /// The file as it was, kept beside it under a name of its own: the way back past the move is the release before and this copy.
    /// No file is no copy: a document that no file holds loses nothing.
    fn keep_copy(admin: &AdminStore, stamp: &str) -> Result<(), AppError> {
        let path = admin.store().path();
        if !path.is_file() {
            return Ok(());
        }
        admin
            .save()
            .map_err(|error| AppError::with_status(format!("the document was not saved before the move: {error}"), 500))?;
        if AliasesMove::keep_copy_as(path, Self::COPY_SUFFIX, stamp) {
            Ok(())
        } else {
            Err(AppError::with_status("the copy before the move was not kept", 500))
        }
    }

    /// The move as a start does it: a build's measured run is weighed again by its new values, so that the move leaves it measured.
    pub fn at_start(app: &App) -> Result<Option<Value>, AppError> {
        let fields = AssemblyFields::read(&app.runners)?;
        Self::run(&app.admin, &app.alias_ids, &app.stamp(), &|slot, before| RunMeasure::carried(&fields, slot, before))
    }

    /// The move at a start: a copy, the move, the file. `None` where no alias waits; else what the move did, for the log. A start
    /// after it finds none waiting and changes nothing.
    pub fn run(admin: &AdminStore, mint: &AliasIdMint, stamp: &str, carry: Carry<'_>) -> Result<Option<Value>, AppError> {
        if !admin.read(Self::pending) {
            return Ok(None);
        }
        Self::keep_copy(admin, stamp)?;
        let moves = admin.saving(|doc| Self::apply(doc, mint, carry))?;
        if moves.is_empty() {
            return Ok(None);
        }
        admin
            .save()
            .map_err(|error| AppError::with_status(format!("the aliases with their new IDs were not saved: {error}"), 500))?;
        Ok(Some(json!({"moves": moves.iter().map(|(old, new)| json!({"was": old, "now": new})).collect::<Vec<_>>()})))
    }

    /// The log's words for what `run` did: how many, and each `old → new`.
    pub fn said(done: &Value) -> String {
        let moves: Vec<String> = done
            .get("moves")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|one| {
                let say = |key: &str| one.get(key).and_then(Value::as_str).unwrap_or("?").to_string(); // absent-ok: the line is said by this move alone
                format!("{} → {}", say("was"), say("now"))
            })
            .collect();
        format!("aliases: {} aliases have a new ID now, journal in aliasIdsMoved: {}", moves.len(), moves.join(", "))
    }
}
