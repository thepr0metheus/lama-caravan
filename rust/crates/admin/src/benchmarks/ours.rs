//! The caravan's own models as the benchmarks page lists them: a row for each folder of the library, and one for each cloud model the
//! accounts' kept lists name.

use super::naming::{BenchName, Naming, Way};
use crate::app::App;
use crate::cloud::catalog::ModelCatalog;
use crate::cloud::data::CloudData;
use crate::common::cloud_sources::CloudSources;
use crate::models::model_list::ModelList;
use crate::models::walk::RelPath;
use rules::Coerce;
use serde_json::{Map, Value, json};

/// Where a model of the page is from.
enum Origin {
    /// A folder of the library, and the repositories its files came from, one for each author.
    Folder(Vec<String>),
    /// A provider's.
    Cloud,
}

/// One model of the page.
pub(super) struct OurModel {
    /// What the page says of it whoever's scores it bears: its id, its name, its kind, and a folder's format or an account's name.
    pub said: Map<String, Value>,
    name: String,
    origin: Origin,
}

impl OurModel {
    fn of(name: &str, origin: Origin, more: (&str, Value)) -> Self {
        let kind = if matches!(origin, Origin::Folder(_)) { "local" } else { "cloud" };
        let mut said = Coerce::fields(&json!({"id": name, "name": name, "kind": kind}));
        said.insert(more.0.to_string(), more.1);
        Self { said, name: name.to_string(), origin }
    }

    /// Whether a provider runs it.
    pub fn is_cloud(&self) -> bool {
        matches!(self.origin, Origin::Cloud)
    }

    /// How its scores are looked up.
    pub fn way(&self, naming: &Naming<'_>) -> Way {
        match &self.origin {
            Origin::Folder(repos) => naming.of_folder(&self.name, repos),
            Origin::Cloud => Way { name: naming.of_cloud(&self.name), cards: Vec::new() },
        }
    }

    /// Whose scores it bears.
    pub fn bench_name(&self, naming: &Naming<'_>) -> BenchName {
        self.way(naming).name
    }
}

/// The list.
pub(super) struct OurModels<'app> {
    app: &'app App,
}

impl<'app> OurModels<'app> {
    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The folders, then the cloud models no folder is called like.
    pub fn list(&self) -> Vec<OurModel> {
        let mut out = self.folders();
        self.clouds(&mut out);
        out
    }

    /// One row per local model folder (the /models page's own grouping). Only the text and vision models: an ASR or embedding model has no
    /// place in an LLM benchmark, and a row of empty cells would read as «measured, found nothing» rather than «not this kind of model».
    fn folders(&self) -> Vec<OurModel> {
        let mut out: Vec<OurModel> = Vec::new();
        for row in ModelList::of(self.app).rows().iter() {
            if !matches!(Coerce::text(row.get("capability")).as_str(), "text" | "vision_likely") {
                continue;
            }
            let path = Coerce::text(row.get("path"));
            let Some(folder) = path.split('/').next().filter(|said| !said.is_empty()) else {
                continue;
            };
            let at = out.iter().position(|model| model.name == folder).unwrap_or_else(|| {
                // The format the library's row says (#435): every row of a file says it, GGUF's word or a package's.
                out.push(OurModel::of(folder, Origin::Folder(Vec::new()), ("format", json!(row.get("format")))));
                out.len() - 1
            });
            let repo = RelPath::repository(&path);
            if let Some(OurModel { origin: Origin::Folder(repos), .. }) = out.get_mut(at)
                && !repo.is_empty()
                && !repos.contains(&repo)
            {
                repos.push(repo);
            }
        }
        out
    }

    fn clouds(&self, out: &mut Vec<OurModel>) {
        let data = CloudData::of(self.app).load();
        let catalog = ModelCatalog::of(self.app);
        for (id, account) in CloudSources::new(&data, None).accounts() {
            let Some(ids) = catalog.cached_model_ids(id) else {
                continue;
            };
            let named = Coerce::stripped(account.get("name"));
            let account = if named.is_empty() { id.clone() } else { named };
            for model in ids {
                if !out.iter().any(|known| known.name == model) {
                    out.push(OurModel::of(&model, Origin::Cloud, ("account", json!(account))));
                }
            }
        }
    }
}
