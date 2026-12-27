//! The ceiling a cell's own memory scope gets: how much of its machine's memory its assembly may hold before the kernel takes its
//! pages back. The scout of the machine sets it at the start, and the controller says it on the form before the start (issue #183
//! step 3), so the two cannot say different numbers of one cell. The form of a Basalt cell said only what its runner promises and
//! nothing of the ceiling above it: the assembly held 42.4 GiB under the 42.3 GiB its scope had been given and answered twenty times
//! slower for an evening, the form having never said a ceiling exists (issue #183).
//!
//! The ceiling is sized by what the start will hold, part by part (`MemoryNeed`, issue #189): the weights the machine keeps, the
//! cache of the context the cell asks for, the engine's buffers, a draft. Where those parts could not be weighed the ceiling is the
//! promise plus the margin this rule has always carried, which is what the fleet ran under before the parts were counted — and the
//! room above the figure differs by which of the two it is, since a measurement leaves out less than a promise does.
//!
//! The ceiling has one other way of being said: the operator writes it. A cell's `MEMORY_CEILING_GB` is their number, in GiB, and
//! where they wrote it it stands instead of this module's arithmetic — because whatever an operator fixes by hand on the live
//! group the next start erases (issue #192: the Basalt cell of issue #183 was given `MemoryHigh=46G` by hand on the machine and
//! stopped being squeezed; a restart, and the 46G was gone with the name it had, and the rule's own figure sat back in its place).
//! The order is therefore said here and nowhere else: named by the operator, else sized by the need, else the plain share of the
//! machine. Absence is the second and the third of those, and is named as one: an empty field is no number, never a ceiling of nought.
//!
//! A need that lifts the ceiling lifts it only to the boundary the machine draws (`ScopeBound`, issue #203): a lifted scope of
//! 46 GiB stands beside the GitLab and the system services that live in the same memory and answer to no ledger, and a ceiling
//! capped only by the machine's own memory climbs over them towards the machine's own OOM. Two things the boundary must not
//! do, learned from the live read of step A1.1 (issue #203): it must not be drawn against the cell's own footprint — the cell
//! being started is not its own neighbour (`own_scope_mib`) — and a bound under the plain share is the machine saying it
//! cannot take this cell at all, which is a refusal to name (`no_room`), never a quiet scope of the leftover. Whether a need
//! stands under the boundary at all is a fact of its own apart from both (`ScopeBound::weigh`, `NeedFit`, issue #203 step
//! A3): the form says it in words before the start, by the machine's own report; the scout makes that word a refusal (step
//! A3b, `NeedFit::refusal_words`) — the same words, so the machine never refuses by other arithmetic than the form warned by,
//! and never by other words than the scout refused with.
//!
//! A cell whose runner promises nothing has no need to size by, and its scope was the plain share of the whole machine: 80 % of a
//! machine of 62 GB is 49 GB, above the 10 GB a running Basalt left there. An engine that grew past what was free woke the kernel's
//! own OOM killer, which takes the largest process of the machine, not the newest: on 2026-11-30 a start of vLLM and then one of
//! GR00T killed the Basalt beside them twice (issue #316). Such a cell is held to what the machine has free at its start
//! (`ScopeBound::free_mib`) wherever that is less than the plain share, its soft ceiling a tenth below; with less than
//! `FREE_LEAST_MIB` free it is refused (`ScopeSizing::refusal`). Then an engine that grows past what was free dies alone in its
//! own scope. The form cannot warn of that refusal: it is the machine's state at the start, and the form names the need unweighed.

use crate::{MemoryNeed, PromiseRoom};

/// The room of this machine's memory one more of its cells may be given, as its scout measured it: the machine's memory, what
/// already lives in it, and what the machine's other cells have promised. A cell's need is weighed against this (issue #203).
/// The figures belong to the moment the bound is measured, which is the start it bounds — not to the scout's boot (issue #203,
/// step A1.1: a bound drawn at the boot was a bound drawn while the cell's own previous run still held the machine).
#[derive(Debug, Clone, Copy, Default)]
pub struct ScopeBound {
    /// The whole memory of the machine, in MiB; `None` where the machine never reported it, which leaves no ceiling to size.
    pub total_mib: Option<f64>,
    /// What was resident of the machine when these figures were read, in MiB — see `highest_mib` for what counts as resident.
    /// `None`: this was not measured; the bound retreats to the machine itself, the rule as it stood before this one.
    pub residents_mib: Option<f64>,
    /// What the other cells of this scout promised of the machine, in MiB, as the start asks; the sum `MemoryLedger` also refuses by.
    pub promised_mib: f64,
    /// What the previous run of this very cell still held of the machine's memory at the moment of the reading, in MiB — the
    /// charge of its own scope. The cell being started is not its own neighbour: the landmine of step A1.1 was the Basalt cell
    /// of sierra-pc bounded against the 45,5 GiB its own previous run held, and handed a scope of 2,36 GiB to die in. `None`:
    /// there is no previous run holding anything — a first start, or an old run already let go — which is an absence, not a zero.
    pub own_scope_mib: Option<f64>,
    /// The part of `promised_mib` the residents do not hold yet, in MiB: the promises of the other cells of this scout that are
    /// still on their way up (issue #316). The memory the kernel counts as available still holds it, and their loads will take it.
    /// A neighbour that is up holds its pages already, and the residents count them. `None`: nobody counted which neighbours are
    /// on their way up — the form's bound, which sizes no free room — and then no free room is drawn (`free_mib`).
    pub coming_mib: Option<f64>,
}

impl ScopeBound {
    /// The room the boundary always leaves unnamed: what no figure of a start weighs — the kernel's own accounting, pages an
    /// engine touches beyond what it asked for, the growth of a neighbour that promised less than it takes. Two GiB, and the
    /// boundary without it would be a machine sized exactly: one page over and the system, not the cell, pays (issue #203).
    pub const RESERVE_MIB: f64 = 2048.0;

    /// The machine and nothing else: nobody measured who else lives in its memory, no neighbour promised any of it. `of` sizes by
    /// this, which is what the form shows — the form of a cell does not know the cell's neighbours, the scout of its machine does.
    pub fn machine(total_mib: Option<f64>) -> Self {
        Self { total_mib, ..Self::default() }
    }

    /// The machine's memory less what stands resident in it (this cell's own footprint off) and less what its other cells
    /// promised, before the reserve: what the machine can spare for one more cell. An engine that sizes its own tiers from the
    /// machine's free RAM at the start (Basalt's resident experts, issue #203 step A2.1) is sized by this figure — the same
    /// subtraction `highest_mib` draws its bound from, so the need and the bound cannot part over what the machine has.
    /// `None` exactly as `highest_mib`: a machine that never reported its memory, or nobody measured who lives in it.
    pub fn spare_mib(&self) -> Option<f64> {
        Some((self.beside_others_mib()? - self.promised_mib.max(0.0)).max(0.0))
    }

    /// What the machine has free for one more cell that promises nothing (issue #316): its memory less what stands resident in it
    /// (this cell's own footprint off, as `spare_mib` takes it), less what the neighbours still on their way up promised and do not
    /// hold yet (`coming_mib`), less the reserve; never under nought. The neighbours that are up count by their residents alone:
    /// their pages are in the figures already. Counting their promises again, as `highest_mib` does on its narrow way, leaves a
    /// machine that runs Basalt no room for even the smallest engine, and an engine of no promise is held to this figure, not
    /// weighed against it. A neighbour of no promise still on its way up counts nothing here: nobody knows what it will take, and
    /// its own scope holds it to what was free at its own start. Two such starts in one moment can still be given the same free
    /// memory twice. `None` as `spare_mib`, and where nobody counted the neighbours on their way up (`coming_mib`).
    pub fn free_mib(&self) -> Option<f64> {
        Some((self.beside_others_mib()? - self.coming_mib?.max(0.0) - Self::RESERVE_MIB).max(0.0))
    }

    /// The same machine as a promise is weighed against it (`PromiseRoom`): what is free there with this cell's own footprint off, and what
    /// the neighbours promised. `None` as `spare_mib`.
    pub fn promise_room(&self) -> Option<PromiseRoom> {
        Some(PromiseRoom {
            total_mib: self.total_mib?,
            available_mib: self.beside_others_mib()?,
            promised_mib: self.promised_mib.max(0.0),
        })
    }

    /// The machine's memory less what the others hold of it: everything resident but this cell's own previous footprint. `None`: a
    /// machine that never reported its memory, or nobody measured who lives in it.
    fn beside_others_mib(&self) -> Option<f64> {
        let total = self.total_mib.filter(|total| *total > 0.)?;
        let residents = self.residents_mib?;
        // absent-ok: a cell with no previous scope of its own has nothing of its own to take off — an absence, not a zero drawn for it.
        let others = (residents - self.own_scope_mib.unwrap_or(0.0).max(0.0)).max(0.0);
        Some(total - others)
    }

    /// The highest ceiling a lifted scope may reach: the machine's memory, less what stood resident in it, less what the other
    /// cells of this scout promised, less the reserve; never under nought. Residents, not reserved: the kernel counted these
    /// pages occupied, nobody decreed a share. Into the count comes everything that held memory when the read was taken — the
    /// kernel and its services, whatever else the operator runs on the machine (the GitLab of the GPU machine of issue #203
    /// holds 8–11 GiB there), and the cells this scout does not manage. Out of it stays what the promised cells have not taken
    /// yet — those promises subtract below — and what starts after the read, which a promise of the next start will name. Where
    /// the read caught the scout's other cells with pages already in them, their footprint is counted here and their promise
    /// subtracted below as well: the bound errs the narrow way, towards refusing a start, never towards the machine's own OOM.
    /// The one footprint that comes off is this cell's own (`own_scope_mib`): the run being replaced holds memory the new run
    /// will hold again, and counting it as a neighbour's bounded the GPU machine's cell against itself (issue #203, step A1.1).
    pub fn highest_mib(&self) -> Option<f64> {
        Some((self.spare_mib()? - Self::RESERVE_MIB).max(0.0))
    }

