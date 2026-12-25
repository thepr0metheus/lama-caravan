//! The GGUF catalog: what the models folder and the libraries hold, as the cell editor's picker reads it.

use super::advice::ModelAdvice;
use super::basalt_header::BasaltHeader;
use super::family_advice::FamilyAdvice;
use super::headers::ModelHeader;
use super::locator::{LibraryStore, Locations, SplitParts};
use super::model_tables::ModelTables;
use super::walk::{RelPath, Walker};
use super::watch::ModelWatch;
use crate::app::App;
use crate::common::draft::DraftFile;
use crate::domain::model_architecture::ModelArchitecture;
mod field_files;
mod sisters;
use crate::domain::build_fields::BuildFields;
use field_files::FieldFileRows;
use rules::{Coerce, WeightFormats};
use serde_json::{Map, Value, json};
use sisters::Sisters;
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// A GGUF of the walk.
#[derive(Debug, Clone)]
struct Found {
    path: Option<PathBuf>,
    rel: String,
    kind: &'static str,
    size: i64,
    mtime: i64,
    store: Option<LibraryStore>,
}

/// The catalog.
pub struct ModelListing<'app> {
    app: &'app App,
    /// The formats of one weight file the packages declare, read once for the listing (#435): what it walks for, and the format each
    /// row says.
    formats: WeightFormats,
    /// The tables of models over the library (#437): a file a table's folder holds is a part of that folder's model, and a model whose
    /// runner's field names a file of its folder is listed by that file (#554).
    tables: ModelTables<'app>,
}

