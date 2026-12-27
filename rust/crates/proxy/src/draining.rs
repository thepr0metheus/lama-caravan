//! The public state follows the listener. Each process leaving it publishes only its own active
//! rows, never a previous aggregate. A replacement reads those rows afresh on each turn (#740).

use crate::config::ProxyConfig;
use crate::drain::Drain;
use files::AtomicFile;
use os::Signals;
use rules::{Coerce, EntrySocket};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

mod legacy;
use legacy::Legacy;

/// The predecessors this writer is responsible for showing.
pub(crate) struct Draining {
    folder: PathBuf,
    /// Those the controller or the public file named: one of them that does not report is said to be missing.
    pids: BTreeSet<u32>,
    /// Those that nobody named and that report by themselves: their controller was away longer than the public file is believed (issue #793).
    alone: BTreeSet<u32>,
    legacy: Option<Legacy>,
}

impl Draining {
    fn folder(path: &Path) -> PathBuf {
        path.with_added_extension("drains")
    }

    /// The lock must survive the atomic replacement of the public file.
    /// A successor may win it first and keep it for its entire lifetime. Once told to leave,
    /// this writer needs only its private file, even if it never owned the public one.
    pub(crate) fn lock(path: &Path, drain: &Drain, turn: Duration) -> io::Result<Option<File>> {
        let folder = Self::folder(path);
        fs::create_dir_all(&folder)?;
        let file = File::options().create(true).append(true).open(folder.join("writer"))?;
        while !drain.is_on() {
            match file.try_lock() {
                Ok(()) => return Ok(Some(file)),
                Err(TryLockError::WouldBlock) => std::thread::sleep(turn),
                Err(TryLockError::Error(error)) => return Err(error),
            }
        }
        Ok(None)
    }

    pub(crate) fn before(config: &ProxyConfig, epoch: impl Fn() -> f64) -> Self {
        let folder = Self::folder(&config.state_file);
        let previous = Self::read(&config.state_file, epoch);
        let mut pids = BTreeSet::new();
        if let Some(ids) = &config.drains {
            pids.extend(ids);
        }
        if let Some(state) = &previous {
            // Even a controller that passes a list cannot name a proxy orphaned by a cold restart.
            // The previous writer releases the lock only after publishing its own active requests.
            pids.extend(state.get("pid").and_then(Value::as_u64).and_then(|pid| u32::try_from(pid).ok()));
            if let Some(drains) = state.get("drains").and_then(Value::as_array) {
                pids.extend(drains.iter().filter_map(Value::as_u64).filter_map(|pid| u32::try_from(pid).ok()));
            }
        }
        pids.retain(|pid| *pid > 0 && *pid != std::process::id());
        // A killed writer or a container restart can leave a file without its reader.
        Self::clear(&folder, |pid| !pids.contains(&pid) && !Signals::alive(i64::from(pid)));
        let legacy = previous
            .as_ref()
            .and_then(|state| Legacy::from_state(state, &config.journal_folder))
            .filter(|legacy| pids.contains(&legacy.pid));
        Self { folder, pids, alone: BTreeSet::new(), legacy }
    }

    /// The process whose report a file here is: whole, under its number, or the temporary file of its write, which a process that ends in
    /// the middle of one leaves (#654). `None` for any other file.
    fn writer_of(name: &str) -> Option<u32> {
        let number = |word: &str| word.parse::<u32>().ok().filter(|pid| pid.to_string() == word);
        match AtomicFile::of_temporary(name) {
            Some((report, writer)) => number(report).filter(|pid| *pid == writer),
            None => number(name),
        }
    }

    /// Removes the reports of the processes that `ended`, and no other file.
    fn clear(folder: &Path, ended: impl Fn(u32) -> bool) {
        for file in fs::read_dir(folder).into_iter().flatten().flatten() {
            if file.file_name().to_str().and_then(Self::writer_of).is_some_and(&ended) {
                drop(fs::remove_file(file.path()));
            }
        }
    }

