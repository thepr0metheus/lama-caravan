//! A set of Moonshine's weights imported through the download queue from a stand-in of moonshine's origin on loopback: the table its
//! package declares (`[models] table`, #437) as the runner registry reads it, its rows' numbers swapped for short bodies of the test's own,
//! so no number here stands for a real file and no request leaves the machine. The places are held to
//! `scripts/fixtures/moonshine-places.json`, the table of cases the cell's own test reads its files from. The same rows summed by
//! Hugging Face's two numbers, SHA-256 and Git's blob id, go through the same queue (#518); and so do the voice clone's sets, by the
//! table its package declares, from a stand-in of Hugging Face that sends each file on as the hub does, each file held to its place in
//! `scripts/fixtures/voice-clone-places.json`, the table of places the voice clone's cell test reads them at.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test stand")]

use super::*;
use crate::app::App;
use crate::models::downloads::{Downloads, SourceSum};
use crate::tests::{PackageTable, StandIn, TestApp, TestFolder};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

const PLACES: &str = include_str!("../../../../../../../scripts/fixtures/moonshine-places.json");
/// Where the voice clone's files land, set by set: the table of places its cell's own test reads them at (#518).
const VOICE_CLONE_PLACES: &str = include_str!("../../../../../../../scripts/fixtures/voice-clone-places.json");
/// Where the files of a Qwen4-35B-A3B build land, build by build: the agreement of epic #527 its start is held to (#529).
const QWEN4_PLACES: &str = include_str!("../../../../../../../scripts/fixtures/strata-qwen4-places.json");

/// A short body of each file, told apart by its name.
fn body_of(name: &str) -> Vec<u8> {
    format!("the bytes of {name}").into_bytes().repeat(3)
}

fn crc(body: &[u8]) -> String {
    let mut sum = net::Crc32c::new();
    sum.update(body);
    sum.base64()
}

fn md5(body: &[u8]) -> String {
    let mut digest = net::Md5::new();
    digest.update(body);
    digest.hex()
}

/// The table Moonshine's package declares, as the runner registry reads it from `engines/moonshine/` (#437).
fn package_table() -> Value {
    PackageTable::weights("moonshine")
}

/// The English recognizer's row of a table.
fn english_row(table: &mut Value) -> &mut Value {
    table["rows"].as_array_mut().unwrap().iter_mut().find(|row| row["word"] == "en").unwrap()
}

/// The package's table with the test's numbers: each file of the English recognizer and of two en-us voices sized and summed by its
/// short body; and the bodies by the path the stand-in serves them at.
fn table() -> (Value, BTreeMap<String, Vec<u8>>) {
    let mut table = package_table();
    let mut served = BTreeMap::new();
    let english = english_row(&mut table);
    let path = english["path"].as_str().unwrap().to_string();
    for file in english["files"].as_array_mut().unwrap() {
        let body = body_of(file["name"].as_str().unwrap());
        file["bytes"] = json!(body.len());
        file["checksum"]["value"] = json!(crc(&body));
        served.insert(format!("/model/{path}/{}", file["name"].as_str().unwrap()), body);
    }
    for voice in ["kokoro_af_heart", "piper_en_US-amy-low"] {
        let names: Vec<String> = table["voice_assets"]["locales"]["en-us"][voice]
            .as_array()
            .unwrap()
            .iter()
            .map(|name| name.as_str().unwrap().to_string())
            .collect();
        for name in names {
            let body = body_of(&name);
            let row = &mut table["voice_assets"]["files"][name.as_str()];
            row["bytes"] = json!(body.len());
            row["checksum"]["value"] = json!(md5(&body));
            served.insert(format!("/tts/{}", wire::Percent::encode_path(&name)), body);
        }
    }
    (table, served)
}

/// A controller over a folder of its own, its library made, and a stand-in of the origin its table's files are fetched from.
struct Stand {
    _folder: TestFolder,
    app: Arc<App>,
    origin: StandIn,
    table: WeightsTable,
    /// The hub's store of files in Git LFS, where the origin is the hub's (`Hub`): the origin sends such a file on to it.
    store: Option<StandIn>,
}

impl Stand {
    /// Moonshine's `table` on a stand-in of moonshine's origin serving `served` by path.
    fn new(name: &str, table: Value, served: BTreeMap<String, Vec<u8>>) -> Self {
        let origin = StandIn::serving(move |head| {
            let target = head.split_whitespace().nth(1).unwrap_or_default();
            match served.get(target) {
                Some(body) => StandIn::answer("200 OK", "", body),
                None => StandIn::answer("404 Not Found", "", b"no such file"),
            }
        });
        Self::over(name, "moonshine", &table, origin, None)
    }

    /// The voice clone's `table` on a stand-in of Hugging Face serving `files` (`Hub`).
    fn hub(name: &str, table: &Value, files: HubFiles) -> Self {
        let Hub { hub, store } = Hub::serving(files);
        Self::over(name, "voice-clone", table, hub, Some(store))
    }

    fn over(name: &str, engine: &str, table: &Value, origin: StandIn, store: Option<StandIn>) -> Self {
        let folder = TestFolder::new(name);
        let app = TestApp::over(&folder.path, &[("CARAVAN_AGENT_DOWNLOAD_RESERVE_GIB", "0")]);
        std::fs::create_dir_all(app.models_dir()).unwrap();
        let table = WeightsTable::over(engine, table, Some(origin.address())).unwrap();
        Self { _folder: folder, app, origin, table, store }
    }

    fn look(&self, what: &WeightsSet) -> Result<WeightsPlan, ModelRefusal> {
        WeightsPlan::look(&self.app, "local", what, &self.table)
    }

