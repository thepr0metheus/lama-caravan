//! Field-only preview (#504). A producer supplies the field edit, never a lookup by the row's display kind.
//! Alias-backed lanes are evaluated by Train instead. Strata companions have a fixed position.

use crate::common::verdict::Verdict;
use crate::domain::aliases::{AliasCommand, AliasRoles, Destination, PlacedValue};
use crate::domain::build_fields::BuildFields;
use crate::domain::runner::{ExpertLayers, LazyTable, Projector, Runner};
use rules::{AliasRole, AppError, Coerce};
use serde_json::{Map, Value, json};

/// A place a part of a model may lie in, each a lane of the machine page: a card of the machine, its memory, or the disk its file lies on —
/// the shelf that holds the copy its engine reads. A part is one file, and the machine's other shelves are no place of it: llama.cpp names
/// the parts of a split model after the first, and Strata and InferSSD look for them beside it (#501).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PartPlace {
    /// A card of the machine, by its number in the machine's report.
    Card(u32),
    /// The machine's memory.
    Ram,
    /// The disk the part's file lies on.
    Disk,
}

impl PartPlace {
    /// The field API calls the SSD lane "disk". Alias commands use the placement vocabulary.
    fn destination(self) -> Destination {
        match self {
            Self::Card(card) => Destination::Card(card),
            Self::Ram => Destination::Ram,
            Self::Disk => Destination::Ssd,
        }
    }

    /// The word a part's `now`, its places and its advice say it by.
    fn word(self) -> &'static str {
        match self {
            Self::Card(_) => "card",
            Self::Ram => "ram",
            Self::Disk => "disk",
        }
    }

    /// The card's number; none for the memory and the disk.
    fn card(self) -> Option<u32> {
        match self {
            Self::Card(card) => Some(card),
            Self::Ram | Self::Disk => None,
        }
    }

    /// The place a part's `now` says: a card by its number — the projector's (#517) —, the memory or the disk; none where it says no
    /// place, or a card and no number.
    fn of_now(now: &Value) -> Option<Self> {
        match now.get("place")?.as_str()? {
            "card" => now.get("card")?.as_u64().and_then(|card| u32::try_from(card).ok()).map(Self::Card),
            "ram" => Some(Self::Ram),
            "disk" => Some(Self::Disk),
            _ => None,
        }
    }

    /// The place in the words of a refusal, and the params a page says them by.
    fn words(self) -> (String, Vec<(&'static str, String)>) {
        let mut params = vec![("place", self.word().to_string())];
        let words = match self {
            Self::Card(card) => {
                params.push(("card", card.to_string()));
                format!("on GPU {card}")
            }
            Self::Ram => "in the machine's memory".to_string(),
            Self::Disk => "on the disk its file lies on".to_string(),
        };
        (words, params)
    }
}

/// A companion the engine places unconditionally, without a field or a measured location.
struct Fixed(PartPlace);

impl Fixed {
    fn of(part: &Value) -> Option<Self> {
        let now = part.get("now")?;
        let fixed = now.get("by")?.as_str()? == "rule" && now.get("field")?.is_null();
        PartPlace::of_now(now).filter(|at| fixed && at.card().is_none()).map(Self)
    }

    fn refusal(&self) -> AppError {
        let (words, params) = self.0.words();
        let words = format!("its engine lays this part {words} by its own rule: no field of the start moves it");
        AppError::with_status(words, 409).said("partMoveFixed", params)
    }
}

/// Only a field editor can apply a patch. Train replaces the positions it owns with the alias's lanes.
#[derive(Clone, Copy)]
pub(super) enum WeightForm<'a> {
    Fields,
    Scalar(&'a str, &'a AliasRoles),
    Train(&'a str),
}

impl WeightForm<'_> {
    /// A field patch is useful only if the engine can actually select that lane.
    fn check(self, role: AliasRole, place: PartPlace) -> Result<(), AppError> {
        let engine = match self {
            Self::Fields => return Ok(()),
            Self::Scalar(id, roles) => {
                if let Some(alias) = roles.holder(role)
                    && matches!(alias.commands.get(id), Some(AliasCommand::Placed { .. }))
                {
                    return PlacedValue::pattern(alias, id, place.destination()).map(|_| ());
                }
                id
            }
            Self::Train(id) => id,
        };
        Err(AppError::with_status(format!("{engine} has no placement commands for this part"), 409)
            .said("trainNoPlaces", [("engine", engine)]))
    }
}

