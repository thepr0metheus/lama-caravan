//! What a scout's facts of its machine's driver mean (`/api/host/driver`): which version runs, which is installed and which `apt` has, and whether a
//! restart is what is left. The facts are the scout's, the meaning is decided here, for every machine alike.

use rules::Coerce;
use serde_json::{Value, json};
use std::cmp::Ordering;

/// The reading of one machine's facts.
pub(super) struct DriverReading;

impl DriverReading {
    /// A version as a list of numbers: "610.43.02" beats "595.84" part by part, not as a string.
    pub(super) fn version_key(text: &str) -> Vec<u64> {
        let runs = text.split(|letter: char| !letter.is_ascii_digit()).filter(|run| !run.is_empty());
        let numbers: Vec<u64> = runs.filter_map(|run| run.parse().ok()).collect();
        if numbers.is_empty() { vec![0] } else { numbers }
    }

    /// Just the driver's own version, without what Debian puts around it: an epoch before it (`1:`) and a revision after it.
    pub(super) fn driver_key(text: &str) -> Vec<u64> {
        let own = text.split_once(':').map_or(text, |(_, after)| after);
        Self::version_key(own.split('-').next().unwrap_or(own))
    }

    /// The newest candidate of the same flavor as what is installed.
    pub(super) fn pick_newest<'rows>(available: &'rows [Value], installed_top: Option<&Value>) -> Option<&'rows Value> {
        let top = Self::version_key(&Coerce::text(available.first()?.get("version")));
        let same: Vec<&Value> =
            available.iter().filter(|row| Self::version_key(&Coerce::text(row.get("version"))) == top).collect();
        let want_open = installed_top.is_none_or(|installed| Coerce::text(installed.get("package")).ends_with("-open"));
        same.iter().find(|row| Coerce::text(row.get("package")).ends_with("-open") == want_open).or_else(|| same.first()).copied()
    }

    /// What the scout's facts mean.
    pub(super) fn decided(facts: &Value) -> Value {
        let running = Coerce::text(facts.get("running"));
        let mut running_error = Coerce::text(facts.get("runningError"));
        let list = |key: &str| Coerce::list(facts.get(key));
        let (installed, available) = (list("installed"), list("available"));
        let top = installed.first();
        let newest = Self::pick_newest(&available, top);
        let version = |row: &Value| Coerce::text(row.get("version"));
        let update = newest.is_some_and(|newest| {
            top.is_none_or(|top| Self::version_key(&version(newest)).cmp(&Self::version_key(&version(top))) == Ordering::Greater)
        });
        let mut reboot =
            top.is_some_and(|top| !running.is_empty() && Self::driver_key(&version(top)) > Self::driver_key(&running));
        if top.is_some() && running.is_empty() && !running_error.is_empty() {
            reboot = true;
        }
        let secure_boot = Coerce::truthy(facts.get("secureBoot"));
        let signed = Coerce::text(facts.get("signedModules"));
        let signed_ok = !signed.is_empty() && Coerce::truthy(facts.get("signedModulesInstalled"));
        let rejected = secure_boot && top.is_some() && running.is_empty() && !Coerce::truthy(facts.get("moduleLoaded"));
        let os_reboot = Coerce::truthy(facts.get("rebootPending"));
        let os_packages = if os_reboot { list("rebootPendingPackages") } else { Vec::new() };
        if rejected {
            reboot = false;
            let mut why = "Secure Boot rejected the unsigned kernel module".to_string();
            if !signed.is_empty() && !signed_ok {
                why.push_str(&format!("; install {signed}"));
            }
            running_error = if running_error.is_empty() { why } else { format!("{running_error} — {why}") };
        }
        let shown: Vec<&Value> = available.iter().take(8).collect();
        json!({
            "ok": true, "hostId": null, "running": running, "runningError": running_error, "installed": top, "installedAll": installed,
            "available": shown, "newest": newest, "updateAvailable": update, "rebootForDriver": reboot, "rebootPending": os_reboot,
            "rebootPendingPackages": os_packages, "rebootRequired": reboot || os_reboot, "auto": null, "secureBoot": secure_boot,
            "signedModules": signed, "signedModulesInstalled": signed_ok, "moduleRejected": rejected,
        })
    }

    /// Whether `name` is a driver package as Ubuntu names one: nothing else goes to a scout.
    pub(super) fn is_package(name: &str) -> bool {
        let Some(rest) = name.strip_prefix("nvidia-driver-") else {
            return false;
        };
        let digits = rest.strip_suffix("-open").unwrap_or(rest);
        (2..=4).contains(&digits.len()) && digits.chars().all(|digit| digit.is_ascii_digit())
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_compares_part_by_part() {
        assert!(DriverReading::version_key("610.43.02") > DriverReading::version_key("595.84"));
        assert!(DriverReading::driver_key("610.43.02-0ubuntu1") == DriverReading::driver_key("610.43.02"));
        assert_eq!(DriverReading::version_key("x"), vec![0]);
    }

    #[test]
    fn the_newest_of_the_same_flavor_is_offered() {
        let available = [
            json!({"version": "600", "package": "nvidia-driver-600"}),
            json!({"version": "600", "package": "nvidia-driver-600-open"}),
            json!({"version": "590", "package": "nvidia-driver-590"}),
        ];
        let open = json!({"package": "nvidia-driver-590-open"});
        let closed = json!({"package": "nvidia-driver-590"});
        assert_eq!(DriverReading::pick_newest(&available, Some(&open)).unwrap()["package"], "nvidia-driver-600-open");
        assert_eq!(DriverReading::pick_newest(&available, Some(&closed)).unwrap()["package"], "nvidia-driver-600");
        assert_eq!(DriverReading::pick_newest(&available, None).unwrap()["package"], "nvidia-driver-600-open");
        assert!(DriverReading::pick_newest(&[], None).is_none());
    }

    #[test]
    fn secure_boot_is_said_as_itself_not_as_a_reboot() {
        let facts = json!({"running": "", "runningError": "no module", "installed": [{"version": "600", "package": "p"}], "available": [], "secureBoot": true, "signedModules": "signed-pkg"});
        let decided = DriverReading::decided(&facts);
        assert_eq!(decided["moduleRejected"], true);
        assert_eq!(decided["rebootForDriver"], false);
        assert_eq!(decided["runningError"], "no module — Secure Boot rejected the unsigned kernel module; install signed-pkg");
    }

    #[test]
    fn a_reboot_is_needed_when_the_installed_driver_is_newer() {
        let facts = json!({"running": "590.1", "installed": [{"version": "600.2-1", "package": "p"}], "available": [{"version": "610", "package": "q"}]});
        let decided = DriverReading::decided(&facts);
        assert_eq!(decided["rebootForDriver"], true);
        assert_eq!(decided["updateAvailable"], true);
        assert_eq!(decided["rebootRequired"], true);
    }

    /// Debian's epoch is a number of the packaging: nvidia-smi says the version that runs without it.
    #[test]
    fn an_epoch_is_no_part_of_the_driver_s_version() {
        assert_eq!(DriverReading::driver_key("1:700.20.02-0ubuntu1"), vec![700, 20, 2]);
        let with = |installed: &str| {
            let facts = json!({"running": "700.10.01", "installed": [{"version": installed, "package": "p"}], "available": []});
            DriverReading::decided(&facts)["rebootForDriver"].clone()
        };
        assert_eq!(with("1:700.20.02-0ubuntu1"), true);
        assert_eq!(with("1:700.10.01-0ubuntu1"), false, "negative: what is installed runs");
    }

    #[test]
    fn a_package_is_a_driver_s() {
        assert!(DriverReading::is_package("nvidia-driver-595"));
        assert!(DriverReading::is_package("nvidia-driver-595-open"));
        assert!(!DriverReading::is_package("nvidia-driver-5"));
        assert!(!DriverReading::is_package("nvidia-driver-595; rm"));
    }
}
