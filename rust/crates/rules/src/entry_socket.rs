//! The entry's socket in the hands of its proxy. The controller holds it open and starts each proxy with it (admin proxies/service.rs);
//! the proxy takes it under one number and accepts from it (proxy listener.rs). A proxy that replaces another accepts from the same
//! socket, so the entry is never closed between the two: one name, one number and one address for the two programs.

/// The entry's socket, as the controller hands it.
pub struct EntrySocket;

impl EntrySocket {
    /// Says a proxy was started with the entry's socket open, under `NUMBER`. A proxy without it binds the entry's address itself.
    pub const VARIABLE: &'static str = "CARAVAN_ENTRY_FD";
    /// Process ids still serving older connections on the same entry, as a JSON array.
    pub const DRAINS: &'static str = "CARAVAN_ENTRY_DRAINS";
    /// How long a proxy snapshot can authorize moving a model, in seconds.
    pub const STALE_SECONDS: f64 = 15.0;
    /// The number a proxy takes it under: the first after the three standard ones, as systemd hands a service its sockets.
    pub const NUMBER: i32 = 3;
    /// What says the address the entry listens on.
    pub const HOST_VARIABLE: &'static str = "AGENT_PROXY_HOST";
    /// The address when nothing says one: every address of the machine.
    pub const ANY_HOST: &'static str = "0.0.0.0";

    /// The address the entry listens on, as `said` (the environment's `HOST_VARIABLE`) says it.
    pub fn host(said: Option<&str>) -> String {
        said.map(str::trim).filter(|host| !host.is_empty()).unwrap_or(Self::ANY_HOST).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_is_the_one_said_and_every_one_when_none_is() {
        assert_eq!(EntrySocket::host(Some("127.0.0.1")), "127.0.0.1");
        assert_eq!(EntrySocket::host(Some(" 127.0.0.1 ")), "127.0.0.1");
        assert_eq!(EntrySocket::host(Some("")), "0.0.0.0");
        assert_eq!(EntrySocket::host(None), "0.0.0.0");
    }
}
