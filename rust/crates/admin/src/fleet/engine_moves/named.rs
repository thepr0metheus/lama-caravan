//! Who names the folder of a version by its path in the words of a start (#760): a build in what it says itself — its own words, its own command with its
//! working folder and its variables, the values of its aliases —, or an engine ID in its start line and in the words of its aliases' commands. Such a
//! start takes files of that folder whatever engine and version it is of, so the folder is needed as it is. The places are the clean-up's own list
//! (`ModelGc::said`, #758), and so is what of a path names it: a folder a variable fills in may be this one, and so may one that holds them all. What a
//! script or a file of an adapter says inside is not read.

use super::BuildOn;
use crate::app::App;
use crate::domain::engine_choices::EnginePins;
use crate::domain::engine_ids::EngineIdRow;
use crate::models::gc::{BuildTexts, ModelGc};
use crate::store::base::Document;
use serde_json::{Value, json};

/// Somebody whose start names a folder.
pub(super) struct Namer<'a, 'doc> {
    /// The engine ID that names it; none where builds do in what they say themselves.
    pub(super) row: Option<&'a EngineIdRow>,
    /// The builds that start so: those on that engine ID, if any are.
    pub(super) builds: Vec<&'a BuildOn<'doc>>,
}

/// One build, with what it says itself and what is said on its engine ID.
struct Said<'a, 'doc> {
    build: &'a BuildOn<'doc>,
    own: Option<BuildTexts>,
    on_id: Option<BuildTexts>,
}

/// What the starts of a document's builds and engine IDs say, read once and asked for the folder of each version.
pub(super) struct FolderNames<'a, 'doc> {
    builds: Vec<Said<'a, 'doc>>,
    /// Each engine ID with its start line. It needs a folder its line names with no build on it too: the next one put there would not start.
    rows: Vec<(&'a EngineIdRow, Option<BuildTexts>)>,
}

impl<'a, 'doc> FolderNames<'a, 'doc> {
    pub(super) fn of(app: &App, doc: &Document, builds: &'a [BuildOn<'doc>], rows: &'a [EngineIdRow]) -> Self {
        let gc = ModelGc::of(app);
        let builds = builds.iter().map(|build| {
            let said = gc.said(doc, build.slot);
            Said { build, own: said.own(), on_id: said.on_id() }
        });
        let rows = rows.iter().map(|row| (row, gc.said(doc, &json!({"engineId": row.number})).on_id()));
        Self { builds: builds.collect(), rows: rows.collect() }
    }

    /// Everybody who names the folder of `version` of `engine`. Not the builds on that version, which need it as they are, and not its own engine IDs,
    /// which go with it.
    pub(super) fn of_version(&self, pins: &EnginePins<'_>, engine: &str, version: &str) -> Vec<Namer<'a, 'doc>> {
        let names = |texts: &Option<BuildTexts>| Self::name(texts.as_ref(), engine, version);
        let others: Vec<&Said<'_, '_>> = self.builds.iter().filter(|said| !said.build.stands_on(engine, version)).collect();
        let own: Vec<_> = others.iter().filter(|said| names(&said.own)).map(|said| said.build).collect();
        let rows = self.rows.iter().filter(|(row, _)| !row.stands_for(pins, engine, version)).filter_map(|(row, line)| {
            let on = |said: &&&Said<'_, '_>| said.build.id.as_ref().is_some_and(|(number, _)| *number == row.number);
            let builds: Vec<_> = others.iter().filter(on).filter(|said| names(&said.on_id)).map(|said| said.build).collect();
            (!builds.is_empty() || names(line)).then_some(Namer { row: Some(row), builds })
        });
        let own = (!own.is_empty()).then_some(Namer { row: None, builds: own });
        own.into_iter().chain(rows).collect()
    }

    /// Whether the start in `slot` — a build's record, or the request a machine keeps of one — names the folder of `version` of `engine`.
    pub(super) fn by_start(app: &App, doc: &Document, slot: &Value, engine: &str, version: &str) -> bool {
        let said = ModelGc::of(app).said(doc, slot);
        [said.own(), said.on_id()].iter().any(|texts| Self::name(texts.as_ref(), engine, version))
    }

    /// Every machine has the folder at this path, whatever home is before it.
    fn name(texts: Option<&BuildTexts>, engine: &str, version: &str) -> bool {
        texts.is_some_and(|texts| texts.name(&format!("engines/{engine}/{version}")))
    }
}