impl<'app> ModelListing<'app> {
    const VISION_WORDS: [&'static str; 6] = ["vision", "vl", "mm", "multimodal", "llava", "minicpmv"];
    const EMBED_WORDS: [&'static str; 3] = ["embed", "embedding", "embeddings"];
    /// The words a file's name says it only loads beside a model by: a tokenizer's (LFM2.5-Audio's, OuteTTS's WavTokenizer) and a vocoder's
    /// (llama.cpp's --model-vocoder). Such a file is no model to launch, whatever its header names (`gguf_kind` answers its own word).
    const BESIDE: [&'static str; 2] = ["tokenizer", "vocoder"];
    /// The kinds the library makes a row of: a model, and the two pieces a start loads with one. What the same rule names besides these — a
    /// model's vocabulary, a tokenizer's or a vocoder's file, the n-gram table a set reads beside its parts (`engram`, #272) — the library
    /// hides: no engine starts them alone, and a shelf of files to launch has no place for a piece of one (#146). The /hf page shows them
    /// all: there the operator browses a repository, and its tokenizer is part of it, shown by what it is and never as a quant of a model
    /// (#169: the two pages held two rules, and had drifted apart).
    const ROWS: [&'static str; 3] = ["model", "mmproj", "draft"];

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app, formats: app.runners.weight_formats(), tables: ModelTables::new(&app.runners) }
    }

    /// The model family from a path's top folder: `^[a-z][a-z0-9]*(\.[0-9]+)?`, and its number after a dash when the word ends in a letter.
    pub fn detect_family(rel: &str) -> String {
        // absent-ok: a path with no word has no family.
        let top = rel.split('/').find(|part| !part.is_empty()).unwrap_or_default().to_lowercase();
        if !top.chars().next().is_some_and(|first| first.is_ascii_lowercase()) {
            return String::new();
        }
        let word = top.chars().take_while(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit()).count();
        let mut end = word;
        if let Some(digits) = top.get(word..).and_then(|rest| rest.strip_prefix('.')) {
            let count = digits.chars().take_while(char::is_ascii_digit).count();
            if count > 0 {
                end = word + 1 + count;
            }
        }
        let (family, rest) = top.split_at(end);
        if family.chars().last().is_some_and(|last| last.is_ascii_digit()) {
            return family.to_string();
        }
        let digits: String =
            // absent-ok: no digits after the word: no version.
            rest.strip_prefix('-').map(|tail| tail.chars().take_while(char::is_ascii_digit).collect()).unwrap_or_default();
        format!("{family}{digits}")
    }

    /// A GGUF's role by its path and, once its header was read, by the architecture the header names: a model of its own (`model`), or the
    /// piece of a model it is — a vision projector (`mmproj`), a draft head (`draft`), the vocabulary it was made from (`vocab`), a
    /// tokenizer's or a vocoder's file (its own word, one of `BESIDE`), the n-gram table Strata reads beside a set (`engram`). `None` for
    /// the one file the rule cannot name: a projector whose header says another architecture. Which of these the library lists is `ROWS`;
    /// the /hf page lists them all, and both ask HERE (#169: /hf kept a copy of its own, reading names alone, and the copies had drifted —
    /// the tokenizer of LFM2.5-Audio, hidden since #146, stood there as a model with a Q8_0 badge; #272: the Engram, hidden by its header
    /// here, stood there as a model with an IQ4_NL badge the quant carousel then offered to download).
    pub fn gguf_kind(rel: &str, architecture: &str) -> Option<&'static str> {
        let name = RelPath::name(rel).to_lowercase();
        let first = rel.split('/').next().unwrap_or_default();
        if name.contains("vocab") || (!rel.is_empty() && matches!(first, "vocabs" | "templates")) {
            return Some("vocab");
        }
        // The n-gram table is named with «-Engram-» between the model's name and its quant (Strata's pinned file,
        // DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf): a table every set of the model reads beside its own parts, never a quant of the set
        // (#272). The dashes keep a model named Engram itself (the word first, no leading dash) a model — the caution the MTP rule keeps.
        if name.contains("-engram-") {
            return Some("engram");
        }
        if !DraftFile::new(rel).sidecar_type().is_empty() {
            return Some("draft");
        }
        let arch = architecture.to_lowercase();
        if arch == "clip" || name.contains("mmproj") || name.contains("mm-proj") {
            return Some("mmproj");
        }
        if name.contains("projector") {
            return if arch.is_empty() { Some("mmproj") } else { None };
        }
        // A beside file answers with its own word, so the page that shows it says what it is: a tokenizer, a vocoder.
        Some(Self::BESIDE.iter().find(|word| name.contains(*word)).copied().unwrap_or("model"))
    }

    /// True for a file its header shows is no model of its own: a piece with no window of its own. A declared architecture is additional evidence that the file can stand alone.
    fn refuses_alone(&self, rel: &str, header: &Value) -> bool {
        if !header.get("headerKeys").is_some_and(|keys| keys.is_i64() || keys.is_u64()) {
            return false;
        }
        if Coerce::truthy(header.get("contextLength")) || Coerce::truthy(header.get("sttVariant")) {
            return false;
        }
        if SplitParts::of(rel).is_some_and(|part| part.index > 1) {
            return false;
        }
        let arch = Coerce::text(header.get("architecture"));
        self.app.runners.arch_claimants(ModelArchitecture::Gguf(&arch, header)).is_empty()
    }

    /// A GGUF header's runtime facts: read here for a file on this disk, remembered for one in a library.
    fn header(&self, path: Option<&Path>, rel: &str, size: i64, store: Option<&LibraryStore>) -> Value {
        match (store, path) {
            (None, Some(path)) => ModelHeader::runtime_meta(&ModelHeader::read_cached(self.app, path)),
            (Some(store), _) => self.app.library_meta.lookup(&store.id, rel, size).map_or_else(|| json!({}), Value::Object),
            (None, None) => json!({}),
        }
    }

    /// The section table of a package-declared pack this walk reads from its own disk (`BasaltHeader::sections`). `None` for GGUF,
    /// formats declared only by engine IDs or operator endings, a library's file, or a file that is no such pack.
    fn pack_sections(&self, entry: &Found) -> Option<BTreeMap<String, u64>> {
        if entry.store.is_some()
            || !self.app.runners.package_formats().of_name(&entry.rel).is_some_and(|format| format != WeightFormats::OWN)
        {
            return None;
        }
        BasaltHeader::sections(entry.path.as_deref()?)
    }

    fn kind_of(&self, path: Option<&Path>, rel: &str, size: i64, store: Option<&LibraryStore>) -> Option<&'static str> {
        // A file a table's folder holds is a part of that folder's model and never one of its own (`ModelTables::hold`, #529): a Qwen4
        // build's PLE table is a GGUF, and the build is the row, by the file its runner's field names (`FieldFileRows`, #554).
        if self.tables.hold(rel) {
            return None;
        }
        // A file of a format a package declares (#435) is a model of its own: no name and no header makes it a piece of a GGUF's model.
        if self.formats.of_name(rel).is_some_and(|format| format != WeightFormats::OWN) {
            return Some("model");
        }
        // The name alone names the kinds no header can turn into a row — a model's vocabulary, a tokenizer's or a vocoder's file — and for
        // those the header is never read.
        let named = Self::gguf_kind(rel, "")?;
        if !Self::ROWS.contains(&named) {
            return None;
        }
        let header = self.header(path, rel, size, store);
        if ModelHeader::strata_packed_mtp(&header) {
            return Some("draft");
        }
        let kind = Self::gguf_kind(rel, &Coerce::text(header.get("architecture")))?;
        (!(kind == "model" && self.refuses_alone(rel, &header))).then_some(kind)
    }

