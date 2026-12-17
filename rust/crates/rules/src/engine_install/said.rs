//! What a scout will run for a plan, said before it runs (#224): the lines of the install's own log, in its order, `{home}` for the
//! version's folder (`~/engines/<id>/<version>`). A page shows them before a person agrees to an install; the scout's tests hold its log to
//! them, so what is shown is what runs.

use super::{EnginePlan, EngineSource};

impl EnginePlan {
    /// The lines: `$ ` before a command as the scout runs it, `# ` before what it checks or does itself.
    pub fn said(&self) -> Vec<String> {
        let mut lines = match &self.source {
            EngineSource::Git { url, tag, commit } => vec![
                "$ git -c init.defaultBranch=caravan init -q".to_string(),
                format!("$ git fetch --depth 1 --no-tags {url} +refs/tags/{tag}:refs/tags/{tag}"),
                format!("# the tag {tag} must stand at {commit}: if it moved, nothing is checked out"),
                format!("$ git -c advice.detachedHead=false checkout -q {commit}"),
            ],
            EngineSource::Archive { url, sha256, .. } => vec![
                format!("# fetch {url}; it is unpacked only when its SHA-256 is {sha256} and no member leaves the folder"),
                "$ tar -xf {home}/.caravan-download -C {home} --no-same-owner".to_string(),
            ],
            EngineSource::Pip { packages } => vec![
                "$ python3 -m venv venv".to_string(),
                format!("$ {{home}}/venv/bin/pip install --no-input --disable-pip-version-check {}", packages.join(" ")),
            ],
        };
        for file in &self.fetch {
            lines.push(format!(
                "# fetch {} as {{home}}/{}; it is kept only when its SHA-256 is {}",
                file.url, file.name, file.sha256
            ));
        }
        for step in &self.install {
            if let Some(say) = &step.say {
                lines.push(format!("# {say}"));
            }
            lines.push(format!("$ sh -c {}", step.run));
        }
        lines
    }
}
