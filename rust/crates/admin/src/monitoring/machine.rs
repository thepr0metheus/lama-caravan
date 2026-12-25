//! What this machine is doing now: its processors, memory, disks and network, and its cards as its scout reports them.

use crate::app::App;
use crate::fleet::machine_scout::MachineScout;
use crate::fleet::terminal::TerminalFrame;
use os::Cpu;
use plumbing::{Commands, Ran};
use rules::{AppError, Coerce, VmStat};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

/// One line of `/proc/stat`.
pub type CpuTimes = Vec<(String, u64, u64)>;

/// The readings of this machine.
pub struct MachineState<'app> {
    app: &'app App,
}

impl<'app> MachineState<'app> {
    /// The readings of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn lines_without_noise(text: &str) -> String {
        let kept: Vec<&str> =
            text.lines().filter(|line| !line.contains("Session terminated") && !line.contains("killing shell")).collect();
        kept.join("\n")
    }

    /// A terminal snapshot of the controller's machine, taken by its scout.
    pub fn snapshot(&self, kind: &str) -> Result<Value, AppError> {
        let scout = MachineScout::of(self.app);
        let now = self.app.now_whole();
        match kind {
            "nvidia-smi" => {
                let answer = scout.read("/api/monitor/nvidia-smi", 8);
                let said = answer.get("output").filter(|said| Coerce::truthy(Some(*said))).or_else(|| answer.get("error"));
                let source =
                    answer.get("source").filter(|said| Coerce::truthy(Some(*said))).cloned().unwrap_or_else(|| json!(kind));
                let time = answer.get("time").filter(|said| Coerce::truthy(Some(*said))).and_then(Coerce::int).unwrap_or(now);
                Ok(
                    json!({"kind": kind, "ok": Coerce::truthy(answer.get("ok")), "output": Coerce::stripped(said), "time": time, "source": source}),
                )
            }
            "btop" => {
                let answer = scout.read("/api/monitor/btop", 12);
                if Coerce::truthy(answer.get("error"))
                    && !Coerce::truthy(answer.get("frame"))
                    && !Coerce::truthy(answer.get("top"))
                {
                    return Ok(json!({"kind": kind, "ok": false, "output": answer.get("error"), "time": now}));
                }
                let raw = Coerce::text(answer.get("frame"));
                let output = Self::lines_without_noise(&TerminalFrame::to_text(&raw, 40, 120));
                let html = Self::lines_without_noise(&TerminalFrame::to_html(&raw, 40, 120));
                if !output.trim().is_empty()
                    && !output.contains("Failed to get size of terminal")
                    && !output.contains("Terminal size too small")
                {
                    return Ok(json!({"kind": kind, "ok": true, "output": output, "html": html, "time": now, "source": "btop"}));
                }
                let top = Coerce::stripped(answer.get("top"));
                let shown = format!("btop snapshot unavailable; showing top fallback.\n\n{top}");
                Ok(json!({"kind": kind, "ok": !top.is_empty(), "output": shown, "time": now, "source": "top"}))
            }
            _ => Err(AppError::with_status("Unknown monitor", 404)),
        }
    }

    /// The processor lines of `/proc/stat`.
    pub fn cpu_times(&self) -> CpuTimes {
        let Ok(text) = std::fs::read_to_string("/proc/stat") else {
            return Vec::new();
        };
        Self::parse_cpu_times(&text)
    }

    fn parse_cpu_times(text: &str) -> CpuTimes {
        let mut rows = Vec::new();
        for line in text.lines().filter(|line| line.starts_with("cpu")) {
            let mut parts = line.split_whitespace();
            let Some(name) = parts.next() else {
                continue;
            };
            if name != "cpu"
                && !name.get(3..).is_some_and(|digits| !digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit()))
            {
                continue;
            }
            let values: Vec<u64> = parts.filter_map(|word| word.parse().ok()).collect();
            // absent-ok: a line with fewer columns has no idle time to add.
            let idle = values.get(3).copied().unwrap_or(0) + values.get(4).copied().unwrap_or(0);
            rows.push((name.to_string(), values.iter().sum(), idle));
        }
        rows
    }

    /// `{total, cores}` between two readings. A share the two do not give is `null`, measured by nobody, and never a 0 (issue #137): the
    /// first reading, a machine without `/proc/stat` — a Mac, whose Server card drew its processor always idle — or a line that did not
    /// tick between them.
    pub fn cpu_percentages(previous: Option<&CpuTimes>, current: &CpuTimes) -> Value {
        let Some(previous) = previous.filter(|previous| !previous.is_empty()) else {
            return json!({"total": null, "cores": []});
        };
        let (mut cores, mut total_pct) = (Vec::new(), Value::Null);
        for (name, total, idle) in current {
            let old = previous.iter().find(|row| row.0 == *name);
            let pct = old.and_then(|old| {
                let total_delta = total.checked_sub(old.1).filter(|delta| *delta > 0)?;
                let idle_delta = idle.saturating_sub(old.2);
                Some(Coerce::rounded(100.0 * (1.0 - idle_delta as f64 / total_delta as f64), 1))
            });
            let shown = pct.map_or(Value::Null, |pct| json!(pct));
            if name == "cpu" {
                total_pct = shown;
            } else {
                cores.push(shown);
            }
        }
        json!({"total": total_pct, "cores": cores})
    }

    /// Bytes read and written on this machine's disks so far.
    pub fn disk_counters(&self) -> Value {
        Self::disk_counts(std::fs::read_to_string("/proc/diskstats").ok().as_deref())
    }

    /// The disks' counters in `/proc/diskstats`, its `text`. A machine without the file (macOS) keeps none: `{}`, and its rates are
    /// measured by nobody — the Server card drew them as 0 B/s (issue #137).
    fn disk_counts(text: Option<&str>) -> Value {
        let Some(text) = text else {
            return json!({});
        };
        let (mut read, mut written) = (0u64, 0u64);
        for line in text.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            let (Some(name), Some(sectors_read), Some(sectors_written)) = (parts.get(2), parts.get(5), parts.get(9)) else {
                continue;
            };
            if parts.len() < 14 || ["loop", "ram", "zram", "sr"].iter().any(|prefix| name.starts_with(prefix)) {
                continue;
            }
            let ends_in_digit = name.chars().last().is_some_and(|letter| letter.is_ascii_digit());
            if ends_in_digit && !name.starts_with("nvme") && !name.starts_with("mmcblk") {
                continue;
            }
            // absent-ok: a column that is no number adds nothing.
            read += sectors_read.parse::<u64>().unwrap_or(0);
            // absent-ok: a column that is no number adds nothing.
            written += sectors_written.parse::<u64>().unwrap_or(0);
        }
        json!({"readBytes": read * 512, "writeBytes": written * 512})
    }

    /// Bytes through this machine's network so far.
    pub fn net_counters(&self) -> Value {
        Self::net_counts(std::fs::read_to_string("/proc/net/dev").ok().as_deref())
    }

    /// The network's counters in `/proc/net/dev`, its `text`: `{}` without the file, as `disk_counts`.
    fn net_counts(text: Option<&str>) -> Value {
        let Some(text) = text else {
            return json!({});
        };
        let (mut received, mut sent) = (0u64, 0u64);
        for line in text.lines().skip(2) {
            let Some((name, raw)) = line.split_once(':') else {
                continue;
            };
            if Coerce::strip(name) == "lo" {
                continue;
            }
            let parts: Vec<&str> = raw.split_whitespace().collect();
            // absent-ok: a column that is no number adds nothing.
            received += parts.first().and_then(|word| word.parse::<u64>().ok()).unwrap_or(0);
            // absent-ok: a column that is no number adds nothing.
            sent += parts.get(8).and_then(|word| word.parse::<u64>().ok()).unwrap_or(0);
        }
        json!({"rxBytes": received, "txBytes": sent})
    }

    /// Each counter's rate between two readings. A rate the two do not give is `null`, measured by nobody, and never a 0 (issue #137): the
    /// first reading, a counter the machine does not keep (a Mac, `{}`), a counter that went back (it was reset between the two).
    pub fn rate_delta(previous: Option<&Value>, current: &Value, elapsed: f64, keys: &[&str]) -> Value {
        let mut out = Map::new();
        for key in keys {
            let at = |side: &Value| side.get(*key).and_then(Value::as_f64);
            let rate = previous.and_then(|previous| {
                let (now, before) = (at(current)?, at(previous)?);
                (elapsed > 0.0 && now >= before).then(|| ((now - before) / elapsed).round() as i64)
            });
            out.insert(format!("{key}PerSec"), rate.map_or(Value::Null, |rate| json!(rate)));
        }
        Value::Object(out)
    }

    /// The first card of the controller's machine this second, as its scout samples it.
    pub fn gpu_sample(&self) -> Value {
        let since = self.app.now_whole() - 15;
        let answer = MachineScout::of(self.app).read(&format!("/api/telemetry?since={since}"), 1);
        let Some(samples) = answer.get("samples").and_then(Value::as_array) else {
            let said = Coerce::text(answer.get("error"));
            return json!({"ok": false, "error": if said.is_empty() { "the scout sent no samples".to_string() } else { said }});
        };
        let Some(last) = samples.last() else {
            return json!({"ok": false, "error": "the scout on the controller's machine has no sample yet"});
        };
        let Some(card) = last.get("gpus").and_then(Value::as_array).and_then(|cards| cards.first()) else {
            return json!({"ok": false, "error": "no GPU on the controller's machine"});
        };
        Self::card_figures(card)
    }

    /// The figures of one card, as the answer names them. A figure the card does not report is `null`, measured by nobody, and never
    /// a 0 (issue #211): the scout names its refusals null, and the controller drew them as 0 — an unread card shown idle, 0 W, 0 %,
    /// 0 °C, while its own comment said «none». A measured 0 stays 0. The memory's share is nobody's where its used part or its total
    /// is not said, or the total is nothing — the rule of `with_used_share` (issue #137), one for both shares.
    fn card_figures(card: &Value) -> Value {
        let figure = |key: &str| card.get(key).filter(|said| said.is_number()).and_then(Value::as_f64);
        let number = |key: &str| figure(key).map_or(Value::Null, |said| json!(said));
        let pct = match (figure("memUsedMiB"), figure("memTotalMiB")) {
            (Some(used), Some(total)) if total > 0.0 => json!(Coerce::rounded(100.0 * used / total, 1)),
            _ => Value::Null,
        };
        json!({
            "ok": true, "utilPct": number("utilPct"), "memoryUsedMiB": number("memUsedMiB"), "memoryTotalMiB": number("memTotalMiB"),
            "memoryPct": pct, "temperatureC": number("tempC"), "powerW": number("powerW"),
        })
    }

    /// The memory of this machine, with how much of it is used.
    pub fn memory_sample(&self) -> Value {
        Self::with_used_share(self.memory_state())
    }

    /// `memory` with the share of it used, `usedPct`: `null` where its total or its used part is not known, measured by nobody, and
    /// never a 0 (issue #137). A memory that was not read stays its refusal.
    fn with_used_share(mut memory: Value) -> Value {
        if !Coerce::truthy(memory.get("ok")) {
            return memory;
        }
        let figure = |key: &str| memory.get(key).and_then(Value::as_f64);
        let share = match (figure("totalMiB"), figure("usedMiB")) {
            (Some(total), Some(used)) if total > 0.0 => json!(Coerce::rounded(100.0 * used / total, 1)),
            _ => Value::Null,
        };
        Coerce::put(&mut memory, "usedPct", share);
        memory
    }

    /// The busiest processes of the controller's machine, as its scout lists them.
    pub fn top_processes(&self) -> Value {
        let answer = MachineScout::of(self.app).read("/api/host/processes", 2);
        answer.get("processes").filter(|said| said.is_array()).cloned().unwrap_or_else(|| json!([]))
    }

    /// The cards of the controller's machine, as its scout reports them.
    pub fn gpu_state(&self) -> Value {
        let host = MachineScout::of(self.app).host();
        if !Coerce::truthy(Some(&host)) {
            return json!({"ok": false, "gpus": [], "error": MachineScout::NO_SCOUT});
        }
        let cards: Vec<&Value> =
            host.get("gpus").and_then(Value::as_array).into_iter().flatten().filter(|card| card.is_object()).collect();
        if cards.is_empty() {
            return json!({"ok": false, "gpus": [], "error": Coerce::text(host.get("gpuError"))});
        }
        json!({"ok": true, "gpus": cards})
    }

    fn load_average() -> (f64, f64, f64) {
        // absent-ok: a system that keeps no load says none, as `os.getloadavg()` failing does in the sample.
        let [one, five, fifteen] = Cpu::load_average().unwrap_or([0.0; 3]);
        (one, five, fifteen)
    }

    /// The load average, rounded.
    pub fn load_rounded() -> Value {
        let (one, five, fifteen) = Self::load_average();
        json!([Coerce::rounded(one, 2), Coerce::rounded(five, 2), Coerce::rounded(fifteen, 2)])
    }

    fn cpu_snapshot() -> Value {
        // absent-ok: a machine with no such file says nothing: the sample shows none.
        let first = Self::parse_cpu_times(&std::fs::read_to_string("/proc/stat").unwrap_or_default());
        std::thread::sleep(Duration::from_millis(120));
        // absent-ok: a machine with no such file says nothing: the sample shows none.
        let second = Self::parse_cpu_times(&std::fs::read_to_string("/proc/stat").unwrap_or_default());
        let (Some(before), Some(after)) = (first.first(), second.first()) else {
            return json!(0);
        };
        let total = after.1.saturating_sub(before.1);
        if total == 0 {
            return json!(0);
        }
        json!(Coerce::rounded(100.0 * (1.0 - after.2.saturating_sub(before.2) as f64 / total as f64), 1))
    }

    /// The processors of this machine.
    pub fn cpu_state(&self) -> Value {
        let Ok(raw) = std::fs::read("/proc/cpuinfo") else {
            return json!({"ok": false, "error": "this machine has no /proc/cpuinfo"});
        };
        let info = String::from_utf8_lossy(&raw);
        let mut model = "unknown".to_string();
        if let Some(line) = info.lines().find(|line| line.starts_with("model name"))
            && let Some((_, said)) = line.split_once(':')
        {
            model = Coerce::strip(said).to_string();
        }
        let logical = Cpu::count();
        let (mut sockets, mut cores, mut current) = (BTreeSet::new(), BTreeSet::new(), String::new());
        for line in info.lines() {
            let Some((_, said)) = line.split_once(':') else {
                continue;
            };
            if line.starts_with("physical id") {
                current = Coerce::strip(said).to_string();
                sockets.insert(current.clone());
            } else if line.starts_with("core id") {
                cores.insert((current.clone(), Coerce::strip(said).to_string()));
            }
        }
        let (one, five, fifteen) = Self::load_average();
        json!({
            "ok": true, "model": model, "logicalCores": logical, "physicalCores": if cores.is_empty() { logical } else { cores.len() },
            "availableCores": Cpu::available(), "sockets": if sockets.is_empty() { 1 } else { sockets.len() },
            "load1": Coerce::rounded(one, 2), "load5": Coerce::rounded(five, 2), "load15": Coerce::rounded(fifteen, 2),
            "usagePct": Self::cpu_snapshot(),
        })
    }

    /// A Mac's memory: its total from `sysctl`, and what is used of it from `vm_stat` by `rules::VmStat`, the rule the scout of a Mac
    /// counts its `usedGb` by, so the two programs say one figure for one Mac. Available is the total less what is used, free is the
    /// pages nobody holds. A tool that does not answer, or says what is not read, gives a refusal and not zeros.
    fn memory_darwin(commands: &dyn Commands) -> Value {
        let run = |argv: &[&str]| commands.run(argv, Duration::from_secs(3)).ok().filter(Ran::ok);
        let (Some(total), Some(stats)) = (run(&["sysctl", "-n", "hw.memsize"]), run(&["vm_stat"])) else {
            return json!({"ok": false, "error": "sysctl/vm_stat unavailable"});
        };
        let Ok(total) = Coerce::strip(&total.stdout).parse::<u64>() else {
            return json!({"ok": false, "error": "sysctl said no number"});
        };
        let Some(stat) = VmStat::of(&stats.stdout) else {
            return json!({"ok": false, "error": "vm_stat said what rules::VmStat does not read"});
        };
        let (total, used) = (total as f64, stat.used_bytes());
        let mib = |bytes: f64| (bytes / 1_048_576.0).round() as i64;
        json!({"ok": true, "totalMiB": mib(total), "availableMiB": mib((total - used).max(0.0)), "freeMiB": mib(stat.free_bytes()), "usedMiB": mib(used)})
    }

    /// The memory of this machine.
    pub fn memory_state(&self) -> Value {
        if !Path::new("/proc/meminfo").exists() {
            return Self::memory_darwin(self.app.commands.as_ref());
        }
        let text = match std::fs::read_to_string("/proc/meminfo") {
            Ok(text) => text,
            Err(error) => return json!({"ok": false, "error": error.to_string()}),
        };
        let figure = |key: &str| -> Option<u64> {
            let line = text.lines().find(|line| line.split(':').next() == Some(key))?;
            line.split(':').nth(1)?.split_whitespace().next()?.parse().ok()
        };
        // absent-ok: a line the file does not hold is none.
        let total = figure("MemTotal").unwrap_or(0);
        // absent-ok: a line the file does not hold is none.
        let free = figure("MemFree").unwrap_or(0);
        let available = figure("MemAvailable").unwrap_or(free);
        let mib = |kib: u64| (kib as f64 / 1024.0).round() as i64;
        json!({"ok": true, "totalMiB": mib(total), "availableMiB": mib(available), "freeMiB": mib(free), "usedMiB": mib(total.saturating_sub(available))})
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use plumbing::NoAnswer;
    use std::collections::BTreeMap;

    /// A Mac's tools as a test sets them: what each command line answers. One it does not name is not installed here.
    struct MacTools {
        said: BTreeMap<&'static str, Result<Ran, NoAnswer>>,
    }

    impl MacTools {
        /// What a MacBook Air with Apple M1 and 16 GB said, the sample beside the rule: the scout's tests read the same file.
        const VM_STAT: &'static str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../rules/tables/vm-stat-mac.txt"));

        /// The same Mac's `sysctl -n hw.memsize`, 16 GiB, and what its `vm_stat` answered.
        fn with(vm_stat: Result<Ran, NoAnswer>) -> Self {
            Self { said: BTreeMap::from([("sysctl -n hw.memsize", Ok(Self::said("17179869184\n"))), ("vm_stat", vm_stat)]) }
        }

        fn said(stdout: &str) -> Ran {
            Ran { code: Some(0), stdout: stdout.to_string(), stderr: String::new() }
        }

        fn memory(&self) -> Value {
            MachineState::memory_darwin(self)
        }
    }

    impl Commands for MacTools {
        fn run(&self, argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
            self.said.get(argv.join(" ").as_str()).cloned().unwrap_or(Err(NoAnswer::NotFound))
        }
    }

    #[test]
    fn a_mac_counts_its_used_memory_by_the_rule_its_scout_counts_by() {
        let memory = MacTools::with(Ok(MacTools::said(MacTools::VM_STAT))).memory();
        // The bytes rules::VmStat counts on this text, which the scout of this Mac says as its usedGb.
        let used = VmStat::of(MacTools::VM_STAT).unwrap().used_bytes();
        assert_eq!(memory["usedMiB"], json!((used / 1_048_576.0).round() as i64));
        // 16 GiB, 854002 pages of 16 KiB of it used and the rest available; free are its 5019 free and 270 speculative pages.
        assert_eq!(memory, json!({"ok": true, "totalMiB": 16384, "availableMiB": 3040, "freeMiB": 83, "usedMiB": 13344}));
    }

    #[test]
    fn a_mac_whose_tools_do_not_answer_is_refused_and_not_zeros() {
        let failed = Ran { code: Some(1), stdout: String::new(), stderr: "vm_stat: host_statistics64 failed\n".to_string() };
        for answer in [Err(NoAnswer::NotFound), Err(NoAnswer::TimedOut), Ok(failed)] {
            let memory = MacTools::with(answer.clone()).memory();
            assert_eq!(memory, json!({"ok": false, "error": "sysctl/vm_stat unavailable"}), "{answer:?}");
        }
        let no_total = MacTools { said: BTreeMap::from([("vm_stat", Ok(MacTools::said(MacTools::VM_STAT)))]) };
        assert_eq!(no_total.memory(), json!({"ok": false, "error": "sysctl/vm_stat unavailable"}));
    }

    #[test]
    fn a_mac_whose_tools_say_what_is_not_read_is_refused_and_not_zeros() {
        // Every vm_stat the rule does not read is the rule's to list (rules vm_stat.rs); these show its refusal reaching the answer.
        let no_wired: Vec<&str> = MacTools::VM_STAT.lines().filter(|line| !line.starts_with("Pages wired down")).collect();
        for text in [String::new(), no_wired.join("\n"), MacTools::VM_STAT.replace("133478.", "many.")] {
            let memory = MacTools::with(Ok(MacTools::said(&text))).memory();
            assert_eq!(memory, json!({"ok": false, "error": "vm_stat said what rules::VmStat does not read"}), "{text}");
        }
        let mut words = MacTools::with(Ok(MacTools::said(MacTools::VM_STAT)));
        words.said.insert("sysctl -n hw.memsize", Ok(MacTools::said("sixteen\n")));
        assert_eq!(words.memory(), json!({"ok": false, "error": "sysctl said no number"}));
    }

    #[test]
    fn processor_lines_are_read_as_totals_and_idle() {
        let rows = MachineState::parse_cpu_times("cpu 1 2 3 4 5\ncpu0 1 1 1 1\ncpux 9\nintr 5\n");
        assert_eq!(rows, [("cpu".to_string(), 15, 9), ("cpu0".to_string(), 4, 1)]);
    }

    #[test]
    fn percentages_are_between_two_readings() {
        let (before, after) = (
            vec![("cpu".to_string(), 100, 50), ("cpu0".to_string(), 100, 50), ("cpu1".to_string(), 100, 50)],
            vec![("cpu".to_string(), 200, 100), ("cpu0".to_string(), 100, 50), ("cpu1".to_string(), 200, 150)],
        );
        assert_eq!(
            MachineState::cpu_percentages(Some(&before), &after),
            json!({"total": 50.0, "cores": [null, 0.0]}),
            "a core that did not tick between the two is measured by nobody; negative: a core idle all along is a measured 0"
        );
        // Issue #137: a share no two readings give is null, and the Server card draws a gap and «—», not an idle processor.
        assert_eq!(MachineState::cpu_percentages(None, &after), json!({"total": null, "cores": []}), "the first reading");
        assert_eq!(
            MachineState::cpu_percentages(Some(&Vec::new()), &Vec::new()),
            json!({"total": null, "cores": []}),
            "a Mac, which has no /proc/stat"
        );
    }

    #[test]
    fn a_rate_is_the_difference_over_the_time() {
        let (before, after) = (json!({"a": 100}), json!({"a": 300}));
        assert_eq!(MachineState::rate_delta(Some(&before), &after, 2.0, &["a"]), json!({"aPerSec": 100}));
        assert_eq!(
            MachineState::rate_delta(Some(&before), &before, 2.0, &["a"]),
            json!({"aPerSec": 0}),
            "negative: a counter that stood still is a measured 0"
        );
        // Issue #137: a rate no two readings give is null — the Server card drew it as 0 B/s.
        assert_eq!(MachineState::rate_delta(None, &after, 2.0, &["a"]), json!({"aPerSec": null}), "the first reading");
        assert_eq!(
            MachineState::rate_delta(Some(&json!({})), &json!({}), 2.0, &["a"]),
            json!({"aPerSec": null}),
            "a Mac keeps no counter"
        );
        assert_eq!(
            MachineState::rate_delta(Some(&after), &before, 2.0, &["a"]),
            json!({"aPerSec": null}),
            "a counter that went back was reset"
        );
    }

    #[test]
    fn a_machine_without_the_counters_files_keeps_no_counter() {
        // Issue #137: a Mac has no /proc; its counters were zeros, and its disks and network 0 B/s on the Server card.
        assert_eq!((MachineState::disk_counts(None), MachineState::net_counts(None)), (json!({}), json!({})));
        let disks = "   8       0 sda 100 0 4 0 50 0 8 0 0 0 0 0 0 0\n   8       1 sda1 100 0 4 0 50 0 8 0 0 0 0 0 0 0\n";
        assert_eq!(
            MachineState::disk_counts(Some(disks)),
            json!({"readBytes": 2048, "writeBytes": 4096}),
            "negative: a machine with the file counts its disks, and a partition not twice"
        );
        let net =
            "Inter-|   Receive\n face |bytes\n    lo: 900 0 0 0 0 0 0 0 900\n  eth0: 1000 0 0 0 0 0 0 0 2000 0 0 0 0 0 0 0\n";
        assert_eq!(
            MachineState::net_counts(Some(net)),
            json!({"rxBytes": 1000, "txBytes": 2000}),
            "negative: a machine with the file counts its network, and not its loopback"
        );
    }

    #[test]
    fn a_share_of_a_memory_not_known_is_measured_by_nobody() {
        let read = |figures: Value| MachineState::with_used_share(figures)["usedPct"].clone();
        assert_eq!(read(json!({"ok": true, "totalMiB": 16384, "usedMiB": 13344})), json!(81.4));
        assert_eq!(
            read(json!({"ok": true, "totalMiB": 16384, "usedMiB": 0})),
            json!(0.0),
            "negative: a memory nobody uses is a measured 0"
        );
        // Issue #137: a share of a total nobody knows was 0 %, an empty machine on the Server card.
        assert_eq!(read(json!({"ok": true, "totalMiB": 0, "usedMiB": 0})), Value::Null, "a total of nothing");
        assert_eq!(read(json!({"ok": true, "totalMiB": 16384})), Value::Null, "a used part not said");
        let refused = json!({"ok": false, "error": "sysctl/vm_stat unavailable"});
        assert_eq!(MachineState::with_used_share(refused.clone()), refused, "a memory that was not read stays its refusal");
    }

    #[test]
    fn a_card_figure_not_reported_is_measured_by_nobody() {
        // Issue #211: the controller drew every figure the card did not name as 0 — an unread card shown idle (0 W, 0 %, 0 °C),
        // while the scout's own rows name the refusal null. The comment said «none»; now the code says it.
        let figures = MachineState::card_figures(&json!({"name": "a card"}));
        assert_eq!(
            figures,
            json!({"ok": true, "utilPct": null, "memoryUsedMiB": null, "memoryTotalMiB": null, "memoryPct": null, "temperatureC": null, "powerW": null})
        );
        let garbage = MachineState::card_figures(&json!({"utilPct": "[N/A]", "powerW": "unknown"}));
        assert_eq!(garbage["utilPct"], Value::Null, "a figure said as words is no measurement");
        assert_eq!(garbage["powerW"], Value::Null);
        // Negative: a measured 0 stays 0 — a card idle at 0 W is not a card nobody read.
        let zero =
            MachineState::card_figures(&json!({"utilPct": 0, "memUsedMiB": 0, "memTotalMiB": 24576, "tempC": 0, "powerW": 0}));
        assert_eq!(
            zero,
            json!({"ok": true, "utilPct": 0.0, "memoryUsedMiB": 0.0, "memoryTotalMiB": 24576.0, "memoryPct": 0.0, "temperatureC": 0.0, "powerW": 0.0})
        );
        let measured = MachineState::card_figures(
            &json!({"utilPct": 7, "memUsedMiB": 2048, "memTotalMiB": 24576, "tempC": 41, "powerW": 55.5}),
        );
        assert_eq!(
            measured,
            json!({"ok": true, "utilPct": 7.0, "memoryUsedMiB": 2048.0, "memoryTotalMiB": 24576.0, "memoryPct": 8.3, "temperatureC": 41.0, "powerW": 55.5})
        );
    }

    #[test]
    fn a_memory_share_of_a_card_total_not_reported_is_measured_by_nobody() {
        // Issue #211: memoryPct was 0 % where the card named no total — an empty card, not an unread one. The rule is
        // with_used_share's (issue #137): a share of a total nobody knows is null, and a total of nothing gives no share either.
        let share = |card: Value| MachineState::card_figures(&card)["memoryPct"].clone();
        assert_eq!(share(json!({"memUsedMiB": 2048})), Value::Null, "a total not said");
        assert_eq!(share(json!({"memTotalMiB": 24576})), Value::Null, "a used part not said");
        assert_eq!(share(json!({"memUsedMiB": 0, "memTotalMiB": 0})), Value::Null, "a total of nothing");
        assert_eq!(
            share(json!({"memUsedMiB": 0, "memTotalMiB": 24576})),
            json!(0.0),
            "negative: a memory nobody uses is a measured 0"
        );
    }
}
