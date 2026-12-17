//! An engine's weights table as an import reads it: which files make a set, where each lands, where it is fetched from, and the size and
//! checksum its source gives, with the dated source the numbers came from. The table is the package's table of models (#437,
//! `rules::model_table`, docs/engine-packages.md «Таблица моделей»), read through the runner registry: its `rows` are the sets, one by the
//! word a cell's field takes, each with its library folders — its own, then its companions' — and the files the table lists in each, a
//! file by its path from its folder. What the words name says how a request names a set (`SetWays`): Moonshine's name languages, a
//! recognizer by `language`, beside the stock voices of its own key `voice_assets` (each locale's voices, their files under the library's
//! folder `voices`); the voice clone's name models, a set by `model` (#518). A place of a repository of the hub is fetched from the hub at
//! the commit the table pins (`revision`), and its numbers are held to a source read at that commit; a place of no repository from the
//! table's own `base` at its row's `path` (Moonshine's own keys).

use super::super::ModelRefusal;
use super::WeightsSet;
use crate::app::App;
use crate::models::downloads::{DownloadFile, SourceSum};
use rules::model_table::{ModelTable, TableModel, TablePlace};
use serde_json::{Map, Value, json};
use wire::Percent;

/// One file of a set: where it lands with its sum, and the table's source of its numbers.
#[derive(Debug, Clone)]
pub struct SetFile {
    /// The file, placed and summed.
    pub file: DownloadFile,
    /// The key of the table's `sources` its size and checksum came from.
    pub source: String,
}

/// How a request names a set of a table, by what the table's words name (`word_names`): the field that names a row is that word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SetWays {
    /// A recognizer by `language`, and a stock voice of the table's `voice_assets` by `locale` and `voice` (Moonshine's).
    Languages,
    /// A set by `model`: a row, with its companions (the voice clone's, #518).
    Models,
}

impl SetWays {
    /// The ways of a table whose words name `word_names`; none where a request names no set by them.
    fn of(word_names: &str) -> Option<Self> {
        match word_names {
            "language" => Some(Self::Languages),
            "model" => Some(Self::Models),
            _ => None,
        }
    }

    /// The ways, as a refusal names them.
    fn said(self) -> &'static str {
        match self {
            Self::Languages => "`language`, or by `locale` and `voice`",
            Self::Models => "`model`",
        }
    }

    /// Whether `set` is asked for one of the ways.
    fn takes(self, set: &WeightsSet) -> bool {
        matches!(
            (self, set),
            (Self::Languages, WeightsSet::Language(_) | WeightsSet::Voice { .. }) | (Self::Models, WeightsSet::Model(_))
        )
    }

    /// A row the table does not hold, as a refusal names it.
    fn unknown(self, word: &str) -> String {
        match self {
            Self::Languages => format!("recognizer of «{word}»"),
            Self::Models => format!("model «{word}»"),
        }
    }
}

/// Where the files of one place are fetched from.
enum Origin<'t> {
    /// The table's own address (`base`), each path led by its row's `path`: Moonshine's recognizers.
    Address { base: &'t str, lead: &'t str },
    /// A repository of the hub at the commit its place pins: its numbers must have been read at that commit.
    Commit { repo: &'t str, revision: &'t str },
    /// A repository of the hub the table pins to no commit: its numbers are of no file an import can fetch.
    Unpinned { repo: &'t str },
}

/// A file of the table as an import fetches it: its row, where it is fetched from and its path there, where it lands — a folder of the
/// library and its path from it —, and the repository and commit its numbers must have been read at, where its place pins one.
struct Fetched<'a> {
    row: &'a Value,
    url: String,
    path: String,
    folder: &'a str,
    relative: &'a str,
    commit: Option<(&'a str, &'a str)>,
}

/// An engine's table, read for one request, and where its files are fetched from: the table's own addresses and the hub, or the stand-in
/// a test or a stand names in `CARAVAN_WEIGHTS_URL` for the origin they share.
pub struct WeightsTable {
    engine: String,
    table: ModelTable,
    ways: SetWays,
    hub: String,
    stand_in: Option<String>,
}

impl WeightsTable {
    const STAND_IN: &'static str = "CARAVAN_WEIGHTS_URL";

