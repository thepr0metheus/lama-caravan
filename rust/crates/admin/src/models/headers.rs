//! A GGUF's runtime facts, from what its header says.

use super::basalt_header::BasaltHeader;
use super::gguf_header::GgufHeader;
use crate::app::App;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// The readings.
pub struct ModelHeader;

/// A reader of a header's facts.
type HeaderReader = fn(&Path) -> Map<String, Value>;

impl ModelHeader {
    /// The readers of a header, by the mark a file starts with: what the file is, not the ending of its name (#435). A format a package
    /// declares (`models.formats`) is one more ending of a file, read here by its mark; a file of no mark here says no facts.
    const READERS: [(&'static [u8], HeaderReader); 2] =
        [(GgufHeader::MARK, GgufHeader::read), (BasaltHeader::MARK, BasaltHeader::read)];

    /// A file's header facts, by the reader its mark asks for; none for a file that starts with no mark of theirs, or that does not open.
    /// The library's child reads through here too (`models/store_probe.rs`), so a file is read the same way wherever it lies.
    pub fn read(path: &Path) -> Map<String, Value> {
        let longest = Self::READERS.iter().map(|(mark, _)| mark.len()).max().unwrap_or_default(); // absent-ok: the table has two readers.
        let mut start = Vec::with_capacity(longest);
        let opened = std::fs::File::open(path).and_then(|file| file.take(longest as u64).read_to_end(&mut start));
        let reader = opened.ok().and_then(|_| Self::READERS.iter().find(|(mark, _)| start.starts_with(mark)));
        reader.map_or_else(Map::new, |(_, read)| read(path))
    }
    /// The header's facts, remembered by (path, mtime, size): a file does not change its header without changing those.
    pub fn read_cached(app: &App, path: &Path) -> Map<String, Value> {
        let Ok(meta) = std::fs::metadata(path) else {
            return Self::read(path);
        };
        let (name, mtime, size) = (path.to_string_lossy().into_owned(), meta.mtime(), meta.size() as i64);
        if let Some(hit) = app.header_memory.recall(&name, mtime, size) {
            return hit;
        }
        let hit = Self::read(path);
        app.header_memory.remember(&name, mtime, size, &hit);
        hit
    }

    fn found<'meta>(meta: &'meta Map<String, Value>, prefix: &str, name: &str) -> Option<&'meta Value> {
        let exact = meta.get(&format!("{prefix}{name}")).filter(|value| !value.is_null());
        exact.or_else(|| meta.iter().find(|(key, _)| key.ends_with(name)).map(|(_, value)| value))
    }

    fn number(meta: &Map<String, Value>, prefix: &str, name: &str) -> i64 {
        match Self::found(meta, prefix, name) {
            Some(Value::Array(items)) => {
                let numbers = items.iter().filter(|item| item.is_number() || item.is_boolean());
                let most = numbers
                    .map(|item| item.as_f64().unwrap_or_else(|| if item == &json!(true) { 1.0 } else { 0.0 }))
                    .fold(None, |held: Option<f64>, value| Some(held.map_or(value, |held| held.max(value))));
                // absent-ok: `max(..., default=0)`: a list of no numbers is 0.
                most.unwrap_or(0.0).trunc() as i64
            }
            Some(Value::Bool(flag)) => i64::from(*flag),
            // absent-ok: `int(value)` of what does not read is 0: what the callers take for "not said".
            Some(value) => Coerce::int(value).unwrap_or(0),
            None => 0,
        }
    }

    fn layers(meta: &Map<String, Value>, prefix: &str, name: &str) -> Vec<i64> {
        let Some(Value::Array(items)) = Self::found(meta, prefix, name) else {
            return Vec::new();
        };
        // absent-ok: one item that does not read leaves no list at all, as a whole: `[]`.
        items
            .iter()
            .map(|item| if item.is_boolean() { Some(i64::from(item == &json!(true))) } else { Coerce::int(item) })
            .collect::<Option<Vec<i64>>>()
            // absent-ok: a header that names no field has nothing to say of it.
            .unwrap_or_default()
    }