    fn found_here(&self, models_dir: &Path) -> Vec<Found> {
        let mut out = Vec::new();
        for path in Walker::ending_in_any(models_dir, &self.formats.endings()) {
            if !path.is_file() {
                continue;
            }
            let Some(rel) = Walker::relative(&path, models_dir) else {
                continue;
            };
            let (size, mtime) = std::fs::metadata(&path).map_or((0, 0), |meta| (meta.size() as i64, meta.mtime()));
            if let Some(kind) = self.kind_of(Some(&path), &rel, size, None) {
                out.push(Found { path: Some(path), rel, kind, size, mtime, store: None });
            }
        }
        out
    }

    fn found_in_libraries(&self, locations: &Locations, local: &BTreeSet<String>) -> Vec<Found> {
        let mut out = Vec::new();
        for (rel, store, file) in locations.library_entries() {
            // A library's files were listed by the formats its child was told then (#435): a format no package declares now is no
            // model here either, as the walk of this disk does not find it.
            if local.contains(rel) || !self.formats.walked(rel) {
                continue;
            }
            // absent-ok: `f.get("size") or 0`: what the look did not get is no size.
            let size = Coerce::whole(file.get("size"));
            if let Some(kind) = self.kind_of(None, rel, size, Some(store)) {
                // absent-ok: as above.
                let mtime = Coerce::whole(file.get("mtime"));
                out.push(Found { path: None, rel: rel.clone(), kind, size, mtime, store: Some(store.clone()) });
            }
        }
        out
    }

    fn where_of(store: Option<&LibraryStore>) -> Map<String, Value> {
        let mut out = Map::new();
        if let Some(store) = store {
            out.insert("store".to_string(), json!({"id": store.id, "name": store.name}));
            out.insert("libraryOnly".to_string(), json!(true));
        }
        out
    }

    fn size_gb(size: i64) -> f64 {
        Coerce::rounded(size as f64 / 1_073_741_824.0, 2)
    }

