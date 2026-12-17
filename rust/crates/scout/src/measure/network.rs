//! Pulling bytes from the controller for a few seconds: how fast the network brings this machine what the controller's machine sends. And
//! the network card the way to it leaves by, so that the page puts the figure on that card's path.

use super::step::{Gauge, Reading};
use crate::commands::Commands;
use crate::http_client::HttpClient;
use os::clock::Clock;
use rules::BaseUrl;
use serde_json::json;
use std::io::Read;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

/// The network read by a pull from the controller.
pub struct NetworkPull {
    url: String,
    token: String,
    seconds: f64,
    http: Arc<HttpClient>,
    commands: Arc<dyn Commands>,
    clock: Arc<dyn Clock>,
}

impl NetworkPull {
    /// How long the controller may take to start sending.
    const WAIT: Duration = Duration::from_secs(10);
    /// One read of the stream.
    const CHUNK: usize = 1 << 20;

    /// The stream at `url`, asked with `token`, read for `seconds` on `clock`.
    pub fn new(
        url: String,
        token: String,
        seconds: f64,
        http: Arc<HttpClient>,
        commands: Arc<dyn Commands>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self { url, token, seconds, http, commands, clock }
    }
}

impl Gauge for NetworkPull {
    fn read(&self) -> Result<Reading, String> {
        let fields = [("X-Caravan-Token", self.token.clone())];
        let mut answer = self
            .http
            .ask("GET", &self.url, &fields, &[], Self::WAIT)
            .map_err(|error| format!("the controller did not send: {error}"))?;
        let mut buffer = vec![0_u8; Self::CHUNK];
        // The clock starts once the head is in: the connection and its handshake are no part of the line's pace.
        let started = self.clock.monotonic();
        let mut bytes = 0_u64;
        while self.clock.monotonic() - started < self.seconds {
            let read = answer.body.read(&mut buffer).map_err(|error| format!("the stream broke: {error}"))?;
            if read == 0 {
                break;
            }
            bytes += read as u64;
        }
        let mut reading = Reading::new(bytes, self.clock.monotonic() - started);
        if let Some(card) = RouteTo::interface(self.commands.as_ref(), &self.url) {
            reading.said.insert("interface".to_string(), json!(card));
        }
        Ok(reading)
    }
}

/// The network card the way to an address leaves by, as the system's routing table says: `ip route get` on Linux, `route get` on macOS.
/// Only the card's name is kept: the addresses on the way are not the page's.
pub struct RouteTo;

impl RouteTo {
    const WAIT: Duration = Duration::from_secs(3);

    /// The card the way to the host of `url` leaves by; none when the host or the way is not known.
    pub fn interface(commands: &dyn Commands, url: &str) -> Option<String> {
        let place = BaseUrl::read(url)?;
        let address = (place.host.as_str(), place.port).to_socket_addrs().ok()?.find(SocketAddr::is_ipv4)?.ip().to_string();
        if cfg!(target_os = "macos") {
            Self::of_route(&commands.run(&["route", "-n", "get", &address], Self::WAIT).ok()?.stdout)
        } else {
            Self::of_ip(&commands.run(&["ip", "-o", "route", "get", &address], Self::WAIT).ok()?.stdout)
        }
    }

    /// `10.0.2.10 via 10.0.3.1 dev eno1 src …` names `eno1`.
    pub fn of_ip(text: &str) -> Option<String> {
        let mut words = text.split_whitespace();
        words.find(|word| *word == "dev")?;
        words.next().map(str::to_string)
    }

    /// `   interface: en0` names `en0`.
    pub fn of_route(text: &str) -> Option<String> {
        text.lines()
            .find_map(|line| line.trim().strip_prefix("interface:"))
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
    }
}