/// The places of the parts of one plan: the lanes of the machine it plans on, and what the plan holds to judge a part against them.
pub(super) struct PartPlaces<'plan> {
    /// The cards of the machine, as its last report said them: none where it said none, or never reported — and then the page draws no
    /// lane of a card either.
    cards: Vec<u32>,
    /// The plan's own weighing of the need against the machine's bound, as its answer says it (`needVsBound`).
    fit: &'plan Value,
    /// The runner of the start: its row, and the cards it lays the start's layers on.
    runner: &'plan dyn Runner,
    /// The config with the loading mode the start carries (`CellRamPlan::weighed_config`).
    weighed: &'plan BuildFields,
    /// The model's header facts (`CellRamPlan::header`).
    header: &'plan Value,
}

impl<'plan> PartPlaces<'plan> {
    /// The bytes of a MiB, the figures of `needVsBound` are said in.
    const MIB: i64 = 1024 * 1024;

    /// The places of a plan on the machine whose cards are `gpus`, by the plan's `fit` and its start's runner, config and header.
    pub(super) fn new(
        gpus: Option<&[Value]>,
        fit: &'plan Value,
        runner: &'plan dyn Runner,
        weighed: &'plan BuildFields,
        header: &'plan Value,
    ) -> Self {
        let mut cards: Vec<u32> =
            gpus.into_iter().flatten().filter_map(|gpu| Coerce::strip(&Coerce::str_of(gpu.get("index"))).parse().ok()).collect();
        cards.sort_unstable();
        cards.dedup();
        Self { cards, fit, runner, weighed, header }
    }

    /// Plain fields still support drops without an engine ID. A holder with a part command
    /// only needs its scalar position here, never a field patch.
    pub(super) fn weights(&self, form: Option<WeightForm<'_>>) -> Vec<Value> {
        let mut parts = Vec::new();
        let row = self.runner.row();
        if let Some(now) = LazyTable::position(row, self.weighed, self.header) {
            self.weight(&mut parts, form, AliasRole::LazyMode, "ple", now, |place| match place {
                PartPlace::Card(_) => Err(LazyTable::off_cards()),
                PartPlace::Ram | PartPlace::Disk => LazyTable::fields(row, self.weighed, self.header, place == PartPlace::Disk),
            });
        }
        if let Some(now) = ExpertLayers::position(row, self.weighed, self.header) {
            self.weight(&mut parts, form, AliasRole::ExpertLayersInRam, "experts", now, |place| match place {
                PartPlace::Card(card) => ExpertLayers::onto_card(row, self.weighed, card, &self.runner.cards(self.weighed)),
                PartPlace::Ram => ExpertLayers::into_memory(row, self.weighed),
                PartPlace::Disk => Err(ExpertLayers::off_disk()),
            });
        }
        parts
    }

    fn weight(
        &self,
        parts: &mut Vec<Value>,
        form: Option<WeightForm<'_>>,
        role: AliasRole,
        kind: &str,
        now: Value,
        edit: impl Fn(PartPlace) -> Result<BuildFields, AppError>,
    ) {
        let bytes = rules::PartSizes::read(self.header, role);
        let part = json!({"kind":kind,"role":role.id(),"fileField":"MODEL_FILE","bytes":bytes,"now":now});
        let Some(form) = form else { return parts.push(part) };
        parts.push(self.place(part, None, true, |place| form.check(role, place), edit));
    }

    pub(super) fn companions(&self, sizes: &crate::config::builder::FileSizes) -> Vec<Value> {
        let mut parts: Vec<_> = self.runner.companion_parts(self.weighed, sizes).into_iter().map(|p| self.companion(p)).collect();
        if let Some(part) = Projector::part(self.runner, self.weighed, sizes, &self.cards) {
            let fits = self.holds(part.get("bytes").and_then(Value::as_i64));
            parts.push(self.place(
                part,
                None,
                fits,
                |_| Ok(()),
                |place| match place {
                    PartPlace::Card(card) => {
                        Projector::onto_card(self.runner.row(), self.weighed, card, &self.runner.cards(self.weighed), &self.cards)
                    }
                    PartPlace::Ram => Projector::into_memory(self.weighed),
                    PartPlace::Disk => Err(Projector::off_disk()),
                },
            ));
        }
        parts
    }

