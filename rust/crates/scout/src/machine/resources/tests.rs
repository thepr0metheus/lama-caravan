//! A machine's memory as the scout says it: a Linux's from the file the run names it (`ScoutPaths::meminfo`); a Mac's total from
//! `sysctl`, and what is used of it from `vm_stat` by `rules::VmStat`, the rule the controller on a Mac counts its own by (the sample
//! beside that rule, `rules/tables/vm-stat-mac.txt`, which the controller's tests read too), and a Mac whose `vm_stat` does not answer,
//! or says what the rule does not read, leaves its used memory unmeasured.

#![allow(clippy::unwrap_used, reason = "a test stops where it found something wrong")]

use super::*;
use crate::commands::{NoAnswer, Ran};
use crate::tests::{NoTools, TestFolder};
use std::collections::BTreeMap;
use std::path::Path;

const SAMPLE: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../rules/tables/vm-stat-mac.txt"));

/// A Mac's tools as a test sets them: what each command line answers. One it does not name is not installed here.
struct MacTools {
    said: BTreeMap<&'static str, Result<Ran, NoAnswer>>,
}

impl MacTools {
    /// The same Mac's `sysctl -n hw.memsize`: 16 GiB.
    const TOTAL: &'static str = "17179869184\n";

    fn with(vm_stat: Result<Ran, NoAnswer>) -> Self {
        Self { said: BTreeMap::from([("sysctl -n hw.memsize", Ok(Self::said(Self::TOTAL))), ("vm_stat", vm_stat)]) }
    }

    fn said(stdout: &str) -> Ran {
        Ran { code: Some(0), stdout: stdout.to_string(), stderr: String::new() }
    }

    fn memory(&self) -> Option<Value> {
        // A Mac says its memory by `sysctl` and `vm_stat`: the file a Linux's kernel keeps its figures in is not read here at all.
        Resources::new(self, false, Path::new("/no/such/meminfo")).memory()
    }
}

impl Commands for MacTools {
    fn run(&self, argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
        self.said.get(argv.join(" ").as_str()).cloned().unwrap_or(Err(NoAnswer::NotFound))
    }
}

#[test]
fn a_mac_says_its_used_memory_beside_its_total() {
    assert_eq!(MacTools::with(Ok(MacTools::said(SAMPLE))).memory(), Some(json!({"usedGb": 13.0, "totalGb": 16.0})));
}

#[test]
fn a_linux_says_its_memory_by_the_file_the_run_names() {
    // The file is `ScoutPaths::meminfo`, the same one the ledger and the bound of a start weigh by: the RAM the board shows of a
    // machine and the RAM a start is refused by are one machine's reading and not two. Issue #212 is the comparison of the scout
    // naming the machine it stands on — this is where that name reaches the machine's table.
    let folder = TestFolder::new("memory-of-a-linux");
    let said = folder.path.join("meminfo");
    std::fs::write(&said, "MemTotal:        67108864 kB\nMemAvailable:    58720256 kB\n").unwrap();
    assert_eq!(Resources::new(&NoTools, true, &said).memory(), Some(json!({"usedGb": 8.0, "totalGb": 64.0})));
    // absent-ok: a machine whose kernel's file is not here says nothing of its memory — not the figures of the machine this test runs on.
    assert_eq!(Resources::new(&NoTools, true, &folder.path.join("nowhere")).memory(), None);
}

#[test]
fn the_bytes_in_use_are_the_rules_count_of_the_same_text() {
    // The controller on a Mac says these very bytes as its usedMiB: it counts them by rules::VmStat too.
    let tools = MacTools::with(Ok(MacTools::said(SAMPLE)));
    assert_eq!(
        Resources::new(&tools, false, Path::new("/no/such/meminfo")).used_by_vm_stat(),
        VmStat::of(SAMPLE).map(|stat| stat.used_bytes())
    );
}

#[test]
fn a_vm_stat_that_does_not_answer_leaves_the_used_memory_unmeasured() {
    let failed = Ran { code: Some(1), stdout: String::new(), stderr: "vm_stat: host_statistics64 failed\n".to_string() };
    for answer in [Err(NoAnswer::NotFound), Err(NoAnswer::TimedOut), Ok(failed)] {
        let memory = MacTools::with(answer.clone()).memory();
        assert_eq!(memory, Some(json!({"usedGb": null, "totalGb": 16.0})), "{answer:?}");
    }
}

#[test]
fn a_vm_stat_in_words_the_rule_does_not_read_leaves_the_used_memory_unmeasured() {
    // Every such answer is the rule's to list (rules vm_stat.rs); these show its refusal reaching the board as null and not as 0.
    let no_wired: String = SAMPLE.lines().filter(|line| !line.starts_with("Pages wired down")).collect::<Vec<_>>().join("\n");
    for text in [String::new(), no_wired, SAMPLE.replace("133478.", "many.")] {
        let memory = MacTools::with(Ok(MacTools::said(&text))).memory();
        assert_eq!(memory, Some(json!({"usedGb": null, "totalGb": 16.0})), "{text}");
    }
}

#[test]
fn a_mac_that_does_not_say_its_total_says_no_memory() {
    let tools = MacTools { said: BTreeMap::from([("vm_stat", Ok(MacTools::said(SAMPLE)))]) };
    assert_eq!(tools.memory(), None);
}
