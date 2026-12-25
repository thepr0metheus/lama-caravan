//! The bounded metadata section of Basalt v2 packs. We read the format, never guess the architecture from its name.

use super::part_index::PartIndex;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// What a `BASALTMF` table says: the `meta` entry's `gguf_kv` object, and every named section of the
/// pack with the bytes the table itself carries. The byte counts are the pack's own words — a RAM need
/// reads them instead of rebuilding weights from a quant or a file name (issue #203).
pub struct BasaltPack {
    /// The placement rule's words: the architecture and its widths, in the keys the pack names them by.
    pub gguf_kv: Map<String, Value>,
    /// The section table, name to bytes. Ordered, so two readers of one pack name one figure.
    pub sections: BTreeMap<String, u64>,
}

/// Reader of the published BASALTMF v2 table, its sections, and `meta.gguf_kv`.
pub struct BasaltHeader;

impl BasaltHeader {
    /// The mark a pack starts with: what tells its header's reader apart (`ModelHeader::read`), whatever the file is named.
    pub const MARK: &'static [u8] = b"BASALTMF";

    /// The bytes of a section name: what stands before the terminating NUL, inside the entry's first
    /// 64 bytes — beyond them stand the offset and the length, so a name that fills the field is not a
    /// name. `None` for an entry this reader cannot name.
    fn name(entry: &[u8]) -> Option<&str> {
        let end = entry.get(..64)?.iter().position(|byte| *byte == 0)?;
        let word = std::str::from_utf8(entry.get(..end)?).ok()?;
        (!word.is_empty()).then_some(word)
    }

    fn number(bytes: &[u8]) -> Option<u64> {
        Some(u64::from_le_bytes(bytes.try_into().ok()?))
    }

    /// The whole table at one pass: the `meta` entry's `gguf_kv`, and the sections beside it. The entry
    /// bounds guard every read, named or not: an offset past the stated size fails the pack whole, as
    /// it did before the sections began to be read — this reader is never read blind.
    fn pack(path: &Path) -> Option<BasaltPack> {
        Self::from_file(std::fs::File::open(path).ok()?, None)
    }

    pub(super) fn from_file(mut file: std::fs::File, mut index: Option<&mut PartIndex>) -> Option<BasaltPack> {
        let actual = file.metadata().ok()?.len();
        let mut header = [0u8; 65536];
        file.read_exact(&mut header).ok()?;
        if &header[..8] != Self::MARK || header[8..12] != 2u32.to_le_bytes() {
            return None;
        }
        let count = u32::from_le_bytes(header[12..16].try_into().ok()?) as usize;
        let size = Self::number(&header[16..24])?;
        if size > actual || size < 65536 || count > (65536 - 64) / 128 {
            return None;
        }
        let mut meta = None;
        let mut sections = BTreeMap::new();
        for entry in header.get(64..64 + count * 128)?.as_chunks::<128>().0 {
            let offset = Self::number(&entry[64..72])?;
            let length = Self::number(&entry[72..80])?;
            if offset < 65536 || offset.checked_add(length)? > size {
                return None;
            }
            if let Some(index) = index.as_deref_mut() {
                index.section(Self::name(entry)?.to_string(), offset, length)?;
            }
            // An entry this reader cannot name stays out of the table: nothing can ask it by a name that does not
            // read, and its bytes belong to no part. Two entries of one name contradict each other, so they fail the pack.
            if let Some(word) = Self::name(entry) {
                if sections.insert(word.to_string(), length).is_some() {
                    return None;
                }
                if word == "meta" {
                    if meta.is_some() || length > 16 * 1024 * 1024 {
                        return None;
                    }
                    meta = Some((offset, length));
                }
            }
        }
        let (offset, length) = meta?;
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut raw = vec![0u8; length as usize];
        file.read_exact(&mut raw).ok()?;
        let parsed: Value = serde_json::from_slice(&raw).ok()?;
        Some(BasaltPack { gguf_kv: parsed.get("gguf_kv")?.as_object()?.clone(), sections })
    }

    /// No readable metadata is an empty map, as with an unreadable GGUF. The row still says its format: the ending its package declares.
    pub fn read(path: &Path) -> Map<String, Value> {
        // absent-ok: unreadable metadata has no facts; the format remains explicitly named on the listing row.
        Self::pack(path).map_or_else(Map::new, |pack| pack.gguf_kv)
    }

