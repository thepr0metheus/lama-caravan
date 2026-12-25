//! What a machine is made of, as its scout reads it, with what the operator wrote beside it. The page of the machine's hardware (issue #109) reads both
//! and works the speeds out. The scout's reading passes as it came, a refusal too. The notes are the controller's: kept in the board's document under
//! `hardwareNotes`, by machine and then by part, so a scout put on anew keeps them, as a machine's settings are kept (machine_settings.rs). A note says
//! what a machine cannot tell: a slot's name on the board, what a disk or a memory module is sold to do.

use super::machine_measure::MachineMeasure;
use super::scout::ScoutCall;
use crate::app::App;
use crate::store::topology::Topology;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};

/// What a note's field takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoteKind {
    /// Words: a slot's name on the board, a label of the operator's.
    Words,
    /// A speed in GB/s: what a disk is sold to read or to write.
    Speed,
    /// Megatransfers a second: what a memory module is sold to run at.
    Rate,
}

/// One change of a note, checked.
#[derive(Debug, Clone, PartialEq)]
pub enum NoteChange {
    /// The field takes the value.
    Set(&'static str, Value),
    /// The field goes.
    Clear(&'static str),
}

impl NoteChange {
    /// The fields a note may hold, and what each takes.
    const FIELDS: [(&'static str, NoteKind); 5] = [
        ("slot", NoteKind::Words),
        ("label", NoteKind::Words),
        ("readGBs", NoteKind::Speed),
        ("writeGBs", NoteKind::Speed),
        ("ratedMts", NoteKind::Rate),
    ];
    const WORDS_MOST: usize = 60;
    const SPEED_MOST: f64 = 1000.0;
    const RATE_MOST: f64 = 20_000.0;

    /// What `field` and `value` ask for: no value, `null` or empty words clear the field. A field no note holds, a speed that is no positive number
    /// and a rate that is no whole one are refused in words: a guess written down would be drawn as the machine's own figure.
    pub fn read(field: &str, value: Option<&Value>) -> Result<Self, AppError> {
        let (name, kind) = Self::FIELDS.iter().find(|(name, _)| *name == field).copied().ok_or_else(|| {
            AppError::new(format!("a note holds no field {field:?}: it holds slot, label, readGBs, writeGBs and ratedMts"))
        })?;
        // Only no value, null and empty words clear: a 0 is a value, and a speed of 0 is refused, not taken for "clear" (`Coerce::text` reads 0 as "").
        let said = value.filter(|value| match value {
            Value::Null => false,
            Value::String(words) => !Coerce::strip(words).is_empty(),
            _ => true,
        });
        let Some(said) = said else {
            return Ok(Self::Clear(name));
        };
        match kind {
            NoteKind::Words => {
                let words: String = Coerce::strip(&Coerce::str_of(Some(said))).chars().take(Self::WORDS_MOST).collect();
                Ok(Self::Set(name, json!(words)))
            }
            NoteKind::Speed => Coerce::float(said)
                .filter(|speed| speed.is_finite() && *speed > 0.0 && *speed <= Self::SPEED_MOST)
                .map(|speed| Self::Set(name, json!(speed)))
                .ok_or_else(|| AppError::new(format!("{name} is a speed in GB/s, above 0 and up to {}", Self::SPEED_MOST))),
            NoteKind::Rate => Coerce::float(said)
                .filter(|rate| rate.fract() == 0.0 && *rate >= 1.0 && *rate <= Self::RATE_MOST)
                .map(|rate| Self::Set(name, json!(rate as i64)))
                .ok_or_else(|| AppError::new(format!("{name} is a whole number of MT/s, from 1 to {}", Self::RATE_MOST))),
        }
    }

    /// The change made on a part's note; whether the note still holds anything.
    fn apply(&self, note: &mut Map<String, Value>) -> bool {
        match self {
            Self::Set(field, value) => {
                note.insert((*field).to_string(), value.clone());
            }
            Self::Clear(field) => {
                note.shift_remove(*field);
            }
        }
        !note.is_empty()
    }
}

/// The hardware of the machines, as their scouts read it, and the operator's notes on it.
pub struct MachineHardware<'app> {
    app: &'app App,
}

impl<'app> MachineHardware<'app> {
    const SECTION: &'static str = "hardwareNotes";
    const PATH: &'static str = "/api/host/hardware";
    /// A first reading runs `nvidia-smi`, `lspci` and `udevadm` on the machine: a few seconds at most, and the scout keeps it a minute.
    const READ_TIMEOUT: u64 = 20;
    /// A part is named by the page: `pci:<address>` for a device, `disk:<model>` for a disk's model, `memory:<part number>` for a module's.
    const PART_MOST: usize = 160;

    /// The hardware of `app`'s machines.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// `{ok: true, hostId, hardware, notes, measures}`: what the machine's scout read, as it said it, the notes kept for the machine by part, and
    /// what its measurements found by part (machine_measure.rs). `hardware` is
    /// `{ok: false, error}` when the scout could not be asked or knows no such path: a scout older than the hardware reading, which is not a machine
    /// with nothing in it. 400 without `hostId`, 404 for a machine that never reported.
    pub fn reading(&self, host_id: &str) -> Result<Value, AppError> {
        let scout = ScoutCall::of_host(self.app, host_id)?;
        let hardware = scout.read(Self::PATH, Self::READ_TIMEOUT);
        let measures = MachineMeasure::of(self.app).kept(scout.host_id());
        Ok(
            json!({"ok": true, "hostId": scout.host_id(), "hardware": hardware, "notes": self.notes(scout.host_id()), "measures": measures}),
        )
    }

    /// The notes kept for a machine: `{part: {field: value}}`, empty for none.
    pub fn notes(&self, host_id: &str) -> Value {
        let kept = self.app.admin.change(|doc| Topology::of(doc).named(Self::SECTION).get(host_id).cloned());
        kept.filter(Value::is_object).unwrap_or_else(|| json!({}))
    }

    /// Sets or clears one field of one part's note and answers `{ok, hostId, part, notes}`. A part left with no field goes, and so does a machine
    /// left with no part. 400 without `hostId` or `part`, for a field no note holds or a value it does not take; 404 for a machine that never reported.
    pub fn note(
        &self,
        host_id: Option<&Value>,
        part: Option<&Value>,
        field: Option<&Value>,
        value: Option<&Value>,
    ) -> Result<Value, AppError> {
        let host_id = Coerce::strip(&Coerce::text(host_id)).to_string();
        let part = Coerce::strip(&Coerce::text(part)).to_string();
        if host_id.is_empty() || part.is_empty() {
            return Err(AppError::new("hostId and part are required"));
        }
        if part.chars().count() > Self::PART_MOST {
            return Err(AppError::new(format!("part is a key of at most {} letters", Self::PART_MOST)));
        }
        let change = NoteChange::read(&Coerce::text(field), value)?;
        let known =
            self.app.admin.change(|doc| Topology::of(doc).hosts().get(&host_id).is_some_and(|host| Coerce::truthy(Some(host))));
        if !known {
            return Err(AppError::with_status(format!("no scout has reported for host {host_id}"), 404));
        }
        let notes = self.app.admin.saving(|doc| Self::changed(Topology::of(doc).named(Self::SECTION), &host_id, &part, &change));
        Ok(json!({"ok": true, "hostId": host_id, "part": part, "notes": notes}))
    }

    /// The machine's notes after the change, written into `kept`.
    fn changed(kept: &mut Map<String, Value>, host_id: &str, part: &str, change: &NoteChange) -> Value {
        // absent-ok: a machine with no note yet starts with none.
        let mut machine = kept.get(host_id).and_then(Value::as_object).cloned().unwrap_or_default();
        // absent-ok: a part with no note yet starts with none.
        let mut note = machine.get(part).and_then(Value::as_object).cloned().unwrap_or_default();
        if change.apply(&mut note) {
            machine.insert(part.to_string(), Value::Object(note));
        } else {
            machine.shift_remove(part);
        }
        if machine.is_empty() {
            kept.shift_remove(host_id);
            return json!({});
        }
        let notes = Value::Object(machine);
        kept.insert(host_id.to_string(), notes.clone());
        notes
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test stops where it found something wrong")]

    use super::*;
    use crate::tests::{StandIn, TestApp, TestFolder};
    use std::sync::Arc;

    fn with_machine(name: &str, agent_url: &str) -> (TestFolder, Arc<App>) {
        let folder = TestFolder::new(name);
        let app = TestApp::over(&folder.path, &[]);
        let host = json!({"id": "box", "agentUrl": agent_url});
        app.admin.change(|doc| {
            Topology::of(doc).hosts().insert("box".to_string(), host);
        });
        (folder, app)
    }

    fn refusal(asked: Result<NoteChange, AppError>) -> String {
        asked.err().map(|error| error.message).unwrap_or_default()
    }

    #[test]
    fn a_note_takes_only_its_fields_and_the_values_each_takes() {
        assert_eq!(NoteChange::read("slot", Some(&json!("  M.2_1 "))).unwrap(), NoteChange::Set("slot", json!("M.2_1")));
        assert_eq!(
            NoteChange::read("label", Some(&json!("x".repeat(80)))).unwrap(),
            NoteChange::Set("label", json!("x".repeat(60)))
        );
        assert_eq!(NoteChange::read("readGBs", Some(&json!("3.1"))).unwrap(), NoteChange::Set("readGBs", json!(3.1)));
        assert_eq!(NoteChange::read("ratedMts", Some(&json!(6000))).unwrap(), NoteChange::Set("ratedMts", json!(6000)));
        for empty in [None, Some(json!(null)), Some(json!("")), Some(json!("  "))] {
            assert_eq!(NoteChange::read("writeGBs", empty.as_ref()).unwrap(), NoteChange::Clear("writeGBs"), "{empty:?} clears");
        }
        assert!(refusal(NoteChange::read("serial", Some(&json!("A1")))).contains("no field \"serial\""));
        assert!(refusal(NoteChange::read("readGBs", Some(&json!(0)))).contains("above 0"), "a speed of nothing is no speed");
        assert!(refusal(NoteChange::read("readGBs", Some(&json!("fast")))).contains("GB/s"));
        assert!(refusal(NoteChange::read("ratedMts", Some(&json!(4800.5)))).contains("whole number"), "not cut to 4800");
    }

    #[test]
    fn notes_are_kept_by_machine_and_part_and_an_emptied_one_goes() {
        let (_folder, app) = with_machine("hardware-notes", "http://10.0.0.5:8092");
        let hardware = MachineHardware::of(&app);
        let note = |part: &str, field: &str, value: Value| {
            hardware.note(Some(&json!("box")), Some(&json!(part)), Some(&json!(field)), Some(&value)).unwrap()
        };
        note("pci:0000:02:00.0", "slot", json!("M.2_1"));
        let answer = note("disk:Samsung SSD 980 500GB", "readGBs", json!(3.1));
        assert_eq!(
            answer["notes"],
            json!({"pci:0000:02:00.0": {"slot": "M.2_1"}, "disk:Samsung SSD 980 500GB": {"readGBs": 3.1}})
        );
        assert_eq!(hardware.notes("box"), answer["notes"], "what is answered is what is kept");
        note("pci:0000:02:00.0", "slot", json!(""));
        assert_eq!(hardware.notes("box"), json!({"disk:Samsung SSD 980 500GB": {"readGBs": 3.1}}), "a part with no field goes");
        note("disk:Samsung SSD 980 500GB", "readGBs", json!(null));
        assert_eq!(hardware.notes("box"), json!({}));
        assert!(
            app.admin.change(|doc| Topology::of(doc).named("hardwareNotes").get("box").is_none()),
            "a machine with no part goes"
        );
    }

    #[test]
    fn a_note_needs_a_machine_that_reported_and_a_part() {
        let (_folder, app) = with_machine("hardware-notes-refused", "http://10.0.0.5:8092");
        let hardware = MachineHardware::of(&app);
        let ghost =
            hardware.note(Some(&json!("ghost")), Some(&json!("pci:x")), Some(&json!("slot")), Some(&json!("A"))).unwrap_err();
        assert_eq!((ghost.status, ghost.message.as_str()), (404, "no scout has reported for host ghost"));
        let no_part = hardware.note(Some(&json!("box")), None, Some(&json!("slot")), Some(&json!("A"))).unwrap_err();
        assert_eq!((no_part.status, no_part.message.as_str()), (400, "hostId and part are required"));
        assert_eq!(hardware.notes("ghost"), json!({}), "nothing was kept for it");
    }

    #[test]
    fn the_reading_passes_the_scouts_answer_with_the_notes() {
        let said = br#"{"ok": true, "system": "linux", "board": {"name": "X870E"}}"#.to_vec();
        let scout = StandIn::table(vec![(
            "/api/host/hardware".to_string(),
            "200 OK".to_string(),
            "Content-Type: application/json\r\n".to_string(),
            said,
        )]);
        let (_folder, app) = with_machine("hardware-reading", scout.address());
        let hardware = MachineHardware::of(&app);
        hardware
            .note(Some(&json!("box")), Some(&json!("pci:0000:01:00.0")), Some(&json!("slot")), Some(&json!("PCIEX16_1")))
            .unwrap();
        assert_eq!(
            hardware.reading("box").unwrap(),
            json!({"ok": true, "hostId": "box", "hardware": {"ok": true, "system": "linux", "board": {"name": "X870E"}},
                   "notes": {"pci:0000:01:00.0": {"slot": "PCIEX16_1"}}, "measures": {}})
        );
        assert_eq!(scout.targets(), ["/api/host/hardware"]);
    }

    #[test]
    fn a_scout_that_knows_no_hardware_path_is_said_and_is_no_empty_machine() {
        let scout = StandIn::table(Vec::new());
        let (_folder, app) = with_machine("hardware-old-scout", scout.address());
        let answer = MachineHardware::of(&app).reading("box").unwrap();
        assert_eq!(answer["hardware"]["ok"], json!(false));
        assert!(answer["hardware"]["error"].as_str().is_some_and(|words| !words.is_empty()), "{answer}");
        assert!(answer["hardware"].get("pci").is_none(), "negative: no empty list of devices drawn as a machine with none");
        let unknown = MachineHardware::of(&app).reading("ghost").unwrap_err();
        assert_eq!(unknown.status, 404);
        assert_eq!(MachineHardware::of(&app).reading("").unwrap_err().message, "hostId is required");
    }
}
