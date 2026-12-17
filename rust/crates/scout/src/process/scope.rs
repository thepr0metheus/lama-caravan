//! The memory limits a cell runs under. On Linux with a user systemd a cell is launched in its own transient scope, so that a model that eats the RAM
//! dies alone instead of taking the machine with it. Elsewhere it runs without limits, and the journal says so once: a limit that is not there must not read as one that is.

use crate::commands::Commands;
use crate::log::Log;
use crate::machine::Rounded;
use rules::{ScopeBound, ScopeCeiling, ScopeSizing};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// What a cell is launched with, and whether a scope can be made here.
pub struct MemoryScope {
    commands: Arc<dyn Commands>,
    linux: bool,
    /// Asked once per scout run.
    usable: Mutex<Option<bool>>,
}

impl MemoryScope {
    const LIMITS: [&'static str; 3] = ["MemoryHigh=70%", "MemoryMax=80%", "MemorySwapMax=2G"];
    const READ_LIMIT: &'static str = r#"cat "/sys/fs/cgroup$(sed -n "s/^0:://p" /proc/self/cgroup)/memory.max""#;

    /// The scope on this machine.
    pub fn new(commands: Arc<dyn Commands>, linux: bool) -> Self {
        Self { commands, linux, usable: Mutex::new(None) }
    }

    fn usable(&self) -> bool {
        let mut usable = self.usable.lock().unwrap_or_else(PoisonError::into_inner);
        *usable.get_or_insert_with(|| {
            let (works, why) = self.probe();
            Log::line(&format!("[cells] {why}"));
            works
        })
    }

    /// Whether a cell launched here gets the limits, and why: systemd accepts `MemoryMax` even where the memory controller is not delegated to the user manager, so what a scope
    /// actually has is read from inside one.
    fn probe(&self) -> (bool, String) {
        const NONE: &str = "cells run without memory limits";
        if !self.linux {
            return (false, format!("{NONE}: the limits come from systemd, and this is not Linux"));
        }
        let limits: Vec<String> = Self::LIMITS.iter().map(|limit| (*limit).to_string()).collect();
        let argv = Self::command(&["sh".to_string(), "-c".to_string(), Self::READ_LIMIT.to_string()], &limits);
        let words: Vec<&str> = argv.iter().map(String::as_str).collect();
        let done = match self.commands.run(&words, Duration::from_secs(10)) {
            Ok(done) => done,
            Err(crate::commands::NoAnswer::NotFound) => return (false, format!("{NONE}: systemd-run is not installed")),
            Err(why) => return (false, format!("{NONE}: systemd-run --user did not answer ({})", why.words("systemd-run"))),
        };
        let said = done.stdout.trim();
        let figure = said.parse::<u64>().ok().filter(|_| done.ok());
        let Some(figure) = figure else {
            let why = done.stderr.trim().lines().last().map_or_else(
                || if said.is_empty() { format!("exit {}", done.code_word()) } else { format!("memory.max = {said}") },
                str::to_string,
            );
            return (false, format!("{NONE}: a user scope gets none here ({why})"));
        };
        (true, format!("cells run in their own scope: {} (MemoryMax {:.1} GB)", Self::LIMITS.join(" "), figure as f64 / 1e9))
    }

    /// The scope's limits for a cell sized as `sizing` says it is — what its start will hold of the machine's memory, and the
    /// ceiling its operator wrote for it — on a machine bounded as `bound` measured it (the machine, its residents, its other
    /// cells' promises). The numbers are `rules::ScopeCeiling`. A need above `MemoryHigh` was a cell throttled by its own scope,
    /// whose sleeps were the session's memory pressure: systemd-oomd killed it (issue #183), and a need sized by weights alone
    /// left the cache of a large window nowhere to go (issue #189). The machine's memory not known: the plain percentages, not a
    /// guess — unless the cell's operator named a figure, which needs no machine to stand (issue #192).
    pub fn limits(sizing: &ScopeSizing, bound: &ScopeBound) -> Vec<String> {
        Self::limits_of(sizing.ceiling(bound))
    }

    /// The limits from a ceiling sized once: what `limits` answers is this reading of it, so the decision is computed the one
    /// time the launch computes it (`wrap`), and nowhere twice.
    fn limits_of(ceiling: Option<ScopeCeiling>) -> Vec<String> {
        match ceiling {
            // The need sits under the plain share and nobody named a figure: systemd's own words say that share, and numbers of a
            // machine this rule only heard about would hold the scope to a figure nobody chose.
            Some(ceiling) if !ceiling.written_as_figures() => Self::LIMITS.iter().map(|limit| (*limit).to_string()).collect(),
            Some(ceiling) => vec![
                format!("MemoryHigh={}M", ceiling.high_mib.trunc() as i64),
                format!("MemoryMax={}M", ceiling.top_mib.trunc() as i64),
                Self::LIMITS[2].to_string(),
            ],
            None => Self::LIMITS.iter().map(|limit| (*limit).to_string()).collect(),
        }
    }

    /// The systemd-run line for these limits, this command inside.
    fn command(argv: &[String], limits: &[String]) -> Vec<String> {
        let mut out: Vec<String> =
            ["systemd-run", "--user", "--scope", "--quiet", "--collect"].iter().map(|word| (*word).to_string()).collect();
        for limit in limits {
            out.push("-p".to_string());
            out.push(limit.clone());
        }
        out.push("--".to_string());
        out.extend(argv.iter().cloned());
        out
    }

    /// The command as it is launched: in a limited scope when one can be made, sized for the memory the cell will hold and
    /// bounded by what the machine has beside it (`bound`, issue #203). A machine whose bound fell under the plain share says
    /// so here, in the scout's log, and launches the cell under the plain shares.
    ///
    /// The scout's own words for the case `ScopeCeiling::no_room` names: the machine left less beside its residents than the
    /// plain share this cell's need passes, so the cell gets the plain shares the machine gives its defaults — and that scope
    /// is not room for it. The request itself refuses such a start before it leases a port (issue #203, step A3b,
    /// `NeedFit::refusal_words`): what reaches this line raced that reading — the machine filled up between the refusal and
    /// the spawn — and the line is said out loud at every such launch, because silence would draw the interim bargain as
    /// permission. The words themselves live in `rules` beside the refusal's, one sentence with two endings.
    pub fn wrap(&self, argv: &[String], sizing: &ScopeSizing, bound: &ScopeBound) -> Vec<String> {
        if !self.usable() {
            return argv.to_vec();
        }
        let ceiling = sizing.ceiling(bound);
        if let Some(words) = ceiling.and_then(|said| said.no_room_words(bound)) {
            Log::line(&format!("[cells] {words}"));
        }
        let limits = Self::limits_of(ceiling);
        if let Some(words) = ceiling.and_then(|said| said.held_free_words()) {
            // A cell of no promise held to what the machine has free says why its scope is so much less than a share (issue #316).
            Log::line(&format!("[cells] {words} — {}", limits.join(" ")));
        } else if limits.first().map(String::as_str) != Self::LIMITS.first().copied() {
            // Whose figure the scope is held to is said with the scope. An operator who wrote 46 GiB into the cell reads this line
            // to learn what the start did with their number, and the rule's own figure must not read as theirs (issue #192).
            let sized = sizing.named_high_mib.map_or_else(
                || format!("a cell that needs {} GiB", Rounded::to(sizing.need.weights_mib / 1024.0, 1)),
                |named| format!("a cell whose operator set its memory ceiling at {} GiB", Rounded::to(named / 1024.0, 1)),
            );
            Log::line(&format!("[cells] {sized} runs in a scope of {}", limits.join(" ")));
        }
        Self::command(argv, &limits)
    }
}

#[cfg(test)]
mod tests {
    use super::MemoryScope;
    use rules::{MemoryNeed, ScopeBound, ScopeSizing};