    /// The table of `engine`'s package, by the runner registry; refused where no engine of the registry has that id, or its package
    /// carries no table, with the engines whose package carries one.
    pub fn of(app: &App, engine: &str) -> Result<Self, ModelRefusal> {
        let runner = app.runners.knows(engine).then(|| app.runners.get(engine));
        let Some((id, text)) = runner.and_then(|runner| Some((runner.row().id, runner.weights_table()?))) else {
            let with: Vec<&str> =
                app.runners.all().filter(|runner| runner.weights_table().is_some()).map(|runner| runner.row().id).collect();
            let words = format!("engine «{engine}» carries no weights table an import reads; these do: {}", with.join(", "));
            return Err(ModelRefusal::new(404, "not_found", words));
        };
        let table = ModelTable::read(text).map_err(|why| Self::broken(id, &why))?;
        let stand_in = app.env.get(Self::STAND_IN).map(|origin| origin.trim_end_matches('/').to_string());
        Self::reading(id, table, app.hub(), stand_in).map_err(|why| Self::broken(id, &why))
    }

    /// A table of a test's, its files fetched from `stand_in` where one is named; refused as the registry refuses a package's table.
    #[cfg(test)]
    pub fn over(engine: &str, table: &Value, stand_in: Option<&str>) -> Result<Self, String> {
        let table = ModelTable::read(&table.to_string())?;
        Self::reading(engine, table, App::HUB, stand_in.map(str::to_string))
    }

    /// The table of `engine`, a file of the hub's fetched from `hub`; refused where its words name nothing a request names a set by.
    fn reading(engine: &str, table: ModelTable, hub: &str, stand_in: Option<String>) -> Result<Self, String> {
        let ways = SetWays::of(&table.word_names).ok_or_else(|| {
            format!("its words name a {}, and a request names a set's row by `language` or by `model`", table.word_names)
        })?;
        Ok(Self { engine: engine.to_string(), table, ways, hub: hub.to_string(), stand_in })
    }

    /// The engine whose table it is, as the registry spells its id.
    pub fn engine(&self) -> &str {
        &self.engine
    }

    fn broken(engine: &str, why: &str) -> ModelRefusal {
        ModelRefusal::new(500, "operation_failed", format!("the weights table of {engine} does not read: {why}"))
    }

    fn object(&self, key: &str) -> Result<&Map<String, Value>, ModelRefusal> {
        let said = self.table.document.get(key).and_then(Value::as_object);
        said.ok_or_else(|| Self::broken(&self.engine, &format!("it has no «{key}»")))
    }

    fn text(&self, key: &str) -> Result<&str, ModelRefusal> {
        let said = self.table.document.get(key).and_then(Value::as_str);
        said.ok_or_else(|| Self::broken(&self.engine, &format!("it has no «{key}»")))
    }

    /// Where a file at `path` of `base` is fetched from: the table's address, or the same path at the stand-in's origin.
    fn fetched_from(&self, base: &str, path: &str) -> String {
        let url = format!("{}/{}", base.trim_end_matches('/'), Percent::encode_path(path));
        let Some(origin) = &self.stand_in else { return url };
        // An address's origin is everything before its third slash: `https://host`.
        let at = url.match_indices('/').nth(2).map_or(url.len(), |(at, _)| at);
        format!("{origin}{}", url.get(at..).unwrap_or(""))
    }

    /// The files of `set`, each placed and summed; refused in words where the table names its sets another way.
    pub fn files(&self, set: &WeightsSet) -> Result<Vec<SetFile>, ModelRefusal> {
        if !self.ways.takes(set) {
            let words = format!(
                "{} names its sets by {}, not by {}: engine_weights_files without a set lists them",
                self.engine,
                self.ways.said(),
                set.fields()
            );
            return Err(ModelRefusal::new(400, "invalid_parameter", words));
        }
        match set {
            WeightsSet::Voice { locale, voice } => self.voice(locale, voice, set),
            WeightsSet::Language(word) | WeightsSet::Model(word) => self.row_files(word, set),
        }
    }

    /// The row of `word`, by the word as the table writes it: a set is asked for by its key, not read as a field.
    fn row(&self, word: &str) -> Option<&TableModel> {
        self.table.rows.iter().find(|row| row.word == word)
    }

    /// The files of the set the row `word` names: each place's in turn, its own first, each file by its path in the place's folder of
    /// the library, where the cell reads it, and fetched from the place's origin.
    fn row_files(&self, word: &str, set: &WeightsSet) -> Result<Vec<SetFile>, ModelRefusal> {
        let Some(row) = self.row(word) else {
            let known: Vec<&str> = self.table.rows.iter().map(|row| row.word.as_str()).collect();
            let words = format!("{} has no {}: {}", self.engine, self.ways.unknown(word), known.join(", "));
            return Err(ModelRefusal::new(404, "not_found", words));
        };
        let mut files = Vec::new();
        for place in row.places() {
            let origin = self.origin(row, place)?;
            for file in &place.files {
                let (url, path, commit) = match origin {
                    Origin::Address { base, lead } => {
                        let path = format!("{lead}/{}", file.name);
                        (self.fetched_from(base, &path), path, None)
                    }
                    Origin::Commit { repo, revision } => {
                        let base = format!("{}/{repo}/resolve/{revision}", self.hub);
                        (self.fetched_from(&base, &file.name), file.name.clone(), Some((repo, revision)))
                    }
                    Origin::Unpinned { repo } => {
                        let why = format!(
                            "the table pins {repo} to no revision, so the file its numbers were read from cannot be fetched"
                        );
                        return Err(self.refusal(set, &place.folder, &file.name, &why));
                    }
                };
                let fetched = Fetched { row: &file.document, url, path, folder: &place.folder, relative: &file.name, commit };
                files.push(self.summed(fetched, set)?);
            }
        }
        Ok(files)
    }

