//! The files an install takes beside its source (#225, `[[fetch]]`): each fetched by its address into the version's folder under its own
//! name before the first step runs, and kept only when its SHA-256 is the pinned one. A step names the file; no step fetches it. So what a
//! version needs from outside is said by the package, pinned, and a copy of the version keeps it by the same pin — a `curl` inside a
//! step's line is what nobody could keep (docs/engine-packages.md, «Копия на NAS»).

use super::{EngineFolder, PinForms, PlanFields, PlanRefusal};
use serde_json::{Value, json};

/// One file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchFile {
    /// Where it is.
    pub url: String,
    /// Its SHA-256: the bytes that are kept, whatever carried them.
    pub sha256: String,
    /// Its name in the version's folder: one file there, nothing hidden (`EngineFolder`'s form).
    pub name: String,
    /// What it is, for a person; none when the package does not say.
    pub say: Option<String>,
}

impl FetchFile {
    /// The fields one file has.
    const FIELDS: [&'static str; 4] = ["url", "sha256", "name", "say"];

    /// As a plan writes it.
    pub fn json(&self) -> Value {
        match &self.say {
            Some(say) => json!({"url": self.url, "sha256": self.sha256, "name": self.name, "say": say}),
            None => json!({"url": self.url, "sha256": self.sha256, "name": self.name}),
        }
    }

    /// The files of `top`, in their order: none where the plan says none. A name said twice is refused at its second place: two files
    /// cannot land under one name.
    pub(super) fn read_all(top: &PlanFields<'_>) -> Result<Vec<Self>, PlanRefusal> {
        let Some(said) = top.map.get("fetch") else {
            return Ok(Vec::new());
        };
        let said = said.as_array().ok_or_else(|| PlanRefusal::at("fetch", "a list of files"))?;
        let mut out: Vec<Self> = Vec::new();
        for (at, file) in said.iter().enumerate() {
            let fields = PlanFields::of(&format!("fetch[{}]", at + 1), file)?;
            fields.only(&Self::FIELDS)?;
            let name = fields.formed("name", EngineFolder::holds)?;
            if out.iter().any(|seen| seen.name == name) {
                return Err(PlanRefusal::at(&fields.place("name"), format!("{name} twice: one name is one file")));
            }
            out.push(Self {
                url: fields.address("url")?,
                sha256: fields.formed("sha256", PinForms::sha256)?,
                name,
                say: fields.optional_text("say")?,
            });
        }
        Ok(out)
    }
}