    /// The rows: models first, with what goes with each, then the projectors and the drafts.
    pub fn rows(&self, config: &BuildFields, locations: &Locations) -> Vec<Value> {
        let models_dir = self.app.models_dir_of(config);
        if !models_dir.exists() && locations.library_entries().next().is_none() {
            return Vec::new();
        }
        let fresh = ModelWatch::of(self.app).freshness_by_path();
        let mut ggufs = self.found_here(&models_dir);
        let local: BTreeSet<String> = ggufs.iter().map(|entry| entry.rel.clone()).collect();
        ggufs.extend(self.found_in_libraries(locations, &local));
        ggufs.sort_by(|left, right| left.rel.split('/').cmp(right.rel.split('/')));
        let sisters = Sisters::of(self, &ggufs);
        let mut models: Vec<(String, Value)> = ggufs
            .iter()
            .filter(|entry| entry.kind == "model")
            .map(|entry| (entry.rel.clone(), self.model_row(entry, &sisters, &fresh)))
            .collect();
        // A model a table names by the file its runner's field names stands among them by that file (#554).
        models.extend(FieldFileRows::new(&models_dir, &fresh).rows(&self.tables));
        models.sort_by(|(left, _), (right, _)| left.split('/').cmp(right.split('/')));
        let mut rows: Vec<Value> = models.into_iter().map(|(_, row)| row).collect();
        for entry in ggufs.iter().filter(|entry| entry.kind != "model") {
            // absent-ok: a file with no time reads as old.
            let mut row = json!({"path": entry.rel, "name": RelPath::name(&entry.rel), "kind": entry.kind, "format": self.formats.of_name(&entry.rel), "size": entry.size, "sizeGb": Self::size_gb(entry.size), "mtime": entry.mtime, "fresh": fresh.get(&entry.rel).cloned().unwrap_or_default()});
            if let Value::Object(fields) = &mut row {
                if entry.kind == "draft" {
                    fields.insert(
                        "ggufMeta".to_string(),
                        self.header(entry.path.as_deref(), &entry.rel, entry.size, entry.store.as_ref()),
                    );
                }
                fields.extend(Self::where_of(entry.store.as_ref()));
            }
            rows.push(row);
        }
        self.app.header_memory.flush();
        rows
    }

    /// `(what a model looks like it does, what its family advises a new llama.cpp build of it)`, by its name and its header; the family
    /// follows.
    fn what_it_does(rel: &str, meta: &Value, has_projector: bool, family: &mut String) -> (&'static str, FamilyAdvice) {
        let lowered = rel.to_lowercase();
        let words: String = lowered
            .chars()
            .map(|letter| if letter.is_ascii_lowercase() || letter.is_ascii_digit() { letter } else { ' ' })
            .collect();
        let tokens: Vec<&str> = words.split_whitespace().collect();
        let hints = |list: &[&str]| tokens.iter().any(|token| list.contains(token));
        // absent-ok: `.get("poolingType", -1)`: a header not read has no pooling.
        let pooling = meta.get("poolingType").and_then(Value::as_i64).unwrap_or(-1);
        if Coerce::truthy(meta.get("sttVariant")) {
            *family = "asr".to_string();
            return ("asr", FamilyAdvice::Nothing);
        }
        if hints(&Self::EMBED_WORDS) || pooling >= 0 {
            *family = "embedding".to_string();
            return (
                "embedding_likely",
                FamilyAdvice::embedding(&tokens.join(" "), pooling, Coerce::i64_or_zero(meta.get("contextLength"))),
            );
        }
        let capability = if has_projector || hints(&Self::VISION_WORDS) { "vision_likely" } else { "text" };
        (capability, FamilyAdvice::Chat(family.clone()))
    }

    /// How many parts of a split model file a start brings, asked of the runners the way a start asks it (`parts_brought`,
    /// fleet/start.rs): the first runner whose model field answers for this file. `None` when no runner has a rule for it —
    /// the count is then the name's own. Issue #213: ISTA-DASLab's set names six parts and brings five (the sixth is the
    /// Engram, named apart); the listing counted the name alone and called the whole set short forever.
    fn runner_parts(&self, rel: &str) -> Option<u32> {
        self.app.runners.all().find_map(|runner| runner.row().model_field.and_then(|field| runner.parts_brought(field, rel)))
    }

    fn mtp_builtin(rel: &str) -> bool {
        let upper = rel.split('/').next().unwrap_or_default().to_uppercase();
        upper.ends_with("-MTP")
            || upper.ends_with("_MTP")
            || upper.ends_with("-MTP-GGUF")
            || upper.ends_with("_MTP-GGUF")
            || ["-MTP-", "_MTP-", "-MTP_", "_MTP_", "-MTP.", "_MTP."].iter().any(|word| upper.contains(word))
    }