    /// The set imported to its job's end: the answer of the start, and the job as it ended.
    fn import(&self, what: &WeightsSet) -> (Value, Value) {
        let plan = self.look(what).unwrap();
        plan.check().unwrap();
        let started = plan.start(&self.app, json!({"kind": "agent", "agentId": "a1", "name": "Codex"})).unwrap();
        let id = started["jobId"].as_str().unwrap().to_string();
        for _ in 0..3000 {
            let job = Downloads::of(&self.app).job(&id).unwrap();
            if job["done"] == true {
                return (started, job);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("{id} did not end");
    }

    fn fetched(&self) -> usize {
        self.origin.targets().len()
    }
}

fn english() -> WeightsSet {
    WeightsSet::Language("en".to_string())
}

fn voice(name: &str) -> WeightsSet {
    WeightsSet::Voice { locale: "en-us".to_string(), voice: name.to_string() }
}

#[test]
fn a_recognizer_lands_where_the_cell_reads_it_each_file_held_to_its_crc32c() {
    let (table, served) = table();
    let stand = Stand::new("moonshine-recognizer", table, served.clone());
    let places: Value = serde_json::from_str(PLACES).unwrap();
    let folder = places["recognizers"]["en"].as_str().unwrap();
    let looked = stand.look(&english()).unwrap().said();
    assert_eq!(looked["files"].as_array().unwrap().len(), 8);
    let first = &looked["files"][0];
    assert_eq!(first["dest"], json!(format!("{folder}/adapter.ort")));
    assert_eq!(first["copy"], json!({"state": "missing", "partialBytes": 0}));
    assert_eq!((first["checksum"]["algorithm"].clone(), first["source"].clone()), (json!("crc32c"), json!("moonshine-v0.1.6")));
    assert!(first["url"].as_str().unwrap().starts_with(stand.origin.address()), "the stand-in's origin: {first}");

    let (started, job) = stand.import(&english());
    assert_eq!((started["status"].clone(), started["started"].clone()), (json!("downloading"), json!(true)));
    assert_eq!(job["status"], "done", "{job}");
    assert_eq!(job["title"], "moonshine en");
    for row in looked["files"].as_array().unwrap() {
        let dest = row["dest"].as_str().unwrap();
        let name = dest.rsplit('/').next().unwrap();
        let path = stand.app.models_dir().join(dest);
        assert_eq!(std::fs::read(&path).unwrap(), body_of(name), "{dest}");
        assert_eq!(job["sums"][dest], json!({"state": "same", "fetched": true}));
    }
    assert_eq!(stand.fetched(), 8);

    let again = stand.look(&english()).unwrap().said();
    assert_eq!(again["files"][0]["copy"]["state"], "unverified", "a file of the source's size, its sum not read since");
    let (_, job) = stand.import(&english());
    assert_eq!(job["status"], "done");
    assert!(job["sums"].as_object().unwrap().values().all(|verdict| *verdict == json!({"state": "same", "fetched": false})));
    assert_eq!(stand.fetched(), 8, "a copy that reads to its sum is not fetched again");
}

#[test]
fn a_voice_and_its_g2p_files_land_under_the_library_s_voices_and_a_second_voice_reads_the_shared_ones() {
    let (table, served) = table();
    let stand = Stand::new("moonshine-voices", table, served);
    let places: Value = serde_json::from_str(PLACES).unwrap();
    let (_, job) = stand.import(&voice("kokoro_af_heart"));
    assert_eq!(job["status"], "done", "{job}");
    let placed: Vec<String> =
        stand.table.files(&voice("kokoro_af_heart")).unwrap().iter().map(|set| set.file.dest_path()).collect();
    for (name, place) in places["voice files"].as_object().unwrap() {
        let place = place.as_str().unwrap();
        assert!(placed.iter().any(|dest| dest == place), "{name} lands at {place}: {placed:?}");
        assert_eq!(std::fs::read(stand.app.models_dir().join(place)).unwrap(), body_of(name), "{place}");
    }
    let tugao =
        stand.table.files(&WeightsSet::Voice { locale: "pt-pt".to_string(), voice: "piper_pt_PT-tugão-medium".to_string() });
    let tugao = tugao.unwrap();
    let file = tugao.iter().find(|set| set.file.name.contains("tug")).unwrap();
    let url = file.file.source_url.as_deref().unwrap();
    assert!(
        url.contains("/tts/pt_pt/piper-voices/pt_PT-tug%C3%A3o-medium."),
        "a name outside ASCII is fetched percent-encoded: {url}"
    );
    assert!(file.file.name.contains("tugão"), "the library keeps the name as the table writes it: {}", file.file.name);

    let fetched = stand.fetched();
    let (_, job) = stand.import(&voice("piper_en_US-amy-low"));
    assert_eq!(job["status"], "done", "{job}");
    let sums = job["sums"].as_object().unwrap();
    let shared = sums.iter().filter(|(_, verdict)| verdict["fetched"] == false).count();
    assert_eq!(shared, 4, "the locale's g2p files lay there already and were read: {sums:?}");
    assert_eq!(stand.fetched() - fetched, sums.len() - shared);
}

#[test]
fn a_body_that_is_not_the_source_s_is_not_put_into_the_library_and_the_job_names_the_file_and_its_folder() {
    let (table, mut served) = table();
    let key = served.keys().find(|key| key.ends_with("/encoder.ort")).unwrap().clone();
    served.get_mut(&key).unwrap()[0] ^= 1;
    let stand = Stand::new("moonshine-broken", table, served);
    let (_, job) = stand.import(&english());
    let folder =
        stand.look(&english()).unwrap().said()["files"][3]["dest"].as_str().unwrap().rsplit_once('/').unwrap().0.to_string();
    let error = job["error"].as_str().unwrap();
    assert!(error.starts_with(&format!("encoder.ort in the library folder {folder}: CRC32C ")), "{error}");
    assert!(error.ends_with("; it is not put into the library"), "{error}");
    assert!(!stand.app.models_dir().join(&folder).join("encoder.ort").exists());
    assert_eq!(job["sums"][format!("{folder}/encoder.ort")]["state"], "differs");
}

#[test]
fn a_row_with_no_sum_or_no_dated_source_refuses_the_set_naming_the_file_and_its_folder() {
    for (spoil, words) in [
        ("checksum", "its source gives no checksum, so it cannot be checked"),
        ("algorithm", "its checksum names no algorithm, so it cannot be checked"),
        ("source", "its row names no source of its numbers, so it cannot be checked"),
        ("date", "its source «moonshine-v0.1.6» is no dated source of the table, so it cannot be checked"),
    ] {
        let (mut table, served) = table();
        let row = &mut english_row(&mut table)["files"][2];
        match spoil {
            "checksum" => drop(row.as_object_mut().unwrap().remove("checksum")),
            "algorithm" => drop(row["checksum"].as_object_mut().unwrap().remove("algorithm")),
            "source" => drop(row.as_object_mut().unwrap().remove("source")),
            _ => drop(table["sources"]["moonshine-v0.1.6"].as_object_mut().unwrap().remove("date")),
        }
        let stand = Stand::new(&format!("moonshine-unchecked-{spoil}"), table, served);
        let refused = stand.look(&english()).err().unwrap();
        assert_eq!((refused.status, refused.code), (409, "cannot_check"), "{spoil}");
        let said = refused.answer()["error"].as_str().unwrap().to_string();
        // A source with no date leaves every row of it unchecked: the first of them is named.
        let file = if spoil == "date" { "adapter.ort" } else { "decoder_kv.ort" };
        assert!(
            said.starts_with(&format!("moonshine en: {file} in the library folder medium-streaming-en/moonshine-ai/")),
            "{said}"
        );
        assert!(said.contains(words) && said.ends_with("nothing of the set is fetched"), "{spoil}: {said}");
        assert_eq!(stand.fetched(), 0);
        assert!(Downloads::of(&stand.app).all().is_empty(), "no job");
    }
}

#[test]
fn what_the_table_does_not_hold_is_refused_with_what_it_does() {
    let (table, served) = table();
    let stand = Stand::new("moonshine-unknown", table, served);
    for (what, words) in [
        (WeightsSet::Language("ru".to_string()), "moonshine has no recognizer of «ru»: en, es, zh, ja, ko, vi, uk, ar"),
        (
            WeightsSet::Voice { locale: "xx-yy".to_string(), voice: "v".to_string() },
            "moonshine has no voice locale «xx-yy»: ar-msa,",
        ),
        (
            voice("zipvoice_american_female"),
            "moonshine has no stock voice «zipvoice_american_female» of en-us: engine_weights_files",
        ),
    ] {
        let refused = stand.look(&what).err().unwrap();
        assert_eq!((refused.status, refused.code), (404, "not_found"));
        let said = refused.answer()["error"].as_str().unwrap().to_string();
        assert!(said.contains(words), "{said}");
    }
}

#[test]
fn a_file_of_another_size_at_its_place_is_never_written_over() {
    let (table, served) = table();
    let stand = Stand::new("moonshine-differs", table, served);
    let place = stand.look(&english()).unwrap().said()["files"][0]["dest"].as_str().unwrap().to_string();
    let at = stand.app.models_dir().join(&place);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(&at, b"another file").unwrap();
    let refused = stand.look(&english()).unwrap().check().err().unwrap();
    assert_eq!((refused.status, refused.code), (409, "copy_differs"));
    assert_eq!(refused.answer()["files"], json!([place]));
    assert_eq!(std::fs::read(&at).unwrap(), b"another file");
}

#[test]
fn the_catalog_lists_each_recognizer_and_each_locale_s_stock_voices() {
    let table = WeightsTable::over("moonshine", &package_table(), None).unwrap();
    let catalog = table.catalog().unwrap();
    let languages: Vec<&str> =
        catalog["languages"].as_array().unwrap().iter().map(|row| row["language"].as_str().unwrap()).collect();
    assert_eq!(languages, ["en", "es", "zh", "ja", "ko", "vi", "uk", "ar"]);
    assert_eq!(catalog["languages"][0]["bytes"], json!(269306511), "English's default, 269 MB");
    let english: Vec<&str> =
        catalog["voices"]["en-us"].as_array().unwrap().iter().map(|row| row["voice"].as_str().unwrap()).collect();
    assert!(english.contains(&"kokoro_af_heart") && english.contains(&"piper_en_US-amy-low"), "{english:?}");
    assert_eq!(catalog["voicesFolder"], "moonshine-tts/moonshine-ai/default");
    let heart = catalog["voices"]["en-us"].as_array().unwrap().iter().find(|row| row["voice"] == "kokoro_af_heart").unwrap();
    assert_eq!(heart["files"], json!(10));
}

/// What Hugging Face sums a file of `body` by, as `algorithm` names it: SHA-256 of its content, for a file in Git LFS (`lfs.oid`), or Git's
/// blob id, for a file outside it (`oid`). The test works its numbers out with one-shot digests of the whole body, Git's header written
/// here, not with the streams the check reads by.
fn hub_sum(algorithm: &str, body: &[u8]) -> String {
    match algorithm {
        "sha256" => net::Sha256::of(body),
        "git-blob-sha1" => net::Sha1::of(&[format!("blob {}\0", body.len()).as_bytes(), body].concat()),
        other => panic!("{other} is none of the hub's numbers"),
    }
}

/// The package's table with the English recognizer summed as Hugging Face sums a file: SHA-256 for every even row, Git's blob id for every
/// odd one.
fn hub_summed() -> (Value, BTreeMap<String, Vec<u8>>) {
    let (mut table, served) = table();
    for (at, row) in english_row(&mut table)["files"].as_array_mut().unwrap().iter_mut().enumerate() {
        let body = body_of(row["name"].as_str().unwrap());
        let algorithm = if at % 2 == 0 { "sha256" } else { "git-blob-sha1" };
        row["checksum"] = json!({"algorithm": algorithm, "value": hub_sum(algorithm, &body)});
    }
    (table, served)
}

#[test]
fn a_set_summed_as_hugging_face_sums_lands_each_file_held_to_its_sha256_or_its_git_blob_id() {
    let (table, served) = hub_summed();
    let stand = Stand::new("weights-hub-summed", table, served);
    let looked = stand.look(&english()).unwrap().said();
    let algorithms: Vec<&str> =
        looked["files"].as_array().unwrap().iter().map(|row| row["checksum"]["algorithm"].as_str().unwrap()).collect();
    assert_eq!(algorithms, ["sha256", "git-blob-sha1"].repeat(4));

    let (_, job) = stand.import(&english());
    assert_eq!(job["status"], "done", "{job}");
    for row in looked["files"].as_array().unwrap() {
        let dest = row["dest"].as_str().unwrap();
        assert_eq!(job["sums"][dest], json!({"state": "same", "fetched": true}), "{dest}");
    }
    assert_eq!(stand.fetched(), 8);
    let (_, job) = stand.import(&english());
    assert!(
        job["sums"].as_object().unwrap().values().all(|verdict| *verdict == json!({"state": "same", "fetched": false})),
        "{job}"
    );
    assert_eq!(stand.fetched(), 8, "a copy that reads to its sum is not fetched again");
}

#[test]
fn a_body_that_is_not_the_hub_s_is_named_by_its_algorithm_and_not_put_into_the_library() {
    for (name, algorithm) in [("adapter.ort", "SHA256"), ("encoder.ort", "GIT-BLOB-SHA1")] {
        let (table, mut served) = hub_summed();
        let key = served.keys().find(|key| key.ends_with(&format!("/{name}"))).unwrap().clone();
        served.get_mut(&key).unwrap()[0] ^= 1;
        let stand = Stand::new(&format!("weights-hub-broken-{name}"), table, served);
        let dest =
            stand.table.files(&english()).unwrap().iter().map(|set| set.file.dest_path()).find(|dest| dest.ends_with(name));
        let dest = dest.unwrap();
        let folder = dest.rsplit_once('/').unwrap().0;
        let (_, job) = stand.import(&english());
        let error = job["error"].as_str().unwrap();
        assert!(error.starts_with(&format!("{name} in the library folder {folder}: {algorithm} ")), "{error}");
        assert!(error.ends_with("; it is not put into the library"), "{error}");
        assert_eq!(job["sums"][&dest]["state"], "differs", "{job}");
        assert!(!stand.app.models_dir().join(&dest).exists(), "{dest}");
    }
}

#[test]
fn a_set_by_model_from_a_table_of_recognizers_and_voices_is_refused_with_the_words_that_name_its_sets() {
    let (table, served) = table();
    let stand = Stand::new("weights-model-of-recognizers", table, served);
    let refused = stand.look(&WeightsSet::Model("first".to_string())).err().unwrap();
    assert_eq!((refused.status, refused.code), (400, "invalid_parameter"));
    assert_eq!(
        refused.answer()["error"],
        "moonshine names its sets by `language`, or by `locale` and `voice`, not by `model`: engine_weights_files without a set lists them"
    );
    assert_eq!(stand.fetched(), 0);
}

/// A row of the catalog weighs what the set it names weighs when it is asked for: the same table's files, each counted once.
#[test]
fn each_set_of_the_catalog_weighs_what_its_files_weigh_when_it_is_asked_for() {
    let table = package_table();
    let stand = Stand::new("weights-catalog-bytes", table, BTreeMap::new());
    let catalog = stand.table.catalog().unwrap();
    let mut sets: Vec<(WeightsSet, &Value)> = Vec::new();
    for row in catalog["languages"].as_array().unwrap() {
        sets.push((WeightsSet::Language(row["language"].as_str().unwrap().to_string()), row));
    }
    for (locale, voices) in catalog["voices"].as_object().unwrap() {
        for row in voices.as_array().unwrap() {
            let voice = row["voice"].as_str().unwrap().to_string();
            sets.push((WeightsSet::Voice { locale: locale.clone(), voice }, row));
        }
    }
    assert!(sets.iter().any(|(set, _)| matches!(set, WeightsSet::Language(_))), "negative: no recognizer was weighed");
    assert!(sets.iter().any(|(set, _)| matches!(set, WeightsSet::Voice { .. })), "negative: no voice was weighed");
    for (set, row) in sets {
        let plan = stand.look(&set).unwrap().said();
        let files = plan["files"].as_array().unwrap().len();
        assert_eq!((row["bytes"].clone(), row["files"].clone()), (plan["bytes"].clone(), json!(files)), "{set:?}");
    }
    // The voice clone's sets by `model`, each with its companions' files (#518).
    let stand = Stand::hub("weights-catalog-bytes-models", &voice_clone_table(), HubFiles::new());
    let catalog = stand.table.catalog().unwrap();
    let models = catalog["models"].as_array().unwrap();
    assert_eq!(models.len(), 3, "negative: no set by model was weighed: {catalog}");
    for row in models {
        let set = WeightsSet::Model(row["model"].as_str().unwrap().to_string());
        let plan = stand.look(&set).unwrap().said();
        let files = plan["files"].as_array().unwrap().len();
        assert_eq!((row["bytes"].clone(), row["files"].clone()), (plan["bytes"].clone(), json!(files)), "{set:?}");
    }
}

#[test]
fn an_import_that_names_no_set_is_refused_with_the_sets_its_table_holds() {
    let table = WeightsTable::over("moonshine", &package_table(), None).unwrap();
    let refused = WeightsSet::unnamed(table.engine(), &table.catalog().unwrap());
    assert_eq!((refused.status, refused.code), (400, "invalid_parameter"));
    let said = refused.answer()["error"].as_str().unwrap().to_string();
    let recognizers = "a recognizer by `language`: en, es, zh, ja, ko, vi, uk, ar";
    let voices = "a stock voice by `locale` and `voice`, of the locales ar-msa, ";
    assert!(said.starts_with(&format!("name a set of moonshine: {recognizers}; or {voices}")), "{said}");
    assert!(said.ends_with(": engine_weights_files with a locale lists its voices"), "{said}");

    let models = json!({"engine": "chorus", "models": [{"model": "first"}, {"model": "second"}]});
    assert_eq!(WeightsSet::unnamed("chorus", &models).answer()["error"], "name a set of chorus: a set by `model`: first, second");
    let none = WeightsSet::unnamed("chorus", &json!({"languages": [], "voices": {}}));
    assert_eq!(
        none.answer()["error"],
        "name a set of chorus: its table lists none",
        "an empty table is said, not drawn as a choice"
    );
}

#[test]
fn a_request_names_one_set_or_is_refused_with_each_field_it_gave() {
    let some = |word: &str| Some(word.to_string());
    assert_eq!(WeightsSet::read(None, None, None, None).unwrap(), None, "no set asks for the catalog");
    assert_eq!(WeightsSet::read(some("en"), None, None, None).unwrap(), Some(english()));
    assert_eq!(WeightsSet::read(None, some("en-us"), some("kokoro_af_heart"), None).unwrap(), Some(voice("kokoro_af_heart")));
    assert_eq!(WeightsSet::read(None, None, None, some("first")).unwrap(), Some(WeightsSet::Model("first".to_string())));
    for ((language, locale, voice, model), named) in [
        ((some("en"), None, some("kokoro_af_heart"), None), "`language` and `voice`"),
        ((some("en"), None, None, some("first")), "`language` and `model`"),
        ((None, some("en-us"), None, None), "`locale` alone"),
        ((None, None, some("kokoro_af_heart"), None), "`voice` alone"),
        ((None, some("en-us"), some("kokoro_af_heart"), some("first")), "`locale`, `voice` and `model`"),
    ] {
        let refused = WeightsSet::read(language, locale, voice, model).err().unwrap();
        assert_eq!((refused.status, refused.code), (400, "invalid_parameter"), "{named}");
        let ways = "a recognizer by `language`, a voice by `locale` and `voice`, or a set by `model`";
        assert_eq!(refused.answer()["error"], format!("name one set: {ways}; this request names {named}"));
    }
}

/// The voice clone's table as its package declares it (`[models] table`, #518), as the runner registry hands it to an import: the file
/// its cell reads too.
fn voice_clone_table() -> Value {
    PackageTable::weights("voice-clone")
}

/// Each place of each row of `table`, a row's own first, then its companions, to be read or changed in turn.
fn each_place(table: &mut Value, mut visit: impl FnMut(&mut Value)) {
    for row in table["rows"].as_array_mut().unwrap() {
        let companions = row.get("companions").map_or(0, |places| places.as_array().unwrap().len());
        visit(row);
        for at in 0..companions {
            visit(&mut row["companions"][at]);
        }
    }
}

/// The files a stand-in of the hub serves, by the address it serves each at, `/<repo>/resolve/<revision>/<name>`: the algorithm its row
/// names, which says how the hub sends it on, and its body.
type HubFiles = BTreeMap<String, (String, Vec<u8>)>;

/// The voice clone's table with the test's numbers: each file of every place sized and summed by its short body, by the algorithm its row
/// names; and the files a stand-in of the hub serves.
fn voice_clone_summed() -> (Value, HubFiles) {
    let mut table = voice_clone_table();
    let mut files = HubFiles::new();
    each_place(&mut table, |place| {
        let at = format!("/{}/resolve/{}", place["repo"].as_str().unwrap(), place["revision"].as_str().unwrap());
        for file in place["files"].as_array_mut().unwrap() {
            let name = file["name"].as_str().unwrap().to_string();
            let (algorithm, body) = (file["checksum"]["algorithm"].as_str().unwrap().to_string(), body_of(&name));
            file["bytes"] = json!(body.len());
            file["checksum"]["value"] = json!(hub_sum(&algorithm, &body));
            files.insert(format!("{at}/{}", wire::Percent::encode_path(&name)), (algorithm, body));
        }
    });
    (table, files)
}

/// Hugging Face on loopback, as it answers a file of a repository at a revision: a file in Git LFS (`sha256`) is sent on to the hub's
/// store, an origin of its own, by a whole address (302); any other to the hub's own cache, by an address from its root (307). Each body
/// is served where it was sent.
struct Hub {
    hub: StandIn,
    store: StandIn,
}

impl Hub {
    /// Where the hub sends a file outside Git LFS.
    const CACHE: &'static str = "/api/resolve-cache/models";

    fn serving(files: HubFiles) -> Self {
        let files = Arc::new(files);
        let held = Arc::clone(&files);
        let store = StandIn::serving(move |head| {
            let target = head.split_whitespace().nth(1).unwrap_or_default();
            match target.strip_prefix("/xet").and_then(|path| held.get(path)) {
                Some((_, body)) => StandIn::answer("200 OK", "", body),
                None => StandIn::answer("404 Not Found", "", b"no such object"),
            }
        });
        let store_at = store.address().to_string();
        let hub = StandIn::serving(move |head| {
            let target = head.split_whitespace().nth(1).unwrap_or_default();
            if let Some(path) = target.strip_prefix(Self::CACHE) {
                return match files.get(path.split('?').next().unwrap_or_default()) {
                    Some((_, body)) => StandIn::answer("200 OK", "", body),
                    None => StandIn::answer("404 Not Found", "", b"Entry not found"),
                };
            }
            match files.get(target) {
                Some((algorithm, _)) if algorithm == "sha256" => {
                    StandIn::answer("302 Found", &format!("Location: {store_at}/xet{target}\r\n"), b"")
                }
                Some(_) => StandIn::answer(
                    "307 Temporary Redirect",
                    &format!("Location: {}{target}?download=true\r\n", Self::CACHE),
                    b"",
                ),
                None => StandIn::answer("404 Not Found", "", b"Entry not found"),
            }
        });
        Self { hub, store }
    }
}

/// The voice clone's three sets imported as an agent imports them (#518), by the table its package declares: each file asked of the hub
/// at the revision its numbers were read at and sent on as the hub sends it — a file in Git LFS to its store, another origin (302), any
/// other to the hub's own cache (307) —, then put into the library where the cell reads it once its bytes read to the size and the sum
/// the table gives: SHA-256 for the first, Git's blob id for the second. F5-TTS's set holds its vocoder's folder, CosyVoice2's the files
/// of its folder CosyVoice-BlankEN, each placed by its path through the rule of any other file.
#[test]
fn each_voice_clone_set_lands_in_the_library_by_the_hub_s_two_ways_each_file_held_to_its_sum() {
    let (table, files) = voice_clone_summed();
    let stand = Stand::hub("voice-clone-import", &table, files.clone());
    let places: Value = serde_json::from_str(VOICE_CLONE_PLACES).unwrap();
    for model in ["xtts", "f5", "cosyvoice"] {
        let set = WeightsSet::Model(model.to_string());
        let looked = stand.look(&set).unwrap().said();
        let rows = looked["files"].as_array().unwrap();
        let dests: Vec<&str> = rows.iter().map(|row| row["dest"].as_str().unwrap()).collect();
        assert_eq!(
            json!(dests),
            places["sets"][model],
            "{model}: each file where the cell reads it, scripts/fixtures/voice-clone-places.json"
        );

        let (_, job) = stand.import(&set);
        assert_eq!(
            (job["status"].clone(), job["title"].clone()),
            (json!("done"), json!(format!("voice-clone {model}"))),
            "{job}"
        );
        for row in rows {
            let (dest, url) = (row["dest"].as_str().unwrap(), row["url"].as_str().unwrap());
            let (_, body) = &files[url.strip_prefix(stand.origin.address()).unwrap()];
            assert_eq!(&std::fs::read(stand.app.models_dir().join(dest)).unwrap(), body, "{dest}");
            assert_eq!(job["sums"][dest], json!({"state": "same", "fetched": true}), "{dest}");
        }
    }
    let asked = stand.origin.targets();
    for target in [
        "/coqui/XTTS-v2/resolve/6c2b0d75eae4b7047358e3b6bd9325f857d43f77/model.pth",
        "/charactr/vocos-mel-24khz/resolve/0feb3fdd929bcd6649e0e7c5a688cf7dd012ef21/config.yaml",
    ] {
        assert!(asked.iter().any(|said| said == target), "each repository at its own revision: {target} in {asked:?}");
    }
    let cached = asked.iter().filter(|target| target.starts_with(Hub::CACHE)).count();
    let stored = stand.store.as_ref().unwrap().targets().len();
    assert_eq!(
        (asked.len() - cached, cached, stored),
        (19, 10, 9),
        "each file asked once; outside Git LFS by the cache, in it by the store"
    );

    for model in ["xtts", "f5", "cosyvoice"] {
        let (_, job) = stand.import(&WeightsSet::Model(model.to_string()));
        let verdicts = job["sums"].as_object().unwrap();
        assert!(verdicts.values().all(|verdict| *verdict == json!({"state": "same", "fetched": false})), "{job}");
    }
    assert_eq!(stand.origin.targets().len(), asked.len(), "a copy that reads to its sum is not fetched again");
}

/// A body the hub sends on that does not read to the table's sum is named by its algorithm and is not put into the library: SHA-256 for a
/// file in Git LFS, Git's blob id for another, and a file of a folder inside the repository's (CosyVoice-BlankEN) by that folder.
#[test]
fn a_body_the_hub_sends_on_that_is_not_the_table_s_is_named_by_its_algorithm_and_not_put_into_the_library() {
    for (at, (model, repo, name, folder, algorithm)) in [
        ("xtts", "/coqui/XTTS-v2/", "model.pth", "XTTS-v2/coqui/default", "SHA256"),
        ("xtts", "/coqui/XTTS-v2/", "config.json", "XTTS-v2/coqui/default", "GIT-BLOB-SHA1"),
        (
            "cosyvoice",
            "/FunAudioLLM/CosyVoice2-0.5B/",
            "CosyVoice-BlankEN/model.safetensors",
            "CosyVoice2-0.5B/FunAudioLLM/default/CosyVoice-BlankEN",
            "SHA256",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let (table, mut files) = voice_clone_summed();
        let key = files.keys().find(|key| key.starts_with(repo) && key.ends_with(&format!("/{name}"))).unwrap().clone();
        files.get_mut(&key).unwrap().1[0] ^= 1;
        let stand = Stand::hub(&format!("voice-clone-broken-{at}"), &table, files);
        let file = name.rsplit('/').next().unwrap();
        let dest = format!("{folder}/{file}");
        let (_, job) = stand.import(&WeightsSet::Model(model.to_string()));
        let error = job["error"].as_str().unwrap();
        assert!(error.starts_with(&format!("{file} in the library folder {folder}: {algorithm} ")), "{error}");
        assert!(error.ends_with("; it is not put into the library"), "{error}");
        assert_eq!(job["sums"][&dest]["state"], "differs", "{job}");
        assert!(!stand.app.models_dir().join(&dest).exists(), "{dest}");
    }
}

/// A file is fetched at the revision its numbers were read at, or not at all: a place of a repository that names no revision, and a file
/// whose dated source was read at another revision, refuse the set in words before anything is fetched.
#[test]
fn a_file_its_source_did_not_read_at_the_revision_it_is_fetched_at_refuses_the_set_before_anything_is_fetched() {
    let revision = "6c2b0d75eae4b7047358e3b6bd9325f857d43f77";
    for (spoil, words) in [
        ("revision", "the table pins coqui/XTTS-v2 to no revision, so the file its numbers were read from cannot be fetched"),
        (
            "source",
            &*format!(
                "its source «coqui/XTTS-v2» was not read at coqui/XTTS-v2 {revision}, where it is fetched from, so it cannot be checked"
            ),
        ),
    ] {
        let (mut table, files) = voice_clone_summed();
        match spoil {
            "revision" => drop(table["rows"][0].as_object_mut().unwrap().remove("revision")),
            _ => {
                let from = table["sources"]["coqui/XTTS-v2"]["from"].as_str().unwrap().replace(revision, &"0".repeat(40));
                table["sources"]["coqui/XTTS-v2"]["from"] = json!(from);
            }
        }
        let stand = Stand::hub(&format!("voice-clone-unpinned-{spoil}"), &table, files);
        let refused = stand.look(&WeightsSet::Model("xtts".to_string())).err().unwrap();
        assert_eq!((refused.status, refused.code), (409, "cannot_check"), "{spoil}");
        let said = refused.answer()["error"].as_str().unwrap().to_string();
        assert!(said.starts_with("voice-clone xtts: config.json in the library folder XTTS-v2/coqui/default: "), "{said}");
        assert!(said.contains(words) && said.ends_with("nothing of the set is fetched"), "{spoil}: {said}");
        assert!(
            stand.origin.asked().is_empty() && Downloads::of(&stand.app).all().is_empty(),
            "negative: nothing fetched, no job"
        );
    }
}

/// Two places of a set may name one repository at two revisions, and a file of the one then lands where the other's does: the set is refused in words that
/// name the place, before anything is fetched (issue #772).
#[test]
fn a_set_with_two_files_at_one_place_is_refused_before_anything_is_fetched() {
    let (mut table, files) = voice_clone_summed();
    let other = "0".repeat(40);
    let mut source = table["sources"]["coqui/XTTS-v2"].clone();
    source["from"] = json!(source["from"].as_str().unwrap().replace("6c2b0d75eae4b7047358e3b6bd9325f857d43f77", &other));
    table["sources"]["older"] = source;
    let row = &mut table["rows"][0];
    let mut twin = row["files"][0].clone();
    twin["source"] = json!("older");
    row["companions"] = json!([{"repo": row["repo"], "variant": row["variant"], "revision": other, "files": [twin]}]);
    let stand = Stand::hub("voice-clone-one-place", &table, files);
    let refused = stand.look(&WeightsSet::Model("xtts".to_string())).err().unwrap();
    assert_eq!((refused.status, refused.code), (409, "cannot_check"));
    let said = refused.answer()["error"].as_str().unwrap().to_string();
    assert!(
        said.starts_with("voice-clone xtts: two files of the request land at one place, XTTS-v2/coqui/default/config.json: "),
        "{said}"
    );
    assert!(said.ends_with("; nothing of the set is fetched"), "{said}");
    assert!(stand.origin.asked().is_empty() && Downloads::of(&stand.app).all().is_empty(), "negative: nothing fetched, no job");
}

/// The voice clone's table (#518) is the common format of a package's table (#437) and nothing of its own: a row a set, by the words of
/// the package's choices in their order, the first the default an empty field takes; each place a repository of the hub pinned to a
/// revision; each file sized and summed by the hub's own numbers, SHA-256 for a file in Git LFS, Git's blob id for any other, from a
/// dated source whose address names that repository at that revision. No licence: the package says it once (`[license] models`).
#[test]
fn the_voice_clone_s_table_is_the_common_format_pinned_to_the_revisions_its_numbers_were_read_at() {
    let mut table = voice_clone_table();
    let defaults = crate::domain::runner::RunnerDefaults { models_dir: "/m".into(), home: "/h".into() };
    let registry = crate::domain::runner::RunnerRegistry::new(&defaults).unwrap();
    let choices = registry.get("voice-clone").row().model_choices;
    let words: Vec<&str> = table["rows"].as_array().unwrap().iter().map(|row| row["word"].as_str().unwrap()).collect();
    assert_eq!(words, choices, "the words its field takes, in the package's order");
    assert_eq!(table["default"], json!(choices[0]), "the empty field's: the first of the choices");
    assert_eq!((table["word_names"].clone(), table["whole"].clone()), (json!("model"), json!("files")));
    assert!(!table.to_string().contains("licence"), "the package says it once: {table}");
    let sources = table["sources"].clone();
    let keys = BTreeSet::from(["word", "label", "repo", "variant", "revision", "files", "companions"]);
    let mut counted = 0;
    each_place(&mut table, |place| {
        let said: BTreeSet<&str> = place.as_object().unwrap().keys().map(String::as_str).collect();
        assert!(said.is_subset(&keys), "the format's keys alone: {place}");
        let (repo, revision) = (place["repo"].as_str().unwrap(), place["revision"].as_str().unwrap());
        for file in place["files"].as_array().unwrap() {
            counted += 1;
            let said: BTreeSet<&str> = file.as_object().unwrap().keys().map(String::as_str).collect();
            assert_eq!(said, BTreeSet::from(["name", "bytes", "checksum", "source"]), "{file}");
            let sum = SourceSum::read(file).unwrap_or_else(|why| panic!("{file}: {why}"));
            let width = match sum.check.algorithm() {
                "sha256" => 64,
                "git-blob-sha1" => 40,
                other => panic!("{other} is none of the hub's numbers: {file}"),
            };
            assert_eq!(file["checksum"]["value"].as_str().unwrap().len(), width, "{file}");
            let source = &sources[file["source"].as_str().unwrap()];
            assert!(!source["date"].as_str().unwrap().is_empty(), "{file}");
            let from = source["from"].as_str().unwrap();
            assert!(
                from.contains(&format!("/{repo}/")) && from.split('/').any(|part| part == revision),
                "{repo} {revision}: {from}"
            );
        }
    });
    assert_eq!(counted, 19);
}

/// The voice clone's catalog lists its sets by the word of each (`model`), with every folder a set lands in, its own first, and what its
/// files weigh: no recognizers, no voices, no licence.
#[test]
fn the_voice_clone_s_catalog_lists_its_sets_by_model_with_every_folder_each_lands_in() {
    let table = WeightsTable::over("voice-clone", &voice_clone_table(), None).unwrap();
    let models = json!([
        {"model": "xtts", "folders": ["XTTS-v2/coqui/default"], "files": 3, "bytes": 1_868_294_705_u64},
        {"model": "cosyvoice", "folders": ["CosyVoice2-0.5B/FunAudioLLM/default"], "files": 12, "bytes": 4_073_955_322_u64},
        {"model": "f5", "folders": ["F5-TTS/SWivid/default", "vocos-mel-24khz/charactr/default"], "files": 4, "bytes": 1_402_816_013_u64},
    ]);
    assert_eq!(table.catalog().unwrap(), json!({"engine": "voice-clone", "models": models}));
}

/// A request the voice clone's table cannot answer is refused in words that name its sets: a recognizer or a voice, which it names none
/// of, and a model it does not list; an import that names no set hears the sets it holds.
#[test]
fn what_the_voice_clone_s_table_does_not_name_is_refused_with_the_words_that_name_its_sets() {
    let stand = Stand::hub("voice-clone-refusals", &voice_clone_table(), HubFiles::new());
    let listed = "engine_weights_files without a set lists them";
    for (set, status, words) in [
        (english(), 400, format!("voice-clone names its sets by `model`, not by `language`: {listed}")),
        (voice("kokoro_af_heart"), 400, format!("voice-clone names its sets by `model`, not by `locale` and `voice`: {listed}")),
        (WeightsSet::Model("bark".to_string()), 404, "voice-clone has no model «bark»: xtts, cosyvoice, f5".to_string()),
    ] {
        let refused = stand.look(&set).err().unwrap();
        assert_eq!((refused.status, refused.answer()["error"].clone()), (status, json!(words)), "{set:?}");
    }
    let refused = WeightsSet::unnamed(stand.table.engine(), &stand.table.catalog().unwrap());
    assert_eq!(refused.answer()["error"], "name a set of voice-clone: a set by `model`: xtts, cosyvoice, f5");
    assert!(stand.origin.asked().is_empty(), "negative: nothing fetched");
}

/// The import reads the table Moonshine's package declares in its engine.toml (`[models] table`, #437) through the registry, the file
/// `engines/moonshine/moonshine_models.json` in the common format: each recognizer lands where the cell reads it. The voice clone's
/// (`engines/voice-clone/tts_weights.json`, #518) is read the same way; an engine whose package declares no table of listed files is
/// refused with the engines that do.
#[test]
fn the_import_reads_the_table_the_package_declares_through_the_registry() {
    let folder = TestFolder::new("moonshine-package-table");
    let app = TestApp::over(&folder.path, &[]);
    let table = WeightsTable::of(&app, "moonshine").unwrap();
    assert_eq!(table.engine(), "moonshine");
    let places: Value = serde_json::from_str(PLACES).unwrap();
    for (language, place) in places["recognizers"].as_object().unwrap() {
        let files = table.files(&WeightsSet::Language(language.clone())).unwrap();
        assert!(!files.is_empty(), "{language}");
        for set in files {
            assert_eq!(set.file.dest_path(), format!("{}/{}", place.as_str().unwrap(), set.file.name), "{language}");
            assert_eq!(set.source, "moonshine-v0.1.6", "{language}");
        }
    }
    let catalog = table.catalog().unwrap();
    assert_eq!(catalog["languages"].as_array().unwrap().len(), package_table()["rows"].as_array().unwrap().len());
    assert!(catalog.get("rows").is_none() && catalog.get("author").is_none(), "the answer keeps its keys: {catalog}");
    let voices = WeightsTable::of(&app, "voice-clone").unwrap();
    let f5: Vec<String> =
        voices.files(&WeightsSet::Model("f5".to_string())).unwrap().iter().map(|set| set.file.dest_path()).collect();
    assert_eq!(f5.first().map(String::as_str), Some("F5-TTS/SWivid/default/F5TTS_v1_Base/model_1250000.safetensors"), "{f5:?}");
    assert_eq!(f5.last().map(String::as_str), Some("vocos-mel-24khz/charactr/default/pytorch_model.bin"), "its companion's last");
    for engine in ["whisper", "translate"] {
        let refused = WeightsTable::of(&app, engine).err().unwrap();
        assert_eq!((refused.status, refused.code), (404, "not_found"), "negative: {engine}");
        let said = refused.answer()["error"].as_str().unwrap().to_string();
        assert!(
            said.ends_with("these do: strata, moonshine, voice-clone"),
            "a table of whole folders lists no files to fetch: {said}"
        );
    }
}

/// Issue #529: Strata's runner carries the table of the Qwen4-35B-A3B builds beside its package (`engines/strata/qwen4_files.json`):
/// its model field names a file, so the package declares no table of words. An agent's import reads the runner's table through the
/// registry as it reads a package's: each build a set by `model`, its seven files fetched from the hub at the revision the table pins,
/// each held to the hub's own numbers and put where the build's start reads it (`scripts/fixtures/strata-qwen4-places.json`).
#[test]
fn an_agent_s_import_knows_the_qwen4_builds_strata_s_runner_carries() {
    let folder = TestFolder::new("strata-qwen4-table");
    let app = TestApp::over(&folder.path, &[]);
    let table = WeightsTable::of(&app, "strata").unwrap();
    assert_eq!(table.engine(), "strata");
    let places: Value = serde_json::from_str(QWEN4_PLACES).unwrap();
    let at = "https://huggingface.co/strata-engine/Qwen4-35B-A3B-Strata/resolve/e41f3637798568c4e0f7844bf14c217bbbe0f69e/";
    for (model, paths) in places["sets"].as_object().unwrap() {
        let files = table.files(&WeightsSet::Model(model.clone())).unwrap();
        let landed: Vec<String> = files.iter().map(|set| set.file.dest_path()).collect();
        assert_eq!(json!(landed), *paths, "{model}: each file where the build's start reads it");
        for set in &files {
            let url = set.file.source_url.clone().unwrap_or_default();
            assert_eq!(url, format!("{at}{}", wire::Percent::encode_path(&set.file.path)), "{model}");
            assert_eq!(set.source, "strata-engine/Qwen4-35B-A3B-Strata", "{model}");
            let sum = set.file.sum.as_ref().map(|sum| sum.check.algorithm());
            let lfs = !set.file.path.contains('/') || set.file.path.ends_with("tokenizer.json");
            assert_eq!(sum, Some(if lfs { "sha256" } else { "git-blob-sha1" }), "{model}: {}", set.file.path);
        }
    }
    let sets: Vec<(Value, Value, Value)> = table.catalog().unwrap()["models"]
        .as_array()
        .unwrap()
        .iter()
        .map(|set| (set["model"].clone(), set["files"].clone(), set["bytes"].clone()))
        .collect();
    let weighed =
        [(json!("compact"), json!(7), json!(23_170_236_881_u64)), (json!("balanced"), json!(7), json!(34_317_107_665_u64))];
    assert_eq!(sets, weighed, "the hub's sizes of each build's files at that revision, summed");
    let refused = table.files(&WeightsSet::Model("ultra".to_string())).err().unwrap();
    assert_eq!(
        (refused.status, refused.answer()["error"].clone()),
        (404, json!("strata has no model «ultra»: compact, balanced")),
        "negative: a build the table does not keep"
    );
}
