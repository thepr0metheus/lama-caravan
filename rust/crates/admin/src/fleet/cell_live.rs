//! A live talk with a running cell over the cell's own WebSocket, through the controller.

use super::both_ways::BothWays;
use super::cell_doorway::CellDoorway;
use super::cell_talk::{CellTalk, RunningCell};
use crate::app::App;
use crate::web::Exchange;
use net::{Base64Std, Sha1};
use plumbing::log::Log;
use rules::{AppError, Coerce};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// The browser's upgrade request.
struct LiveAsk {
    fields: Vec<(&'static str, String)>,
}

impl LiveAsk {
    const VERSION: &'static str = "13";
    const PASSED: [&'static str; 4] =
        ["Sec-WebSocket-Key", "Sec-WebSocket-Version", "Sec-WebSocket-Extensions", "Sec-WebSocket-Protocol"];
    const GUID: &'static str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

    /// True when the request asks to become a WebSocket.
    fn wanted(h: &Exchange<'_>) -> bool {
        let connection = h.field_or_empty("Connection");
        let upgrade = connection.split(',').any(|token| Coerce::strip(token).eq_ignore_ascii_case("upgrade"));
        Coerce::strip(&h.field_or_empty("Upgrade")).eq_ignore_ascii_case("websocket") && upgrade
    }

    fn get(&self, name: &str) -> &str {
        self.fields.iter().find(|(field, _)| *field == name).map_or("", |(_, value)| value.as_str())
    }

    /// The ask, refused when its handshake is not a WebSocket's.
    fn read(h: &Exchange<'_>) -> Result<Self, AppError> {
        let ask = Self {
            fields: Self::PASSED.iter().map(|name| (*name, Coerce::strip(&h.field_or_empty(name)).to_string())).collect(),
        };
        if ask.get("Sec-WebSocket-Version") != Self::VERSION {
            return Err(AppError::new(format!("Sec-WebSocket-Version must be {}", Self::VERSION)));
        }
        if Base64Std::decode(ask.get("Sec-WebSocket-Key")).is_none_or(|key| key.len() != 16) {
            return Err(AppError::new("Sec-WebSocket-Key must be 16 bytes in base64"));
        }
        Ok(ask)
    }

    /// The Sec-WebSocket-Accept a server must answer this ask with.
    fn accept(&self) -> String {
        Base64Std::encode(&Sha1::bytes_of(format!("{}{}", self.get("Sec-WebSocket-Key"), Self::GUID).as_bytes()))
    }

    fn lines(&self) -> Vec<String> {
        self.fields.iter().filter(|(_, value)| !value.is_empty()).map(|(name, value)| format!("{name}: {value}")).collect()
    }
}

/// The head of the cell's answer to the handshake.
struct CellHead {
    head: Vec<u8>,
    rest: Vec<u8>,
    status: u16,
    line: String,
    fields: BTreeMap<String, String>,
}

impl CellHead {
    fn new(head: Vec<u8>, rest: Vec<u8>) -> Self {
        let text: String = head.iter().map(|byte| char::from(*byte)).collect();
        let (first, more) = text.split_once("\r\n").unwrap_or((text.as_str(), ""));
        // absent-ok: a head with no status is read as no answer.
        let status = first.split(' ').nth(1).and_then(|word| word.parse().ok()).unwrap_or(0);
        let mut fields = BTreeMap::new();
        for line in more.split("\r\n") {
            if let Some((name, value)) = line.split_once(':') {
                fields.insert(Coerce::strip(name).to_lowercase(), Coerce::strip(value).to_string());
            }
        }
        Self { status, line: first.to_string(), fields, head, rest }
    }
}

/// Opens a running cell's WebSocket for the board and passes the talk on both ways.
pub struct CellLive<'app> {
    app: &'app App,
}

impl<'app> CellLive<'app> {
    const CONNECT: Duration = Duration::from_secs(10);
    const HEAD_LIMIT: usize = 16384;