    /// A cell's need of this machine's memory weighed against this bound: does the need, with the very room `ScopeCeiling`
    /// would size a scope above it by, stand under the bound? This comparison lives here and nowhere else — neither the
    /// controller nor the page draws a bound or adds a need to it on its own, or a form would one day promise the operator
    /// a fit the scout then refused (issue #203, step A3).
    ///
    /// A bound this rule draws for a fact is the machine's own bound, drawn whole: unlike `of_bound`, which falls back to the
    /// machine alone when nobody read who lives in it, `weigh` says `MachineUnsaid` there — a ceiling may retreat to the old
    /// rule and still hold water, but a claim of fit drawn from half a report is a guess drawn as a figure.
    pub fn weigh(&self, need: &MemoryNeed) -> NeedFit {
        // The figure and the room come from `need_room`, the one function `ScopeCeiling::sized` sizes by too: the need a
        // ceiling is sized by and the need weighed against the bound cannot drift apart, because they are the same call.
        let Some((need_mib, room_mib)) = ScopeCeiling::need_room(need) else {
            return NeedFit::NeedUnweighed;
        };
        self.against(need_mib, room_mib)
    }

    /// The most a run of the cell held (`RunPeak`, #712) with its own margin already in it, weighed against this bound with no room
    /// beside it: the margin is the owner's (5 %, not under 1 GiB), and no ceiling is sized by a peak, so the GiB a ceiling keeps over
    /// a need is not asked of it a second time. The machine's own reserve stays: the bound subtracts it from every start.
    pub fn weigh_peak(&self, peak_mib: f64) -> NeedFit {
        if peak_mib > 0.0 { self.against(peak_mib, 0.0) } else { NeedFit::NeedUnweighed }
    }

    /// The one comparison `weigh` and `weigh_peak` make.
    fn against(&self, need_mib: f64, room_mib: f64) -> NeedFit {
        // absent-ok: a machine that did not say both its figures leaves `highest_mib` silent, and this says so by its own word.
        let Some(bound_mib) = self.highest_mib() else {
            return NeedFit::MachineUnsaid;
        };
        if need_mib + room_mib > bound_mib {
            NeedFit::Above { need_mib, room_mib, bound_mib }
        } else {
            NeedFit::Fits { need_mib, room_mib, bound_mib }
        }
    }
}

/// A cell's need weighed against the bound its machine draws: a state of its own, named whole — never a zero, never silence
/// (issue #203, step A3: the form has to say, before the start, that the need does not stand under the bound of the machine
/// as its last report drew it).
///
/// Two different questions, each named by its own answer: `no_room` on a `ScopeCeiling` says the machine's bound fell under
/// the plain share — the machine cannot hold this cell even the way it holds its defaults; `weigh` answers whether the need
/// and its room stand under the bound at all — `Above` when they do not. They are not each other's negation and must not be
/// blurred: a machine that cannot give the share is also a machine the need will not stand under, and the form has to say
/// which bargain failed (step A1.1's log names the one, step A3's form names the other).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NeedFit {
    /// The need and the room it is sized with stand under the bound: a scope drawn around them is a scope the machine can give.
    Fits {
        /// What the need is sized by, in MiB: the sum of its parts, or the weights alone where a part has no figure.
        need_mib: f64,
        /// The room `ScopeCeiling` leaves above that figure — a measured need's GiB or a promise's two.
        room_mib: f64,
        /// The bound itself, in MiB: the machine's memory, less its residents, promises and reserve.
        bound_mib: f64,
    },
    /// The need and its room do not stand under the bound: a scope drawn to it would clamp the cell, and the shortfall is what
    /// the kernel takes back mid-work. This is the one state that refuses a start (`refusal_words`, issue #203 step A3b): the
    /// form warns in these words before the start, and the scout of the machine answers the start by them before a port is
    /// leased — the form promises no refusal the machine would not keep, and the machine keeps no refusal the form did not say.
    Above {
        /// What the need is sized by, in MiB: the sum of its parts, or the weights alone where a part has no figure.
        need_mib: f64,
        /// The room `ScopeCeiling` leaves above that figure — a measured need's GiB or a promise's two.
        room_mib: f64,
        /// The bound it does not stand under, in MiB: the machine's memory, less its residents, promises and reserve.
        bound_mib: f64,
    },
    /// The machine did not say both figures of itself — its whole memory and what already lives in it: no bound to weigh
    /// against. Absence named, not a bound drawn from half a report.
    MachineUnsaid,
    /// The need was never weighed at all: the runner promises nothing and no part is known. Nothing to weigh — absence named,
    /// not a need of nought that fits any bound.
    NeedUnweighed,
}

impl NeedFit {
    /// The state as an answer names it and as the page reads it: one word per state, the four of them the whole of the answer.
    pub fn word(&self) -> &'static str {
        match self {
            Self::Fits { .. } => "fits",
            Self::Above { .. } => "above",
            Self::MachineUnsaid => "machineUnsaid",
            Self::NeedUnweighed => "needUnweighed",
        }
    }

    /// The words for a start this machine refuses, or `None` for every other state: a fitting need starts, and a weighing
    /// that misses its figures names the absence instead of refusing — a start refused on what nobody measured is the defect
    /// of a zero drawn as a fact, here at the door of the machine (issue #203, step A3b).
    ///
    /// `Above` is the one state that refuses, and it refuses as the form warned: by the same weighing `of_bound` sizes the
    /// scope by, in the same sentence the interim log of step A1.1 said. Not `Above` is not refusal: a need over the plain
    /// share but under the bound is a cell this fleet has always started on a raised scope, and a cell whose need or machine
    /// said nothing starts under the rule it ran under — the absences have their own words for the form to say.
    pub fn refusal_words(&self) -> Option<String> {
        match self {
            Self::Above { need_mib, room_mib, bound_mib } => Some(format!(
                "{} — this start is refused (issue #203)",
                ScopeCeiling::room_words(*need_mib + *room_mib, *bound_mib)
            )),
            Self::Fits { .. } | Self::MachineUnsaid | Self::NeedUnweighed => None,
        }
    }
}

/// The field an operator writes a cell's soft memory ceiling under: GiB, a cell's own setting, read by its name in this one place
/// so the form and the machine never mean two numbers of one word (issue #192). It is no flag of an engine and no setting of a
/// machine: it sizes the scope of one cell, whichever engine that cell runs.
pub const NAMED_HIGH_FIELD: &str = "MEMORY_CEILING_GB";

/// The ceiling of one cell's memory scope, in MiB of its machine's memory.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScopeCeiling {
    /// Where the kernel begins to take the group's pages back while it works.
    pub high_mib: f64,
    /// Where the group stops growing at all.
    pub top_mib: f64,
    /// The soft ceiling the operator named for this cell, in MiB. `None`: nobody named one, and every figure below is this
    /// module's own arithmetic. The two are not the same fact to show an operator: their number is the one they chose, this
    /// module's is the one that moves when this module does (issue #192).
    pub named_high_mib: Option<f64>,
    /// Whether the cell's own need lifted the ceiling above its plain share of the machine.
    pub raised: bool,
    /// What the ceiling was sized from, in MiB: the whole need where its parts are known, its promise alone where they are not —
    /// the weights, and a conversation cache promised beside them (#618).
    /// `None`: nothing was weighed for this cell — a runner that promises nothing, whose named ceiling stands on its own (issue
    /// #192) — and an absence the form says, never a need of nought a ceiling was drawn over.
    pub need_mib: Option<f64>,
    /// The room this left above that figure.
    pub reserve_mib: f64,
    /// Whether `need_mib` is the sum of weighed parts or a runner's promise on its own.
    pub measured: bool,
    /// Whether the machine's bound fell under even the plain soft share this cell's need passed: the machine cannot give this
    /// cell its ordinary share at all. The start of such a shape is refused before it leases a port (step A3b, through the
    /// same weighing, `NeedFit::refusal_words`); this field and `no_room_words` name what a launch still meets when the
    /// machine filled up between that refusal's reading and the spawn — the scope keeps the plain shares, the bargain every
    /// cell of an unweighed need ran under, and the missing room is said out loud, because a quiet scope of what happens to
    /// be left is the death cycle step A1.1 came to break.
    pub no_room: bool,
    /// Whether the ceiling is what the machine had free at the start (`ScopeBound::free_mib`), because nothing was weighed for
    /// the cell and the plain share stood above that figure (issue #316). Then `need_mib` is `None` and `reserve_mib` is what the
    /// machine keeps free.
    pub held_free: bool,
}

impl ScopeCeiling {
    /// The least a cell that promises nothing is given of what the machine has free: less, and it only dies at its ceiling, so
    /// the start is refused instead (issue #316).
    pub const FREE_LEAST_MIB: f64 = 1024.0;
    /// Where the soft ceiling of a cell held to what is free stands, as a share of its hard one: a little below it.
    const FREE_HIGH: f64 = 0.9;
    /// The share of the machine's memory a cell holds before the kernel pushes back.
    const HIGH: f64 = 0.70;
    /// The share of it a cell may not pass.
    const TOP: f64 = 0.80;
    /// Over a need whose parts were all weighed: what the parts still leave out — a recurrent state, the engine's own allocator,
    /// the peak of a step — and no more than that, since the ceiling that squeezed the Basalt cell of issue #189 was short by the
    /// cache alone, and the cache is weighed now.
    const MEASURED_MIB: f64 = 1024.0;
    /// Over a need of weights alone: the margin the fleet has run under since issue #183. It has to cover every part nobody
    /// weighed, which is why it stays the larger of the two; issue #189 is about naming those parts, not about shrinking the
    /// room left for what still has no name.
    const PROMISED_MIB: f64 = 2048.0;

