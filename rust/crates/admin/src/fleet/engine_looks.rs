//! A repository looked at before its engine is added by link (#224, docs/engine-packages.md), through the scout of the machine the person
//! chose: the scout has git and fetches and reads, nothing of the repository runs there (scout `RepoLook`); what the caravan makes of the
//! look is the controller's (`EngineLook`). Beside it, the check of a package the person edited, and what the package of an engine says
//! for the page that adds it or installs it.

use super::engine_installs::EngineInstalls;
use crate::app::App;
use crate::domain::engine_adds::EngineAdds;
use crate::domain::engine_icon::{EngineIcon, EngineIcons};
use crate::domain::engine_look::{EngineChoice, EngineLook};
use crate::domain::runner::LinkSeen;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// The looks of this controller's machines.
pub struct EngineLooks<'app> {
    app: &'app App,
}

impl<'app> EngineLooks<'app> {
    /// The scout that looks at a repository.
    pub const SCOUT: [u32; 3] = [2, 58, 0];
    /// A look lists the tags, clones one without its blobs and reads a few files: a large repository takes a minute or two.
    pub(crate) const LOOK: u64 = 300;

    /// The looks of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// `{hostId, url, tag?, engine?}`: the repository at `url`, an address over TLS or ssh, looked at by the scout of `hostId` at `tag` —
    /// at the tag the package of the engine read pins, else at its newest. Of the engines of the catalog made there, `engine` is the one
    /// read (`EngineChoice`). Refused before the machine is asked: an address that is none (400), an `engine` that is no engine of the
    /// catalog (404) or one made elsewhere (409), a machine that never reported (404), a scout older than `SCOUT` (409); and by the
    /// machine, in its words and with its status.
    pub fn inspect(&self, body: &Value) -> Result<Value, AppError> {
        let (host_id, url, tag) =
            (Coerce::stripped(body.get("hostId")), Coerce::stripped(body.get("url")), Coerce::stripped(body.get("tag")));
        let chosen = Coerce::stripped(body.get("engine"));
        EngineAdds::address(&url)?;
        let read = self.app.admin.read(|doc| EngineChoice::of(doc, &self.app.runners, &url, &chosen))?.read().map(str::to_string);
        let tag = EngineLook::tag_to_look(&self.app.runners, read.as_deref(), &tag);
        let scout = EngineInstalls::scout_of(self.app, &host_id, Self::SCOUT, "look at repositories")?;
        let mut asked = json!({"url": url});
        if !tag.is_empty() {
            Coerce::put(&mut asked, "tag", json!(tag));
        }
        let said = scout.post_as_said("/api/engines/inspect", &asked, Self::LOOK)?;
        let mut answer =
            self.app.admin.read(|doc| EngineLook::answer(doc, &self.app.runners, scout.host_id(), &url, &said, &chosen))?;
        self.sign_file(&mut answer)?;
        Ok(answer)
    }

    /// `{toml, link}`: a package as the person edited it, held as an add would hold it.
    pub fn check(&self, body: &Value) -> Result<Value, AppError> {
        self.verify_file(body)?;
        EngineLook::check(&self.app.runners, body)
    }

    fn icon_receipt(link: &LinkSeen, file: &Value) -> Option<String> {
        let name = file.get("name")?.as_str()?;
        let data = file.get("data")?.as_str()?;
        if !rules::engine_icon::EngineIconFile::accepts(name)
            || data.len() > rules::engine_icon::EngineIconFile::BYTES.div_ceil(3) * 4
        {
            return None;
        }
        Some(json!([link.url, link.tag, link.commit, name, data]).to_string())
    }

    fn sign_file(&self, answer: &mut Value) -> Result<(), AppError> {
        if answer.get("packageIconFile").is_none() {
            return Ok(());
        }
        let refuse = || AppError::with_status("cannot attest the scout's package icon", 500);
        let link = EngineAdds::link_of(answer.get("look").ok_or_else(refuse)?)?;
        let file = answer.get_mut("packageIconFile").ok_or_else(refuse)?;
        let receipt = Self::icon_receipt(&link, file).ok_or_else(refuse)?;
        let key = self.app.engine_icon_receipts.as_ref().ok_or_else(refuse)?;
        Coerce::put(file, "receipt", json!(key.sign(receipt.as_bytes())));
        Ok(())
    }

    /// An uploaded replacement is an admin's choice. Default package bytes must come from an inspection of this pin.
    pub fn verify_file(&self, body: &Value) -> Result<(), AppError> {
        let Some(file) = body.get("packageIconFile") else { return Ok(()) };
        let link = EngineAdds::link_of(body.get("link").unwrap_or(&Value::Null))?;
        let valid =
            Self::icon_receipt(&link, file).zip(file.get("receipt").and_then(Value::as_str)).is_some_and(|(receipt, tag)| {
                self.app.engine_icon_receipts.as_ref().is_some_and(|key| key.verifies(receipt.as_bytes(), tag))
            });
        if valid {
            Ok(())
        } else {
            Err(AppError::new("inspect this repository and tag again to read its icon")
                .said("engineIconInspectAgain", std::iter::empty::<(&str, &str)>()))
        }
    }

    /// What the package of engine `id` says — a package of the catalog's, or one added by link —, for the page that adds or installs it:
    /// `{ok, engine, from, toml, check}`, `check` as a look's. An engine of the program that is no package yet is 404, said so: its licence
    /// is not the program's to say, and nothing of it is installed by the caravan (#229).
    pub fn package(&self, id: &str) -> Result<Value, AppError> {
        let id = Coerce::strip(id);
        if id.is_empty() {
            return Err(AppError::new("engine is required"));
        }
        let runners = &self.app.runners;
        if let Some(facts) = runners.catalog_facts(id) {
            let check = EngineLook::facts_json(id, facts);
            return Ok(
                json!({"ok": true, "engine": id, "from": "catalog", "toml": EngineLook::catalog_text(id), "check": check}),
            );
        }
        let (linked, text, image) = self.app.admin.read(|doc| {
            let set = EngineAdds::set(doc)?;
            Ok::<_, AppError>((
                EngineAdds::linked_of(&set, runners),
                EngineAdds::package_text(doc, id)?,
                set.get(id).and_then(EngineIcons::linked_image),
            ))
        })?;
        match (linked.get(id).map(|package| &package.reading), text) {
            (Some(Ok(facts)), Some(text)) => {
                let mut check = EngineLook::facts_json(id, facts);
                if let Some(image) = &image {
                    EngineIcon::say(&mut check, Some(image));
                }
                Ok(json!({"ok": true, "engine": id, "from": "link", "toml": text, "check": check}))
            }
            (Some(Err(refusal)), _) => Err(AppError::with_status(format!("{id}: its package does not read: {refusal}"), 409)),
            _ if runners.knows(id) => Err(AppError::with_status(
                format!("{id} is no package yet: the program runs it and says no licence of it (#229)"),
                404,
            )),
            _ => Err(AppError::with_status(format!("no engine {id:?} in the catalog"), 404)),
        }
    }
}

#[cfg(test)]
#[path = "engine_looks_tests.rs"]
mod tests;