    /// The talks of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// `(the way to it, path, config)` of a running cell whose runner talks live.
    fn target(&self, cell: &str) -> Result<(CellDoorway, &'static str, Value), AppError> {
        let talk = CellTalk::of(self.app);
        let id = CellTalk::named(cell)?;
        self.app.admin.read(|doc| RunningCell::for_people(doc, &id).map(drop))?;
        let (way, config) = talk.cell(cell)?;
        let row = talk.runner_of(&config).row();
        if row.live.path.is_empty() {
            let who = if row.id.is_empty() { "command" } else { row.id };
            return Err(AppError::new(format!("a {who} cell does not talk live")));
        }
        Ok((way, row.live.path, config))
    }

    /// What a talk would reach, and whether the cell answers its health.
    pub fn check(&self, cell: &str) -> Result<Value, AppError> {
        let (way, _, config) = self.target(cell)?;
        let talk = CellTalk::of(self.app);
        let runner = talk.runner_of(&config);
        let said = talk.health_path(cell)?;
        let health = if said.is_empty() { "/health" } else { said.as_str() };
        let out = match talk.ask(&way, health, None) {
            Ok(answer) => {
                let error = if answer.status < 400 { String::new() } else { CellTalk::refusal(answer.status, &answer.raw) };
                json!({"status": answer.status, "error": error, "ms": answer.ms})
            }
            Err(error) => {
                let mut out = json!({"status": 0, "ms": null});
                Coerce::extend(&mut out, &error.answer());
                out
            }
        };
        Ok(json!({"ok": true, "runner": runner.row().id, "protocol": runner.row().live.protocol, "health": out}))
    }

    fn read_head(&self, socket: &mut TcpStream) -> Result<CellHead, AppError> {
        let mut data = Vec::new();
        let mut chunk = [0u8; 4096];
        let at_end = |data: &[u8]| data.windows(4).position(|window| window == b"\r\n\r\n");
        while at_end(&data).is_none() {
            let count = socket
                .read(&mut chunk)
                .map_err(|error| AppError::with_status(format!("the cell broke off the handshake: {error}"), 502))?;
            if count == 0 {
                break;
            }
            data.extend_from_slice(chunk.get(..count).unwrap_or_default());
            if data.len() > Self::HEAD_LIMIT {
                return Err(AppError::with_status(
                    format!("the cell's answer to the handshake is longer than {} bytes", Self::HEAD_LIMIT),
                    502,
                ));
            }
        }
        let Some(at) = at_end(&data) else {
            return Err(AppError::with_status("the cell closed the connection before it answered the handshake", 502));
        };
        let rest = data.split_off(at + 4);
        Ok(CellHead::new(data, rest))
    }

    /// The cell's WebSocket on `path`, opened through its machine's scout: the scout passes the upgrade on to the cell and every
    /// byte after it both ways (the scout's cells/door.rs), so what comes back is the cell's own handshake.
    fn open(&self, way: &CellDoorway, path: &str, ask: &LiveAsk) -> Result<(TcpStream, CellHead), AppError> {
        let address = way.address();
        let named = way.named();
        let mut socket = way.dial(Self::CONNECT)?;
        drop(socket.set_read_timeout(Some(Self::CONNECT)));
        let mut request = vec![
            format!("GET {} HTTP/1.1", way.target(path)),
            format!("Host: {address}"),
            "Upgrade: websocket".to_string(),
            "Connection: Upgrade".to_string(),
        ];
        request.extend(way.fields().iter().map(|(name, value)| format!("{name}: {value}")));
        request.extend(ask.lines());
        let text = format!("{}\r\n\r\n", request.join("\r\n"));
        socket
            .write_all(text.as_bytes())
            .map_err(|error| AppError::with_status(format!("the {named} broke off the handshake: {error}"), 502))?;
        let mut answer = self.read_head(&mut socket)?;
        if answer.status == rules::ScoutTarget::WRONG {
            // A scout writes a small JSON refusal. Its body may arrive after the HTTP head.
            if let Some(size) = answer.fields.get("content-length").and_then(|n| n.parse::<usize>().ok())
                && size <= Self::HEAD_LIMIT
                && size > answer.rest.len()
            {
                let missing = size - answer.rest.len();
                drop((&mut socket).take(missing as u64).read_to_end(&mut answer.rest));
            }
            if let Some(error) = way.refusal(self.app, answer.status, &answer.rest) {
                return Err(error);
            }
        }
        if answer.status != 101 {
            let line = if answer.line.is_empty() { "no answer" } else { &answer.line };
            return Err(AppError::with_status(format!("the cell did not open a WebSocket on {path}: {line}"), 502));
        }
        if answer.fields.get("sec-websocket-accept").map(String::as_str) != Some(ask.accept().as_str()) {
            return Err(AppError::with_status("the cell's Sec-WebSocket-Accept is not the one of the key it was given", 502));
        }
        drop(socket.set_read_timeout(None));
        Ok((socket, answer))
    }