    /// The soft ceiling the operator named for this cell, read off its launch config: `MEMORY_CEILING_GB` of GiB (issue #192).
    /// Empty, nought, or no field at all: nobody named one, and the answer is `None` — an absence, not a ceiling of nought GiB
    /// drawn for the cell, which is the same defect as a share of a machine nobody reported. Why nought reads as none: a scope of
    /// nought GiB is not a limit but a death sentence, so an operator who types 0 means «no number of mine».
    pub fn named_high_mib(config: &serde_json::Map<String, serde_json::Value>) -> Option<f64> {
        let gib = crate::Coerce::float(config.get(NAMED_HIGH_FIELD)?)?;
        (gib > 0.0).then_some(gib * 1024.0)
    }

    /// The ceiling of a cell whose machine holds `total_mib`, sized by what the start will need of it (`MemoryNeed`), bounded
    /// only by that memory: the machine and nothing else, as the form sees it before the scout of the machine says who else
    /// lives there (issue #203 gives the form the boundary too, and then this and `of_bound` answer the same cell one figure).
    ///
    /// The need sits under the soft ceiling by its reserve, so that a cell which keeps what it needed is never pushed by its own
    /// scope. A need above the plain share lifts the soft ceiling to itself and the hard one above that, never past the machine's
    /// memory. `None`: no need to size by, or a machine nobody reported. The scout leaves such a cell the plain percentages, which
    /// need no machine to say them; the form has no ceiling to show, and the share of an unreported machine would be a guess drawn
    /// as a figure. `named_high_mib`: the soft ceiling this cell's operator wrote, in MiB, where they wrote one (issue #192).
    pub fn of(need: &MemoryNeed, total_mib: Option<f64>, named_high_mib: Option<f64>) -> Option<Self> {
        Self::of_bound(need, &ScopeBound::machine(total_mib), named_high_mib)
    }

    /// The ceiling of a cell bounded by its machine as its scout measured it (`ScopeBound`): a need that lifts the ceiling past
    /// the machine's plain shares lifts it no higher than the machine's bound — the memory left when what already lives there and
    /// what the neighbours promised came off it. A need above a bound that still stands above the plain share gets the bound, not
    /// the need: a scope is drawn to what the machine can give; the start that asks past it is the form's to refuse, not a clamp
    /// to be discovered mid-work (issue #203). A bound under the plain share is the other half of that sentence, and it is not a
    /// licence to clamp at whatever is left — `ScopeCeiling::no_room` says so (step A1.1). `None` exactly as `of`, save that a
    /// ceiling its operator named needs no machine to stand (issue #192).
    ///
    /// A cell nothing was weighed for and no operator named a figure for gets the plain shares where the machine has that much
    /// free beside the others, and is held to what is free where it has less (`held_free`, issue #316) — both only where the bound
    /// measured who lives there; `None` where it did not, and the scout writes systemd's own percentages as before.
    pub fn of_bound(need: &MemoryNeed, bound: &ScopeBound, named_high_mib: Option<f64>) -> Option<Self> {
        let total = bound.total_mib.filter(|total| *total > 0.);
        // A cache-only plan participates in admission but has no reservation for the process (#660).
        // Only the scout knows the available memory at launch. The form still shows the planned budget.
        if named_high_mib.is_none()
            && need.needs_free_limit()
            && let Some(free) = bound.free_mib()
        {
            return Some(Self::free(total?, free));
        }
        Self::sized(need, total, bound.highest_mib(), named_high_mib)
    }

    /// The ceiling of a cell of no need on a machine of `total` MiB with `free_mib` free for it (issue #316): the plain shares where
    /// the plain hard share stands under what is free, else the free memory as the hard ceiling and a tenth below it as the soft one,
    /// never above the plain soft share.
    fn free(total: f64, free_mib: f64) -> Self {
        let held = free_mib < total * Self::TOP;
        Self {
            high_mib: if held { (free_mib * Self::FREE_HIGH).min(total * Self::HIGH) } else { total * Self::HIGH },
            top_mib: if held { free_mib } else { total * Self::TOP },
            named_high_mib: None,
            raised: false,
            need_mib: None,
            reserve_mib: ScopeBound::RESERVE_MIB,
            measured: false,
            no_room: false,
            held_free: held,
        }
    }

    /// The words that refuse a start of no need and no operator's figure on a machine with less than `FREE_LEAST_MIB` free for it
    /// (issue #316); `None` for every other start. `ScopeSizing::refusal` says these with the refusal of a need past the bound.
    pub fn free_refusal_words(need: &MemoryNeed, bound: &ScopeBound) -> Option<String> {
        if !need.needs_free_limit() {
            return None;
        }
        let free_mib = bound.free_mib()?;
        (free_mib < Self::FREE_LEAST_MIB).then(|| {
            format!(
                "{}, less than the {:.1} GiB such an engine is given at least — this start is refused (issue #316)",
                Self::free_words(free_mib),
                Self::FREE_LEAST_MIB / 1024.0
            )
        })
    }

    /// The words of a scope held to what the machine has free (`held_free`): the scout's log says them with the scope, so the
    /// operator sees why this cell got less than a share of the machine. `None` for every other ceiling.
    pub fn held_free_words(&self) -> Option<String> {
        self.held_free.then(|| {
            format!(
                "{}: its scope is held to it, not to a share of the whole machine (issue #316)",
                Self::free_words(self.top_mib)
            )
        })
    }

    /// The head sentence of both: what a cell of no promise has of this machine. One sentence with two endings, as `room_words` is.
    fn free_words(free_mib: f64) -> String {
        format!(
            "an engine that promises no memory has {:.1} GiB free on this machine beside what runs there and the cells still loading, {:.1} GiB kept free",
            free_mib / 1024.0,
            ScopeBound::RESERVE_MIB / 1024.0
        )
    }

    /// Whether the scope is written as figures of this much memory rather than in systemd's own shares: the cell's need lifted it,
    /// its operator named it, or it is held to what the machine has free. Each is a number this fleet knows; a plain share is a
    /// number of a machine this rule only heard about, and the two are not written the same way (`MemoryScope::limits`).
    pub fn written_as_figures(&self) -> bool {
        self.raised || self.named_high_mib.is_some() || self.held_free
    }

    /// The words that say whose figure a soft ceiling is, and by them only: the form's answer and the scout's report name the two
    /// states these two words, so the card cannot read one author while the form promised the other (issue #192).
    pub const SAID_BY_OPERATOR: &'static str = "operator";
    /// The ceiling is this module's arithmetic: nobody wrote a number, and it moves when this module does.
    pub const SAID_BY_RULE: &'static str = "rule";