    fn model_row(&self, entry: &Found, sisters: &Sisters, fresh: &BTreeMap<String, String>) -> Value {
        let split = SplitParts::of(&entry.rel);
        let whole = split.as_ref().filter(|part| part.index == 1).and_then(|part| sisters.split_files.get(&part.group));
        let total = whole.map_or(entry.size, |parts| parts.values().map(|part| part.bytes).sum());
        let mut family = Self::detect_family(&entry.rel);
        let has_mtp_builtin = Self::mtp_builtin(&entry.rel);
        let mut meta = self.header(entry.path.as_deref(), &entry.rel, entry.size, entry.store.as_ref());
        if let (Some(parts), Some(part)) = (whole, split.as_ref()) {
            Sisters::whole_meta(parts, part.total, &mut meta);
        }
        let compatible: Vec<String> = sisters.merged(&entry.rel, "mmproj").into_iter().take(5).collect();
        let (capability, family_advice) = Self::what_it_does(&entry.rel, &meta, !compatible.is_empty(), &mut family);
        let mut row = Map::new();
        row.insert("path".to_string(), json!(entry.rel));
        row.insert("name".to_string(), json!(RelPath::name(&entry.rel)));
        row.insert("kind".to_string(), json!(entry.kind));
        // Every row says its format (#435): the one its ending is of, which the walk found it by — a word of a package's or GGUF's.
        row.insert("format".to_string(), json!(self.formats.of_name(&entry.rel)));
        // A Basalt pack's sections with their bytes, as its own table says them (issue #504: the machine page lists an assembly's parts).
        // Only a pack read here: a library's pack, read elsewhere, says none, and the page names that as not known.
        if let Some(sections) = self.pack_sections(entry) {
            row.insert("sections".to_string(), json!(sections));
        }
        row.insert("size".to_string(), json!(total));
        row.insert("sizeGb".to_string(), json!(Self::size_gb(total)));
        if let (Some(whole), Some(part)) = (whole, split.as_ref()) {
            // The count the build is whole at: the runner's rule where one answers, else the name's; found counts the parts the rule brings.
            let expected = self.runner_parts(&entry.rel).map_or(part.total, i64::from);
            row.insert("parts".to_string(), json!(expected));
            row.insert("partsFound".to_string(), json!(whole.keys().filter(|index| **index <= expected).count()));
            let files: Vec<Value> = whole
                .iter()
                .filter(|(index, _)| (1..=expected).contains(index))
                .map(|(index, file)| file.words(*index, &meta))
                .collect();
            row.insert("splitParts".to_string(), json!(files));
        }
        row.insert("mtime".to_string(), json!(entry.mtime));
        // absent-ok: a file with no time reads as old.
        row.insert("fresh".to_string(), json!(fresh.get(&entry.rel).cloned().unwrap_or_default()));
        row.insert("capability".to_string(), json!(capability));
        row.insert("compatibleMmprojs".to_string(), json!(compatible));
        // absent-ok: no projector fits: the row shows none.
        row.insert("suggestedMmproj".to_string(), json!(compatible.first().cloned().unwrap_or_default()));
        row.extend(sisters.draft_fields(&entry.rel, &Coerce::text(meta.get("architecture"))));
        row.insert("hasMtpBuiltin".to_string(), json!(has_mtp_builtin));
        row.insert("detectedFamily".to_string(), json!(family));
        let drafts = has_mtp_builtin || !Coerce::stripped(row.get("suggestedDraft")).is_empty();
        row.insert("advice".to_string(), json!(ModelAdvice::words(&entry.rel, &family_advice, drafts)));
        row.insert("ggufMeta".to_string(), meta);
        row.extend(Self::where_of(entry.store.as_ref()));
        Value::Object(row)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