    pub(crate) fn empty(&self) -> bool {
        self.pids.is_empty() && self.alone.is_empty()
    }

    /// The processes that nobody named and whose reports lie here, fresh or not: `include` reads them. This process may have the number of one that ended.
    fn unnamed(&self) -> BTreeSet<u32> {
        let files = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let writers = files.filter_map(|file| file.file_name().to_str().and_then(Self::writer_of));
        writers.filter(|pid| !self.pids.contains(pid) && *pid != std::process::id()).collect()
    }

    fn read(path: &Path, epoch: impl Fn() -> f64) -> Option<Value> {
        let state: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
        // Sample after reading: the writer can cross a second while we build our board.
        // Allow a small backwards clock step, without extending the stale limit.
        const CLOCK_SKEW_SECONDS: f64 = 2.0;
        let age = epoch() - state.get("time")?.as_f64()?;
        (-CLOCK_SKEW_SECONDS..=EntrySocket::STALE_SECONDS).contains(&age).then_some(state)
    }

    /// Only routing and lifecycle metadata crosses a handover. In particular, the normal
    /// request summary includes a preview of the client's message.
    fn metadata(item: &mut Value) {
        if let Some(fields) = item.as_object_mut() {
            fields.retain(|field, _| {
                matches!(
                    field.as_str(),
                    "id" | "route"
                        | "routeId"
                        | "clientDeadline"
                        | "startedAt"
                        | "queue"
                        | "slotAt"
                        | "priority"
                        | "phase"
                        | "routedOutputId"
                        | "routedOutputName"
                        | "cloudPoolId"
                        | "poolStepId"
                        | "providerId"
                        | "upstream"
                        | "upstreamType"
                        | "upstreamHost"
                        | "upstreamPort"
                        | "readerFor"
                        | "bytes"
                        | "chunks"
                )
            });
        }
    }

    pub(crate) fn publish(path: &Path, mut state: Value) -> io::Result<()> {
        if let Some(agents) = state.get_mut("agents").and_then(Value::as_object_mut) {
            agents.retain(|_, row| {
                Coerce::put(row, "recent", json!([]));
                let Some(Value::Array(items)) = row.get_mut("active") else { return false };
                items.iter_mut().for_each(Self::metadata);
                !items.is_empty()
            });
        }
        let file = Self::folder(path).join(std::process::id().to_string());
        AtomicFile::write_private(&file, state.to_string().as_bytes())
    }

    pub(crate) fn include(&mut self, state: &mut Value, epoch: impl Fn() -> f64) {
        let now = epoch();
        let (mut missing, mut oldest) = (Vec::new(), now);
        let unnamed = self.unnamed();
        let (folder, legacy) = (&self.folder, &mut self.legacy);
        let runs = |pid: &u32| {
            let runs = Signals::alive(i64::from(*pid));
            if !runs {
                Self::clear(folder, |writer| writer == *pid);
            }
            runs
        };
        let mut shown = |pid: u32| {
            let report = if let Some(legacy) = legacy.as_mut().filter(|legacy| legacy.pid == pid) {
                Coerce::put(state, "legacyDrain", json!(pid));
                legacy.report(now)
            } else {
                Self::read(&folder.join(pid.to_string()), &epoch).filter(|report| report.get("pid") == Some(&json!(pid)))
            };
            if let Some(at) = report.as_ref().and_then(|row| row.get("time")).and_then(Value::as_f64) {
                oldest = oldest.min(at);
            }
            report.is_some_and(|report| Self::merge(state, report))
        };
        self.pids.retain(|pid| {
            let runs = runs(pid);
            if runs && !shown(*pid) {
                missing.push(*pid);
            }
            runs
        });
        // Its report is all that is known of such a one: with none that is fresh there is nobody to wait for.
        self.alone = unnamed.into_iter().filter(|pid| runs(pid) && shown(*pid)).collect();
        if self.legacy.as_ref().is_some_and(|legacy| !self.pids.contains(&legacy.pid)) {
            self.legacy = None;
        }
        Coerce::put(state, "drains", json!(self.pids.union(&self.alone).collect::<Vec<_>>()));
        if oldest < now {
            Coerce::put(state, "oldestDrainAt", json!(oldest));
        }
        if !missing.is_empty() {
            Coerce::put(state, "missingDrains", json!(missing));
        }
    }

