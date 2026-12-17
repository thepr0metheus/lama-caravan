//! Companions and split measurements owned by one model walk.

use super::*;
use crate::common::draft::DraftPairing;
use rules::PartSizes;

/// What goes with what in one walk: the sizes of the parts of each split file, the projectors and drafts of each folder, and the drafts by architecture.
pub(super) struct Sisters {
    pub(super) split_files: BTreeMap<(String, String, String), BTreeMap<i64, SplitFile>>,
    companions: BTreeMap<String, (Vec<String>, Vec<String>)>,
    pairing: DraftPairing,
    packed_mtp: DraftPairing,
    packed_by_folder: BTreeMap<String, Vec<String>>,
}

/// A file in a split GGUF, with the tensor classes its header could weigh.
pub(super) struct SplitFile {
    pub(super) bytes: i64,
    header: Value,
}

impl SplitFile {
    pub(super) fn words(&self, index: i64, whole: &Value) -> Value {
        let mut row = json!({"index": index, "bytes": self.bytes});
        for role in PartSizes::GGUF {
            // A known total proves all sisters were scanned and at least one matched.
            let size =
                PartSizes::read(&self.header, role).and_then(Value::as_u64).or_else(|| PartSizes::read(whole, role).map(|_| 0));
            PartSizes::set(&mut row, role, size);
        }
        row
    }
}

impl Sisters {
    pub(super) fn of(listing: &ModelListing<'_>, ggufs: &[Found]) -> Self {
        let mut this = Self {
            split_files: BTreeMap::new(),
            companions: BTreeMap::new(),
            pairing: DraftPairing::default(),
            packed_mtp: DraftPairing::default(),
            packed_by_folder: BTreeMap::new(),
        };
        for entry in ggufs {
            if entry.kind == "model" {
                if let Some(part) = SplitParts::of(&entry.rel) {
                    this.split_files.entry(part.group).or_default().insert(part.index, Self::split_file(listing, entry));
                }
                continue;
            }
            let parent = RelPath::parent(&entry.rel);
            if entry.kind == "mmproj" {
                this.companions.entry(parent).or_default().0.push(entry.rel.clone());
                continue;
            }
            let header = listing.header(entry.path.as_deref(), &entry.rel, entry.size, entry.store.as_ref());
            let architecture = Coerce::text(header.get("architecture"));
            if ModelHeader::strata_packed_mtp(&header) {
                this.packed_mtp.add(json!(entry.rel), &architecture);
                this.packed_by_folder.entry(parent.clone()).or_default().push(entry.rel.clone());
            }
            // Other runners still pair by their original sidecar vocabulary.
            if !DraftFile::new(&entry.rel).sidecar_type().is_empty() {
                this.companions.entry(parent).or_default().1.push(entry.rel.clone());
                this.pairing.add(json!(entry.rel), &architecture);
            }
        }
        this
    }

    /// The tensor sizes in one file of a split model, using the header the walk already read.
    fn split_file(listing: &ModelListing<'_>, entry: &Found) -> SplitFile {
        let header = listing.header(entry.path.as_deref(), &entry.rel, entry.size, entry.store.as_ref());
        SplitFile { bytes: entry.size, header }
    }

    /// Sum only complete measurements, including remote files.
    pub(super) fn whole_meta(parts: &BTreeMap<i64, SplitFile>, total: i64, meta: &mut Value) {
        PartSizes::combine(meta, (1..=total).map(|i| parts.get(&i).map(|file| &file.header)));
    }

    /// The companions of a model: its own folder's first, then `default/`, then its other quant folders', each once.
    pub(super) fn merged(&self, rel: &str, kind: &str) -> Vec<String> {
        Self::in_folders(rel, &self.companions, |(mmprojs, drafts)| if kind == "mmproj" { mmprojs } else { drafts })
    }

    /// The picker lists for drafts. Keep the legacy limit on the shared list.
    pub(super) fn draft_fields(&self, rel: &str, architecture: &str) -> Map<String, Value> {
        let by_folder = self.merged(rel, "draft");
        let by_arch = self.pairing.of(architecture);
        let others = by_arch.iter().filter_map(Value::as_str).filter(|draft| !by_folder.iter().any(|said| said == draft));
        let drafts: Vec<&str> = by_folder.iter().map(String::as_str).chain(others).take(5).collect();
        let strata = self.strata_drafts(rel, architecture);
        let mut fields = Map::new();
        fields.insert("compatibleDrafts".to_string(), json!(drafts));
        // absent-ok: the shared picker expects an empty suggestion when there is no match.
        fields.insert("suggestedDraft".to_string(), json!(drafts.first().copied().unwrap_or_default()));
        if !strata.is_empty() {
            fields.insert("compatibleStrataDrafts".to_string(), json!(strata));
        }
        fields
    }

    /// Strata uses the same order, after both format and architecture have matched.
    fn strata_drafts(&self, rel: &str, architecture: &str) -> Vec<Value> {
        let by_arch = self.packed_mtp.of(architecture);
        if by_arch.is_empty() {
            return by_arch;
        }
        let mut drafts: Vec<Value> = Self::in_folders(rel, &self.packed_by_folder, |paths| paths)
            .into_iter()
            .map(Value::String)
            .filter(|path| by_arch.contains(path))
            .collect();
        for path in by_arch {
            if !drafts.contains(&path) {
                drafts.push(path);
            }
        }
        drafts
    }

    fn in_folders<R>(rel: &str, folders: &BTreeMap<String, R>, files: impl Fn(&R) -> &[String]) -> Vec<String> {
        let parent = RelPath::parent(rel);
        let quant_root = RelPath::parent(&parent);
        let default_sibling = RelPath::sibling(&parent, "default");
        let others = folders
            .keys()
            .filter(|folder| **folder != parent && **folder != default_sibling && RelPath::parent(folder) == quant_root);
        let groups = [&parent, &default_sibling].into_iter().chain(others);
        let mut out = Vec::new();
        for group in groups {
            if let Some(group) = folders.get(group) {
                for file in files(group) {
                    if !out.contains(file) {
                        out.push(file.clone());
                    }
                }
            }
        }
        out
    }
}