    const PLAIN: &str = "MemoryHigh=70% MemoryMax=80% MemorySwapMax=2G";

    /// A need of weights alone, as a start of an older controller sends it.
    fn promised(mib: f64) -> MemoryNeed {
        MemoryNeed::promised(mib)
    }

    /// A need whose parts were all weighed, the way `MemoryNeed::to_json` carries them.
    fn measured(weights: f64, parts: (f64, f64, f64)) -> MemoryNeed {
        let (kv, buffers, draft) = parts;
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

    /// The machine and nothing else: nobody measured its residents, nobody else promised (what `of` sized by, the form's rule).
    fn machine(total_mib: f64) -> ScopeBound {
        ScopeBound::machine(Some(total_mib))
    }

    /// The sizing of a start nobody named a ceiling for: the need, and no figure of an operator's (issue #192).
    fn sized(need: MemoryNeed) -> ScopeSizing {
        ScopeSizing { need, named_high_mib: None }
    }

    /// The sizing of a start whose operator did name one, in MiB.
    fn named(need: MemoryNeed, named_mib: f64) -> ScopeSizing {
        ScopeSizing { need, named_high_mib: Some(named_mib) }
    }

    /// A need that sits under the cell's share of the machine gets systemd's own words, not figures of a machine this rule only
    /// heard about: the same plain scope where the machine's memory is not known at all, or where nothing was asked for.
    #[test]
    fn a_need_under_the_share_keeps_the_plain_scope() {
        // 8 GiB on a 64 GiB machine.
        assert_eq!(MemoryScope::limits(&sized(promised(8192.0)), &machine(65536.0)).join(" "), PLAIN);
        assert_eq!(MemoryScope::limits(&sized(promised(8192.0)), &ScopeBound::default()).join(" "), PLAIN);
        assert_eq!(MemoryScope::limits(&sized(MemoryNeed::default()), &machine(65536.0)).join(" "), PLAIN);
        assert_eq!(MemoryScope::limits(&sized(measured(8192.0, (2048., 256., 0.))), &machine(65536.0)).join(" "), PLAIN);
    }

    /// A need above the share sizes the scope for the need and the room over it — `rules::ScopeCeiling`, the numbers the form
    /// shows before the start (issue #183: a cell of 42.4 GiB held under a 42.3 GiB ceiling answered twenty times slower for an
    /// evening; #189: the ceiling had been sized by weights alone, and the cache of its window had nowhere to go).
    #[test]
    fn a_need_above_the_share_sizes_the_scope() {
        // 46 GiB promised on a 64 GiB machine: 2 GiB above the promise, and the hard ceiling no lower than its own share.
        assert_eq!(
            MemoryScope::limits(&sized(promised(47104.0)), &machine(65536.0)).join(" "),
            "MemoryHigh=49152M MemoryMax=52428M MemorySwapMax=2G"
        );
        // The cell of issue #189: its 26.9 GiB of weights sit under the plain share, and its 18 GiB of cache does not — sized by
        // the promise alone it kept the plain scope and was squeezed by it; sized by the parts it gets a scope over the whole of it.
        assert_eq!(
            MemoryScope::limits(&sized(promised(27_545.6)), &machine(65536.0)).join(" "),
            PLAIN,
            "the promise alone never lifted it"
        );
        assert_eq!(
            MemoryScope::limits(&sized(measured(27_545.6, (18_000., 644., 0.))), &machine(65536.0)).join(" "),
            "MemoryHigh=47213M MemoryMax=52428M MemorySwapMax=2G",
            "the soft ceiling stands a GiB over the parts — the small room a measurement is safe under"
        );
    }

    /// The bound the machine draws (issue #203): the same 64 GiB with 8 GiB of programs that answer to no ledger and a neighbour
    /// holding an 8 GiB promise leaves 46 GiB — a lifted scope stops there, under the machine's own 80 %, whatever else it was sized for.
    #[test]
    fn a_lifted_scope_stops_at_the_bound_the_machine_draws() {
        let bound = ScopeBound {
            total_mib: Some(65_536.0),
            residents_mib: Some(8_192.0),
            promised_mib: 8_192.0,
            own_scope_mib: None,
            coming_mib: None,
        };
        // The cell of issue #189 sized by its parts: its need and its room reach past the bound, and both ceilings stand at it.
        assert_eq!(
            MemoryScope::limits(&sized(measured(27_545.6, (18_000., 644., 0.))), &bound).join(" "),
            "MemoryHigh=47104M MemoryMax=47104M MemorySwapMax=2G",
            "the lifted scope stops where the residents and the neighbour's promise say, not at the machine"
        );
        // The same machine beside nobody else: the bound stands above the need, and the scope is what #189 sized it.
        let alone = ScopeBound {
            total_mib: Some(65_536.0),
            residents_mib: Some(8_192.0),
            promised_mib: 0.0,
            own_scope_mib: None,
            coming_mib: None,
        };
        assert_eq!(
            MemoryScope::limits(&sized(measured(27_545.6, (18_000., 644., 0.))), &alone).join(" "),
            "MemoryHigh=47213M MemoryMax=52428M MemorySwapMax=2G",
            "what a neighbour promises is off this cell's room whole"
        );
    }

    /// Issue #316: a cell whose runner promises nothing, on the machine of the issue — 61 916 MiB, 52 089 resident with Basalt — gets a
    /// scope of what is free, not 80 % of the whole machine; a roomy machine, and one whose cells on their way up nobody counted, keep the
    /// plain scope as before.
    #[test]
    fn a_cell_of_no_promise_is_scoped_to_what_the_machine_has_free() {
        let beside_basalt = ScopeBound {
            total_mib: Some(61_916.0),
            residents_mib: Some(52_089.0),
            promised_mib: 40_243.0,
            own_scope_mib: None,
            coming_mib: Some(0.0),
        };
        let none = sized(MemoryNeed::default());
        assert_eq!(
            MemoryScope::limits(&none, &beside_basalt).join(" "),
            "MemoryHigh=7001M MemoryMax=7779M MemorySwapMax=2G",
            "what the machine has free beside Basalt, less the reserve, and a tenth below it"
        );
        let roomy = ScopeBound { residents_mib: Some(8_192.0), ..beside_basalt };
        assert_eq!(MemoryScope::limits(&none, &roomy).join(" "), PLAIN, "the plain share is the smaller there");
        let uncounted = ScopeBound { coming_mib: None, ..beside_basalt };
        assert_eq!(MemoryScope::limits(&none, &uncounted).join(" "), PLAIN, "negative: nothing measured, the old scope");
    }

    /// Step A1.1, the case the landmine was: a bound under the plain share is the machine saying it cannot take this cell even
    /// as its defaults. The scope keeps the plain percentages — never a quiet scope of the leftover — and `no_room_words` says
    /// the missing room, which is where that absence lives for a launch that raced the refusal of step A3b.
    #[test]
    fn a_bound_under_the_plain_share_keeps_the_plain_scope_and_says_the_room_is_missing() {
        // A 64 GiB machine whose residents leave a bound of 10 GiB; the need wants 53.
        let short = ScopeBound {
            total_mib: Some(65_536.0),
            residents_mib: Some(65_536.0 - 10_000.0 - 2_048.0),
            promised_mib: 0.0,
            own_scope_mib: None,
            coming_mib: None,
        };
        let need = measured(34_000.0, (18_000., 1_000., 0.));
        assert_eq!(
            MemoryScope::limits(&sized(need), &short).join(" "),
            PLAIN,
            "systemd's own words, not a scope of the leftover"
        );
        let words = rules::ScopeCeiling::of_bound(&need, &short, None).unwrap().no_room_words(&short).unwrap();
        assert!(words.contains("no room on this machine"), "{words}");
        assert!(words.contains("52.8 GiB"), "what the cell wants beside its room: {words}");
        assert!(words.contains("9.8 GiB"), "what the machine has left, under the plain 44.8: {words}");
        assert!(words.contains("44.8 GiB"), "the plain share the interim bargain keeps: {words}");
        assert!(words.contains("issue #203"), "named as the interim it is, not a permission: {words}");
    }

    /// Issue #192, the whole point of the field: the number the operator wrote is what `systemd-run` is given. 46 GiB on a 64 GiB
    /// machine whose own shares are 44,8 and 51,2 — the soft ceiling is their figure and not the rule's near miss beside it, and
    /// the hard one keeps the machine's own share above it.
    #[test]
    fn a_ceiling_the_operator_named_is_written_as_figures() {
        assert_eq!(
            MemoryScope::limits(&named(promised(8192.0), 46.0 * 1024.0), &machine(65536.0)).join(" "),
            "MemoryHigh=47104M MemoryMax=52428M MemorySwapMax=2G"
        );
        // A cell of a machine nobody measured, and a need nobody weighed — a command cell, a whisper cell: the plain scope of
        // every start before issue #192, and their number all the same, because it needs neither a need nor a machine to stand.
        assert_eq!(
            MemoryScope::limits(&named(MemoryNeed::default(), 12.0 * 1024.0), &ScopeBound::default()).join(" "),
            "MemoryHigh=12288M MemoryMax=14336M MemorySwapMax=2G"
        );
        // The same cells with nobody's number: systemd's own words, exactly as they were.
        assert_eq!(MemoryScope::limits(&sized(MemoryNeed::default()), &ScopeBound::default()).join(" "), PLAIN);
        assert_eq!(MemoryScope::limits(&sized(promised(8192.0)), &machine(65536.0)).join(" "), PLAIN);
    }

    /// And the machine that has room says nothing: the words belong to the missing room alone.
    #[test]
    fn a_machine_with_room_says_nothing() {
        let roomy = ScopeBound {
            total_mib: Some(65_536.0),
            residents_mib: Some(8_192.0),
            promised_mib: 0.0,
            own_scope_mib: None,
            coming_mib: None,
        };
        assert_eq!(
            rules::ScopeCeiling::of_bound(&measured(27_545.6, (18_000., 644., 0.)), &roomy, None).unwrap().no_room_words(&roomy),
            None
        );
        // A machine nobody measured has no bound to fall short of: the plain scope it always had, and no words either.
        assert_eq!(
            rules::ScopeCeiling::of_bound(&promised(8192.0), &ScopeBound::default(), None)
                .and_then(|said| said.no_room_words(&ScopeBound::default())),
            None
        );
    }
}