    /// The runtime facts of a header's facts.
    pub fn runtime_meta(meta: &Map<String, Value>) -> Value {
        let arch = Coerce::str_of(meta.get("general.architecture"));
        let prefix = if arch.is_empty() { String::new() } else { format!("{arch}.") };
        let number = |name: &str| Self::number(meta, &prefix, name);
        let layers = |name: &str| Self::layers(meta, &prefix, name);
        let mut pooling = -1;
        if let Some((_, value)) = meta.iter().find(|(key, _)| key.ends_with("pooling_type")) {
            // absent-ok: a pooling that does not read is the same -1 as none.
            pooling = Coerce::int(value).unwrap_or(-1);
        }
        let languages: Vec<String> = match meta.get("general.languages") {
            Some(Value::String(one)) if !one.is_empty() => vec![one.clone()],
            Some(Value::Array(many)) => many.iter().take(8).map(|one| Coerce::str_of(Some(one))).collect(),
            _ => Vec::new(),
        };
        let head_count = number("attention.head_count");
        let head_count_kv = number("attention.head_count_kv");
        let keys = meta.get(GgufHeader::KEYS).filter(|keys| keys.is_i64() || keys.is_u64());
        // absent-ok: `int(meta.get(...) or 0)`: no expert tensors found.

        let mut facts = json!({
            "architecture": arch,
            "sttVariant": Coerce::text(meta.get("stt.variant")),
            "languages": languages,
            "blockCount": number("block_count"),
            "contextLength": number("context_length"),
            "embeddingLength": number("embedding_length"),
            "headCount": head_count,
            "headCountKv": if head_count_kv != 0 { head_count_kv } else { head_count },
            "keyLength": number("attention.key_length"),
            "valueLength": number("attention.value_length"),
            "headCountKvLayers": layers("attention.head_count_kv"),
            "slidingWindow": number("attention.sliding_window"),
            "slidingWindowLayers": layers("attention.sliding_window_pattern"),
            "keyLengthSwa": number("attention.key_length_swa"),
            "valueLengthSwa": number("attention.value_length_swa"),
            "sharedKvLayers": number("attention.shared_kv_layers"),
            "fullAttentionInterval": number("full_attention_interval"),
            "recurrentLayers": layers("attention.recurrent_layers"),
            "poolingType": pooling,
            "specBlockSize": number("block_size"),
            "expertCount": number("expert_count"),

            "headerKeys": keys,
            // Whether its tensors lie within the file (GgufHeader::FITS, issue #155): null where nobody checked, never taken for whole.
            "fits": meta.get(GgufHeader::FITS).filter(|fits| fits.is_boolean()),
        });
        if let (Some(true), Value::Object(fields)) =
            (meta.get(GgufHeader::STRATA_PACKED_MTP).and_then(Value::as_bool), &mut facts)
        {
            fields.insert("strataPackedMtp".to_string(), json!(true));
        }
        Self::part_sizes(meta, &mut facts);
        facts
    }

    fn part_sizes(meta: &Map<String, Value>, facts: &mut Value) {
        for role in rules::PartSizes::GGUF {
            // A split needs to distinguish an unreadable sister (no key) from a scanned one with no match (null).
            if let Some(value) = meta.get(GgufHeader::PART_SIZES).and_then(|sizes| sizes.get(role.id()))
                && (value.is_null() || value.is_u64())
            {
                rules::PartSizes::set(facts, role, value.as_u64());
            }
        }
    }

    /// A known packed MTP header which the size check has not found cut short.
    pub fn strata_packed_mtp(facts: &Value) -> bool {
        facts.get("strataPackedMtp").and_then(Value::as_bool) == Some(true)
            && facts.get("fits").and_then(Value::as_bool) != Some(false)
    }

    /// The header's runtime facts where this controller reads it; empty for a file that is not here.
    pub fn of_path(app: &App, path: &Path) -> Value {
        #[cfg(test)]
        crate::tests::SilentFolder::stands(path);
        if !path.is_file() {
            return json!({});
        }
        Self::runtime_meta(&Self::read_cached(app, path))
    }

