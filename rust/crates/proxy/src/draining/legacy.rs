//! 2.2.26 stops reporting on SIGTERM. Follow only the ids in its last fresh snapshot.
//! In particular, a journal line can never create a request or send one upstream.

use os::LocalTime;
use rules::Coerce;
use serde_json::{Value, json};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub(super) struct Legacy {
    pub(super) pid: u32,
    agents: Value,
    folder: PathBuf,
    day: String,
    offset: Option<u64>,
}

impl Legacy {
    pub(super) fn from_state(state: &Value, folder: &Path) -> Option<Self> {
        // A second handover can occur while the first generation still has connections.
        let first = state.get("drains").is_none();
        let pid = u32::try_from(state.get(if first { "pid" } else { "legacyDrain" })?.as_u64()?).ok()?;
        let mut agents = state.get("agents")?.clone();
        agents.as_object_mut()?.retain(|_, row| {
            Coerce::put(row, "recent", json!([]));
            let Some(Value::Array(items)) = row.get_mut("active") else { return false };
            items.retain(|item| first || item.get("legacyDrain") == Some(&json!(pid)));
            for item in &mut *items {
                super::Draining::metadata(item);
                Coerce::put(item, "legacyDrain", json!(pid));
            }
            !items.is_empty()
        });
        let day = LocalTime::of(state.get("time")?.as_i64()?)?.date();
        Some(Self { pid, agents, folder: folder.to_owned(), day, offset: None })
    }

    pub(super) fn report(&mut self, now: f64) -> Option<Value> {
        let day = LocalTime::of(now as i64)?.date();
        self.follow().ok()?;
        if day != self.day {
            self.day = day;
            self.offset = Some(0);
            self.follow().ok()?;
        }
        Some(json!({"agents": self.agents}))
    }

    fn follow(&mut self) -> io::Result<()> {
        let path = self.folder.join(format!("{}.jsonl", self.day));
        let file = match File::open(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound && self.offset == Some(0) => return Ok(()),
            result => result?,
        };
        let mut input = BufReader::new(file);
        let length = input.get_ref().metadata()?.len();
        // Cover events between the last snapshot and SIGTERM without replaying a whole day's log.
        let start = self.offset.filter(|offset| *offset <= length).unwrap_or_else(|| length.saturating_sub(1 << 20));
        input.seek(SeekFrom::Start(start))?;
        if start > 0 && self.offset != Some(start) {
            input.skip_until(b'\n')?;
        }
        self.offset = Some(input.stream_position()?);
        let mut line = Vec::new();
        while input.read_until(b'\n', &mut line)? > 0 && line.last() == Some(&b'\n') {
            if let Ok(event) = serde_json::from_slice::<Value>(&line) {
                self.apply(&event);
            }
            self.offset = Some(input.stream_position()?);
            line.clear();
        }
        Ok(())
    }

    fn apply(&mut self, event: &Value) {
        let Some(id) = event.get("requestId").and_then(Value::as_str) else { return };
        let kind = event.get("event").and_then(Value::as_str);
        for row in self.agents.as_object_mut().into_iter().flat_map(|rows| rows.values_mut()) {
            let Some(Value::Array(items)) = row.get_mut("active") else { continue };
            items.retain_mut(|item| {
                if item.get("id").and_then(Value::as_str) != Some(id) {
                    return true;
                }
                match kind {
                    Some("finished" | "blocked" | "client_disconnected_queued") => return false,
                    Some("admitted" | "upstream_started") => {
                        Coerce::put(item, "phase", json!("upstream"));
                        if let Some(active) = event.get("item") {
                            for field in ["slotAt", "routedOutputId", "queue"] {
                                if let Some(value) = active.get(field) {
                                    Coerce::put(item, field, value.clone());
                                }
                            }
                        }
                    }
                    _ => {}
                }
                true
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use files::Journal;

    #[test]
    fn an_old_writer_can_finish_one_request_and_admit_another_across_midnight_and_a_second_release() {
        let root = std::env::temp_dir().join(format!("caravan-legacy-{}", std::process::id()));
        let log = Journal::new(root.clone(), None);
        let now = 1_790_000_000_i64;
        let day = LocalTime::of(now).unwrap().date();
        let later = (now..).step_by(60).find(|at| LocalTime::of(*at).unwrap().date() != day).unwrap();
        let state = json!({"pid": 11, "time": later-60, "agents": {"a": {"active": [
            {"id":"one","phase":"queued","request":{"lastTextPreview":"private"}},
            {"id":"two","phase":"queued","queue":{"since":now}}
        ]}}});
        let mut legacy = Legacy::from_state(&state, &root).unwrap();
        log.append(later - 60, br#"{"requestId":"one","event":"client_disconnected_queued"}"#).unwrap();
        let first = legacy.report((later - 60) as f64).unwrap();
        assert_eq!(first["agents"]["a"]["active"].as_array().unwrap().len(), 1);
        log.append(later, br#"{"requestId":"two","event":"admitted"}"#).unwrap();
        log.append(later, br#"{"requestId":"other","event":"admitted"}"#).unwrap();
        let mut second = legacy.report(later as f64).unwrap();
        assert_eq!(second["agents"]["a"]["active"][0]["phase"], "upstream");
        Coerce::extend(&mut second, &json!({"time":later,"pid":22,"drains":[11],"legacyDrain":11}));
        let mut again = Legacy::from_state(&second, &root).unwrap();
        assert_eq!(again.pid, 11);
        log.append(later, br#"{"requestId":"two","event":"finished"}"#).unwrap();
        assert_eq!(again.report(later as f64).unwrap()["agents"]["a"]["active"], json!([]));
        std::fs::remove_dir_all(root).unwrap();
    }
}
