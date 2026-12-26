//! Reboot or power off a fleet host from the board, and when it goes off by itself.

use super::controller_machine::ControllerMachine;
use super::machine_scout::MachineScout;
use super::scout::ScoutCall;
use crate::app::App;
use crate::common::daytime::Daytime;
use crate::paths::HostIds;
use crate::store::topology::Topology;
use os::LocalTime;
use plumbing::Ticking;
use plumbing::log::Log;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::sync::Arc;
use std::time::Duration;

/// The power of the machines with a scout.
pub struct HostPower<'app> {
    app: &'app App,
}

impl<'app> HostPower<'app> {
    const ACTIONS: [&'static str; 2] = ["reboot", "poweroff"];
    /// The board settles after a start of the controller before the schedules are first looked at.
    const SETTLES: Duration = Duration::from_secs(20);
    /// How often they are looked at: a machine goes off within its minute or the two after it (`tick`).
    const LOOKS: Duration = Duration::from_secs(60);

    /// The power of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The named host rebooted or powered off through its scout: the controller's own machine through the scout on it.
    pub fn act(&self, body: &Value, action: &str) -> Result<Value, AppError> {
        if !Self::ACTIONS.contains(&action) {
            return Err(AppError::new(format!("unknown action: {action}")));
        }
        let mut host_id = Coerce::stripped(body.get("hostId"));
        if host_id.is_empty() {
            return Err(AppError::new("hostId is required"));
        }
        if HostIds::is_controller(&host_id) {
            host_id = MachineScout::of(self.app).host_id();
            if host_id.is_empty() {
                return Err(AppError::with_status(MachineScout::NO_SCOUT, 409));
            }
        }
        let result = ScoutCall::of_host(self.app, &host_id)?.post(&format!("/api/host/{action}"), &json!({}), 8)?;
        let ok = result.get("ok").is_none_or(|said| Coerce::truthy(Some(said)));
        Ok(json!({"ok": ok, "hostId": host_id, "action": action, "result": result, "at": self.app.now_whole()}))
    }

    /// A schedule as the record keeps it.
    fn normalized(payload: &Value) -> Result<Value, AppError> {
        if !payload.is_object() {
            return Err(AppError::new("schedule must be an object"));
        }
        Ok(json!({
            "enabled": Coerce::truthy(payload.get("enabled")),
            "at": Daytime::hhmm(payload.get("at"), "03:00")?,
            "daily": payload.get("daily").is_none_or(|said| Coerce::truthy(Some(said))),
        }))
    }

    fn minutes(at: &str) -> i64 {
        let (hour, minute) = at.split_once(':').unwrap_or(("3", "0"));
        // absent-ok: a stored time is one `Daytime::hhmm` wrote.
        hour.parse::<i64>().unwrap_or(0) * 60 + minute.parse::<i64>().unwrap_or(0)
    }

    /// A machine's schedule from now on. A time already past today waits for tomorrow.
    pub fn set_schedule(&self, body: &Value) -> Result<Value, AppError> {
        let host_id = Coerce::stripped(body.get("hostId"));
        if host_id.is_empty() {
            return Err(AppError::new("hostId is required"));
        }
        let mut schedule =
            Self::normalized(body.get("schedule").filter(|said| Coerce::truthy(Some(*said))).unwrap_or(&json!({})))?;
        if Coerce::truthy(schedule.get("enabled"))
            && let Some(now) = LocalTime::of(self.app.now_whole())
            && Self::minutes(&Coerce::text(schedule.get("at"))) <= i64::from(now.hour) * 60 + i64::from(now.minute)
        {
            Coerce::put(&mut schedule, "lastFired", json!(now.date()));
        }
        self.app.admin.saving(|doc| {
            Topology::of(doc).power_schedules().insert(host_id.clone(), schedule.clone());
        });
        Ok(json!({"ok": true, "hostId": host_id, "schedule": schedule}))
    }

    /// `{host id: schedule}`.
    pub fn schedules(&self) -> Map<String, Value> {
        self.app.admin.change(|doc| Topology::of(doc).power_schedules().clone())
    }

    /// A schedule keyed to the controller's own id moved onto its machine's node.
    fn adopt_controller_schedule(&self, schedules: &mut Map<String, Value>) -> bool {
        let keys: Vec<String> = schedules.keys().filter(|key| HostIds::is_controller(key)).cloned().collect();
        if keys.is_empty() {
            return false;
        }
        let here = ControllerMachine::of(self.app);
        let target = self.app.admin.change(|doc| here.host_id(Topology::of(doc).hosts().values()));
        if target.is_empty() {
            return false;
        }
        for key in keys {
            let Some(schedule) = schedules.shift_remove(&key) else {
                continue;
            };
            if schedules.contains_key(&target) {
                Log::line(&format!("[host-power-schedule] {key}: dropped — {target} has its own schedule"));
            } else {
                schedules.insert(target.clone(), schedule);
                Log::line(&format!("[host-power-schedule] {key}: moved to {target}, the controller's machine"));
            }
        }
        true
    }

    /// Fires any host poweroff whose minute has arrived.
    pub fn tick(&self) {
        self.look(Log::line);
    }

    /// The same, `says` given each line of what was ordered and what came of it: nobody is at the board at that minute, and the journal alone keeps it.
    fn look(&self, says: impl Fn(&str)) {
        let mut schedules = self.schedules();
        if schedules.is_empty() {
            return;
        }
        let Some(now) = LocalTime::of(self.app.now_whole()) else {
            return;
        };
        let mut changed = self.adopt_controller_schedule(&mut schedules);
        let today = now.date();
        let current = i64::from(now.hour) * 60 + i64::from(now.minute);
        let mut firing = Vec::new();
        for (host_id, schedule) in &mut schedules {
            if !schedule.is_object()
                || !Coerce::truthy(schedule.get("enabled"))
                || Coerce::text(schedule.get("lastFired")) == today
            {
                continue;
            }
            let at = {
                let said = Coerce::text(schedule.get("at"));
                if said.is_empty() { "03:00".to_string() } else { said }
            };
            let minute = Self::minutes(&at);
            if !(minute <= current && current < (minute + 3).min(24 * 60)) {
                continue;
            }
            Coerce::put(schedule, "lastFired", json!(today));
            if !Coerce::truthy(schedule.get("daily")) {
                Coerce::put(schedule, "enabled", json!(false));
            }
            changed = true;
            firing.push((host_id.clone(), at));
        }
        if changed {
            self.app.admin.saving(|doc| {
                *Topology::of(doc).power_schedules() = schedules;
            });
        }
        for (host_id, at) in firing {
            says(&format!("[host-power-schedule] {host_id}: poweroff at {at}"));
            if let Err(error) = self.act(&json!({"hostId": host_id}), "poweroff") {
                says(&format!("[host-power-schedule] {host_id}: poweroff failed: {}", error.message));
            }
        }
    }

    /// The thread that looks at the schedules, for as long as the controller lives.
    pub fn start_thread(app: &Arc<App>) -> std::io::Result<()> {
        Self::watch(app, Self::SETTLES, Self::LOOKS)
    }

    fn watch(app: &Arc<App>, settles: Duration, looks: Duration) -> std::io::Result<()> {
        let app = Arc::clone(app);
        std::thread::Builder::new().name("host-power-schedule".to_string()).spawn(move || {
            std::thread::sleep(settles);
            Ticking::forever("host-power-schedule", looks, || HostPower::of(&app).tick());
        })?;
        Ok(())
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{HandClock, StandIn, TestApp, TestFolder};
    use std::time::Instant;

    #[test]
    fn the_first_look_is_after_twenty_seconds() {
        assert_eq!(HostPower::SETTLES, Duration::from_secs(20));
    }

    #[test]
    fn the_timer_looks_every_minute() {
        assert_eq!(HostPower::LOOKS, Duration::from_secs(60));
    }

    #[test]
    fn a_schedule_reads_with_its_defaults() {
        let schedule = HostPower::normalized(&json!({"enabled": 1})).unwrap();
        assert_eq!(schedule, json!({"enabled": true, "at": "03:00", "daily": true}));
        assert!(HostPower::normalized(&json!(5)).is_err());
        assert_eq!(HostPower::minutes("03:10"), 190);
    }

    /// The machine `hotel`, its scout a stand-in that is asked to power off and does nothing, and the controller's clock in the test's hand.
    struct Hotel {
        folder: TestFolder,
        app: Arc<App>,
        clock: Arc<HandClock>,
        scout: StandIn,
    }

    impl Hotel {
        /// 08:00 in Greenwich: in no zone is that the last half hour of a day, so what is a few minutes on is the same day here.
        const START: i64 = 1_800_000_000;

        fn new(name: &str) -> Self {
            let folder = TestFolder::new(name);
            let clock = HandClock::at(Self::START.unsigned_abs());
            let app = TestApp::with_clock(&folder.path, &[], clock.clone());
            let ok = ("/api/host/poweroff".to_string(), "200 OK".to_string(), String::new(), br#"{"ok": true}"#.to_vec());
            let scout = StandIn::table_whole(vec![ok]);
            app.admin.change(|doc| {
                Topology::of(doc)
                    .hosts()
                    .insert("hotel".to_string(), json!({"id": "hotel", "agentUrl": scout.address(), "checksHostId": true}));
            });
            Self { folder, app, clock, scout }
        }

        /// The schedule saved as the machine's menu saves it, for `minutes` past the start.
        fn save(&self, enabled: bool, minutes: i64, daily: bool) {
            let at = LocalTime::of(Self::START + minutes * 60).unwrap();
            let schedule = json!({"enabled": enabled, "at": format!("{:02}:{:02}", at.hour, at.minute), "daily": daily});
            HostPower::of(&self.app).set_schedule(&json!({"hostId": "hotel", "schedule": schedule})).unwrap();
        }

        /// How many times the machine was asked to power off once `minutes` more have passed and the schedules were looked at.
        fn asked_after(&self, minutes: u64) -> usize {
            self.clock.pass(minutes * 60);
            HostPower::of(&self.app).tick();
            self.asked()
        }

        /// The lines of the journal once `minutes` more have passed and the schedules were looked at.
        fn journal_after(&self, minutes: u64) -> Vec<String> {
            self.clock.pass(minutes * 60);
            let lines = std::cell::RefCell::new(Vec::new());
            HostPower::of(&self.app).look(|line| lines.borrow_mut().push(line.to_string()));
            lines.into_inner()
        }

        /// How many times the machine was asked to power off so far: it is asked nothing else.
        fn asked(&self) -> usize {
            let targets = self.scout.targets();
            assert!(targets.iter().all(|target| target == "/api/host/poweroff?addressed"), "{targets:?}");
            targets.len()
        }

        /// How many times the machine was asked once the thread had it asked `times` times, or in ten seconds.
        fn asked_by_the_thread(&self, times: usize) -> usize {
            let start = Instant::now();
            while self.asked() < times && start.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(5));
            }
            self.asked()
        }

        fn kept(app: &App) -> Value {
            HostPower::of(app).schedules().get("hotel").cloned().unwrap()
        }
    }

    #[test]
    fn a_machine_goes_off_at_its_minute_every_day_or_once_and_one_switched_off_does_not() {
        const DAY: u64 = 24 * 60;
        let hotel = Hotel::new("host-power-fires");
        hotel.save(true, 5, true);
        assert_eq!(hotel.asked_after(4), 0, "a minute before");
        assert_eq!(hotel.asked_after(1), 1, "in its minute");
        assert_eq!(hotel.asked_after(1), 1, "once a day");
        assert_eq!(hotel.asked_after(DAY - 1), 2, "and the next day again");
        hotel.save(true, 10, false);
        assert_eq!(
            (hotel.asked_after(5), &Hotel::kept(&hotel.app)["enabled"]),
            (3, &json!(false)),
            "one of a single day switches itself off"
        );
        assert_eq!(hotel.asked_after(DAY), 3, "and does not come again");
        hotel.save(false, 15, true);
        assert_eq!(hotel.asked_after(5), 3, "one switched off fires nothing");
        // Saved: another controller over the same folder reads what the first one kept.
        assert!(hotel.app.admin.save().unwrap());
        let next = TestApp::over(&hotel.folder.path, &[]);
        assert_eq!(Hotel::kept(&next), Hotel::kept(&hotel.app));
    }

    #[test]
    fn a_late_tick_has_three_minutes_including_the_due_minute() {
        for (late, requests) in [(0, 1), (1, 1), (2, 1), (3, 0)] {
            let hotel = Hotel::new("host-power-late");
            hotel.save(true, 1, false);
            assert_eq!(hotel.asked_after(1 + late), requests, "{late} minutes late");
        }
    }

    #[test]
    fn a_refusal_by_the_first_machine_does_not_cancel_the_second() {
        for status in ["200 OK", "503 Service Unavailable"] {
            let hotel = Hotel::new("host-power-two");
            let first = StandIn::serving(move |_| StandIn::answer(status, "", br#"{"ok":true}"#));
            hotel.app.admin.change(|doc| {
                Topology::of(doc)
                    .hosts()
                    .insert("ahead".into(), json!({"id":"ahead","agentUrl":first.address(),"checksHostId":true}));
            });
            hotel.save(true, 1, false);
            hotel.app.admin.change(|doc| {
                let mut topology = Topology::of(doc);
                let schedules = topology.power_schedules();
                let later = schedules.shift_remove("hotel").unwrap();
                schedules.insert("ahead".into(), later.clone());
                schedules.insert("hotel".into(), later);
            });
            let requests = hotel.asked_after(1);
            assert_eq!(first.targets(), ["/api/host/poweroff?addressed"]);
            assert_eq!(requests, 1, "the first scout returned {status}");
            assert_eq!(hotel.asked_after(1), 1);
            assert_eq!(first.targets().len(), 1);
        }
    }

    #[test]
    fn a_schedule_cannot_power_off_the_machine_that_took_the_address() {
        for checks in [false, true] {
            let hotel = Hotel::new("host-power-other");
            hotel.save(true, 1, true);
            let other = StandIn::table_whole(vec![
                ("/api/pairing".into(), "200 OK".into(), String::new(), br#"{"hostId":"other"}"#.to_vec()),
                (
                    "/api/host/poweroff".into(),
                    "421 Misdirected Request".into(),
                    String::new(),
                    br#"{"scoutHostId":"other"}"#.to_vec(),
                ),
            ]);
            hotel.app.admin.change(|doc| {
                Topology::of(doc)
                    .hosts()
                    .insert("hotel".into(), json!({"id":"hotel","agentUrl":other.address(),"checksHostId":checks}));
            });
            let lines = hotel.journal_after(1);
            assert_eq!(hotel.asked(), 0);
            assert_eq!(other.targets(), [if checks { "/api/host/poweroff?addressed" } else { "/api/pairing" }]);
            assert!(other.asked().iter().all(|head| head.lines().any(|line| line == "X-Caravan-Host: hotel")));
            assert_eq!(lines.len(), 2, "what was ordered, and what came of it: {lines:?}");
            assert!(lines[0].starts_with("[host-power-schedule] hotel: poweroff at "), "{lines:?}");
            let refused = "hotel: another machine answers at its address: other";
            assert_eq!(lines[1], format!("[host-power-schedule] hotel: poweroff failed: {refused}"), "checks: {checks}");
        }
    }

    /// The machine never goes off by itself again until the next day, and nobody saw the refusal: the journal says each one, whatever its reason.
    #[test]
    fn a_schedule_that_came_to_nothing_is_said_in_the_journal() {
        let hotel = Hotel::new("host-power-journal");
        hotel.save(true, 1, true);
        assert_eq!(hotel.journal_after(1).len(), 1, "negative: a machine that took the order has nothing more to say");
        assert_eq!(hotel.asked(), 1);
        hotel.app.admin.change(|doc| {
            Topology::of(doc)
                .hosts()
                .insert("hotel".into(), json!({"id":"hotel","agentUrl":"http://127.0.0.1:1","checksHostId":true}));
        });
        let lines = hotel.journal_after(24 * 60);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[1].starts_with("[host-power-schedule] hotel: poweroff failed: hotel unreachable: "), "{lines:?}");
    }

    #[test]
    fn the_schedules_are_looked_at_by_a_thread_of_their_own() {
        let due = |name: &str, looks: Duration| {
            let hotel = Hotel::new(name);
            hotel.save(true, 1, true);
            hotel.clock.pass(60);
            HostPower::watch(&hotel.app, Duration::ZERO, looks).unwrap();
            hotel
        };
        // The next look is an hour away: the one that fires is the first, right after the board settled.
        assert_eq!(due("host-power-first-look", Duration::from_secs(3600)).asked_by_the_thread(1), 1);
        // And it looks again: the next day's minute is seen by a look after the first.
        let hotel = due("host-power-looks", Duration::from_millis(100));
        assert_eq!(hotel.asked_by_the_thread(1), 1);
        hotel.clock.pass(24 * 60 * 60);
        assert_eq!(hotel.asked_by_the_thread(2), 2);
    }
}