    fn companion(&self, mut part: Value) -> Value {
        if let Some(fixed) = Fixed::of(&part) {
            return self.place(part, Some(fixed.0), true, |_| Ok(()), |_| Err(fixed.refusal()));
        }
        Coerce::put(&mut part, "places", Value::Null);
        Coerce::put(&mut part, "recommend", Value::Null);
        part
    }

    fn lanes(&self) -> impl Iterator<Item = PartPlace> + '_ {
        self.cards.iter().map(|card| PartPlace::Card(*card)).chain([PartPlace::Ram, PartPlace::Disk])
    }

    fn place(
        &self,
        mut part: Value,
        fixed: Option<PartPlace>,
        fits: bool,
        check: impl Fn(PartPlace) -> Result<(), AppError>,
        edit: impl Fn(PartPlace) -> Result<BuildFields, AppError>,
    ) -> Value {
        let now = part.get("now").and_then(PartPlace::of_now);
        let mut lanes = Vec::new();
        let mut disk = false;
        let mut current_supported = true;
        for place in self.lanes() {
            let verdict = if let Err(error) = check(place) {
                current_supported &= now != Some(place);
                Err(error)
            } else if now == Some(place) {
                let (words, params) = place.words();
                Err(AppError::with_status(format!("this part lies {words} already"), 409).said("partMoveHere", params))
            } else {
                edit(place)
            };
            disk |= place == PartPlace::Disk && verdict.is_ok();
            lanes.push(Self::lane(place, &verdict));
        }
        Coerce::put(&mut part, "places", Value::Array(lanes));
        // Do not recommend keeping or moving a part on the strength of an unavailable command.
        let advice = if current_supported { self.advice(now, fixed, fits, disk) } else { Value::Null };
        Coerce::put(&mut part, "recommend", advice);
        part
    }

    /// Disk advice requires an actual permitted lane. A separate file must fit beside the reserved memory.
    fn advice(&self, now: Option<PartPlace>, fixed: Option<PartPlace>, fits: bool, disk: bool) -> Value {
        let said = |place: PartPlace, why: &str, params: Value| json!({"place": place.word(), "card": place.card(), "why": why, "params": params});
        if let Some(at) = fixed {
            return said(at, if at == PartPlace::Disk { "diskOnly" } else { "alreadyThere" }, Value::Null);
        }
        match (now, self.fit.get("said").and_then(Value::as_str)) {
            (Some(PartPlace::Disk), _) => said(PartPlace::Disk, "alreadyThere", Value::Null),
            (Some(PartPlace::Ram), Some("fits")) if fits => said(PartPlace::Ram, "alreadyThere", Value::Null),
            (Some(PartPlace::Ram), Some("above")) if disk => {
                self.short_mib().map_or(Value::Null, |short| said(PartPlace::Disk, "ramShort", json!({"shortMiB": short})))
            }
            _ => Value::Null,
        }
    }

    /// The MiB the bound leaves past the need and its room, in the figures the plan's `needVsBound` shows: one difference, read off them.
    /// None where the answer does not carry the three of them — an `above` and a `fits` always do (`CellRamPlan::need_vs_bound`).
    fn spare_mib(&self) -> Option<i64> {
        let figure = |name: &str| self.fit.get(name).and_then(Value::as_i64);
        Some(figure("boundMiB")? - figure("needMiB")? - figure("roomMiB")?)
    }

    /// The MiB the need and its room stand above the bound: the spare, short.
    fn short_mib(&self) -> Option<i64> {
        self.spare_mib().map(|spare| -spare)
    }

    /// Whether the memory holds `bytes` beside the need and its room: not where nobody weighed the part, or the answer carries no spare.
    fn holds(&self, bytes: Option<i64>) -> bool {
        bytes.zip(self.spare_mib()).is_some_and(|(bytes, spare)| bytes <= spare.saturating_mul(Self::MIB))
    }

    /// One lane's verdict, in the verdict's one shape, with the place it is of and the fields a drop there writes.
    fn lane(place: PartPlace, said: &Result<BuildFields, AppError>) -> Value {
        let mut row = Map::new();
        row.insert("place".to_string(), json!(place.word()));
        row.insert("card".to_string(), json!(place.card()));
        row.extend(Verdict::of(said));
        row.insert("fields".to_string(), said.as_ref().map_or(Value::Null, |fields| Value::Object(fields.clone().into_map())));
        Value::Object(row)
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
