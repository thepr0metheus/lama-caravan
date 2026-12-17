//! What the machine lacks before an engine is installed: the system part of its package (`[needs]`) and what the scout's own way of
//! installing its source takes — `git`, `tar`, a Python that makes a venv. The scout names what is missing and installs none of it: the
//! system part is the owner's, and the scout runs as its own user, never as root.

use crate::commands::Commands;
use crate::runtimes::prism::PrismRuntime;
use rules::{EnginePlan, EngineSource, Release};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// The look at the machine.
pub struct NeedsCheck {
    commands: Arc<dyn Commands>,
}

impl NeedsCheck {
    const QUICK: Duration = Duration::from_secs(10);

    /// Asking the machine's tools through `commands`.
    pub fn new(commands: Arc<dyn Commands>) -> Self {
        Self { commands }
    }

    /// What the machine lacks of what `plan` takes, each in words, with `path` the `PATH` the install runs with; empty when it lacks
    /// nothing.
    pub fn missing(&self, plan: &EnginePlan, path: &str) -> Vec<String> {
        let mut tools: Vec<&str> = match plan.source {
            EngineSource::Git { .. } => vec!["git"],
            EngineSource::Archive { .. } => vec!["tar"],
            EngineSource::Pip { .. } => vec!["python3"],
        };
        for tool in &plan.needs.tools {
            if !tools.contains(&tool.as_str()) {
                tools.push(tool);
            }
        }
        let mut missing: Vec<String> =
            tools.iter().filter(|tool| !Self::on_path(tool, path)).map(|tool| format!("{tool} (not on the PATH)")).collect();
        if let Some(floor) = &plan.needs.cuda {
            missing.extend(self.cuda_short_of(floor));
        }
        let python = matches!(plan.source, EngineSource::Pip { .. }) || plan.needs.python.is_some();
        if python && Self::on_path("python3", path) {
            missing.extend(self.python_short_of(plan.needs.python.as_ref(), matches!(plan.source, EngineSource::Pip { .. })));
        }
        missing
    }

    /// Whether `tool` is a program on `path`: an executable file in one of its folders, or at its own path when it names one.
    pub fn on_path(tool: &str, path: &str) -> bool {
        let runnable = |file: &Path| file.metadata().is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0);
        if tool.contains('/') {
            return runnable(Path::new(tool));
        }
        path.split(':').filter(|folder| !folder.is_empty()).any(|folder| runnable(&Path::new(folder).join(tool)))
    }

    /// CUDA as the driver says it (`nvidia-smi`, the same reading the PrismML runtime picks its archive by), when it is older than
    /// `floor` or not said at all.
    fn cuda_short_of(&self, floor: &Release) -> Option<String> {
        let wanted = format!("CUDA {} or newer", floor.text());
        let page = self.commands.run(&["nvidia-smi"], Self::QUICK).ok().filter(crate::commands::Ran::ok);
        let Some(page) = page else {
            return Some(format!("{wanted} (no NVIDIA driver answered)"));
        };
        match PrismRuntime::cuda_in(&page.stdout).and_then(|said| Release::read(&said)) {
            Some(have) if have.at_least(floor) => None,
            Some(have) => Some(format!("{wanted} (the driver says {})", have.text())),
            None => Some(format!("{wanted} (the driver names no CUDA)")),
        }
    }

    /// Python as `python3 --version` says it, when it is older than `floor`; and, for a pip source, whether it can make a venv with pip in
    /// it: Debian ships that apart, as `python3-venv`.
    fn python_short_of(&self, floor: Option<&Release>, venv: bool) -> Vec<String> {
        let mut missing = Vec::new();
        if let Some(floor) = floor {
            let wanted = format!("Python {} or newer", floor.text());
            let said = self.commands.run(&["python3", "--version"], Self::QUICK).ok().filter(crate::commands::Ran::ok);
            // Python before 3.4 said its version on the error stream.
            let have = said.and_then(|ran| Release::first_in(&format!("{} {}", ran.stdout, ran.stderr)));
            match have {
                Some(have) if have.at_least(floor) => {}
                Some(have) => missing.push(format!("{wanted} (python3 says {})", have.text())),
                None => missing.push(format!("{wanted} (python3 did not say its version)")),
            }
        }
        if venv && !self.commands.run(&["python3", "-c", "import venv, ensurepip"], Self::QUICK).is_ok_and(|ran| ran.ok()) {
            missing.push("a venv of python3 (it has no venv or ensurepip: on Debian, the python3-venv package)".to_string());
        }
        missing
    }
}