    /// Whose figure this soft ceiling is — the operator's own number, or this module's arithmetic. The card and the form say it
    /// by this word and draw no author of their own (issue #192: an operator who set 46 GiB by hand has to see that the number
    /// on the card is theirs, and one who left the box empty has to see that it is the rule's).
    pub fn high_said(&self) -> &'static str {
        if self.named_high_mib.is_some() { Self::SAID_BY_OPERATOR } else { Self::SAID_BY_RULE }
    }

    /// The figure a ceiling is sized by, and the room it leaves above that figure: the whole need where its parts are known,
    /// the weights alone where they are not, with the room that kind of figure has always carried. `None`: a need that says
    /// nothing — no ceiling to size by it, and nothing to weigh against a bound (`ScopeBound::weigh` says which absence that is).
    /// The one place this figure is drawn: `sized` and `weigh` read the same need of the same cell, and cannot part over it.
    fn need_room(need: &MemoryNeed) -> Option<(f64, f64)> {
        if need.is_empty() {
            return None;
        }
        let (need_mib, room_mib) = match need.total_mib() {
            Some(sum) => (sum, Self::MEASURED_MIB),
            None => (need.lower_bound_mib(), Self::PROMISED_MIB),
        };
        (need_mib > 0.0).then_some((need_mib, room_mib))
    }

    /// The head sentence every refusal says: when a cell's memory is not enough for this machine, said once for all — by the
    /// start the machine refuses (`NeedFit::refusal_words`), by the relaunch it refuses, by the interim log of a launch that
    /// raced the refusal (`no_room_words`). The figures are GiB to one decimal, as every memory figure on the card and in the
    /// log is rounded; each caller passes what is left of the machine — its bound, whole. It stands by the ceiling it bounds:
    /// the two tellings of the missing room are nobody's method alone, and one sentence is the point of them.
    fn room_words(need_mib: f64, left_mib: f64) -> String {
        format!(
            "no room on this machine for a cell that needs {:.1} GiB: what is left of its memory beside residents and promises is {:.1} GiB",
            need_mib / 1024.0,
            left_mib / 1024.0
        )
    }

    /// The words for what this ceiling's `no_room` names, said by the machine's own bound: the interim log of a launch that
    /// raced the refusal — the machine filled up between the start's reading and the spawn, and the scope kept the plain
    /// shares, which are not room for this cell. `None`: this ceiling says no `no_room`, the bound it was drawn by said no
    /// figure, or nothing was weighed to be short of room — there is nothing to say. The head sentence is `room_words`, the same one the refusal of step A3b says, so
    /// the log and the refusal of one machine are one sentence with two endings (issue #203).
    pub fn no_room_words(&self, bound: &ScopeBound) -> Option<String> {
        if !self.no_room {
            return None;
        }
        // `no_room` is the bound falling under the share: without a bound there is nothing that fell under anything.
        let highest = bound.highest_mib()?;
        // absent-ok: `no_room` names the need that passes the share, so a ceiling with nothing weighed has no shortfall to say.
        let need_mib = self.need_mib?;
        Some(format!(
            "{}, under the plain {:.1} GiB share — keeping the plain scope, never a scope of the leftover (issue #203)",
            Self::room_words(need_mib + self.reserve_mib, highest),
            self.high_mib / 1024.0
        ))
    }

    /// The ceiling its operator named: their figure as the soft ceiling, and this module's own bargain above it. `room`: what
    /// the cell's need would have sized the rule's ceiling by, where anything was weighed (issue #192).
    ///
    /// A need that would have lifted the rule's share lifts nothing here, and a need past the named number is not a mistake this
    /// rule corrects: the cell of issue #183 runs well under a ceiling smaller than what it wants, which is exactly why 46 GiB
    /// was written by hand on that machine. `raised` stays false, because nothing was raised — the figure is where the operator
    /// put it.
    ///
    /// The machine's bound does not press the named figure down either. The bound is this module's guess at what a machine can
    /// spare beside its residents and its neighbours' promises; an operator who names a ceiling past it has weighed their machine
    /// and said a number. And what a machine cannot hold at all is the cell's NEED — which the refusal of step A3b weighs before a
    /// port is leased, whatever the ceiling says. Clamping a named figure to this module's guess would be the rule overruling the
    /// very word it exists to be the default of.
    ///
    /// Above the soft ceiling the hard one keeps the bargain it has always kept: the machine's own hard share, or the room this
    /// module leaves over the figure, whichever is greater — so naming a soft ceiling never takes the hard one below where the
    /// rule would have held the cell anyway.
    fn named_high(named: f64, room: Option<(f64, f64)>, measured: bool, total: Option<f64>) -> Self {
        let reserve = room.map_or(Self::PROMISED_MIB, |(_, room)| room);
        // A machine nobody reported has no hard share of its own to keep: over a named figure the room this module leaves is
        // all the hard ceiling stands on — more room than no figure at all would have drawn.
        // absent-ok: that is the absence this default stands for.
        let share = total.map_or(0.0, |total| total * Self::TOP);
        Self {
            high_mib: named,
            top_mib: share.max(named + reserve),
            named_high_mib: Some(named),
            raised: false,
            need_mib: room.map(|(need_mib, _)| need_mib),
            reserve_mib: reserve,
            measured,
            no_room: false,
            held_free: false,
        }
    }

    /// The ceiling itself: the number its operator named where they named one, and this module's arithmetic over a machine of
    /// `total` whose lifted ceiling stops at `highest` where they did not (issue #192).
    fn sized(need: &MemoryNeed, total: Option<f64>, highest: Option<f64>, named_high_mib: Option<f64>) -> Option<Self> {
        let room = Self::need_room(need);
        let measured = need.measured();
        if let Some(named) = named_high_mib.filter(|mib| *mib > 0.) {
            return Some(Self::named_high(named, room, measured, total));
        }
        let (need_mib, reserve) = room?;
        // absent-ok: a ceiling this module sizes is a share of a machine, and a machine nobody reported has no share to take;
        // the scout answers that absence with systemd's own percentages, which need no machine to say them.
        let total = total?;
        // absent-ok: a machine that cannot say what lives in it keeps itself as its own bound, as it did before issue #203.
        let highest = highest.unwrap_or(total);
        let share = total * Self::HIGH;
        let lifted = (need_mib + reserve).max(share);
        if lifted <= share || highest < share {
            // A need under the share keeps the plain shares. So does one above it where the machine drew a bound under the
            // share it gives a cell of no promise at all: it cannot hold this cell even the way it holds its defaults. Clamping
            // the scope to the leftover was the landmine of step A1.1 — the Basalt cell of sierra-pc was handed a 2,36 GiB scope
            // for its 45 GiB of need by the memory its own previous run still held, and every restart died into the same scope.
            // Step A3b refuses such a start at the request, before a port is leased; a launch that reaches this branch raced
            // that reading — the machine filled up in between — and the cell keeps the plain shares while `no_room` says out
            // loud that the machine has no room for it; the scout turns that name into a line of its log (`no_room_words`).
            // Silence would draw the interim bargain as permission.
            return Some(Self {
                high_mib: share,
                top_mib: total * Self::TOP,
                named_high_mib: None,
                raised: false,
                need_mib: Some(need_mib),
                reserve_mib: reserve,
                measured,
                no_room: lifted > share,
                held_free: false,
            });
        }
        // The lifted ceiling climbs to the bound the machine drew, not to what the machine could spare if nothing else lived
        // there (issue #203): a hard ceiling past the bound was the way to take the pages back from the kernel's own work.
        let top = highest.min((total * Self::TOP).max(lifted + reserve));
        Some(Self {
            high_mib: lifted.min(top),
            top_mib: top,
            named_high_mib: None,
            raised: true,
            need_mib: Some(need_mib),
            reserve_mib: reserve,
            measured,
            no_room: false,
            held_free: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{NeedFit, ScopeBound, ScopeCeiling};
    use crate::{MemoryNeed, PromiseRoom};
    use serde_json::{Value, json};

    /// The shares are not exact in binary, so a ceiling is weighed to what the machine's memory comes to in whole MiB.
    fn near(ceiling: Option<ScopeCeiling>, high: f64, top: f64, raised: bool) -> bool {
        ceiling
            .is_some_and(|said| (said.high_mib - high).abs() < 1.0 && (said.top_mib - top).abs() < 1.0 && said.raised == raised)
    }

    /// A need of weights the cache and buffers of which nothing is known: the rule as it was while only a promise existed.
    fn promised(weights: f64) -> MemoryNeed {
        MemoryNeed::promised(weights)
    }

    /// A need whose parts are all weighed, the way a start sends them.
    fn measured(weights: f64, kv: f64, buffers: f64, draft: f64) -> MemoryNeed {
        MemoryNeed {
            weights_mib: weights,
            kv_mib: Some(kv),
            buffers_mib: Some(buffers),
            draft_mib: Some(draft),
            experts_mib: Some(0.),
            placed: false,
            cache_mib: Some(0.),
        }
    }

    /// Issue #618: where a part is unweighed the promise stands in for the sum, and the conversation cache a runner promises beside its
    /// weights is in that promise: the room is kept over both, never over the weights alone. A cache nobody weighed adds nothing.
    #[test]
    fn an_unweighed_need_keeps_its_promised_cache_in_the_figure() {
        let cached = MemoryNeed { cache_mib: Some(6144.), ..promised(2113.) };
        let said = ScopeCeiling::of(&cached, Some(12_288.), None).unwrap();
        assert_eq!(said.need_mib, Some(2113. + 6144.), "the weights and the cache: the promise");
        assert_eq!((said.reserve_mib, said.measured), (2048., false), "with the room a promise carries");
        assert!(near(Some(said), 2113. + 6144. + 2048., 12_288., true), "and they lift the ceiling over a small machine's share");
        assert!(
            near(ScopeCeiling::of(&promised(2113.), Some(12_288.), None), 12_288. * 0.70, 12_288. * 0.80, false),
            "negative: a cache nobody weighed adds nothing, and the weights alone keep the plain share"
        );
    }

    #[test]
    fn a_small_promise_keeps_the_plain_share() {
        // 8 GiB promised on a 64 GiB machine: the share it is given is more than it asks for and more than the promise plus the margin.
        assert!(near(ScopeCeiling::of(&promised(8192.0), Some(65536.0), None), 65536.0 * 0.70, 65536.0 * 0.80, false));
    }

    #[test]
    fn a_promise_above_the_share_lifts_both_ceilings() {
        // 44 GiB on a 64 GiB machine: the soft ceiling goes to the promise and the margin over it, the hard one goes no lower than its own share.
        assert!(near(ScopeCeiling::of(&promised(45056.0), Some(65536.0), None), 47104.0, 65536.0 * 0.80, true));
    }

    #[test]
    fn the_hard_ceiling_never_passes_the_machine() {
        // 60 GiB promised on a 64 GiB machine: the soft ceiling is the promise and the margin, and the hard one has nowhere to go past the memory itself.
        assert!(near(ScopeCeiling::of(&promised(61440.0), Some(65536.0), None), 63488.0, 65536.0, true));
    }

    #[test]
    fn nothing_promised_or_nothing_known_has_no_ceiling() {
        assert_eq!(ScopeCeiling::of(&promised(0.0), Some(65536.0), None), None);
        assert_eq!(ScopeCeiling::of(&MemoryNeed::default(), Some(65536.0), None), None);
        assert_eq!(ScopeCeiling::of(&promised(8192.0), None, None), None);
        assert_eq!(ScopeCeiling::of(&promised(8192.0), Some(0.0), None), None);
    }

    /// The shape of the Basalt cell of issue #189 on a 64 GiB machine: 26.9 GiB of weights stay in memory, its 262144-token window
    /// asks for 17.6 GiB of cache, its batches for 0.6 more. The assembly held more than the ceiling it was given.
    const BASELINE: f64 = 27_545.6;
    const CACHE: f64 = 18_000.0;
    const BUFFERS: f64 = 644.0;
    const MACHINE: f64 = 65_536.0;

    #[test]
    fn a_measured_need_lifts_the_ceiling_over_the_parts_not_the_weights() {
        let said = ScopeCeiling::of(&measured(BASELINE, CACHE, BUFFERS, 0.0), Some(MACHINE), None).unwrap();
        assert!(said.raised, "the parts together are above the plain share of the machine, and lift it");
        assert!(said.measured, "every part was weighed");
        assert!((said.high_mib - 47_213.6).abs() < 1.0, "the soft ceiling stands a GiB over the sum of the parts");
        assert!(said.high_mib <= MACHINE * 0.80, "and the machine's own hard share bounds it");
        assert_eq!(said.reserve_mib, 1024.0, "a measured need is left the small room");

        // The same cell sized by its promise alone — the rule this is: the weights sit under the plain share, so the scope was the
        // plain share, and the cache the cell went on to hold had nowhere to go. That is the squeeze of issue #189.
        let promise = ScopeCeiling::of(&promised(BASELINE), Some(MACHINE), None).unwrap();
        assert!(!promise.raised, "the promise alone never lifted the ceiling");
        assert!(promise.high_mib < BASELINE + CACHE + BUFFERS, "and the cell held more than the ceiling it was given");
    }

    #[test]
    fn an_unweighed_part_keeps_the_old_room_and_the_old_ceiling() {
        // The same weights on a 32 GiB machine, where the promise alone is above the share: the fixed margin the fleet has run
        // under since issue #183, and the ceiling does not pretend to have measured what it did not.
        let weights = ScopeCeiling::of(&promised(BASELINE), Some(32_768.0), None).unwrap();
        assert!(weights.raised);
        assert!(!weights.measured);
        assert_eq!(weights.reserve_mib, 2048.0);
        assert!((weights.high_mib - 29_593.6).abs() < 1.0, "the promise plus the margin it has always carried");

        // The same machine, with the parts weighed: the cell's need is past its memory, and the ceiling says so instead of
        // leaving the kernel to take the pages back.
        let need = ScopeCeiling::of(&measured(BASELINE, CACHE, BUFFERS, 0.0), Some(32_768.0), None).unwrap();
        assert!(need.measured);
        assert_eq!(need.reserve_mib, 1024.0);
        assert!(need.high_mib > 32_768.0 * 0.80, "a need past the machine lifts the hard ceiling off its share");
        assert!(need.high_mib <= 32_768.0, "and the machine's memory is still the bound");
    }

    /// The machine of issue #203: 64 GiB, 8 of them held by programs that answer to no ledger, one neighbour of the scout holding
    /// its 8 GiB promise. The bound is 64 − 8 − 8 − 2 = 46 GiB; the cell's need of 45 GiB and its room climb over the machine's
    /// own shares and are stopped at the bound, not at the machine.
    const RESIDENTS: f64 = 8_192.0;
    const NEIGHBOURS: f64 = 8_192.0;
    const BOUND: f64 = MACHINE - RESIDENTS - NEIGHBOURS - 2_048.0;

    fn bound(residents: Option<f64>, promised_mib: f64) -> ScopeBound {
        ScopeBound { total_mib: Some(MACHINE), residents_mib: residents, promised_mib, own_scope_mib: None, coming_mib: None }
    }

    #[test]
    fn a_measured_need_lifts_the_scope_past_the_shares_and_stops_at_the_bound() {
        // A cell of 44.5 GiB weighed to the last byte beside the residents and a neighbour: the need and its GiB stand under the
        // bound and keep their room; the hard ceiling stands at the bound, below the machine's own 80 % that lifted it otherwise.
        let said =
            ScopeCeiling::of_bound(&measured(40_960.0, 4_096.0, 512.0, 0.0), &bound(Some(RESIDENTS), NEIGHBOURS), None).unwrap();
        assert!(said.raised, "a measured need lifts the ceiling above the machine's shares");
        assert!((said.high_mib - 46_592.0).abs() < 1.0, "the sum of the parts and the GiB over them, which is under the bound");
        assert!((said.top_mib - BOUND).abs() < 1.0, "the hard ceiling stops where the machine's residents and promises say");
        assert!(said.top_mib < MACHINE * 0.80, "which here is below the machine's own share of the hard ceiling");
        assert!(said.high_mib <= said.top_mib, "and the soft one is never pushed past the hard");
    }

    #[test]
    fn a_need_past_the_bound_gets_the_bound_and_not_the_need() {
        // 52 GiB of measured need: the start of it is what the form will one day refuse (issue #203 step A3); the scope it is
        // given today is the bound, so the machine's own work still has its memory while the cell runs short of its own.
        let said = ScopeCeiling::of_bound(&measured(34_000.0, 18_000.0, 1_000.0, 0.0), &bound(Some(RESIDENTS), NEIGHBOURS), None)
            .unwrap();
        assert!(said.raised);
        assert!((said.high_mib - BOUND).abs() < 1.0, "both ceilings stand at the bound");
        assert!((said.top_mib - BOUND).abs() < 1.0);
        assert!(
            Some(said.need_mib.unwrap() + said.reserve_mib) > Some(BOUND),
            "the need and its room are past the bound: the scope was clamped, not spared"
        );
    }

    #[test]
    fn the_bound_takes_the_machines_own_memory_the_residents_the_promises_and_the_reserve() {
        // The bound is that formula and nothing else: take any term out and these figures move, which is what the negatives check.
        let said = ScopeCeiling::of_bound(&measured(34_000.0, 18_000.0, 1_000.0, 0.0), &bound(Some(RESIDENTS), NEIGHBOURS), None)
            .unwrap();
        assert!((MACHINE - RESIDENTS - NEIGHBOURS - 2_048.0 - said.top_mib).abs() < 1.0);
        // A neighbour of 100 MiB more pulls the bound — and this ceiling — down by its whole 100 MiB, while the bound stands
        // above the plain share and the ceiling has a room to be clamped to.
        let wider = ScopeCeiling::of_bound(
            &measured(34_000.0, 18_000.0, 1_000.0, 0.0),
            &bound(Some(RESIDENTS), NEIGHBOURS + 100.0),
            None,
        )
        .unwrap();
        assert!((wider.top_mib - (BOUND - 100.0)).abs() < 1.0, "what a neighbour promised is off every neighbour's room");
        // And a neighbour big enough to pull the bound under the plain share (here to 43 GiB, under 44,8) crosses the line
        // step A1.1 drew: that is the machine saying it cannot give this cell even its share — the plain shares stand and
        // the missing room is named (`no_room`), never quietly clamped to what the neighbours left.
        let crossed = ScopeCeiling::of_bound(
            &measured(34_000.0, 18_000.0, 1_000.0, 0.0),
            &bound(Some(RESIDENTS), NEIGHBOURS + 4_096.0),
            None,
        )
        .unwrap();
        assert!(crossed.no_room, "the bound fell under the share this need passes");
        assert!((crossed.top_mib - MACHINE * 0.80).abs() < 1.0, "the plain shares, not a scope of the leftover");
    }

    #[test]
    fn a_need_under_the_plain_share_ignores_the_bound_and_keeps_70_and_80() {
        // The promise of a small cell is not lifted by the rule, and the bound of the machine does not press it down either:
        // the owner's «70/80 остаются default для клеток без обещания» stands as systemd's own words.
        assert!(
            near(
                ScopeCeiling::of_bound(&promised(8192.0), &bound(Some(RESIDENTS), NEIGHBOURS), None),
                MACHINE * 0.70,
                MACHINE * 0.80,
                false
            ),
            "the plain shares, exactly as the machine alone would give them"
        );
    }

    #[test]
    fn residents_and_promises_of_nothing_is_the_machine_rule() {
        // Nothing measured of the residents, nobody promised: the bound says «take 2 GiB off the machine», and a machine that
        // cannot say its residents keeps itself as the bound — the absence is faced by the old rule, not drawn as zero.
        let old = ScopeCeiling::of(&measured(BASELINE, CACHE, BUFFERS, 0.0), Some(MACHINE), None).unwrap();
        let unknown = ScopeCeiling::of_bound(&measured(BASELINE, CACHE, BUFFERS, 0.0), &bound(None, 0.0), None).unwrap();
        assert_eq!(old, unknown, "the machine alone is the bound the rule had before this one");
    }

    #[test]
    fn the_bound_never_passes_below_what_it_left() {
        // A machine fully spoken for: the bound is nought, and the lifted ceiling stands at nought — an impossible scope, said
        // plainly, which the refusal of issue #203 step A3 will come to replace before the port is even leased.
        assert_eq!(bound(Some(RESIDENTS), 60_000.0).highest_mib(), Some(0.0));
        // A machine that never reported its memory has no bound to draw, as it has no ceiling to size.
        assert_eq!(ScopeBound::machine(None).highest_mib(), None);
        assert_eq!(ScopeCeiling::of_bound(&promised(8192.0), &ScopeBound::default(), None), None);
    }

    /// Issue #203 step A3: the fact the form reads — the need weighed against the bound, not a second subtraction drawn
    /// beside it. The same machine, the same need `of_bound` sizes a ceiling by: the cell of 44.5 GiB stands under the bound
    /// and the fact says `Fits`; the #189 cell summed over its parts stands past it and the fact says `Above` — the start
    /// the form warns about today and the scout refuses before leasing the port (step A3b).
    #[test]
    fn a_need_is_weighed_against_the_bound_it_must_stand_under() {
        let said = bound(Some(RESIDENTS), NEIGHBOURS).weigh(&measured(40_960.0, 4_096.0, 512.0, 0.0));
        assert!(
            matches!(said, NeedFit::Fits { need_mib, room_mib, bound_mib }
                if (need_mib + room_mib - 46_592.0).abs() < 1.0 && (bound_mib - BOUND).abs() < 1.0),
            "the need and its GiB stand under the bound the residents and promises draw"
        );
        let said = bound(Some(RESIDENTS), NEIGHBOURS).weigh(&measured(34_000.0, 18_000.0, 1_000.0, 0.0));
        assert!(
            matches!(said, NeedFit::Above { need_mib, room_mib, bound_mib }
                if (need_mib + room_mib - 54_024.0).abs() < 1.0 && (bound_mib - BOUND).abs() < 1.0),
            "52.8 GiB of need and room past a 46 GiB bound: the clamp is said, not hidden in the ceiling"
        );
        // The fact is the same call `of_bound` sizes by: the ceiling is clamped exactly where the fact says Above.
        let clamped =
            ScopeCeiling::of_bound(&measured(34_000.0, 18_000.0, 1_000.0, 0.0), &bound(Some(RESIDENTS), NEIGHBOURS), None)
                .unwrap();
        assert!((clamped.high_mib - BOUND).abs() < 1.0, "the scope stands at the bound, under the need");
        assert!(clamped.need_mib.unwrap() + clamped.reserve_mib > clamped.high_mib, "which is what the fact's word says");
    }

    /// A promise that is only a promise is weighed by the weights and the room a promise carries — the same figure the
    /// ceiling is sized by, because it is the same function. And a need under the machine's plain share has a fact too:
    /// the fit is not only a question about cells that lift their scope.
    #[test]
    fn a_promise_alone_is_weighed_as_the_ceiling_is_sized() {
        // weights + 2 GiB exactly to the bound: `>` and nothing more — at the bound, it stands.
        let at = bound(Some(RESIDENTS), NEIGHBOURS).weigh(&promised(BOUND - 2_048.0));
        assert!(matches!(at, NeedFit::Fits { .. }));
        let past = bound(Some(RESIDENTS), NEIGHBOURS).weigh(&promised(BOUND - 2_048.0 + 1.0));
        assert!(matches!(past, NeedFit::Above { .. }), "one MiB over the bound and the answer changes — the comparison is one");
        let small = bound(Some(RESIDENTS), NEIGHBOURS).weigh(&promised(8_192.0));
        assert!(
            matches!(small, NeedFit::Fits { .. }),
            "a cell that never lifts its scope still fits, and that is a fact of its own"
        );
    }

    /// A peak (#712) is weighed by the bound the need is, and asked for no room beside it: it has its margin in it, and the reserve
    /// the machine keeps for itself is the bound's, the same for every start.
    #[test]
    fn a_peak_is_weighed_by_the_same_bound_with_no_room_over_it() {
        let machine = bound(Some(RESIDENTS), NEIGHBOURS);
        assert!(
            matches!(machine.weigh_peak(BOUND), NeedFit::Fits { need_mib, room_mib, bound_mib }
                if need_mib == BOUND && room_mib == 0.0 && (bound_mib - BOUND).abs() < 1.0),
            "at the bound it stands, with nothing added over the figure"
        );
        assert!(matches!(machine.weigh_peak(BOUND + 1.0), NeedFit::Above { .. }), "one MiB over it and the answer changes");
        assert!(
            matches!(machine.weigh(&measured(BOUND - 512.0, 0.0, 0.0, 0.0)), NeedFit::Above { .. }),
            "negative: a need of the same figure keeps its GiB of room, and is above where the peak stands"
        );
        assert_eq!(ScopeBound::machine(None).weigh_peak(8_192.0), NeedFit::MachineUnsaid, "a machine that said nothing is named");
        assert_eq!(machine.weigh_peak(0.0), NeedFit::NeedUnweighed, "a peak of nothing weighs nothing");
    }

    /// Both absences the answer may name, and the words it names them in. A machine that told its memory but not who lives
    /// in it has no bound for a fact — unlike `of_bound`, which may fall back to the machine alone, a claim of fit drawn from
    /// half a report would be a guess drawn as a figure. And a need nobody weighed is named apart from a machine that said
    /// nothing, so the form can say which of the two stands.
    #[test]
    fn a_weighing_without_its_inputs_is_named_and_never_guessed() {
        // The machine told its whole memory; nobody read who lives in it: no bound, no fact — and never a `Fits` drawn from the fallback.
        let unread = ScopeBound {
            total_mib: Some(MACHINE),
            residents_mib: None,
            promised_mib: 0.0,
            own_scope_mib: None,
            coming_mib: None,
        };
        assert_eq!(unread.weigh(&measured(34_000.0, 18_000.0, 1_000.0, 0.0)), NeedFit::MachineUnsaid);
        assert_eq!(ScopeBound::machine(None).weigh(&promised(8_192.0)), NeedFit::MachineUnsaid);
        // A need with no figure in it has nothing to weigh, machine or no machine: the need's absence is named first.
        assert_eq!(bound(Some(RESIDENTS), NEIGHBOURS).weigh(&MemoryNeed::default()), NeedFit::NeedUnweighed);
        assert_eq!(bound(Some(RESIDENTS), NEIGHBOURS).weigh(&promised(0.0)), NeedFit::NeedUnweighed);
        assert_eq!(ScopeBound::default().weigh(&MemoryNeed::default()), NeedFit::NeedUnweighed);
        // The four words are the wire: the page reads exactly these and nothing it invents.
        assert_eq!(NeedFit::Above { need_mib: 1.0, room_mib: 2.0, bound_mib: 0.5 }.word(), "above");
        assert_eq!(NeedFit::Fits { need_mib: 1.0, room_mib: 2.0, bound_mib: 4.0 }.word(), "fits");
        assert_eq!(NeedFit::MachineUnsaid.word(), "machineUnsaid");
        assert_eq!(NeedFit::NeedUnweighed.word(), "needUnweighed");
    }

    /// What step A1.1 named and what step A3 names are two cases with two names, never one blurred into the other. Where the
    /// bound fell under the plain share, the scope keeps the share (`no_room`, `raised` false) and the fact that the need does
    /// not stand under the bound is said apart (`Above`); where the bound stands over the share and the need past the bound,
    /// there is no `no_room` at all — the scope is lifted and clamped, and only the fact names the shortfall.
    #[test]
    fn no_room_and_above_are_two_names_and_not_one() {
        // A 64 GiB machine whose residents leave a bound of 10 GiB: under the plain 44,8 share, and the need wants 53.
        let starved = bound(Some(MACHINE - 10_000.0 - 2_048.0), 0.0);
        let need = measured(34_000.0, 18_000.0, 1_000.0, 0.0);
        let said = ScopeCeiling::of_bound(&need, &starved, None).unwrap();
        assert!(said.no_room, "the machine cannot hold even the default way of holding this cell");
        assert!(!said.raised, "and the scope it is given is not a lifted one");
        assert!(
            matches!(starved.weigh(&need), NeedFit::Above { .. }),
            "the need past this bound is a second fact, named apart from the missing room"
        );
        // The bound over the plain share, the need past the bound: the scope was lifted and clamped, and no `no_room` stands.
        let roomy = bound(Some(RESIDENTS), NEIGHBOURS);
        let said = ScopeCeiling::of_bound(&need, &roomy, None).unwrap();
        assert!(said.raised && !said.no_room, "the machine can hold the cell the default way; only the whole need does not fit");
        assert!(matches!(roomy.weigh(&need), NeedFit::Above { .. }));
    }

    #[test]
    fn the_reserve_is_named_on_the_machine_and_not_in_the_need() {
        // Two needs that weigh the same, one measured to the last byte and one all of weights: both are stopped at the same
        // bound, whose 2 GiB reserve belongs to the machine and is the same bargain whatever the need was sized from.
        let whole =
            ScopeCeiling::of_bound(&measured(34_000.0, 18_000.0, 1_000.0, 0.0), &bound(Some(RESIDENTS), NEIGHBOURS), None)
                .unwrap();
        let promise = ScopeCeiling::of_bound(&promised(52_000.0), &bound(Some(RESIDENTS), NEIGHBOURS), None).unwrap();
        assert!((whole.top_mib - BOUND).abs() < 1.0);
        assert!((promise.top_mib - BOUND).abs() < 1.0, "a lifted promise is bounded as a measured need is");
    }

    /// Step A3b: the weighing turns into a refusal by the one state that outranks the rest — `Above`. A fitting need gets no
    /// refusal, and neither do the two absences: what is missing is named for the form to say, never drawn as a reason to refuse.
    #[test]
    fn only_above_refuses_and_the_absences_are_never_refused() {
        let need = measured(34_000.0, 18_000.0, 1_000.0, 0.0);
        // The #189 cell beside the residents and the neighbour's promise: the need and its room do not stand under the bound —
        // this is the start the machine now refuses, in words naming both figures that do not meet.
        let words = bound(Some(RESIDENTS), NEIGHBOURS).weigh(&need).refusal_words().unwrap();
        assert!(words.contains("no room on this machine"), "{words}");
        assert!(words.contains("52.8 GiB"), "the need beside its room: {words}");
        assert!(words.contains("46.0 GiB"), "the bound it does not stand under: {words}");
        assert!(words.contains("this start is refused"), "said as what it is, not a warning to read around: {words}");
        assert!(words.contains("issue #203"), "and named by the issue that made it: {words}");
        // A need that stands under the bound starts, and says nothing: the refusal is not a shape every scope wears.
        assert_eq!(bound(Some(RESIDENTS), NEIGHBOURS).weigh(&measured(40_960.0, 4_096.0, 512.0, 0.0)).refusal_words(), None);
        // And the absences start by the rule they always ran under — refused on what nobody measured would be the zero of the
        // defect, standing in the door of the machine.
        assert_eq!(
            ScopeBound::machine(None).weigh(&need).refusal_words(),
            None,
            "a machine that said no residents is not a refusal"
        );
        assert_eq!(
            bound(Some(RESIDENTS), NEIGHBOURS).weigh(&MemoryNeed::default()).refusal_words(),
            None,
            "an unweighed need is not a refusal"
        );
    }

    /// The refusal of A3b and the interim log of A1.1 are one sentence with two endings: the head that names the two figures
    /// that do not meet is the same words for both, drawn by the one `room_words` — or one machine would one day refuse in
    /// other words than its own log warned in.
    #[test]
    fn the_refusal_and_the_interim_log_share_one_head_sentence() {
        // A 64 GiB machine whose residents leave a bound of 10 GiB: the need wants 53, and every telling says 52.8 and 9.8.
        let starved = bound(Some(MACHINE - 10_000.0 - 2_048.0), 0.0);
        let need = measured(34_000.0, 18_000.0, 1_000.0, 0.0);
        let refused = starved.weigh(&need).refusal_words().unwrap();
        let interim = ScopeCeiling::of_bound(&need, &starved, None).unwrap().no_room_words(&starved).unwrap();
        let head = refused.split(" — ").next().unwrap_or_default();
        assert!(interim.starts_with(head), "the same head sentence, said by both: {interim}");
        // `no_room_words` belongs to the missing room alone: a lifted-and-clamped ceiling, and a machine with room, say nothing.
        let clamped = ScopeCeiling::of_bound(&need, &bound(Some(RESIDENTS), NEIGHBOURS), None).unwrap();
        assert!(clamped.raised && !clamped.no_room);
        assert_eq!(
            clamped.no_room_words(&bound(Some(RESIDENTS), NEIGHBOURS)),
            None,
            "negative: the bound stands over the share — the scope was clamped, and only `weigh` has a word there"
        );
        // A bound nobody drew has nothing that fell under anything: the absence is named, and stays unsaid here.
        assert_eq!(
            ScopeCeiling::of(&need, Some(MACHINE), None).unwrap().no_room_words(&ScopeBound::machine(Some(MACHINE))),
            None
        );
    }

    /// The live figures of sierra-pc from step A1.1's note: 60,46 GiB whole and 4,36 free — 57 446 MiB resident, and of those
    /// the Basalt cell being restarted holds 46 592 MiB (45,5 GiB) in its own scope. The bound of A1 read those 45,5 GiB as a
    /// neighbour's: 61 911 − 57 446 − 0 − 2 048 = 2 417 MiB — 2,36 GiB, under the cell's own need, the death cycle of a restart
    /// confined to a scope of two gigabytes. With the cell's own footprint off the residents, the bound is 49 009 MiB (≈47,9 GiB).
    const SIERRA_TOTAL: f64 = 61_911.0;
    const SIERRA_RESIDENTS: f64 = 57_446.0;
    const SIERRA_OWN_SCOPE: f64 = 46_592.0;

    /// The cell being started is not its own neighbour (step A1.1): its previous run's scope comes off the residents,
    /// and the #189 cell — the shape this whole line of issues is about — fits again.
    #[test]
    fn the_cell_being_started_is_no_neighbour_of_itself() {
        let sierra = |own: Option<f64>| ScopeBound {
            total_mib: Some(SIERRA_TOTAL),
            residents_mib: Some(SIERRA_RESIDENTS),
            promised_mib: 0.0,
            own_scope_mib: own,
            coming_mib: None,
        };
        // The landmine itself, drawn here so it cannot come back unnamed: with the cell's own 45,5 GiB counted among the
        // neighbours, the bound is 2,36 GiB — a scope to die into, not to work in.
        assert!((sierra(None).highest_mib().unwrap() - 2_417.0).abs() < 1.0, "negative: this is the figure A1.1 came to break");
        // The same machine read honestly, with the cell's own scope off the residents: 47,9 GiB, not the leftover.
        assert!((sierra(Some(SIERRA_OWN_SCOPE)).highest_mib().unwrap() - 49_009.0).abs() < 1.0);
        // And the #189 cell of ~45 GiB needs no clamping there: the scope lifts to the sum of its parts and their room, and
        // the hard ceiling stands above it, not under the need.
        let said =
            ScopeCeiling::of_bound(&measured(BASELINE, CACHE, BUFFERS, 0.0), &sierra(Some(SIERRA_OWN_SCOPE)), None).unwrap();
        assert!(said.raised, "the need is above the plain share and lifts the ceiling");
        assert!(!said.no_room, "with the cell's own memory off the residents this machine has room for this cell");
        assert!((said.high_mib - 47_213.6).abs() < 1.0, "the soft ceiling stands a GiB over the parts, not at the leftover");
        assert!(said.high_mib < said.top_mib, "and the cell is not squeezed by its own scope the minute it loads");
    }

    /// A footprint no one counted among the residents — a scope read bigger than the machine's own residents figures, two
    /// readings one moment apart — is taken at the word of each: what is left to subtract is never less than nothing.
    #[test]
    fn an_own_scope_beyond_the_residents_leaves_no_negative_room() {
        let said = ScopeBound {
            total_mib: Some(MACHINE),
            residents_mib: Some(8_192.0),
            promised_mib: 0.0,
            own_scope_mib: Some(16_384.0),
            coming_mib: None,
        };
        assert!((said.highest_mib().unwrap() - (MACHINE - 2_048.0)).abs() < 1.0);
    }

    /// The other half of step A1.1: a bound under the plain share is the machine saying it cannot take this cell even as it
    /// takes its defaults. That is step A3's refusal to make — until it comes, the scope keeps the plain shares, and the case
    /// is named (`no_room`), not quietly clamped to whatever happens to be left.
    #[test]
    fn a_machine_that_cannot_give_even_the_plain_share_is_named_and_not_quietly_clamped() {
        // A 64 GiB machine whose residents leave a bound of 10 GiB: under the plain 44,8 GiB share, and the need wants 53.
        let said = ScopeCeiling::of_bound(
            &measured(34_000.0, 18_000.0, 1_000.0, 0.0),
            &bound(Some(MACHINE - 10_000.0 - 2_048.0), 0.0),
            None,
        )
        .unwrap();
        assert!(said.no_room, "the bound of the machine fell under the share this need passes");
        assert!(!said.raised, "a scope the machine cannot give is not a lifted scope");
        assert!((said.high_mib - MACHINE * 0.70).abs() < 1.0, "the plain shares, the bargain a default cell gets");
        assert!((said.top_mib - MACHINE * 0.80).abs() < 1.0);
        assert!(said.high_mib > 10_240.0, "never a scope of the 10 GiB that happened to be left");
    }

    /// And the name is said only where there is something to say: a need under the share asks nothing a default cell has not
    /// always asked, and a bound under the share is no unmet lift.
    #[test]
    fn a_need_under_the_share_never_says_the_machine_has_no_room() {
        let said = ScopeCeiling::of_bound(&promised(8_192.0), &bound(Some(MACHINE - 10_000.0 - 2_048.0), 0.0), None).unwrap();
        assert!(!said.raised);
        assert!(!said.no_room, "negative: nothing was lifted, so nothing was left past what the machine can give");
    }

    /// Issue #192, the whole point of the field: the number the operator wrote IS the soft ceiling. The live shape of it is the
    /// Basalt cell of issue #183 — its parts sum past its share, so the rule lifts its own ceiling to just under 46,1 GiB, and
    /// the operator who wrote 46 wants 46 and not the rule's near miss.
    #[test]
    fn a_ceiling_the_operator_named_stands_where_they_put_it() {
        let said = ScopeCeiling::of(&measured(BASELINE, CACHE, BUFFERS, 0.0), Some(MACHINE), Some(46.0 * 1024.0)).unwrap();
        assert_eq!(said.high_mib, 47_104.0, "46 GiB of theirs, not the rule's figure beside it");
        assert_eq!(said.named_high_mib, Some(47_104.0), "and said as theirs, so the card can tell where the ceiling came from");
        assert!(!said.raised, "nothing was lifted: the figure is where they wrote it");
        assert!(said.written_as_figures(), "a named ceiling is a number, never systemd's 70% of a machine");
        assert!(
            (said.top_mib - MACHINE * 0.80).abs() < 1.0,
            "the hard ceiling keeps the machine's own hard share, which stands above"
        );
        assert!(
            (said.need_mib.unwrap() - (BASELINE + CACHE + BUFFERS)).abs() < 1.0,
            "and what the cell will hold is said beside it"
        );
        // The same cell with nobody's number: every figure of it is the rule's own, and it says so by naming no author.
        let rule = ScopeCeiling::of(&measured(BASELINE, CACHE, BUFFERS, 0.0), Some(MACHINE), None).unwrap();
        assert_eq!(rule.named_high_mib, None, "negative: no name, no named ceiling");
        assert!((rule.high_mib - 47_213.6).abs() < 1.0, "and that is the figure the operator's 46 replaced");
    }

    /// A named ceiling under what the cell will hold is not a mistake this module corrects. The cell of issue #183 runs well under
    /// a ceiling smaller than its need — that is why 46 GiB was written by hand on it at all — and a rule that quietly lifted the
    /// number back would be the defect of #192 wearing a friendly face.
    #[test]
    fn a_named_ceiling_under_the_need_is_kept_and_not_lifted_by_the_need() {
        let need = measured(34_000.0, 18_000.0, 1_000.0, 0.0); // 51,5 GiB of need, weighed to the last part.
        let said = ScopeCeiling::of_bound(&need, &bound(Some(RESIDENTS), NEIGHBOURS), Some(20.0 * 1024.0)).unwrap();
        assert_eq!(said.high_mib, 20_480.0, "the need does not push the operator's number up");
        assert!(said.high_mib < said.top_mib, "and the hard ceiling stands above it: a named soft ceiling is not a clamp");
        assert!(
            !said.no_room,
            "the bound is this module's guess at the machine; an operator's number is not weighed against it here"
        );
        // The same machine and need without the number: the rule sizes 46 GiB and calls the shape `no_room`-free but clamped —
        // a different bargain, which is exactly the difference the card has to show.
        let rule = ScopeCeiling::of_bound(&need, &bound(Some(RESIDENTS), NEIGHBOURS), None).unwrap();
        assert!(
            rule.raised && (rule.high_mib - BOUND).abs() < 1.0,
            "the rule clamps to the bound where the operator named a figure"
        );
    }

    /// A named soft ceiling never leaves the hard one under it: the hard one is the greater of the machine's own hard share and
    /// the room this module has always left over the figure it sizes by.
    #[test]
    fn a_named_ceiling_leaves_the_hard_ceiling_the_room_it_always_left() {
        // 60 GiB named on a 64 GiB machine: the machine's hard share (51,2) stands under it, so the room over the figure rules.
        let said = ScopeCeiling::of(&promised(8_192.0), Some(MACHINE), Some(60.0 * 1024.0)).unwrap();
        assert!((said.top_mib - (61_440.0 + 2_048.0)).abs() < 1.0, "2 GiB over the named figure, the room a promise carries");
        assert!(said.top_mib > said.high_mib, "and never the soft ceiling standing on the hard one");
    }

    /// `MEMORY_CEILING_GB` is read here and nowhere else, and its absences are absences: no field, an empty box, a typed nought and
    /// a word that is not a figure all mean «no number of mine» — never a ceiling of nought GiB drawn for the cell (issue #192).
    #[test]
    fn a_ceiling_nobody_named_is_not_a_ceiling_of_nought() {
        let read = |config: Value| ScopeCeiling::named_high_mib(config.as_object().unwrap());
        assert_eq!(read(json!({})), None, "no field at all: the cell says nothing of its ceiling");
        assert_eq!(read(json!({"MEMORY_CEILING_GB": ""})), None, "the box left empty by the operator");
        assert_eq!(read(json!({"MEMORY_CEILING_GB": "0"})), None, "a nought typed by hand means none, not a scope of nought GiB");
        assert_eq!(read(json!({"MEMORY_CEILING_GB": "wide"})), None, "negative: what does not read is not a ceiling");
        assert_eq!(read(json!({"MEMORY_CEILING_GB": "-5"})), None, "negative: nor is a ceiling under nought");
        assert_eq!(read(json!({"MEMORY_CEILING_GB": "46"})), Some(47_104.0), "GiB as the form writes it: words on the wire");
        assert_eq!(read(json!({"MEMORY_CEILING_GB": 46})), Some(47_104.0), "and as a number, which a start may carry");
    }

    /// A named ceiling needs neither a weighed need nor a reported machine: the cell of a runner that promises nothing of itself
    /// had the plain shares because nothing could be sized, and for such a cell «тем более нужен способ сказать число» (issue
    /// #192) — a command cell, a whisper cell, a Basalt cell of no read pack table.
    #[test]
    fn a_named_ceiling_stands_without_a_weighed_need_or_a_reported_machine() {
        let said = ScopeCeiling::of(&MemoryNeed::default(), None, Some(12.0 * 1024.0)).unwrap();
        assert_eq!(said.high_mib, 12_288.0, "a machine nobody reported, a need nobody weighed — and the number stands");
        assert_eq!(said.need_mib, None, "negative: nothing was weighed, and no need of nought is drawn beside the number");
        // 2 GiB, the room this module carries over a figure it could not weigh (`PROMISED_MIB`), is all the hard ceiling has to
        // stand on once the machine said nothing of itself.
        assert!((said.top_mib - (12_288.0 + 2_048.0)).abs() < 1.0);
        // The rule alone, on the same shape, sizes nothing at all: that is the absence the operator's number takes the place of.
        assert_eq!(ScopeCeiling::of(&MemoryNeed::default(), None, None), None);
        // A plain share of a reported machine is not written as figures; a named ceiling is, however small the cell.
        assert!(!ScopeCeiling::of(&promised(8_192.0), Some(MACHINE), None).unwrap().written_as_figures());
        assert!(ScopeCeiling::of(&promised(8_192.0), Some(MACHINE), Some(8.0 * 1024.0)).unwrap().written_as_figures());
    }

    /// The machine of issue #316, sierra-pc on 2026-11-30: 61 916 MiB, 52 089 of them resident with the Basalt that holds most of
    /// them, its promise of 40 243 MiB in its pages already, nobody still loading.
    const SIERRA_316_TOTAL: f64 = 61_916.0;
    const SIERRA_316_RESIDENTS: f64 = 52_089.0;
    const BASALT_PROMISE: f64 = 40_243.0;

    fn beside_basalt(coming_mib: Option<f64>) -> ScopeBound {
        ScopeBound {
            total_mib: Some(SIERRA_316_TOTAL),
            residents_mib: Some(SIERRA_316_RESIDENTS),
            promised_mib: BASALT_PROMISE,
            own_scope_mib: None,
            coming_mib,
        }
    }

    /// Issue #316: a cell whose runner promises nothing got the plain share of the whole machine — 80 % of 61 916 MiB is 49 533 MiB —
    /// beside a Basalt that left 9 827 MiB; the engine grew past what was free, and the kernel killed Basalt, the largest process.
    /// Such a cell is held to what the machine has free beside what runs there, less the reserve: 7 779 MiB, its soft ceiling a tenth
    /// below.
    #[test]
    fn a_cell_of_no_promise_is_held_to_what_the_machine_has_free() {
        let none = MemoryNeed::default();
        let said = ScopeCeiling::of_bound(&none, &beside_basalt(Some(0.0)), None).unwrap();
        assert!(said.held_free && said.written_as_figures(), "held to what is free, in figures: {said:?}");
        assert!((said.top_mib - 7_779.0).abs() < 1.0, "the hard ceiling: what is free less the reserve — {:.0}", said.top_mib);
        assert!((said.high_mib - 7_001.1).abs() < 1.0, "the soft ceiling a tenth below — {:.1}", said.high_mib);
        assert_eq!(said.need_mib, None, "nothing was weighed, and nothing is drawn as weighed");
        assert!(said.top_mib < SIERRA_316_TOTAL * 0.80, "negative: not the share of the whole machine that killed Basalt");
        assert_eq!(
            said.held_free_words().unwrap(),
            "an engine that promises no memory has 7.6 GiB free on this machine beside what runs there and the cells still loading, 2.0 GiB kept free: its scope is held to it, not to a share of the whole machine (issue #316)"
        );
        // Basalt's promise counted again over its pages, the narrow way a weighed need is bounded by, leaves no room at all here.
        assert_eq!(beside_basalt(Some(0.0)).highest_mib(), Some(0.0), "the bound a weighed need is refused by");
        // The form sizes by the machine alone, and draws nothing for a need nobody weighed; its word stays the absence it was.
        assert_eq!(ScopeCeiling::of(&none, Some(SIERRA_316_TOTAL), None), None);
        assert_eq!(beside_basalt(Some(0.0)).weigh(&none), NeedFit::NeedUnweighed);
    }

    /// A neighbour still on its way up does not hold its promise yet: the machine's free memory still counts it, and its load will
    /// take it. Where nobody counted who is on the way up — the form's bound — no free room is drawn, and the plain shares stand.
    #[test]
    fn a_neighbour_still_loading_takes_its_promise_off_what_is_free() {
        let none = MemoryNeed::default();
        // Basalt just launched: 12 000 MiB of the machine resident so far, its whole promise still coming.
        let loading = ScopeBound { residents_mib: Some(12_000.0), ..beside_basalt(Some(BASALT_PROMISE)) };
        let said = ScopeCeiling::of_bound(&none, &loading, None).unwrap();
        let free = SIERRA_316_TOTAL - 12_000.0 - BASALT_PROMISE - 2_048.0;
        assert!(said.held_free && (said.top_mib - free).abs() < 1.0, "the promise on its way comes off: {said:?}");
        assert_eq!(
            ScopeCeiling::of_bound(&none, &beside_basalt(None), None),
            None,
            "negative: an uncounted figure draws no room"
        );
    }

    /// The ledger's machine and the bound's are one (#753): what this cell's own previous run holds is free for it again, and what the
    /// neighbours promised is not.
    #[test]
    fn the_room_for_a_promise_sets_this_cell_s_own_footprint_aside() {
        let bound = ScopeBound {
            total_mib: Some(60_000.),
            residents_mib: Some(40_000.),
            promised_mib: 5_000.,
            own_scope_mib: Some(30_000.),
            coming_mib: None,
        };
        let room = PromiseRoom { total_mib: 60_000., available_mib: 50_000., promised_mib: 5_000. };
        assert_eq!(bound.promise_room(), Some(room));
        assert_eq!(ScopeBound::machine(Some(60_000.)).promise_room(), None, "nobody said who lives in it");
    }

    /// A machine with more free than the plain share keeps the plain share for a cell of no promise: the smaller of the two, written
    /// in systemd's own words as before.
    #[test]
    fn a_roomy_machine_keeps_the_plain_share_for_a_cell_of_no_promise() {
        let roomy = ScopeBound {
            total_mib: Some(MACHINE),
            residents_mib: Some(RESIDENTS),
            promised_mib: 0.0,
            own_scope_mib: None,
            coming_mib: Some(0.0),
        };
        let said = ScopeCeiling::of_bound(&MemoryNeed::default(), &roomy, None).unwrap();
        assert!(!said.held_free && !said.written_as_figures(), "{said:?}");
        assert!(near(Some(said), MACHINE * 0.70, MACHINE * 0.80, false));
        assert_eq!(said.held_free_words(), None, "negative: nothing to say of a plain scope");
    }
}