    /// Sum whole bytes and each measured role independently. A gap cannot expose the first file as the total.
    pub fn of_whole(app: &App, path: &Path) -> Value {
        let mut facts = Self::of_path(app, path);
        if facts.as_object().is_none_or(Map::is_empty) {
            // A file not here, or one that says nothing: no facts to weigh it by, and none are made up for it.
            return facts;
        }
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(); // absent-ok: a path of no name is no part.
        let parts: Vec<std::path::PathBuf> = match (super::locator::SplitParts::sisters(&name), path.parent()) {
            (Some(names), Some(folder)) => names.iter().map(|name| folder.join(name)).collect(),
            _ => vec![path.to_path_buf()],
        };
        if parts.len() == 1 {
            return facts;
        }
        let headers: Vec<_> = parts.iter().map(|part| Self::of_path(app, part)).collect();
        rules::PartSizes::combine(&mut facts, headers.iter().map(Some));
        let whole = parts.iter().try_fold(0_u64, |sum, part| sum.checked_add(std::fs::metadata(part).ok()?.len()));
        if let Some(bytes) = whole {
            Coerce::put(&mut facts, "wholeBytes", json!(bytes));
        }
        facts
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::super::listing::ModelListing;
    use super::super::locator::Locations;
    use super::*;
    use crate::domain::build_fields::BuildFields;
    use crate::tests::{TestApp, TestFolder, gguf_with};
    use std::time::{Duration, SystemTime};

    fn stamped(path: &Path, seconds: u64) {
        let when = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
        std::fs::File::options().write(true).open(path).unwrap().set_modified(when).unwrap();
    }

    fn architecture(app: &App, path: &Path) -> Value {
        ModelHeader::read_cached(app, path).get("general.architecture").cloned().unwrap_or(Value::Null)
    }

    #[test]
    fn a_header_is_read_once_and_a_file_that_changed_is_read_again() {
        let folder = TestFolder::new("headers-cached");
        let app = TestApp::over(&folder.path, &[]);
        let path = folder.path.join("a.gguf");
        let first = gguf_with(&[("general.architecture", "first")]);
        let second = gguf_with(&[("general.architecture", "other")]);
        assert_eq!(first.len(), second.len(), "the same size: only the time tells them apart");
        std::fs::write(&path, &first).unwrap();
        stamped(&path, 1_780_000_000);
        assert_eq!(architecture(&app, &path), json!("first"));
        std::fs::write(&path, &second).unwrap();
        stamped(&path, 1_780_000_000);
        assert_eq!(architecture(&app, &path), json!("first"), "the same second and size: recalled, and nothing is parsed");
        stamped(&path, 1_780_000_005);
        assert_eq!(architecture(&app, &path), json!("other"), "written again at the same size: parsed again");
        std::fs::write(&path, gguf_with(&[("general.architecture", "grown!")])).unwrap();
        stamped(&path, 1_780_000_005);
        assert_eq!(architecture(&app, &path), json!("grown!"), "the same second and another size: parsed again");
    }

    #[test]
    fn a_header_read_in_one_start_is_recalled_in_the_next() {
        let folder = TestFolder::new("headers-restart");
        let path = folder.path.join("a.gguf");
        std::fs::write(&path, gguf_with(&[("general.architecture", "first")])).unwrap();
        stamped(&path, 1_780_000_000);
        let app = TestApp::over(&folder.path, &[]);
        assert_eq!(architecture(&app, &path), json!("first"));
        assert!(app.header_memory.flush());
        std::fs::write(&path, gguf_with(&[("general.architecture", "other")])).unwrap();
        stamped(&path, 1_780_000_000);
        assert_eq!(
            architecture(&TestApp::over(&folder.path, &[]), &path),
            json!("first"),
            "the same second and size after a restart: nothing is parsed"
        );
    }

    #[test]
    fn a_header_that_said_nothing_is_read_once_in_a_process_and_again_after_a_restart() {
        let folder = TestFolder::new("headers-nothing");
        let path = folder.path.join("junk.gguf");
        let good = gguf_with(&[("general.architecture", "first")]);
        std::fs::write(&path, vec![b'j'; good.len()]).unwrap();
        stamped(&path, 1_780_000_000);
        let app = TestApp::over(&folder.path, &[]);
        assert!(ModelHeader::read_cached(&app, &path).is_empty());
        std::fs::write(&path, &good).unwrap();
        stamped(&path, 1_780_000_000);
        assert!(ModelHeader::read_cached(&app, &path).is_empty(), "read once in this process");
        assert!(!app.header_memory.flush(), "and nothing was written of it");
        assert_eq!(architecture(&TestApp::over(&folder.path, &[]), &path), json!("first"), "a start that follows reads it again");
    }

    #[test]
    fn a_file_that_is_not_there_is_asked_of_the_reader_each_time_and_remembered_by_nobody() {
        let folder = TestFolder::new("headers-gone");
        let app = TestApp::over(&folder.path, &[]);
        let gone = folder.path.join("gone.gguf");
        assert!(ModelHeader::read_cached(&app, &gone).is_empty());
        assert_eq!(app.header_memory.recall(&gone.to_string_lossy(), 0, 0), None);
        std::fs::write(&gone, gguf_with(&[("general.architecture", "came")])).unwrap();
        assert_eq!(architecture(&app, &gone), json!("came"), "when it comes, it is read");
    }

    #[test]
    fn a_walk_of_the_folder_writes_the_header_that_said_something_and_not_the_file_that_is_no_gguf() {
        let folder = TestFolder::new("headers-walk");
        let app = TestApp::over(&folder.path, &[]);
        let models = app.models_dir();
        let (model, junk) = (models.join("Demo-GGUF/x/Q4_K_M/demo-Q4_K_M.gguf"), models.join("Other-GGUF/x/Q8_0/junk-Q8_0.gguf"));
        std::fs::create_dir_all(model.parent().unwrap()).unwrap();
        std::fs::create_dir_all(junk.parent().unwrap()).unwrap();
        let mut bytes = gguf_with(&[("general.architecture", "llama"), ("llama.context_length", "1")]);
        bytes.extend(b"tensors".repeat(10));
        std::fs::write(&model, &bytes).unwrap();
        std::fs::write(&junk, b"not a gguf at all").unwrap();
        let rows = ModelListing::of(&app).rows(&BuildFields::new(), &Locations::new(&[], "/h"));
        assert_eq!(rows.len(), 2, "two rows: {rows:?}");
        let doc: Value = serde_json::from_slice(&std::fs::read(&app.paths.gguf_headers_file).unwrap()).unwrap();
        let files = doc["files"].as_object().unwrap();
        let said = model.to_string_lossy().into_owned();
        assert_eq!(files.keys().collect::<Vec<_>>(), [&said]);
        assert_eq!(
            files[&said]["meta"],
            json!({"general.architecture": "llama", "llama.context_length": "1", "caravan.keys": 2, "caravan.fits": true, "caravan.part_sizes":{"expert-layers-in-ram":null,"lazy-mode":null}})
        );
        let meta = std::fs::metadata(&model).unwrap();
        assert_eq!((&files[&said]["mtime"], &files[&said]["size"]), (&json!(meta.mtime()), &json!(meta.size())));
    }

    /// Issue #435: a header is read by the mark its file starts with, not by the ending of its name — the ending is a package's word,
    /// and a file of a format a package declares is read by what it is.
    #[test]
    fn a_header_is_read_by_the_mark_its_file_starts_with_whatever_its_name() {
        let folder = TestFolder::new("headers-mark");
        let pack = folder.path.join("pack.gguf");
        let kv = json!({"general.architecture": "qwen4exp", "qwen4exp.context_length": 262144});
        std::fs::write(&pack, crate::tests::basalt_pack(&kv, &[("dense", 10)])).unwrap();
        assert_eq!(
            ModelHeader::read(&pack)["general.architecture"],
            json!("qwen4exp"),
            "a pack named .gguf is read as the pack it is"
        );
        let gguf = folder.path.join("model.tile");
        std::fs::write(&gguf, gguf_with(&[("general.architecture", "llama")])).unwrap();
        assert_eq!(ModelHeader::read(&gguf)["general.architecture"], json!("llama"), "a GGUF of any ending is read as a GGUF");
        let junk = folder.path.join("junk.basalt");
        std::fs::write(&junk, b"no mark at all, whatever the name says").unwrap();
        assert!(ModelHeader::read(&junk).is_empty(), "negative: no mark, no facts");
        assert!(ModelHeader::read(&folder.path.join("gone.gguf")).is_empty(), "negative: no file, no facts");
    }

    #[test]
    fn a_later_part_of_a_header_says_its_facts_by_the_name_they_end_in_where_the_architecture_says_none() {
        let meta = json!({"general.architecture": "qwen3", "other.context_length": 512, "qwen3.block_count": 4})
            .as_object()
            .unwrap()
            .clone();
        let facts = ModelHeader::runtime_meta(&meta);
        assert_eq!((&facts["contextLength"], &facts["blockCount"]), (&json!(512), &json!(4)));
        let chosen =
            json!({"general.architecture": "qwen3", "a.block_count": 1, "qwen3.block_count": 4}).as_object().unwrap().clone();
        assert_eq!(ModelHeader::runtime_meta(&chosen)["blockCount"], json!(4), "the architecture's own key goes first");
    }

    #[test]
    fn a_header_comes_to_its_facts() {
        let meta = json!({"general.architecture": "qwen3", "qwen3.context_length": 4096, "qwen3.attention.head_count": [8, 16, 4], "other.block_count": 12, "general.languages": "en", "caravan.keys": 5, "qwen3.pooling_type": 1}).as_object().unwrap().clone();
        let facts = ModelHeader::runtime_meta(&meta);
        assert_eq!(facts.get("contextLength"), Some(&json!(4096)));
        assert_eq!(facts.get("headCount"), Some(&json!(16)));
        assert_eq!(facts.get("headCountKv"), Some(&json!(16)));
        assert_eq!(facts.get("blockCount"), Some(&json!(12)));
        assert_eq!(facts.get("languages"), Some(&json!(["en"])));
        assert_eq!(facts.get("headerKeys"), Some(&json!(5)));
        assert_eq!(facts.get("poolingType"), Some(&json!(1)));
        let empty = ModelHeader::runtime_meta(&Map::new());
        assert_eq!(empty.get("poolingType"), Some(&json!(-1)));
        assert_eq!(empty.get("headerKeys"), Some(&Value::Null));
    }
}
