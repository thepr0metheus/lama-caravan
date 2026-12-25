//! What a container must be told before it may start: the time zone its schedules are written in (TZ), and the address the fleet reaches it at.

use rules::Coerce;
use std::path::Path;

/// The two settings a container cannot guess, checked before anything starts. Without a zone every schedule fires hours off; without an address the agents are handed http://127.0.0.1:<port>, which leads nowhere from their machines. So in a container both must be stated, or the process does not start and says why.
pub struct ContainerPreflight;

impl ContainerPreflight {
    const ADDRESS_VAR: &'static str = "LLAMA_TOPOLOGY_SERVER_IP";
    const ZONES: &'static str = "/usr/share/zoneinfo";

    /// Whether this process runs in the caravan's container: the one place that reads it.
    pub fn in_container(said: Option<&str>) -> bool {
        // absent-ok: the variable not set is not "1".
        Coerce::strip(said.unwrap_or_default()) == "1"
    }

    /// Whether the system's zone data has this zone.
    fn zone_exists(name: &str) -> bool {
        name == "UTC" || (!name.contains("..") && Path::new(Self::ZONES).join(name).is_file())
    }

    fn zone_problem(tz: &str) -> Option<String> {
        let name = Coerce::strip(tz);
        if name.is_empty() {
            return Some("TZ is not set: the container would run in UTC and every schedule would fire hours off. Set TZ to this controller's time zone, e.g. TZ=Europe/Berlin (TZ=UTC when UTC is meant)".to_string());
        }
        (!Self::zone_exists(name.trim_start_matches(':')))
            .then(|| format!("TZ={name}: no such time zone in this image's zone data"))
    }

    fn address_problem(address: &str) -> Option<String> {
        let var = Self::ADDRESS_VAR;
        let raw = Coerce::strip(address);
        if raw.is_empty() {
            return Some(format!(
                "{var} is not set: agents would be handed http://127.0.0.1:<port>, which leads nowhere from their machines. Set it to this machine's LAN address"
            ));
        }
        let itself = raw.to_lowercase() == "localhost"
            || raw.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback() || ip.is_unspecified());
        itself.then(|| format!("{var}={raw}: that is this container itself, not an address the fleet reaches"))
    }

    /// Why this process may not start, or nothing: outside a container always nothing.
    pub fn problems(in_container: bool, tz: &str, address: &str) -> Vec<String> {
        if !in_container {
            return Vec::new();
        }
        [Self::zone_problem(tz), Self::address_problem(address)].into_iter().flatten().collect()
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_container_is_told_its_zone_and_its_address() {
        assert!(ContainerPreflight::problems(false, "", "").is_empty());
        let both = ContainerPreflight::problems(true, "", "");
        assert_eq!(both.len(), 2);
        assert!(both.first().unwrap().starts_with("TZ is not set"));
        assert!(ContainerPreflight::problems(true, "UTC", "127.0.0.1").first().unwrap().contains("this container itself"));
        assert!(ContainerPreflight::problems(true, "UTC", "0.0.0.0").first().unwrap().contains("this container itself"));
        assert!(ContainerPreflight::problems(true, "UTC", "caravan.home.arpa").is_empty());
        assert!(ContainerPreflight::problems(true, "UTC", "10.0.0.5").is_empty());
    }
}
