//! Evidence for a new argument binding. The build that said a flag, and the builder that forwards it, are separate facts.

use crate::domain::engine_catalog::EngineCatalog;
use crate::domain::engine_choices::EngineUse;
use crate::domain::host::HostRecord;
use crate::domain::runner::RunnerRegistry;
use net::Sha256;
use rules::Coerce;
use serde_json::{Value, json};

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

pub(super) struct ParamEngine<'a> {
    pub(super) id: &'a str,
    pub(super) row: &'a Value,
    pub(super) registry: &'a RunnerRegistry,
    pub(super) host: Option<&'a Value>,
    /// The version of this engine chosen for that machine (#306); none when its assemblies follow the package.
    pub(super) chosen: Option<String>,
    pub(super) now: i64,
    pub(super) ttl: i64,
}

impl ParamEngine<'_> {
    fn help(&self) -> Option<&Value> {
        self.host?.get("buildFlags")?.get(self.id).filter(|row| row["state"] == "read")
    }

    pub(super) fn flags(&self) -> impl Iterator<Item = &str> {
        self.help()
            .and_then(|row| row.get("flags"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|flag| Self::is_flag(flag))
    }

    pub(super) fn is_flag(flag: &str) -> bool {
        flag.strip_prefix("--").is_some_and(|word| {
            word.len() <= 128
                && word.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
                && word.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
    }

    /// Whether the help report reads the build a start of the engine runs on there (`EngineUse`): the version in use — the one chosen for
    /// the machine, else the one its package pins — as the machine installed it. With no version in use no start goes (#424), and no help
    /// is the start's: not the help of a build of before, which names no package. A chosen version the machine lost has none either.
    fn matching_package(&self, host: &Value, help: &Value) -> bool {
        let Some(plan) = self.registry.plan(self.id) else { return true };
        let in_use = EngineUse::of(host.get("installedEngines"), self.id, Some(plan.version()), self.chosen.as_deref());
        let (Some(version), Some(path)) = (in_use.version(), in_use.folder()) else { return false };
        let package = &help["package"];
        package["path"] == path
            && package["version"] == version
            && host["installedEngines"].as_array().into_iter().flatten().any(|row| {
                row["engine"] == self.id
                    && row["version"] == version
                    && row["state"] == "installed"
                    && row["path"] == path
                    && row["commit"] == package["commit"]
                    && row["finishedAt"] == package["finishedAt"]
            })
    }

    pub(super) fn evidence(&self, flag: &str) -> Value {
        let unknown = |reason| json!({"status": "unverified", "reason": reason});
        if !EngineCatalog::raw_args(self.registry, self.id) {
            return json!({"status": "referenceOnly", "reason": "This launcher has no operator argument forwarding"});
        }
        let Some(host) = self.host else { return unknown("Select a machine whose scout has read this engine's help") };
        if HostRecord::liveness(host, self.now, self.ttl).0 != "online" {
            return unknown("The selected machine has no current scout report");
        }
        let Some(help) = self.help() else { return unknown("The scout has not read help for this engine") };
        let Some(build) = help["build"].as_str().filter(|word| !word.is_empty()) else {
            return unknown("The help report has no build identity");
        };
        if !self.matching_package(host, help) {
            return unknown("The help report does not identify the installed package selected for launch");
        }
        if !self.flags().any(|said| said == flag) {
            return unknown("The selected build's help does not list this flag");
        }
        let version = help
            .get("package")
            .and_then(|package| package.get("version"))
            .and_then(Value::as_str)
            .or_else(|| help.get("version").and_then(Value::as_str))
            .filter(|word| !word.is_empty());
        json!({"status": "observed", "source": "scoutHelp", "build": Sha256::of(build.as_bytes()), "version": version})
    }

    pub(super) fn identity(&self) -> Value {
        let mut answer = json!({"id": self.id, "name": self.row["name"], "labelKey": self.row["labelKey"],
            "packageVersion": self.row["version"], "argumentForwarding": self.row["arguments"]});
        if let Some(name) = self.row.pointer("/words/name").filter(|name| name.get("en").is_some()) {
            Coerce::put(&mut answer, "words", json!({"name": name}));
        }
        answer
    }
}