    /// The section table of a pack the reader reads: name to bytes, as the table carries them. `None`
    /// is the pack saying nothing — the same failure the metadata answers with an empty map.
    pub fn sections(path: &Path) -> Option<BTreeMap<String, u64>> {
        Self::pack(path).map(|pack| pack.sections)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{basalt_pack, basalt_pack_at};
    use serde_json::json;

    #[test]
    fn section_offsets_are_bounded_and_truncation_never_names_a_model() {
        let folder = crate::tests::TestFolder::new("basalt-header");
        let path = folder.path.join("pack.basalt");
        let meta = br#"{"gguf_kv":{"general.architecture":"qwen4exp","qwen4exp.context_length":262144}}"#;
        let mut data = vec![0u8; 65536];
        data[..8].copy_from_slice(b"BASALTMF");
        data[8..12].copy_from_slice(&2u32.to_le_bytes());
        data[12..16].copy_from_slice(&1u32.to_le_bytes());
        data[16..24].copy_from_slice(&(65536u64 + meta.len() as u64).to_le_bytes());
        data[64..68].copy_from_slice(b"meta");
        data[128..136].copy_from_slice(&65536u64.to_le_bytes());
        data[136..144].copy_from_slice(&(meta.len() as u64).to_le_bytes());
        data.extend(meta);
        std::fs::write(&path, &data).unwrap();
        assert_eq!(BasaltHeader::read(&path)["general.architecture"], json!("qwen4exp"));
        let app = crate::tests::TestApp::over(&folder.path, &[]);
        assert_eq!(super::super::headers::ModelHeader::of_path(&app, &path)["contextLength"], json!(262144));
        data.pop();
        std::fs::write(&path, &data).unwrap();
        assert!(BasaltHeader::read(&path).is_empty());
        data[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        std::fs::write(&path, &data).unwrap();
        assert!(BasaltHeader::read(&path).is_empty());
    }

    /// The table carries the sizes, so a reader weighs a pack by its own bytes and not by its name
    /// (issue #203): the sections come out beside the metadata, under the same bounds.
    #[test]
    fn the_table_hands_over_its_sections_with_their_bytes_and_bounds() {
        let folder = crate::tests::TestFolder::new("basalt-sections");
        let path = folder.path.join("pack.basalt");
        let kv = json!({"general.architecture": "qwen4exp", "qwen4exp.block_count": 48});
        std::fs::write(&path, basalt_pack(&kv, &[("dense", 1000), ("experts", 500), ("tokenizer/merged", 250)])).unwrap();
        let sections = BasaltHeader::sections(&path).unwrap();
        assert_eq!(sections["dense"], 1000);
        assert_eq!(sections["experts"], 500);
        assert_eq!(sections["tokenizer/merged"], 250);
        assert_eq!(
            sections["meta"],
            serde_json::to_vec(&json!({"gguf_kv": kv})).unwrap().len() as u64,
            "the metadata entry is a section of the table like any other, and says its own length"
        );
        assert_eq!(sections.len(), 4);
        assert_eq!(BasaltHeader::read(&path)["qwen4exp.block_count"], json!(48), "the metadata comes with it, unchanged");
        // A pack of a real's size reads the same: the table, the metadata where its entry points, holes between,
        // and no reading of a byte in the holes — 50 GiB of experts cost a sparse file nothing.
        let big = folder.path.join("big.basalt");
        basalt_pack_at(
            &big,
            &kv,
            &[
                ("dense", 1_485_688_320),
                ("dense.index", 93_449),
                ("experts", 50_292_326_400),
                ("experts.layout", 1_449),
                ("gguf", 58_924_268_544),
                ("mtp/dense", 116_099_072),
                ("mtp/experts", 707_788_800),
                ("mtp/draft_vocab", 425_196),
                ("vision/mmproj", 907_543_008),
                ("vision/text_vocab", 10_946_560),
                ("hc8", 712_920_832),
                ("tokenizer/merged", 9_500_000),
            ],
        );
        let big_sections = BasaltHeader::sections(&big);
        assert_eq!(
            big_sections.as_ref().map(|sections| sections.len()),
            Some(13),
            "every named entry of a real pack's table reads"
        );
        assert_eq!(big_sections.unwrap()["experts"], 50_292_326_400, "the bytes as the table states them");
        // Two entries of one name contradict each other; the pack says nothing rather than one of them.
        std::fs::write(&path, basalt_pack(&kv, &[("dense", 10), ("dense", 20)])).unwrap();
        assert!(BasaltHeader::sections(&path).is_none(), "negative: a name said twice");
        assert!(BasaltHeader::read(&path).is_empty(), "and no metadata is drawn from a table that contradicts itself");
    }
}