    /// Where the files of `place`, a place of `row`, are fetched from: the hub, for a repository's; else the table's `base` at the row's
    /// `path`, which only a row's own place has.
    fn origin<'t>(&'t self, row: &'t TableModel, place: &'t TablePlace) -> Result<Origin<'t>, ModelRefusal> {
        if let Some(repo) = place.repo.as_deref() {
            return Ok(match place.revision.as_deref() {
                Some(revision) => Origin::Commit { repo, revision },
                None => Origin::Unpinned { repo },
            });
        }
        let unread =
            || Self::broken(&self.engine, &format!("{} of «{}» names no address to fetch it from", place.folder, row.word));
        let own = std::ptr::eq(place, &row.place);
        let lead = own.then(|| row.document.get("path").and_then(Value::as_str)).flatten().ok_or_else(unread)?;
        Ok(Origin::Address { base: self.text("base")?, lead })
    }

    /// A stock voice of `locale`: the files the table names for it, under the library's folder of voices, each at its path in the table.
    fn voice(&self, locale: &str, voice: &str, set: &WeightsSet) -> Result<Vec<SetFile>, ModelRefusal> {
        let assets = self.object("voice_assets")?;
        let part =
            |key: &str| assets.get(key).ok_or_else(|| Self::broken(&self.engine, &format!("its voice_assets have no «{key}»")));
        let locales = part("locales")?.as_object().ok_or_else(|| Self::broken(&self.engine, "its voice locales are no map"))?;
        let Some(voices) = locales.get(locale).and_then(Value::as_object) else {
            let known: Vec<&str> = locales.keys().map(String::as_str).collect();
            let words = format!("{} has no voice locale «{locale}»: {}", self.engine, known.join(", "));
            return Err(ModelRefusal::new(404, "not_found", words));
        };
        let Some(names) = voices.get(voice).and_then(Value::as_array) else {
            let words = format!(
                "{} has no stock voice «{voice}» of {locale}: engine_weights_files with this locale lists them",
                self.engine
            );
            return Err(ModelRefusal::new(404, "not_found", words));
        };
        let base = part("base")?.as_str().ok_or_else(|| Self::broken(&self.engine, "its voice_assets' base is no address"))?;
        let (rows, root) = (part("files")?, self.text("voices")?);
        names
            .iter()
            .map(|name| {
                let name = name.as_str().ok_or_else(|| Self::broken(&self.engine, &format!("a file of {voice} is no name")))?;
                // A file the voice names and the rows do not is a file of no size and no checksum: refused below, in words.
                let row = rows.get(name).unwrap_or(&Value::Null);
                let fetched = Fetched {
                    row,
                    url: self.fetched_from(base, name),
                    path: name.to_string(),
                    folder: root,
                    relative: name,
                    commit: None,
                };
                self.summed(fetched, set)
            })
            .collect()
    }

    /// The folder a file lands in and its own name, for its path `relative` from the folder `folder`: a file the table names inside a
    /// folder of its place (`CosyVoice-BlankEN/model.safetensors`, a voice's `en_us/kokoro/…`) lands in that folder under the place's.
    /// One rule for the files of every set.
    fn placed(folder: &str, relative: &str) -> (String, String) {
        match relative.rsplit_once('/') {
            Some((inside, name)) => (format!("{folder}/{inside}"), name.to_string()),
            None => (folder.to_string(), relative.to_string()),
        }
    }

    /// The refusal of a set for the file at `relative` of `folder`, with the file and its library folder named: nothing of the set is
    /// fetched then, since a set is no use without each of its files.
    fn refusal(&self, set: &WeightsSet, folder: &str, relative: &str, why: &str) -> ModelRefusal {
        let (folder, name) = Self::placed(folder, relative);
        let words =
            format!("{}: {name} in the library folder {folder}: {why}; nothing of the set is fetched", set.words(&self.engine));
        ModelRefusal::new(409, "cannot_check", words)
    }

    /// One file of a set, placed and summed; refused where its row gives no size, no checksum, no algorithm or no dated source, or its
    /// source was not read at the commit the file is fetched at.
    fn summed(&self, fetched: Fetched<'_>, set: &WeightsSet) -> Result<SetFile, ModelRefusal> {
        let refused = |why: String| self.refusal(set, fetched.folder, fetched.relative, &why);
        let sum = SourceSum::read(fetched.row).map_err(refused)?;
        let source = self.dated(fetched.row, fetched.commit).map_err(refused)?;
        let (folder, name) = Self::placed(fetched.folder, fetched.relative);
        let file = DownloadFile::summed(&fetched.url, &fetched.path, &folder, &name, sum);
        if !file.lands_inside() {
            return Err(Self::broken(&self.engine, &format!("{name} in {folder} would land outside the library")));
        }
        Ok(SetFile { file, source })
    }

    /// The row's source: a key of the table's `sources` that says on what date its numbers were read; for a file of a repository its place
    /// pins to a commit, a source whose address names that repository at that commit, so that the numbers are of the bytes fetched.
    fn dated(&self, row: &Value, commit: Option<(&str, &str)>) -> Result<String, String> {
        let key =
            row.get("source").and_then(Value::as_str).ok_or("its row names no source of its numbers, so it cannot be checked")?;
        let source = self.table.document.get("sources").and_then(|sources| sources.get(key));
        if !source.and_then(|source| source.get("date")).and_then(Value::as_str).is_some_and(|date| !date.is_empty()) {
            return Err(format!("its source «{key}» is no dated source of the table, so it cannot be checked"));
        }
        if let Some((repo, revision)) = commit {
            let from = source.and_then(|source| source.get("from")).and_then(Value::as_str);
            if !from.is_some_and(|from| Self::names_commit(from, repo, revision)) {
                return Err(format!(
                    "its source «{key}» was not read at {repo} {revision}, where it is fetched from, so it cannot be checked"
                ));
            }
        }
        Ok(key.to_string())
    }

    /// Whether the address `from` names `repo` at `revision`: the repository's path in it, and the commit one part of it.
    fn names_commit(from: &str, repo: &str, revision: &str) -> bool {
        from.contains(&format!("/{repo}/")) && from.split('/').any(|part| part == revision)
    }

    /// How many files the set of `row` has, in each of its places, and what they weigh: `None` where a file gives no size, since a sum
    /// that leaves one out would be drawn as the whole.
    fn weight(row: &TableModel) -> (usize, Option<u64>) {
        let sizes: Vec<Option<u64>> = row.places().flat_map(|place| &place.files).map(|file| file.bytes).collect();
        (sizes.len(), sizes.into_iter().sum())
    }

    /// The sets the table holds, the way it names them: each recognizer with its folder, files and bytes, and each locale's stock voices
    /// with theirs; or each set by `model` with every folder it lands in, its own first.
    pub fn catalog(&self) -> Result<Value, ModelRefusal> {
        match self.ways {
            SetWays::Models => {
                let models: Vec<Value> = self
                    .table
                    .rows
                    .iter()
                    .map(|row| {
                        let (files, bytes) = Self::weight(row);
                        let folders: Vec<&str> = row.places().map(|place| place.folder.as_str()).collect();
                        json!({"model": row.word, "folders": folders, "files": files, "bytes": bytes})
                    })
                    .collect();
                Ok(json!({"engine": self.engine, "models": models}))
            }
            SetWays::Languages => self.languages(),
        }
    }

    /// The recognizers and each locale's stock voices of a table of languages.
    fn languages(&self) -> Result<Value, ModelRefusal> {
        let languages: Vec<Value> = self
            .table
            .rows
            .iter()
            .map(|row| {
                let (files, bytes) = Self::weight(row);
                json!({"language": row.word, "folder": row.place.folder, "files": files, "bytes": bytes})
            })
            .collect();
        let assets = self.object("voice_assets")?;
        let rows = assets.get("files").and_then(Value::as_object);
        let size = |name: &Value| name.as_str().and_then(|name| rows?.get(name)?.get("bytes")?.as_u64());
        let mut voices = Map::new();
        for (locale, choices) in assets.get("locales").and_then(Value::as_object).into_iter().flatten() {
            let listed: Vec<Value> = choices
                .as_object()
                .into_iter()
                .flatten()
                .map(|(voice, names)| {
                    let names = names.as_array().map_or(&[][..], Vec::as_slice);
                    json!({"voice": voice, "files": names.len(), "bytes": names.iter().map(size).sum::<Option<u64>>()})
                })
                .collect();
            voices.insert(locale.clone(), json!(listed));
        }
        Ok(json!({"engine": self.engine, "languages": languages, "voices": voices, "voicesFolder": self.text("voices")?}))
    }
}
