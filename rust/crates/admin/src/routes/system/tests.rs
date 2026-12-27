//! The driver of a chosen machine as the page asks for it (#768): through the server, and from it to a scout that is made up. No package is installed
//! anywhere: the stand-in writes down what it was asked for.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test stand")]

#[path = "tests/other_machine/tests.rs"]
mod other_machine;
#[path = "tests/watcher/tests.rs"]
mod watcher;

use crate::app::App;
use crate::fleet::gpu_driver::{DriverWatch, MachineDriver};
use crate::fleet::reports::FleetReads;
use crate::routes::AllRoutes;
use crate::tests::{Asked, HandClock, StandIn, TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DRIVER: &str = "/api/gpu-driver";
const MACHINES: &str = "/api/gpu-driver/machines";
const UPDATE: &str = "/api/gpu-driver/update";
const JOB: &str = "/api/gpu-driver/update-status";
const AUTO: &str = "/api/gpu-driver/auto";

/// How an install of a made-up machine ends.
enum Ends {
    /// With code 0, and the package is there.
    Well,
    /// With code 0, and the machine has this version of this package: `apt` goes by its lists of that moment.
    With(&'static str, &'static str),
    /// With this code, and the machine has the driver of before. That may be 0: under Secure Boot an older scout's script goes on after an `apt` that failed.
    Badly(i64),
    /// The scout starts anew and remembers no install, and `apt` goes on without it: so many looks still find the driver of before, the next one the package.
    Forgotten(usize),
    /// It brought nothing, and a person began another install of the same package at once. That one runs, or is over and brought the package.
    Replaced { over: bool },
}

/// What a made-up machine says of itself, its driver and its install.
struct Says {
    scout: &'static str,
    /// The computer's own name: where it is this one's, the machine is the controller's own.
    hostname: String,
    /// The machine that answers at this address by now, where it is another one.
    taken_by: Option<&'static str>,
    /// Whether its scout checks whom a request is for, and names the machine in a job reply.
    checked: bool,
    cards: Value,
    boot: Value,
    facts: Value,
    job: Value,
    /// How many questions about an install hear it run before it ends. None of them: it ends before its request is answered, as quick as a package that is
    /// there already. `None`: it ends when the test says so.
    ends_after: Option<usize>,
    ends: Ends,
    /// How many looks do not find the package yet that `apt` brings without the scout (`Ends::Forgotten`).
    comes_after: Option<usize>,
    /// How many questions about an install that runs get no answer at all.
    silent: usize,
    /// A request for an install gets no answer. After so many questions about it the scout tells of an install of this package: it reads its packages first.
    unheard: Option<(usize, &'static str)>,
    /// What is left of those questions, once the request came.
    begins_after: Option<usize>,
    /// Those questions wait for the test (`Scout::hold`).
    held_unheard: bool,
    /// The answer to a request for an install waits for the test (`Scout::hold`): the install itself begins after it.
    held_install: bool,
    installs: Vec<String>,
    /// How many times its packages were read.
    looks: usize,
    /// The look at its packages from which on they wait for the test (`Scout::hold`).
    held_from: usize,
}

impl Says {
    fn row(package: &str, version: &str) -> Value {
        json!({"package": package, "version": version})
    }

    /// Driver 700.10 on one card, and in the system's lists a newer 700 and a newer series.
    fn driver() -> Value {
        let had = Self::row("nvidia-driver-700-open", "700.10.01-0ubuntu1");
        json!({"ok": true, "running": "700.10.01", "runningError": "", "installed": [had], "available": [
            Self::row("nvidia-driver-710-open", "710.05.01-0ubuntu1"), Self::row("nvidia-driver-710", "710.05.01-0ubuntu1"),
            Self::row("nvidia-driver-700-open", "700.20.02-0ubuntu1"), Self::row("nvidia-driver-700", "700.20.02-0ubuntu1"),
        ], "secureBoot": true, "moduleLoaded": true, "signedModules": "linux-modules-nvidia-700-open-generic", "signedModulesInstalled": true,
            "rebootPending": false, "rebootPendingPackages": [], "kernel": "7.0.0-10-generic", "checkedAt": 1_000})
    }

    fn idle() -> Value {
        json!({"running": false, "startedAt": 0, "tag": "", "done": false, "rc": null, "error": "", "lines": []})
    }

    fn whole() -> Self {
        let boot = json!({"secureBoot": true, "kernelRunning": "7.0.0-10-generic", "kernelNext": "7.0.0-11-generic", "loaded": "700.10.01",
            "installed": "700.10.01", "nextModule": {"path": "/lib/modules/x/nvidia.ko", "version": "700.10.01", "signer": "Somebody's kernel key"},
            "dkmsKey": null, "package": "nvidia-driver-700-open"});
        let cards =
            json!([{"index": "0", "name": "NVIDIA Testcard 24G", "vendor": "nvidia", "driverStatus": "ok", "uuid": "GPU-a"}]);
        Self {
            scout: "2.80.0",
            hostname: String::new(),
            taken_by: None,
            checked: false,
            cards,
            boot,
            facts: Self::driver(),
            job: Self::idle(),
            ends_after: None,
            ends: Ends::Well,
            comes_after: None,
            silent: 0,
            unheard: None,
            begins_after: None,
            held_unheard: false,
            held_install: false,
            installs: Vec::new(),
            looks: 0,
            held_from: 1,
        }
    }

    /// The package `apt` has for `package` stands in place of the one before it.
    fn brought(&mut self, package: &str) {
        let taken = self.facts["available"].as_array().unwrap().iter().find(|row| row["package"] == package).cloned().unwrap();
        self.facts["installed"] = json!([taken]);
    }

    /// The package is there, as after an install that ended.
    fn installed(&mut self, package: &str) {
        self.brought(package);
        self.ended(0);
    }

    /// What a look at the packages finds now.
    fn looked(&mut self) -> Value {
        self.looks += 1;
        match self.comes_after {
            Some(0) => {
                let package = self.installs.last().cloned().unwrap();
                self.brought(&package);
                self.comes_after = None;
            }
            Some(left) => self.comes_after = Some(left - 1),
            None => {}
        }
        self.facts.clone()
    }

    fn ended(&mut self, code: i64) {
        self.job["running"] = json!(false);
        self.job["done"] = json!(true);
        self.job["rc"] = json!(code);
    }

    fn started(at: i64, package: &str) -> Value {
        json!({"running": true, "startedAt": at, "tag": format!("driver:{package}"), "done": false, "rc": null, "error": "", "lines": ["Reading package lists..."]})
    }

    /// The scout begins an install of `package`: what it says of it.
    fn begin(&mut self, package: &str) -> Value {
        let job = Self::started(1_000, package);
        self.job = job.clone();
        self.installs.push(package.to_string());
        if self.ends_after == Some(0) {
            self.over();
        }
        job
    }

    /// The install that runs is over, in this machine's way.
    fn over(&mut self) {
        let package = self.installs.last().cloned().unwrap();
        match self.ends {
            Ends::Well => self.installed(&package),
            Ends::With(package, version) => {
                self.facts["installed"] = json!([Self::row(package, version)]);
                self.ended(0);
            }
            Ends::Badly(code) => self.ended(code),
            Ends::Forgotten(looks) => {
                self.job = Self::idle();
                self.comes_after = Some(looks);
            }
            Ends::Replaced { over } => {
                self.job = Self::started(2_000, &package);
                if over {
                    self.installed(&package);
                }
            }
        }
    }

    /// The install as the scout tells it to who asks now; nothing while the machine is silent. Each question brings one that runs nearer its end.
    fn job_now(&mut self) -> Option<Value> {
        match (self.begins_after, self.unheard) {
            (Some(0), Some((_, package))) => {
                self.begins_after = None;
                self.begin(package);
            }
            (Some(left), _) => self.begins_after = Some(left - 1),
            (None, _) => {}
        }
        if self.job["running"] == true && self.silent > 0 {
            self.silent -= 1;
            return None;
        }
        match self.ends_after.filter(|_| self.job["running"] == true) {
            Some(0) => self.over(),
            Some(left) => self.ends_after = Some(left - 1),
            None => {}
        }
        Some(self.job.clone())
    }
}

/// The scout of a made-up machine.
struct Scout {
    stand_in: StandIn,
    says: Arc<Mutex<Says>>,
    /// While the test holds this, a look at the packages does not end (`Says::held_from`).
    hold: Arc<Mutex<()>>,
}

impl Scout {
    fn silent(stand: &DriverStand, name: &str) -> crate::fleet::refused::Refused {
        let port = crate::fleet::refused::Refused::new();
        stand.heard(name, &format!("http://{}", port.address()), &Says::whole());
        port
    }

    /// Machine `name` of `stand`, its id in small letters, heard now.
    fn at(stand: &DriverStand, name: &'static str, says: Says) -> Self {
        let id = name.to_lowercase();
        let (says, hold) = (Arc::new(Mutex::new(says)), Arc::new(Mutex::new(())));
        let (mine, held) = (Arc::clone(&says), Arc::clone(&hold));
        let json = |status: &str, body: &Value| {
            StandIn::answer(status, "Content-Type: application/json\r\n", body.to_string().as_bytes())
        };
        let host = move |said: &Says| {
            let (id, name) = said.taken_by.map_or_else(|| (id.clone(), name), |other| (other.to_lowercase(), other));
            json!({"id": id, "name": name, "hostname": said.hostname})
        };
        let path =
            |request: &str| request.split_whitespace().nth(1).unwrap_or_default().trim_end_matches("?addressed").to_string();
        let stand_in = StandIn::serving_at_once(move |request| match path(request).as_str() {
            "/api/state" => {
                let said = mine.lock().unwrap();
                let body = json!({"controllerUrl": "http://controller", "host": host(&said), "scoutVersion": said.scout, "gpus": said.cards, "driver": said.boot});
                json("200 OK", &body)
            }
            "/api/pairing" => {
                let said = mine.lock().unwrap();
                json("200 OK", &json!({"service": "caravan-scout", "version": said.scout, "hostId": host(&said)["id"]}))
            }
            "/api/host/driver" => {
                let mut said = mine.lock().unwrap();
                let (facts, waits) = (said.looked(), said.looks >= said.held_from);
                drop(said);
                if waits {
                    drop(held.lock().unwrap());
                }
                json("200 OK", &facts)
            }
            "/api/host/driver/install-status" => {
                let waits = Self::waits_unheard(&mine);
                if waits {
                    drop(held.lock().unwrap());
                }
                let mut said = mine.lock().unwrap();
                let Some(job) = said.job_now() else { return Vec::new() };
                if said.checked {
                    let fields = format!("X-Caravan-Host: {}\r\n", host(&said)["id"].as_str().unwrap());
                    StandIn::answer("200 OK", &fields, job.to_string().as_bytes())
                } else {
                    json("200 OK", &job)
                }
            }
            "/api/host/driver/install" => {
                let asked: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
                let package = asked["package"].as_str().unwrap().to_string();
                let waits = mine.lock().unwrap().held_install;
                if waits {
                    drop(held.lock().unwrap());
                }
                let mut said = mine.lock().unwrap();
                if said.job["running"] == true {
                    return json("409 Conflict", &json!({"error": "a driver install is already running"}));
                }
                if let Some((questions, _)) = said.unheard {
                    said.begins_after = Some(questions);
                    return Vec::new();
                }
                json("200 OK", &said.begin(&package))
            }
            other => json("404 Not Found", &json!({"error": other})),
        });
        let scout = Self { stand_in, says, hold };
        stand.heard(name, scout.stand_in.address(), &scout.says.lock().unwrap());
        scout
    }

    /// Whether a question about an install waits for the test now (`Says::held_unheard`).
    fn waits_unheard(says: &Mutex<Says>) -> bool {
        let said = says.lock().unwrap();
        said.held_unheard && said.begins_after.is_some()
    }

    fn say(&self, change: impl FnOnce(&mut Says)) {
        change(&mut self.says.lock().unwrap());
    }

    fn installs(&self) -> Vec<String> {
        self.says.lock().unwrap().installs.clone()
    }

    /// How many times it was asked to install, whatever came of it.
    fn requests(&self) -> usize {
        self.stand_in.targets().iter().filter(|path| path.trim_end_matches("?addressed") == "/api/host/driver/install").count()
    }

    /// How many times its packages were read.
    fn looks(&self) -> usize {
        self.says.lock().unwrap().looks
    }

    /// Waits until `came` is true of it; `what` that is, in the words of a test that waited in vain.
    fn wait_until(&self, what: &str, came: impl Fn(&Self) -> bool) {
        for _ in 0..4_000 {
            if came(self) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("it did not come: {what}");
    }

    /// Waits until its packages were read `times` times.
    fn wait_for_looks(&self, times: usize) {
        self.wait_until(&format!("look {times} at its packages"), |scout| scout.looks() >= times);
    }
}

/// A controller with one administrator and one viewer, and a clock in the test's hand.
struct DriverStand {
    _folder: TestFolder,
    clock: Arc<HandClock>,
    app: Arc<App>,
    routes: RouteTable,
    admin: String,
    viewer: String,
}

impl DriverStand {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let clock = HandClock::at(1_000_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
        app.auth.create_user("observer", "a test password", "viewer", 1_000).unwrap();
        let cookie = |id| format!("caravan_session={}", app.auth.create_session(id, "local", "test", 1_000_000).unwrap());
        let (admin, viewer) = (cookie(1), cookie(2));
        Self { _folder: folder, clock, app, routes: AllRoutes::table().unwrap(), admin, viewer }
    }

    /// The report of machine `name`, whose scout answers at `address`.
    fn heard(&self, name: &str, address: &str, says: &Says) {
        let report = json!({"host": {"id": name.to_lowercase(), "name": name, "hostname": says.hostname}, "agentUrl": address, "scoutVersion": says.scout, "gpus": says.cards,
            "driver": says.boot, "checksHostId": says.checked});
        FleetReads::of(&self.app).record(&report, false).unwrap();
    }

    fn call(&self, cookie: &str, method: &str, path: &str, body: Option<&Value>) -> (u16, Value) {
        let body = body.map_or_else(String::new, Value::to_string);
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nCookie: {cookie}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let response = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        (head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap(), serde_json::from_str(body).unwrap())
    }

    fn get(&self, path: &str) -> (u16, Value) {
        self.call(&self.admin, "GET", path, None)
    }

    /// The driver of the machine `id`, read with no refusal.
    fn driver(&self, id: &str) -> Value {
        let (status, said) = self.get(&format!("{DRIVER}?hostId={id}"));
        assert_eq!(status, 200, "{said}");
        said
    }

    /// The switches of machine `id` turned: what the page hears back.
    fn switch(&self, id: &str, check: bool, install: bool) -> Value {
        let (status, said) =
            self.call(&self.admin, "POST", AUTO, Some(&json!({"hostId": id, "check": check, "install": install})));
        assert_eq!(status, 200, "{said}");
        said
    }

    /// The switches of machine `id`, as the list of the machines says them.
    fn switches(&self, id: &str) -> Value {
        let (status, said) = self.get(MACHINES);
        assert_eq!(status, 200, "{said}");
        said["machines"].as_array().unwrap().iter().find(|row| row["hostId"] == id).unwrap()["auto"].clone()
    }

    /// What is kept of the switches.
    fn kept(&self) -> Value {
        self.app.admin.read(|doc| doc.get("gpuDriverAuto").cloned()).unwrap_or(Value::Null)
    }

    /// Machine `id` is removed from the caravan.
    fn remove(&self, id: &str) {
        let (status, said) = self.call(&self.admin, "POST", "/api/topology/scout/disconnect", Some(&json!({"hostId": id})));
        assert_eq!(status, 200, "{said}");
    }

    fn update(&self, id: &str, package: &str, version: &str) -> (u16, Value) {
        self.call(&self.admin, "POST", UPDATE, Some(&json!({"hostId": id, "package": package, "version": version})))
    }
}

/// The list is what the records say: nobody is asked, so a machine that is off holds up no page. A machine that has a driver and names no card did not
/// read them: that is not a machine without cards.
#[test]
fn the_machines_are_listed_with_their_cards_and_nobody_is_asked() {
    let stand = DriverStand::new("driver-machines");
    let alpha = Scout::at(&stand, "Alpha", Says::whole());
    let unread = Scout::at(&stand, "Bravo", Says { cards: json!([]), ..Says::whole() });
    let bare = Scout::at(&stand, "Charlie", Says { cards: json!([]), boot: Value::Null, ..Says::whole() });
    stand.clock.pass(3_600);
    stand.heard("Alpha", alpha.stand_in.address(), &alpha.says.lock().unwrap());
    let (status, said) = stand.get(MACHINES);
    assert_eq!((status, &said["ok"]), (200, &json!(true)), "{said}");
    let rows: Vec<Value> = said["machines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| json!([row["hostId"], row["name"], row["online"], row["cards"]]))
        .collect();
    assert_eq!(
        rows,
        [
            json!(["alpha", "Alpha", true, ["NVIDIA Testcard 24G"]]),
            json!(["bravo", "Bravo", false, null]),
            json!(["charlie", "Charlie", false, []])
        ]
    );
    for scout in [&alpha, &unread, &bare] {
        assert_eq!(scout.stand_in.targets(), Vec::<String>::new(), "negative: no machine was asked");
    }
    assert_eq!(stand.call(&stand.viewer, "GET", MACHINES, None).0, 200, "who may only look, looks");
}

/// The page asks for the list again and again. It changes nothing, so the writer has nothing to print and compare the whole of the settings for (#735).
#[test]
fn a_look_at_the_list_leaves_the_writer_nothing_to_do() {
    let stand = DriverStand::new("driver-machines-read");
    let _alpha = Scout::at(&stand, "Alpha", Says::whole());
    let _home = Scout::at(&stand, "Home", Says { hostname: stand.app.hostname(), ..Says::whole() });
    stand.app.admin.save().unwrap();
    assert!(!stand.app.admin.waiting());
    let (status, said) = stand.get(MACHINES);
    assert_eq!((status, said["machines"].as_array().unwrap().len()), (200, 2), "{said}");
    assert!(!stand.app.admin.waiting(), "the list was read and marked the settings changed");
}

#[test]
fn a_chosen_machine_says_its_driver_through_its_own_scout() {
    let stand = DriverStand::new("driver-chosen");
    let _alpha = Scout::at(&stand, "Alpha", Says::whole());
    let mut other = Says::whole();
    other.facts["running"] = json!("700.20.02");
    other.facts["installed"] = json!([Says::row("nvidia-driver-700", "700.20.02-0ubuntu1")]);
    let _bravo = Scout::at(&stand, "Bravo", other);
    let said = stand.driver("alpha");
    assert_eq!(
        (&said["hostId"], &said["name"], &said["running"], &said["installed"]["version"], &said["cards"]),
        (&json!("alpha"), &json!("Alpha"), &json!("700.10.01"), &json!("700.10.01-0ubuntu1"), &json!(["NVIDIA Testcard 24G"]))
    );
    assert_eq!(
        said["offers"],
        json!([{"kind": "same", "package": "nvidia-driver-700-open", "version": "700.20.02-0ubuntu1"},
            {"kind": "new", "package": "nvidia-driver-710-open", "version": "710.05.01-0ubuntu1"}])
    );
    assert_eq!(
        said["nextBoot"],
        json!({"kernel": "7.0.0-11-generic", "loader": null, "kernelRunning": "7.0.0-10-generic", "secureBoot": true,
            "module": {"version": "700.10.01", "signer": "Somebody's kernel key"}, "warnings": []})
    );
    assert_eq!(said["job"], json!({"running": false, "startedAt": 0, "tag": "", "done": false, "rc": null, "error": ""}));
    assert_eq!((&said["rebootRequired"], &said["checkedAt"]), (&json!(false), &json!(1_000_000)));
    let of_bravo = stand.driver("bravo");
    assert_eq!(
        (&of_bravo["name"], &of_bravo["running"]),
        (&json!("Bravo"), &json!("700.20.02")),
        "negative: not the other machine's"
    );
    assert_eq!(of_bravo["offers"], json!([{"kind": "new", "package": "nvidia-driver-710", "version": "710.05.01-0ubuntu1"}]));
}

/// A look at the packages takes about a second, and a page asks often: it is kept two minutes, each machine's apart. «Check now» looks again.
#[test]
fn a_look_is_kept_for_two_minutes_and_a_forced_one_is_new() {
    let stand = DriverStand::new("driver-kept");
    let alpha = Scout::at(&stand, "Alpha", Says::whole());
    let bravo = Scout::at(&stand, "Bravo", Says::whole());
    stand.driver("alpha");
    alpha.say(|says| says.facts["running"] = json!("700.99.99"));
    stand.clock.pass(119);
    assert_eq!(stand.driver("alpha")["running"], "700.10.01");
    assert_eq!((alpha.looks(), bravo.looks()), (1, 0));
    stand.driver("bravo");
    assert_eq!(bravo.looks(), 1, "negative: one machine's look is not another's");
    let (status, fresh) = stand.get(&format!("{DRIVER}?hostId=alpha&force=1"));
    assert_eq!((status, &fresh["running"]), (200, &json!("700.99.99")));
    alpha.say(|says| says.facts["running"] = json!("700.11.11"));
    assert_eq!(stand.driver("alpha")["running"], "700.99.99", "the forced look is the one kept now");
    stand.clock.pass(120);
    assert_eq!(stand.driver("alpha")["running"], "700.11.11");
}

/// What a machine cannot do is said at once and in words: which machine, and what stands in the way. Each refusal has a key for the page's languages.
#[test]
fn a_machine_that_is_silent_old_bare_or_unknown_is_refused_in_words() {
    let stand = DriverStand::new("driver-refused");
    let ask = |id: &str| stand.get(&format!("{DRIVER}?hostId={id}&force=1"));
    let old = Scout::at(&stand, "Oldone", Says { scout: "2.23.9", ..Says::whole() });
    let bare = Scout::at(&stand, "Bare", Says { cards: json!([]), boot: Value::Null, ..Says::whole() });
    let _off = Scout::silent(&stand, "Offone");
    let (status, said) = ask("offone");
    assert_eq!(
        (status, &said["key"], &said["params"]),
        (502, &json!("engineMachineSilent"), &json!({"host": "Offone"})),
        "{said}"
    );
    let (status, said) = ask("oldone");
    assert_eq!(
        (status, &said["key"], &said["params"]),
        (409, &json!("driverScoutOld"), &json!({"host": "Oldone", "have": "2.23.9", "need": "2.24.0"})),
        "{said}"
    );
    let (status, said) = ask("bare");
    assert_eq!((status, &said["key"], &said["params"]), (409, &json!("driverNoCards"), &json!({"host": "Bare"})), "{said}");
    assert_eq!(ask("nobody").0, 404);
    for scout in [&old, &bare] {
        assert_eq!(scout.looks(), 0, "negative: the long question was not asked");
    }
    let (status, said) = stand.update("bare", "nvidia-driver-700-open", "700.20.02-0ubuntu1");
    assert_eq!((status, bare.installs()), (409, Vec::new()), "{said}");
}

/// The machine is there and says nothing: the connection stands, and no answer comes. It is left after the two seconds of a machine's own word, not
/// after the long question of its packages.
#[test]
fn a_machine_that_hangs_is_left_after_two_seconds() {
    let stand = DriverStand::new("driver-hangs");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    stand.heard("Hangs", &format!("http://{}", listener.local_addr().unwrap()), &Says::whole());
    let from = Instant::now();
    let (status, said) = stand.get(&format!("{DRIVER}?hostId=hangs"));
    assert_eq!((status, &said["key"]), (502, &json!("engineMachineSilent")), "{said}");
    assert!(from.elapsed() < Duration::from_secs(20), "it took {:?}", from.elapsed());
}

/// A proxy before the browser waits a minute, and then answers in the server's place and names no machine. A look asks its questions one after another: the
/// limits they were asked with are less than that minute together.
#[test]
fn a_look_ends_before_a_proxy_gives_it_up() {
    for checked in [true, false] {
        let stand = DriverStand::new("driver-minute");
        let alpha = Scout::at(&stand, "Alpha", Says { checked, ..Says::whole() });
        let (_, asked) = Asked::during(|| stand.driver("alpha"));
        let paths: Vec<&str> = asked.iter().map(|(path, _)| path.as_str()).collect();
        assert_eq!(paths, alpha.stand_in.targets(), "each question the machine heard is here with its limit");
        assert_eq!(paths.iter().filter(|path| **path == "/api/pairing").count(), if checked { 0 } else { 2 });
        let most: u64 = asked.iter().map(|(_, seconds)| seconds).sum();
        assert!(most < 60, "{most} s for {asked:?}");
    }
}

/// A press is a look at the machine and the order after it, and the proxy waits for the two together a minute. Where every answer of the look comes at the last
/// moment the order leaves all the same, with the time that is left for it. A scout of before is asked who it is before that order too.
#[test]
fn a_press_ends_before_a_proxy_gives_it_up() {
    for checked in [true, false] {
        let stand = DriverStand::new("driver-press-minute");
        let alpha = Scout::at(&stand, "Alpha", Says { checked, ..Says::whole() });
        let press = || stand.update("alpha", "nvidia-driver-700-open", "700.20.02-0ubuntu1");
        let ((status, said), asked) = Asked::at_the_last_moment(&stand.clock, press);
        assert_eq!((status, &said["running"], alpha.requests()), (200, &json!(true), 1), "{said}");
        assert_eq!(asked.len(), if checked { 5 } else { 8 }, "each question is here with its limit: {asked:?}");
        let most: u64 = asked.iter().map(|(_, seconds)| seconds).sum();
        assert!(most < 60, "{most} s for {asked:?}");
        let quick = Scout::at(&stand, "Quick", Says { checked, ..Says::whole() });
        let (_, asked) = Asked::during(|| stand.update("quick", "nvidia-driver-700-open", "700.20.02-0ubuntu1"));
        let (path, seconds) = asked.last().unwrap();
        assert!(
            path.starts_with("/api/host/driver/install") && *seconds == 30,
            "negative: a look that was quick takes nothing from the order: {asked:?}"
        );
        assert_eq!(quick.requests(), 1);
    }
}

/// The order left, and in the time there was for it no answer came: its scout reads the packages before it says a word, or the answer was lost. The driver may
/// be installing by then, so the page hears that and no «does not answer»; and the look after it finds the install.
#[test]
fn a_press_whose_order_got_no_answer_says_the_driver_may_be_installing() {
    let package = "nvidia-driver-700-open";
    let lost = Says { unheard: Some((0, package)), ..Says::whole() };
    let late = Says { held_install: true, ..Says::whole() };
    for (name, says) in [("lost", lost), ("late", late)] {
        let stand = DriverStand::new(&format!("driver-unconfirmed-{name}"));
        let alpha = Scout::at(&stand, "Alpha", says);
        let held = alpha.hold.lock().unwrap();
        // The packages are read without the test's word here: the order alone is what waits.
        alpha.say(|says| says.held_from = usize::MAX);
        let ((status, said), _) =
            Asked::at_the_last_moment(&stand.clock, || stand.update("alpha", package, "700.20.02-0ubuntu1"));
        let expected = (502, &json!("driverInstallUnconfirmed"), &json!({"host": "Alpha"}));
        assert_eq!((status, &said["key"], &said["params"]), expected, "{name}: {said}");
        drop(held);
        alpha.wait_until("the machine began what it was asked for", |scout| {
            let (_, look) = stand.get(&format!("{DRIVER}?hostId=alpha&force=1"));
            look["job"]["running"] == true && scout.installs() == [package]
        });
        assert_eq!(alpha.requests(), 1, "{name}: negative: it is not asked for once more");
    }
}

/// Check the real pairing call too: counting it as a short question would miss a call still using the longer order timeout.
#[test]
fn the_identity_question_after_a_driver_job_uses_the_short_limit() {
    let stand = DriverStand::new("driver-job-limit");
    let scout = StandIn::serving_at_once(|request| {
        if request.starts_with("GET /api/pairing ") {
            std::thread::sleep(Duration::from_secs(MachineDriver::JOB_TIMEOUT + 1));
        }
        StandIn::answer("200 OK", "", br#"{"hostId":"alpha"}"#)
    });
    stand.heard("Alpha", scout.address(), &Says::whole());
    let (status, said) = stand.get(&format!("{JOB}?hostId=alpha"));
    assert_eq!((status, &said["key"]), (502, &json!("engineMachineSilent")), "{said}");
    assert_eq!(scout.targets(), ["/api/host/driver/install-status", "/api/pairing"]);
}

/// After an install and before the restart nvidia-smi reads no card, and a machine with no lspci then names none at all. That is a driver to look at, not
/// a machine without cards.
#[test]
fn cards_that_were_not_read_are_not_no_cards() {
    let stand = DriverStand::new("driver-unread");
    let mut says = Says { cards: json!([]), ..Says::whole() };
    says.facts["running"] = json!("");
    says.facts["runningError"] = json!("Failed to initialize NVML: Driver/library version mismatch");
    says.facts["moduleLoaded"] = json!(true);
    let _alpha = Scout::at(&stand, "Alpha", says);
    let said = stand.driver("alpha");
    assert_eq!((&said["cards"], &said["rebootForDriver"]), (&Value::Null, &json!(true)), "{said}");
}

/// A card nobody put a driver for is named by lspci. There is no series to keep to: the newest driver is offered, and nothing is told of a next boot.
#[test]
fn a_card_with_no_driver_is_offered_the_newest() {
    let stand = DriverStand::new("driver-none");
    let card = json!([{"index": "0", "name": "NVIDIA Testcard 24G", "vendor": "nvidia", "driverStatus": "driver_missing"}]);
    let mut says = Says { cards: card, boot: Value::Null, ..Says::whole() };
    says.facts["running"] = json!("");
    says.facts["runningError"] = json!("nvidia-smi: command not found");
    says.facts["installed"] = json!([]);
    says.facts["moduleLoaded"] = json!(false);
    let _alpha = Scout::at(&stand, "Alpha", says);
    let said = stand.driver("alpha");
    assert_eq!(
        (&said["cards"], &said["installed"], &said["nextBoot"], &said["rebootRequired"]),
        (&json!(["NVIDIA Testcard 24G"]), &Value::Null, &Value::Null, &json!(false)),
        "{said}"
    );
    assert_eq!(said["offers"], json!([{"kind": "new", "package": "nvidia-driver-710-open", "version": "710.05.01-0ubuntu1"}]));
}

#[test]
fn only_the_offer_the_request_names_is_installed() {
    let stand = DriverStand::new("driver-update");
    let alpha = Scout::at(&stand, "Alpha", Says::whole());
    let refused = [
        (400, "nvidia-driver-700-open", ""),
        (400, "bash", "700.20.02-0ubuntu1"),
        (409, "nvidia-driver-700-open", "700.20.03-0ubuntu1"),
        (409, "nvidia-driver-700", "700.20.02-0ubuntu1"),
        (409, "nvidia-driver-710-open", "700.20.02-0ubuntu1"),
    ];
    for (wanted, package, version) in refused {
        let (status, said) = stand.update("alpha", package, version);
        assert_eq!(status, wanted, "{package} {version}: {said}");
    }
    assert_eq!(alpha.installs(), Vec::<String>::new(), "negative: nothing that was not offered went to the machine");
    let (status, said) = stand.update("alpha", "nvidia-driver-700-open", "700.20.02-0ubuntu1");
    assert_eq!((status, &said["running"], &said["tag"]), (200, &json!(true), &json!("driver:nvidia-driver-700-open")), "{said}");
    assert_eq!(alpha.installs(), ["nvidia-driver-700-open"]);
}

/// The system's lists moved on between the look and the press: another version would come under the name the page showed. The page's own look is two
/// minutes old at most, and the press does not go by it.
#[test]
fn a_version_that_moved_on_since_the_page_looked_is_refused_and_not_swapped() {
    let stand = DriverStand::new("driver-moved");
    let alpha = Scout::at(&stand, "Alpha", Says::whole());
    assert_eq!(stand.driver("alpha")["offers"][0]["version"], "700.20.02-0ubuntu1");
    alpha.say(|says| says.facts["available"][2]["version"] = json!("700.30.03-0ubuntu1"));
    let (status, said) = stand.update("alpha", "nvidia-driver-700-open", "700.20.02-0ubuntu1");
    let params = json!({"host": "Alpha", "package": "nvidia-driver-700-open", "version": "700.20.02-0ubuntu1"});
    assert_eq!((status, &said["key"], &said["params"]), (409, &json!("driverOfferGone"), &params), "{said}");
    assert_eq!(alpha.installs(), Vec::<String>::new());
    assert_eq!(stand.driver("alpha")["offers"][0]["version"], "700.30.03-0ubuntu1", "the page that looks again sees the new one");
}

/// Two presses are one install. The second comes while the first still looks at the packages, when the machine's own scout has nothing to refuse it by
/// yet; the next while the install runs; and the last once it is over.
#[test]
fn two_presses_are_one_install() {
    let stand = DriverStand::new("driver-twice");
    let alpha = Scout::at(&stand, "Alpha", Says { ends_after: Some(0), ..Says::whole() });
    let press = || stand.update("alpha", "nvidia-driver-700-open", "700.20.02-0ubuntu1");
    let (first, second) = std::thread::scope(|scope| {
        let held = alpha.hold.lock().unwrap();
        let first = scope.spawn(press);
        alpha.wait_for_looks(1);
        let second = press();
        drop(held);
        (first.join().unwrap(), second)
    });
    assert_eq!(first.0, 200, "{}", first.1);
    assert_eq!(
        (second.0, &second.1["key"], &second.1["params"]),
        (409, &json!("driverInstallRuns"), &json!({"host": "Alpha"})),
        "{}",
        second.1
    );
    assert_eq!(press().0, 409, "it is installed already: there is nothing to offer");
    assert_eq!(alpha.installs().len(), 1);

    let bravo = Scout::at(&stand, "Bravo", Says::whole());
    let press = || stand.update("bravo", "nvidia-driver-700-open", "700.20.02-0ubuntu1");
    assert_eq!(press().0, 200);
    let (status, said) = press();
    assert_eq!((status, &said["key"]), (409, &json!("driverInstallRuns")), "the machine installs: {said}");
    assert_eq!(bravo.installs().len(), 1);
}

/// While a machine installs, its state is of neither side, so it is not kept: the first look after the end is the new one. One that ends while its
/// packages are read is no exception.
#[test]
fn a_look_during_an_install_is_not_kept() {
    let stand = DriverStand::new("driver-during");
    let alpha = Scout::at(&stand, "Alpha", Says::whole());
    assert_eq!(stand.update("alpha", "nvidia-driver-700-open", "700.20.02-0ubuntu1").0, 200);
    let during = stand.driver("alpha");
    assert_eq!((&during["job"]["running"], &during["job"]["tag"]), (&json!(true), &json!("driver:nvidia-driver-700-open")));
    assert_eq!(during["job"].get("lines"), None, "the lines are the job's own answer");
    let (status, job) = stand.get(&format!("{JOB}?hostId=alpha"));
    assert_eq!((status, &job["lines"]), (200, &json!(["Reading package lists..."])), "{job}");
    alpha.say(|says| says.installed("nvidia-driver-700-open"));
    let after = stand.driver("alpha");
    assert_eq!(
        (&after["installed"]["version"], &after["running"], &after["rebootForDriver"]),
        (&json!("700.20.02-0ubuntu1"), &json!("700.10.01"), &json!(true)),
        "installed, and a restart is what is left"
    );
    assert_eq!(
        after["job"],
        json!({"running": false, "startedAt": 1_000, "tag": "driver:nvidia-driver-700-open", "done": true, "rc": 0, "error": ""})
    );

    let bravo = Scout::at(&stand, "Bravo", Says::whole());
    assert_eq!(stand.update("bravo", "nvidia-driver-700-open", "700.20.02-0ubuntu1").0, 200);
    let looks = bravo.looks();
    let read = std::thread::scope(|scope| {
        let held = bravo.hold.lock().unwrap();
        let read = scope.spawn(|| stand.driver("bravo"));
        bravo.wait_for_looks(looks + 1);
        bravo.say(|says| says.installed("nvidia-driver-700-open"));
        drop(held);
        read.join().unwrap()
    });
    assert_eq!(
        (&read["installed"]["version"], &read["job"]["done"]),
        (&json!("700.10.01-0ubuntu1"), &json!(true)),
        "the packages are of before the end, the job of after it"
    );
    assert_eq!(stand.driver("bravo")["installed"]["version"], "700.20.02-0ubuntu1", "so the next look is a new one");
}

#[test]
fn the_job_of_a_silent_machine_is_a_refusal_and_not_an_empty_job() {
    let stand = DriverStand::new("driver-job-silent");
    let _off = Scout::silent(&stand, "Offone");
    let (status, said) = stand.get(&format!("{JOB}?hostId=offone"));
    assert_eq!((status, &said["key"]), (502, &json!("engineMachineSilent")), "{said}");
}

/// Whoever may only look changes nothing: neither a driver nor a switch of the watcher, on a machine or on the controller's own.
#[test]
fn a_viewer_installs_nothing_and_switches_nothing() {
    let stand = DriverStand::new("driver-viewer");
    let alpha = Scout::at(&stand, "Alpha", Says::whole());
    let named = json!({"hostId": "alpha", "package": "nvidia-driver-700-open", "version": "700.20.02-0ubuntu1"});
    let asks = [
        (UPDATE, named),
        (UPDATE, json!({"package": "nvidia-driver-700-open"})),
        (AUTO, json!({"hostId": "alpha", "check": true, "install": true})),
        (AUTO, json!({"check": true, "install": true})),
    ];
    for (path, body) in asks {
        assert_eq!(stand.call(&stand.viewer, "POST", path, Some(&body)).0, 403, "{path} {body}");
    }
    assert_eq!(alpha.stand_in.targets(), Vec::<String>::new());
    assert!(stand.app.admin.read(|doc| doc.get("gpuDriverAuto").is_none()), "no switch was written");
}

/// With no machine named the answers are the controller's own machine's, word for word as before #768: the page of before asks so.
#[test]
fn with_no_machine_named_the_controller_s_own_answers_as_before() {
    let stand = DriverStand::new("driver-unnamed");
    let _alpha = Scout::at(&stand, "Alpha", Says::whole());
    let none = "there is no scout on the controller's machine — add one (Machines → Add scout) to read and act on this machine from the board";
    let (status, said) = stand.get(DRIVER);
    assert_eq!(
        (status, said["error"].as_str().unwrap()),
        (409, format!("the driver of the controller's machine cannot be read: {none}").as_str())
    );
    assert_eq!(stand.get(JOB), (200, json!({"ok": false, "error": none})));
    let (status, said) = stand.call(&stand.admin, "POST", UPDATE, Some(&json!({"package": "nvidia-driver-700-open"})));
    assert_eq!((status, &said["error"]), (409, &json!(none)));
    let (status, said) = stand.call(
        &stand.admin,
        "POST",
        UPDATE,
        Some(&json!({"hostId": "", "package": "nvidia-driver-700-open", "version": "1"})),
    );
    assert_eq!(
        (status, &said["error"]),
        (400, &json!("hostId is required")),
        "negative: a machine named by nothing is not the controller's own"
    );
}

/// Each machine has two switches of its own, and both are off until a person turns them on.
#[test]
fn every_machine_has_its_own_two_switches_and_both_are_off_at_first() {
    let stand = DriverStand::new("driver-switches");
    let alpha = Scout::at(&stand, "Alpha", Says::whole());
    let _bravo = Scout::at(&stand, "Bravo", Says::whole());
    let off = json!({"check": false, "install": false, "lastCheckAt": 0, "lastInstall": null});
    assert_eq!((stand.switches("alpha"), stand.switches("bravo")), (off.clone(), off.clone()));
    assert_eq!(stand.driver("alpha")["auto"], off);
    assert_eq!(stand.kept(), Value::Null, "negative: a look writes nothing");
    let on = json!({"check": true, "install": true, "lastCheckAt": 0, "lastInstall": null});
    assert_eq!(stand.switch("alpha", false, true), on, "an install needs a check");
    assert_eq!((stand.switches("alpha"), stand.switches("bravo")), (on.clone(), off.clone()));
    assert_eq!((&stand.driver("alpha")["auto"], &stand.driver("bravo")["auto"]), (&on, &off));
    assert_eq!(alpha.looks(), 1, "negative: a switch turned is no reason to read the packages anew");
    assert_eq!(stand.kept(), json!({"hosts": {"alpha": {"check": true, "install": true}}}));
    let (status, said) = stand.call(&stand.admin, "POST", AUTO, Some(&json!({"hostId": "nobody", "check": true})));
    assert_eq!(status, 404, "{said}");
    assert_eq!(stand.switch("alpha", false, false), off);
    assert_eq!(stand.kept(), json!({"hosts": {"alpha": {"check": false, "install": false}}}));
}

/// The two switches of before #768 are the controller's own machine's. They move to no other, and the page of before, which writes those two alone, leaves
/// what the others have.
#[test]
fn the_two_switches_of_before_stay_with_the_controller_s_own_machine() {
    let stand = DriverStand::new("driver-switches-before");
    let _alpha = Scout::at(&stand, "Alpha", Says::whole());
    let last = json!({"package": "nvidia-driver-700-open", "version": "700.10.01-0ubuntu1", "at": 4});
    let before = json!({"check": true, "install": true, "lastCheckAt": 5, "lastInstall": last});
    stand.app.admin.saving(|doc| drop(doc.insert("gpuDriverAuto".to_string(), before.clone())));
    let off = json!({"check": false, "install": false, "lastCheckAt": 0, "lastInstall": null});
    assert_eq!(stand.switches("alpha"), off, "negative: they are not every machine's");
    stand.switch("alpha", true, false);
    let (status, said) = stand.call(&stand.admin, "POST", AUTO, Some(&json!({"check": true, "install": false})));
    assert_eq!((status, said), (200, json!({"check": true, "install": false, "lastCheckAt": 5, "lastInstall": last})));
    assert_eq!(
        stand.kept(),
        json!({"check": true, "install": false, "lastCheckAt": 5, "lastInstall": last, "hosts": {"alpha": {"check": true, "install": false}}})
    );
}

/// The controller's own machine has one pair of switches, whether it is named by its id or not at all.
#[test]
fn the_controller_s_own_machine_has_one_pair_of_switches() {
    let stand = DriverStand::new("driver-switches-own");
    let _home = Scout::at(&stand, "Home", Says { hostname: stand.app.hostname(), ..Says::whole() });
    let _alpha = Scout::at(&stand, "Alpha", Says::whole());
    let on = json!({"check": true, "install": false, "lastCheckAt": 0, "lastInstall": null});
    assert_eq!(stand.switch("home", true, false), on);
    assert_eq!(stand.kept(), json!({"check": true, "install": false}), "negative: not a second pair under its id");
    let (status, said) = stand.get(DRIVER);
    assert_eq!((status, &said["hostId"], &said["auto"]), (200, &json!("home"), &on), "{said}");
    assert_eq!(stand.switches("home"), on);
    assert_eq!(stand.switches("alpha")["check"], false);
}

/// A machine that left and came back is a new one: nobody finds a driver installed by a switch turned a year ago.
#[test]
fn the_switches_of_a_machine_that_leaves_go_with_it() {
    let stand = DriverStand::new("driver-switches-left");
    let alpha = Scout::at(&stand, "Alpha", Says::whole());
    let _bravo = Scout::at(&stand, "Bravo", Says::whole());
    stand.switch("alpha", true, true);
    stand.switch("bravo", true, false);
    stand.remove("alpha");
    assert_eq!(stand.kept(), json!({"hosts": {"bravo": {"check": true, "install": false}}}));
    stand.heard("Alpha", alpha.stand_in.address(), &alpha.says.lock().unwrap());
    assert_eq!(stand.switches("alpha")["install"], false);
}

/// The controller's own machine is no exception, though its switches are kept apart from the others'. The watcher installs nothing on it when it is back.
#[test]
fn the_switches_of_the_controller_s_own_machine_go_with_it_too() {
    let stand = DriverStand::new("driver-switches-own-left");
    let home = Scout::at(&stand, "Home", Says { hostname: stand.app.hostname(), ..Says::whole() });
    let _alpha = Scout::at(&stand, "Alpha", Says::whole());
    let last = json!({"package": "nvidia-driver-700-open", "version": "700.10.01-0ubuntu1", "at": 4});
    let alpha = json!({"check": false, "install": false, "lastCheckAt": 7});
    let kept = json!({"check": true, "install": true, "lastCheckAt": 5, "lastInstall": last, "hosts": {"alpha": alpha}});
    stand.app.admin.saving(|doc| drop(doc.insert("gpuDriverAuto".to_string(), kept)));
    assert_eq!(stand.switches("home")["install"], true);
    stand.remove("home");
    assert_eq!(stand.kept(), json!({"hosts": {"alpha": alpha}}), "negative: the others' stay");
    stand.heard("Home", home.stand_in.address(), &home.says.lock().unwrap());
    assert_eq!(stand.switches("home"), json!({"check": false, "install": false, "lastCheckAt": 0, "lastInstall": null}));
    DriverWatch::of(&stand.app).pass();
    assert_eq!((home.looks(), home.installs()), (0, Vec::new()));
}

/// The controller's computer has two records when its scout was set up anew under another name. The first is taken for its own, and the switches of the second are
/// kept with the other machines' until the first is gone. They go with it all the same, and both records come back with both switches off.
#[test]
fn a_computer_of_two_records_leaves_no_switches_behind() {
    let stand = DriverStand::new("driver-switches-twice");
    let same = || Says { hostname: stand.app.hostname(), ..Says::whole() };
    let (first, second) = (Scout::at(&stand, "Home", same()), Scout::at(&stand, "Newhome", same()));
    let _alpha = Scout::at(&stand, "Alpha", Says::whole());
    for id in ["home", "newhome", "alpha"] {
        stand.switch(id, true, true);
    }
    let on = json!({"check": true, "install": true});
    assert_eq!(stand.kept(), json!({"check": true, "install": true, "hosts": {"newhome": on, "alpha": on}}));
    stand.remove("home");
    stand.remove("newhome");
    assert_eq!(stand.kept(), json!({"hosts": {"alpha": on}}), "negative: another machine's stay");
    stand.heard("Home", first.stand_in.address(), &first.says.lock().unwrap());
    stand.heard("Newhome", second.stand_in.address(), &second.says.lock().unwrap());
    for id in ["home", "newhome"] {
        let auto = stand.switches(id);
        assert_eq!((&auto["check"], &auto["install"]), (&json!(false), &json!(false)), "{id}");
    }
}