    fn merge(state: &mut Value, mut report: Value) -> bool {
        let Some(Value::Object(rows)) = Coerce::take(&mut report, "agents") else { return false };
        let Some(Value::Object(agents)) = state.get_mut("agents") else { return false };
        for (route, mut row) in rows {
            let Some(Value::Array(mut older)) = Coerce::take(&mut row, "active") else { return false };
            Coerce::put(&mut row, "active", json!([]));
            let target = agents.entry(route).or_insert(row);
            let Some(Value::Array(current)) = target.get_mut("active") else { return false };
            current.append(&mut older);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cold_controller_cannot_name_the_proxies_still_answering() {
        let root = std::env::temp_dir().join(format!("caravan-drain-reboot-{}", std::process::id()));
        let config = ProxyConfig::from_lookup(|name| match name {
            "CARAVAN_RUST_ENTRY_PORT" => Some("23998".to_string()),
            "CARAVAN_DATA_DIR" => Some(root.display().to_string()),
            EntrySocket::DRAINS => Some("[]".to_string()),
            _ => None,
        })
        .unwrap();
        fs::create_dir_all(config.state_file.parent().unwrap()).unwrap();
        fs::write(&config.state_file, json!({"time":99, "pid":31, "drains":[29]}).to_string()).unwrap();
        let before = Draining::before(&config, || 100.0);
        assert_eq!(before.pids, BTreeSet::from([29, 31]));
        assert!(Draining::before(&config, || 200.0).empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_drain_may_cross_the_second_but_never_advance_the_aggregate_clock() {
        let pid = std::process::id();
        let root = std::env::temp_dir().join(format!("caravan-drain-clock-{pid}"));
        let path = root.join("state");
        let folder = Draining::folder(&path);
        let mut older = Draining { folder, pids: BTreeSet::from([pid]), alone: BTreeSet::new(), legacy: None };
        for (at, now, accepted) in [
            (101, 100.999, true),
            (100, 100.0, true),
            (102, 100.0, true),
            (102, 99.999, false),
            (200, 100.0, false),
            (100, 100.0 + EntrySocket::STALE_SECONDS, true),
            (100, 100.001 + EntrySocket::STALE_SECONDS, false),
        ] {
            let report = json!({"pid":pid, "time":at, "agents":{"a":{"active":[{"id":"old","phase":"streaming"}]}}});
            Draining::publish(&path, report).unwrap();
            let mut view = json!({"time":now as i64,"agents":{}});
            older.include(&mut view, || now);
            assert_eq!(view.get("missingDrains").is_none(), accepted, "{at} at {now}");
            if accepted {
                assert_eq!(view["agents"]["a"]["active"], json!([{"id":"old","phase":"streaming"}]));
                assert_eq!(view.get("oldestDrainAt").and_then(Value::as_f64), ((at as f64) < now).then_some(at as f64));
            } else {
                assert_eq!(view["missingDrains"], json!([pid]));
                assert_eq!(view["agents"], json!({}));
                assert!(view.get("oldestDrainAt").is_none());
            }
        }
        // The read itself can take the report past the stale limit.
        Draining::publish(&path, json!({"pid":pid, "time":100, "agents":{}})).unwrap();
        let time = std::cell::Cell::new(100.0);
        let mut view = json!({"time":100,"agents":{}});
        older.include(&mut view, || time.replace(101.0 + EntrySocket::STALE_SECONDS));
        assert_eq!(view["missingDrains"], json!([pid]));
        fs::remove_dir_all(root).unwrap();
    }

    /// Issue #793: the controller was away longer than the public file is believed. The proxy it left alone goes on writing its own report, and nobody
    /// names it. Its requests are shown while that report is fresh, and nobody waits for one that is not.
    #[test]
    fn a_proxy_that_nobody_names_is_shown_by_its_own_report() {
        let root = std::env::temp_dir().join(format!("caravan-drain-alone-{}", std::process::id()));
        let config = ProxyConfig::from_lookup(|name| match name {
            "CARAVAN_RUST_ENTRY_PORT" => Some("23998".to_string()),
            "CARAVAN_DATA_DIR" => Some(root.display().to_string()),
            EntrySocket::DRAINS => Some("[]".to_string()),
            _ => None,
        })
        .unwrap();
        let folder = Draining::folder(&config.state_file);
        let shown = |draining: &mut Draining, now: f64| {
            let mut state = json!({"time": now, "agents": {}});
            draining.include(&mut state, || now);
            assert!(state.get("missingDrains").is_none(), "at {now}: {state}");
            let rows = state["agents"].as_object().unwrap().values().flat_map(|row| row["active"].as_array().unwrap());
            let mut rows: Vec<String> = rows.map(|row| row["id"].as_str().unwrap().to_string()).collect();
            rows.sort();
            assert_eq!(state["drains"].as_array().unwrap().len(), rows.len(), "{state}");
            assert_eq!(draining.empty(), rows.is_empty());
            (rows, state.get("oldestDrainAt").and_then(Value::as_f64))
        };
        let nobody = (Vec::new(), None);

        assert_eq!(shown(&mut Draining::before(&config, || 1000.0), 1000.0), nobody, "there is no folder yet");
        fs::create_dir_all(&folder).unwrap();
        let mut others = [(); 3].map(|()| std::process::Command::new("sleep").arg("60").spawn().unwrap());
        let [first, second, reused] = [0, 1, 2].map(|at: usize| others[at].id());
        let report = |file: u32, pid: u32, time: i64, id: &str| {
            let said = json!({"pid": pid, "time": time, "agents": {id: {"active": [{"id": id, "phase": "queued"}]}}});
            fs::write(folder.join(file.to_string()), said.to_string()).unwrap();
        };
        // The public file went stale with the controller, and says nothing of them.
        fs::write(&config.state_file, json!({"time": 900, "pid": first, "drains": []}).to_string()).unwrap();
        report(first, first, 990, "waits");
        report(second, second, 998, "waits too");
        report(reused, first, 999, "a report that is of another process");
        report(std::process::id(), std::process::id(), 999, "of the one whose number is this process's now");
        let mut serving = Draining::before(&config, || 1000.0);
        let both = vec!["waits".to_string(), "waits too".to_string()];
        assert_eq!(shown(&mut serving, 1000.0), (both.clone(), Some(990.0)));
        // One stands still, as after a sleep of the machine, and is shown again with its next report.
        assert_eq!(shown(&mut serving, 1006.0), (vec!["waits too".to_string()], Some(998.0)));
        report(first, first, 1007, "waits");
        assert_eq!(shown(&mut serving, 1008.0), (both, Some(998.0)));
        for other in &mut others {
            other.kill().unwrap();
            other.wait().unwrap();
        }
        assert_eq!(shown(&mut serving, 1008.0), nobody, "they ended");
        assert!(![first, second].iter().any(|pid| folder.join(pid.to_string()).exists()), "their reports went with them");
        fs::remove_dir_all(root).unwrap();
    }

    /// A process that ends between the two halves of a report's write leaves the temporary one, under a name nobody looked for (#654).
    #[test]
    fn a_process_that_ended_in_the_middle_of_its_report_leaves_no_file_and_the_files_of_others_stay() {
        let root = std::env::temp_dir().join(format!("caravan-drain-half-{}", std::process::id()));
        let config = ProxyConfig::from_lookup(|name| match name {
            "CARAVAN_RUST_ENTRY_PORT" => Some("23998".to_string()),
            "CARAVAN_DATA_DIR" => Some(root.display().to_string()),
            _ => None,
        })
        .unwrap();
        let folder = Draining::folder(&config.state_file);
        fs::create_dir_all(&folder).unwrap();
        let mut ended = std::process::Command::new("true").spawn().unwrap();
        let (left, runs) = (ended.id(), std::process::id());
        ended.wait().unwrap();
        let theirs = [left.to_string(), format!("{left}.{left}.3.tmp"), format!("{left}.{left}.12.tmp")];
        let mut others = vec![
            "writer".to_string(),
            runs.to_string(),
            format!("{runs}.{runs}.3.tmp"),
            format!("{left}.{runs}.3.tmp"),
            format!("{left}.{left}.x.tmp"),
            format!("{left}.{left}..tmp"),
            format!("{left}.3.tmp"),
            format!("{left}.tmp"),
            format!("a.{left}.{left}.3.tmp"),
        ];
        others.sort();
        let put = || theirs.iter().chain(&others).for_each(|name| fs::write(folder.join(name), "{}").unwrap());
        let there = || {
            let names = fs::read_dir(&folder).unwrap().flatten();
            let mut names: Vec<String> = names.map(|file| file.file_name().into_string().unwrap()).collect();
            names.sort();
            names
        };

        put();
        let mut serving =
            Draining { folder: folder.clone(), pids: BTreeSet::from([left, runs]), alone: BTreeSet::new(), legacy: None };
        serving.include(&mut json!({"agents": {}}), || 100.0);
        assert_eq!(there(), others, "a predecessor of this process left while it served");
        put();
        Draining::before(&config, || 100.0);
        assert_eq!(there(), others, "one was killed before this process came, and nobody named it");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_live_drain_must_report_freshly_and_never_copy_the_prompt() {
        let pid = std::process::id();
        let root = std::env::temp_dir().join(format!("caravan-drains-{pid}"));
        let path = root.join("state");
        let folder = Draining::folder(&path);
        let mut older = Draining { folder: folder.clone(), pids: BTreeSet::from([pid]), alone: BTreeSet::new(), legacy: None };
        let view = || json!({"agents": {"a": {"active": [{"id": "new"}]}}});
        let mut missing = view();
        older.include(&mut missing, || 100.0);
        assert_eq!(missing["missingDrains"], json!([pid]));
        let report = json!({"time": 100, "pid": pid, "agents": {"a": {
            "active": [{"id":"old", "request":{"lastTextPreview":"private"}, "phase":"queued","queue":{"since": 80}}],
            "recent": [{"id":"done", "request":{"lastTextPreview":"private"}}]}}});
        Draining::publish(&path, report).unwrap();
        let file = folder.join(pid.to_string());
        assert!(!fs::read_to_string(&file).unwrap().contains("private"));
        let mut fresh = view();
        older.include(&mut fresh, || 101.0);
        assert_eq!(fresh["agents"]["a"]["active"][1]["queue"]["since"], 80);
        assert!(fresh.get("missingDrains").is_none());
        let mut stale = view();
        older.include(&mut stale, || 101.0 + EntrySocket::STALE_SECONDS);
        assert_eq!(stale["missingDrains"], json!([pid]));
        assert_eq!(stale["agents"], view()["agents"]);
        for invalid in [json!({"pid":pid, "time":"100", "agents":{}}), json!({"pid":pid+1, "time":100, "agents":{}})] {
            Draining::publish(&path, invalid).unwrap();
            let mut rejected = view();
            older.include(&mut rejected, || 100.0);
            assert_eq!(rejected["missingDrains"], json!([pid]));
        }
        fs::write(file, "{").unwrap();
        let mut broken = view();
        older.include(&mut broken, || 102.0);
        assert_eq!(broken["missingDrains"], json!([pid]));
        fs::remove_dir_all(root).unwrap();
    }
}