    /// `GET /api/cell-live` answered: what it would reach when no WebSocket is asked for, else the talk itself.
    pub fn serve(&self, h: &mut Exchange<'_>, cell: &str) -> Result<(), AppError> {
        if !LiveAsk::wanted(h) {
            h.ok(&self.check(cell)?);
            return Ok(());
        }
        let ask = LiveAsk::read(h)?;
        let (way, path, config) = self.target(cell)?;
        let id = CellTalk::of(self.app).runner_of(&config).row().id;
        let (socket, answer) = self.open(&way, path, &ask)?;
        h.close = true;
        h.write(&answer.head);
        Log::line(&format!("cell-live {cell} through {} {id} {path} opened", way.address()));
        let (_, client) = h.socket();
        let moved = BothWays::on(self.app.clock.as_ref()).pass(client, &socket, &answer.rest);
        Log::line(&format!(
            "cell-live {cell} ended ({}): {} B up, {} B down, {} s",
            Coerce::text(moved.get("ended")),
            Coerce::str_of(moved.get("up")),
            Coerce::str_of(moved.get("down")),
            Coerce::str_of(moved.get("seconds")),
        ));
        Ok(())
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::topology::Topology;
    use crate::tests::{StandIn, TestApp, TestFolder};

    /// Issue #772: an engine ID of its own line names the address where its builds say that they are ready. The live talk asked the engine's, which such
    /// a program has not, and the window said that the model does not answer. A build of before is named by its port as well.
    #[test]
    fn a_build_is_asked_where_the_line_of_its_engine_id_says_it_is_ready() {
        let folder = TestFolder::new("cell-live-health");
        let app = TestApp::over(&folder.path, &[]);
        let scout = StandIn::serving_at_once(|request| {
            let path = request.split_whitespace().nth(1).unwrap_or_default();
            let ready = path == "/api/cell/c23001/ready" || path == "/api/cell/c0a1b2c3e/health";
            StandIn::answer(if ready { "200 OK" } else { "404 Not Found" }, "", b"{}")
        });
        let agent = scout.address().to_string();
        app.admin.saving(|doc| {
            let row = |number: &str, place: i64| json!({"number": number, "name": null, "engine": "minicpm-omni", "version": {"kind": "package"}, "place": place});
            let mut lined = row("E1", 1);
            lined["launch"] = json!({"command": "{home}/run --port {port} --model {model}", "health": "/ready"});
            doc.insert("engineIds".to_string(), json!({"next": 3, "ids": [lined, row("E2", 2)]}));
            let mut topology = Topology::of(doc);
            for (cell, number) in [("c23001", "E1"), ("c0a1b2c3e", "E2")] {
                topology.put_slot(cell, json!({"hostId": "box", "engineId": number, "config": {"RUNNER": "minicpm-omni"}}));
            }
            let nodes = ["c23001", "c0a1b2c3e"].map(|cell| json!({"id": cell, "running": true, "phase": "running", "pid": 7}));
            topology.hosts().insert("box".to_string(), json!({"id": "box", "agentUrl": agent, "llamaNodes": nodes}));
        });
        for named in ["c23001", "23001", "c0a1b2c3e"] {
            let said = CellLive::of(&app).check(named).unwrap();
            assert_eq!((&said["protocol"], &said["health"]["status"]), (&json!("minicpm-omni"), &json!(200)), "{named}: {said}");
        }
        // A run of a check answers the check alone (#778): a live talk is no request its group knows of, and nobody would leave for it.
        app.admin.saving(|doc| doc["topology"]["hosts"]["box"]["llamaNodes"][1]["checkPasses"] = json!(3));
        let refused = CellLive::of(&app).check("c0a1b2c3e").unwrap_err();
        assert_eq!((refused.status, refused.message.contains("a check of the nominations")), (409, true), "{}", refused.message);
        assert!(CellLive::of(&app).check("c23001").is_ok(), "the other of the machine talks on");
    }

    #[test]
    fn a_health_refusal_names_both_machines_in_the_live_window() {
        let folder = TestFolder::new("live-health-refusal");
        let app = TestApp::over(&folder.path, &[]);
        let scout = StandIn::serving_at_once(|_| StandIn::answer("421 Misdirected Request", "", br#"{"scoutHostId":"india"}"#));
        app.admin.change(|doc| {
            let mut topology = Topology::of(doc);
            topology.put_slot("c23001", json!({"hostId":"hotel","config":{"RUNNER":"minicpm-omni"}}));
            topology.hosts().insert(
                "hotel".to_string(),
                json!({"id":"hotel","agentUrl":scout.address(),"scoutVersion":"2.89.0",
                "llamaNodes":[{"id":"c23001","running":true,"phase":"running","pid":7}]}),
            );
        });
        let result = CellLive::of(&app).check("c23001").unwrap();
        let health = &result["health"];
        assert_eq!(health["status"], 0);
        assert_eq!(health["key"], "driverOtherMachine");
        assert_eq!(health["params"], json!({"host":"hotel","other":"india"}));
    }

    /// Issue #771: another machine has the address by now, and its scout refuses the talk: that is no cell which opens no WebSocket.
    #[test]
    fn a_talk_another_machine_refused_is_said_with_both_names() {
        let folder = TestFolder::new("live-other-machine");
        let app = TestApp::over(&folder.path, &[]);
        let opened = |body: &'static [u8]| {
            let scout = StandIn::serving_at_once(move |_| StandIn::answer("421 Misdirected Request", "", body));
            let host = json!({"id": "hotel", "agentUrl": scout.address(), "scoutVersion": "2.89.0"});
            app.admin.change(|doc| {
                doc["topology"] = json!({"hosts": {"hotel": host, "india": {"id": "india"}}, "clientAliases": {"hotel": "Studio", "india": "Lab"}});
            });
            let way = CellDoorway::of(&app, &host, "c1").unwrap();
            CellLive::of(&app).open(&way, "/backend", &LiveAsk { fields: Vec::new() }).err().unwrap()
        };
        let refused = opened(br#"{"error": "another machine answers at this address", "scoutHostId": "india"}"#);
        assert_eq!((refused.status, &refused.answer()["key"]), (502, &json!("driverOtherMachine")), "{}", refused.message);
        assert_eq!(refused.answer()["params"], json!({"host": "Studio", "other": "Lab"}));
        let own = opened(b"{}");
        assert!(own.said.is_none() && own.message.contains("did not open a WebSocket"), "negative: {}", own.message);
    }

    #[test]
    fn a_head_is_read_as_latin_one_lines() {
        let head =
            CellHead::new(b"HTTP/1.1 101 Switching\r\nSec-WebSocket-Accept: abc\r\nX: y\r\n\r\n".to_vec(), b"rest".to_vec());
        assert_eq!(head.status, 101);
        assert_eq!(head.fields["sec-websocket-accept"], "abc");
        assert_eq!(head.rest, b"rest");
    }
}
