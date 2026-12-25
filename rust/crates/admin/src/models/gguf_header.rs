//! What a GGUF file's header says. Only the wanted facts are kept, and as little of the file is read as the format lets.

mod index;
mod layout;
mod types;
use super::part_index::PartIndex;
use serde_json::{Map, Value, json};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Why a header could not be read: a file that ends early, or a header past any header's length. Either way the file says nothing.
#[derive(Debug)]
struct NoHeader;

/// One reading of a file.
pub struct GgufHeader {
    file: File,
    buf: Vec<u8>,
}

impl GgufHeader {
    /// The mark a GGUF file starts with: what tells its header's reader apart (`ModelHeader::read`), whatever the file is named.
    pub const MARK: &'static [u8] = b"GGUF";
    const STRING: u32 = 8;
    const ARRAY: u32 = 9;
    const WANTED: [&'static str; 3] = ["general.architecture", "stt.variant", "general.languages"];
    const SUFFIXES: [&'static str; 17] = [
        "block_count",
        "block_size",
        "context_length",
        "embedding_length",
        "attention.head_count",
        "attention.head_count_kv",
        "attention.key_length",
        "attention.value_length",
        "attention.sliding_window",
        "attention.sliding_window_pattern",
        "attention.key_length_swa",
        "attention.value_length_swa",
        "attention.shared_kv_layers",
        "full_attention_interval",
        "attention.recurrent_layers",
        "pooling_type",
        "expert_count",
    ];
    const KEPT: u64 = 32;
    const PER_LAYER: [&'static str; 4] =
        ["attention.head_count", "attention.head_count_kv", "attention.sliding_window_pattern", "attention.recurrent_layers"];
    const LAYERS: u64 = 1024;
    /// Small role summaries, never the directory itself.
    pub const PART_SIZES: &'static str = "caravan.part_sizes";
    /// How many keys the header has, once it was read to its end.
    pub const KEYS: &'static str = "caravan.keys";
    /// Whether the tensors the header lists lie within the file (issue #155: a file that will not load was offered to start): false for a
    /// file cut short — a tensor that starts or ends past its end, as a download that stopped leaves it — true when every tensor is of a
    /// kind this reader sizes (`tensor_bytes`) and lies within it. Not said when one is of a kind it does not size and none lies past the
    /// end, nor when the list was not read: such a file was not checked, and is never told as whole.
    pub const FITS: &'static str = "caravan.fits";
    /// The two tensors required by Strata's launcher (strata_launch.py, DRAFT_EXPERTS, issue #250).
    const STRATA_MTP_EXPERTS: [&'static str; 2] = ["mtp.layers.0.mlp.experts.gate_up_proj", "mtp.layers.0.mlp.experts.down_proj"];
    /// Present only when both packed MTP tensor names were read.
    pub const STRATA_PACKED_MTP: &'static str = "caravan.strata_packed_mtp";
    /// The format of the facts both header memories keep. Version 10 conflated a missing match and a measured zero.
    pub const FACTS_FORMAT: i64 = 11;
    const TENSORS: u64 = 1 << 16;
    const ALIGNMENT: u64 = 32;
    const BLOCK: usize = 4 << 20;
    const LIMIT: u64 = 256 << 20;
    const LIMIT_KEYS: u64 = 256;

    /// The wanted facts of the file's header; none for a file that says none.
    pub fn read(path: &Path) -> Map<String, Value> {
        let Ok(file) = File::open(path) else {
            return Map::new();
        };
        // absent-ok: a file that is no GGUF, or ends early, says nothing: `{}` is what its readers take for that.
        Self { file, buf: Vec::new() }.facts(None).map(|(facts, _)| facts).unwrap_or_default()
    }

    /// Whether the file proves that it is all there: its list reads by the strict rule, and its tensors fill the file (`Tensors::fill`). `FITS` says less, that
    /// each lies within the file: so do two that share one place, and a list of zeros. By this word the last copy of a model may go (#763).
    pub fn is_whole(file: &File) -> bool {
        let read = file.try_clone().ok().and_then(|file| Self { file, buf: Vec::new() }.listed(true).ok());
        let laid = read.and_then(|said| said.tensors.zip(said.layout.alignment().ok()));
        laid.is_some_and(|(tensors, alignment)| tensors.fill(alignment))
    }

    fn wanted(key: &str) -> bool {
        Self::WANTED.contains(&key) || Self::SUFFIXES.iter().any(|suffix| key.ends_with(suffix))
    }

    fn ensure(&mut self, end: u64) -> Result<(), NoHeader> {
        if end > Self::LIMIT {
            return Err(NoHeader);
        }
        let end = end as usize;
        while self.buf.len() < end {
            let mut chunk = vec![0u8; (end - self.buf.len()).max(Self::BLOCK)];
            let read = self.file.read(&mut chunk).map_err(|_| NoHeader)?;
            if read == 0 {
                return Err(NoHeader);
            }
            self.buf.extend_from_slice(chunk.get(..read).ok_or(NoHeader)?);
        }
        Ok(())
    }

    fn take(&mut self, pos: u64, size: u64) -> Result<&[u8], NoHeader> {
        self.ensure(pos + size)?;
        self.buf.get(pos as usize..(pos + size) as usize).ok_or(NoHeader)
    }

    fn u32_at(&mut self, pos: u64) -> Result<u32, NoHeader> {
        let bytes: [u8; 4] = self.take(pos, 4)?.try_into().map_err(|_| NoHeader)?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn u64_at(&mut self, pos: u64) -> Result<u64, NoHeader> {
        let bytes: [u8; 8] = self.take(pos, 8)?.try_into().map_err(|_| NoHeader)?;
        Ok(u64::from_le_bytes(bytes))
    }

    fn string_at(&mut self, pos: u64) -> Result<(String, u64), NoHeader> {
        let length = self.u64_at(pos)?;
        let end = (pos + 8).checked_add(length).ok_or(NoHeader)?;
        let text = String::from_utf8_lossy(self.take(pos + 8, length)?).into_owned();
        Ok((text, end))
    }

    /// The size of a number of this type; none for a type that is no number.
    fn number_size(code: u32) -> Option<u64> {
        match code {
            0 | 1 | 7 => Some(1),
            2 | 3 => Some(2),
            4..=6 => Some(4),
            10..=12 => Some(8),
            _ => None,
        }
    }

    fn number(&mut self, code: u32, pos: u64) -> Result<Value, NoHeader> {
        let size = Self::number_size(code).ok_or(NoHeader)?;
        let bytes = self.take(pos, size)?;
        // absent-ok: past the end reads as zero: the length check refuses it next.
        let at = |index: usize| bytes.get(index).copied().unwrap_or_default();
        let wide = |count: usize| (0..count).rev().fold(0u64, |held, index| (held << 8) | u64::from(at(index)));
        Ok(match code {
            0 => json!(at(0)),
            1 => json!(at(0) as i8),
            2 => json!(wide(2) as u16),
            3 => json!(wide(2) as u16 as i16),
            4 => json!(wide(4) as u32),
            5 => json!(wide(4) as u32 as i32),
            6 => json!(f64::from(f32::from_bits(wide(4) as u32))),
            7 => json!(at(0) != 0),
            10 => json!(wide(8)),
            11 => json!(wide(8) as i64),
            _ => json!(f64::from_bits(wide(8))),
        })
    }

    fn value_at(&mut self, code: u32, pos: u64, kept: u64) -> Result<(Value, u64), NoHeader> {
        if code == Self::STRING {
            let (text, end) = self.string_at(pos)?;
            return Ok((json!(text), end));
        }
        if code == Self::ARRAY {
            let item = self.u32_at(pos)?;
            let length = self.u64_at(pos + 4)?;
            let mut at = pos + 12;
            let mut values = Vec::new();
            for _ in 0..length.min(kept) {
                let (value, end) = self.value_at(item, at, Self::KEPT)?;
                values.push(value);
                at = end;
            }
            let end = self.skip_items(item, at, length - values.len() as u64)?;
            return Ok((Value::Array(values), end));
        }
        match Self::number_size(code) {
            Some(size) => Ok((self.number(code, pos)?, pos + size)),
            None => Ok((Value::Null, pos)),
        }
    }

    fn skip_at(&mut self, code: u32, pos: u64) -> Result<u64, NoHeader> {
        if code == Self::STRING {
            return Ok(pos + 8 + self.u64_at(pos)?);
        }
        if code == Self::ARRAY {
            let item = self.u32_at(pos)?;
            let length = self.u64_at(pos + 4)?;
            return self.skip_items(item, pos + 12, length);
        }
        // absent-ok: a kind of no fixed size was handled above.
        Ok(pos + Self::number_size(code).unwrap_or_default())
    }

    fn skip_items(&mut self, item: u32, pos: u64, count: u64) -> Result<u64, NoHeader> {
        if count == 0 {
            return Ok(pos);
        }
        if let Some(size) = Self::number_size(item) {
            return pos.checked_add(count.checked_mul(size).ok_or(NoHeader)?).ok_or(NoHeader);
        }
        if item == Self::STRING || item == Self::ARRAY {
            let mut at = pos;
            for _ in 0..count {
                at = self.skip_at(item, at)?;
            }
            return Ok(at);
        }
        Ok(pos)
    }

    /// What the header says. `strict`: a header the format does not allow is none.
    fn listed(&mut self, strict: bool) -> Result<Listed, NoHeader> {
        self.ensure(24).map_err(|_| NoHeader)?;
        if self.buf.get(..Self::MARK.len()) != Some(Self::MARK) || self.u32_at(4)? < 2 {
            return Err(NoHeader);
        }
        let pairs = self.u64_at(16)?;
        if strict && (pairs > Self::LIMIT_KEYS || self.u32_at(4)? > 3) {
            return Err(NoHeader);
        }
        let mut meta = Map::new();
        let mut layout = layout::Layout::default();
        let mut pos = 24;
        for _ in 0..pairs.min(Self::LIMIT_KEYS) {
            let (key, after_key) = self.string_at(pos)?;
            let code = self.u32_at(after_key)?;
            pos = after_key + 4;
            if layout.read(self, &key, code, pos, strict)? {
                pos = self.skip_at(code, pos)?;
            } else if Self::wanted(&key) {
                let kept = if Self::PER_LAYER.iter().any(|suffix| key.ends_with(suffix)) { Self::LAYERS } else { Self::KEPT };
                let (value, end) = self.value_at(code, pos, kept)?;
                meta.insert(key, value);
                pos = end;
            } else {
                pos = self.skip_at(code, pos)?;
            }
        }
        self.ensure(pos)?;
        if pairs > Self::LIMIT_KEYS {
            return Ok(Listed { meta, layout, tensors: None });
        }
        meta.insert(Self::KEYS.to_string(), json!(pairs));
        let count = self.u64_at(8)?;
        let tensors = self.tensors(pos, count, strict, layout.alignment()?)?;
        Ok(Listed { meta, layout, tensors })
    }

    fn facts(&mut self, index: Option<&mut PartIndex>) -> Result<(Map<String, Value>, layout::Layout), NoHeader> {
        let Listed { mut meta, layout, tensors } = self.listed(index.is_some())?;
        if tensors.as_ref().is_some_and(|tensors| tensors.strata_mtp) {
            meta.insert(Self::STRATA_PACKED_MTP.to_string(), json!(true));
        }
        if let Some(fits) = Self::fits(&tensors) {
            meta.insert(Self::FITS.to_string(), json!(fits));
        }
        if let Some(index) = index {
            Self::index_tensors(tensors, index)?;
        } else if let Some(sizes) = Self::scan_sizes(tensors) {
            meta.insert(Self::PART_SIZES.to_string(), sizes);
        }
        Ok((meta, layout))
    }

    /// The list of `count` tensors from `pos`, as the header lists them, beside the bytes of data the file holds after the list; none when
    /// the list is longer than this reader reads.
    fn tensors(&mut self, pos: u64, count: u64, keep_names: bool, alignment: u64) -> Result<Option<Tensors>, NoHeader> {
        if count > Self::TENSORS {
            return Ok(None);
        }
        let mut list = Vec::with_capacity(count as usize);
        let mut strata_mtp = [false; Self::STRATA_MTP_EXPERTS.len()];
        let mut at = pos;
        let mut remaining = PartIndex::MAX_NAMES as u64;
        for _ in 0..count {
            let length = self.u64_at(at)?;
            let retain = length <= PartIndex::MAX_NAME as u64 && length <= remaining;
            if retain {
                remaining -= length;
            } else if keep_names {
                return Err(NoHeader);
            }
            let (name, end) = self.string_at(at)?;
            for (found, expert) in strata_mtp.iter_mut().zip(Self::STRATA_MTP_EXPERTS) {
                *found |= expert == name;
            }
            let (bytes, offset, next) = self.tensor_shape(end, keep_names)?;
            if keep_names && !offset.is_multiple_of(alignment) {
                return Err(NoHeader);
            }
            at = next;
            list.push(Tensor { offset, bytes, name: retain.then_some(name) });
        }
        let size = self.file.seek(SeekFrom::End(0)).map_err(|_| NoHeader)?;
        let start = at.div_ceil(alignment).checked_mul(alignment).ok_or(NoHeader)?;
        if keep_names && count > 0 && size < start {
            return Err(NoHeader);
        }
        Ok(Some(Tensors { list, data: size.saturating_sub(start), strata_mtp: strata_mtp.into_iter().all(|found| found) }))
    }

    /// Whether the tensors lie within the file (`FITS`): false once one lies past the end of the data — a tensor of a sized kind that
    /// ends past it, or one of any kind that starts at it or past it; true when every one is sized and within it; none when the list was
    /// not read, or one is of a kind this reader does not size and none lies past the end.
    fn fits(tensors: &Option<Tensors>) -> Option<bool> {
        let tensors = tensors.as_ref()?;
        let past = |tensor: &Tensor| match tensor.bytes {
            Some(bytes) => tensor.offset.checked_add(bytes).is_none_or(|end| end > tensors.data),
            None => tensor.offset >= tensors.data,
        };
        if tensors.list.iter().any(past) {
            return Some(false);
        }
        tensors.list.iter().all(|tensor| tensor.bytes.is_some()).then_some(true)
    }
}

/// One bounded directory entry, with its size when the element type is known.
struct Tensor {
    name: Option<String>,
    offset: u64,
    bytes: Option<u64>,
}

/// What a header says.
struct Listed {
    /// The wanted keys, and what is counted of the header itself.
    meta: Map<String, Value>,
    /// The keys of the format itself.
    layout: layout::Layout,
    /// `None`: there are more keys or tensors than this reader reads.
    tensors: Option<Tensors>,
}

/// The tensors of a header and the bytes of data the file holds after the list.
struct Tensors {
    list: Vec<Tensor>,
    data: u64,
    strata_mtp: bool,
}

impl Tensors {
    /// Whether the data are these tensors and nothing else, as llama.cpp's own reader has them: in the order of the list, the first where the data begin and
    /// each other at the next aligned place after the one before. The file ends with the last one, or with what fills it up to the next such place.
    fn fill(&self, alignment: u64) -> bool {
        let end = self.list.iter().try_fold((0, 0), |(_, next), tensor| {
            let end = tensor.offset.checked_add(tensor.bytes?)?;
            (tensor.offset == next).then_some((end, end.checked_next_multiple_of(alignment)?))
        });
        !self.list.is_empty() && end.is_some_and(|(end, filled)| [end, filled].contains(&self.data))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    struct Writer(Vec<u8>);

    impl Writer {
        fn u32(&mut self, value: u32) {
            self.0.extend_from_slice(&value.to_le_bytes());
        }

        fn u64(&mut self, value: u64) {
            self.0.extend_from_slice(&value.to_le_bytes());
        }

        fn text(&mut self, value: &str) {
            self.u64(value.len() as u64);
            self.0.extend_from_slice(value.as_bytes());
        }
    }

    #[test]
    fn the_wanted_keys_and_the_experts_are_read() {
        let mut out = Writer(b"GGUF".to_vec());
        out.u32(3);
        out.u64(2);
        out.u64(5);
        out.text("general.architecture");
        out.u32(8);
        out.text("qwen3");
        out.text("qwen3.context_length");
        out.u32(4);
        out.u32(4096);
        out.text("other.thing");
        out.u32(9);
        out.u32(8);
        out.u64(2);
        out.text("a");
        out.text("b");
        out.text("qwen3.attention.head_count");
        out.u32(9);
        out.u32(5);
        out.u64(2);
        out.u32(7);
        out.u32(9);
        out.text("qwen3.rope.scale");
        out.u32(6);
        out.0.extend_from_slice(&1.5f32.to_le_bytes());
        for (name, offset) in [("blk.0.ffn_up_exps", 0u64), ("blk.0.other", 100)] {
            out.text(name);
            out.u32(1);
            out.u64(10);
            out.u32(0);
            out.u64(offset);
        }
        let length = out.0.len() as u64;
        let total = length.div_ceil(32) * 32 + 300;
        out.0.resize(total as usize, 0);
        let path = std::env::temp_dir().join(format!("gguf-{}.gguf", std::process::id()));
        std::fs::write(&path, &out.0).unwrap();
        let meta = GgufHeader::read(&path);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(meta.get("general.architecture"), Some(&json!("qwen3")));
        assert_eq!(meta.get("qwen3.context_length"), Some(&json!(4096)));
        assert_eq!(meta.get("qwen3.attention.head_count"), Some(&json!([7, 9])));
        assert!(meta.get("other.thing").is_none());
        assert_eq!(meta.get(GgufHeader::KEYS), Some(&json!(5)));
        assert_eq!(meta[GgufHeader::PART_SIZES], json!({"expert-layers-in-ram":100, "lazy-mode":null}));
        assert_eq!(meta.get(GgufHeader::FITS), Some(&json!(true)), "two tensors of 40 bytes in 300 bytes of data");
    }

    /// A file of `tensors` (name, ggml type, values, offset) and `data` bytes after their list, laid by `alignment` where the file is to say one.
    fn file_of(alignment: Option<u32>, tensors: &[(&str, u32, u64, u64)], data: u64) -> Vec<u8> {
        let mut out = Writer(b"GGUF".to_vec());
        out.u32(3);
        out.u64(tensors.len() as u64);
        out.u64(1 + u64::from(alignment.is_some()));
        out.text("general.architecture");
        out.u32(8);
        out.text("llama");
        if let Some(alignment) = alignment {
            out.text("general.alignment");
            out.u32(4);
            out.u32(alignment);
        }
        for (name, code, values, offset) in tensors {
            out.text(name);
            out.u32(2);
            out.u64(*values / 4);
            out.u64(4);
            out.u32(*code);
            out.u64(*offset);
        }
        let start = out.0.len().next_multiple_of(alignment.map_or(32, |alignment| alignment as usize));
        out.0.resize(start + data as usize, 0);
        out.0
    }

    /// What the reader says of such a file.
    fn fits_of(label: &str, tensors: &[(&str, u32, u64, u64)], data: u64) -> Map<String, Value> {
        let path = std::env::temp_dir().join(format!("gguf-fits-{label}-{}.gguf", std::process::id()));
        std::fs::write(&path, file_of(None, tensors, data)).unwrap();
        let meta = GgufHeader::read(&path);
        std::fs::remove_file(&path).unwrap();
        meta
    }

    #[test]
    fn scan_measures_roles_from_masks() {
        let tensors = [
            ("blk.1.ffn_gate_up_chexps.weight", 0, 4, 0),
            ("blk.2.ffn_gate_shexp.weight", 0, 4, 64),
            ("per_layer_token_embd.weight", 0, 4, 96),
        ];
        let meta = fits_of("roles", &tensors, 128);
        assert_eq!(meta["caravan.part_sizes"]["expert-layers-in-ram"], 64);
        assert_eq!(meta["caravan.part_sizes"]["lazy-mode"], 32);
        assert!(!fits_of("short-roles", &tensors, 97).contains_key("caravan.part_sizes"));
    }

    #[test]
    fn the_table_of_n_grams_is_weighed_by_its_name_alone() {
        // Issue #502: the table llama.cpp reads lazily, from its start to the next tensor; a tensor that only holds its words in its
        // name is not it.
        let table = ("per_layer_token_embd.weight", 0, 4, 64);
        let other = ("blk.0.per_layer_token_embd_proj.weight", 0, 4, 0);
        let meta = fits_of("table", &[other, table], 64 + 1000);
        assert_eq!(meta[GgufHeader::PART_SIZES]["lazy-mode"], 1000);
        assert_eq!(fits_of("no-table", &[other], 64)[GgufHeader::PART_SIZES].get("lazy-mode"), Some(&Value::Null));
    }

    #[test]
    fn only_both_packed_mtp_tensors_identify_a_strata_draft() {
        let gate = ("mtp.layers.0.mlp.experts.gate_up_proj", 0, 4, 0);
        let down = ("mtp.layers.0.mlp.experts.down_proj", 0, 4, 32);
        let llama = ("blk.48.nextn.eh_proj.weight", 0, 4, 0);
        let fact =
            |label, tensors: &[(&str, u32, u64, u64)]| fits_of(label, tensors, 48).get("caravan.strata_packed_mtp").cloned();
        assert_eq!(fact("packed", &[gate, down]), Some(json!(true)));
        assert_eq!(fact("half", &[gate]), None);
        assert_eq!(fact("llama-mtp", &[llama]), None);
    }

    #[test]
    fn a_file_cut_short_does_not_fit_and_one_not_sized_is_not_checked() {
        // Issue #155: what the header lists against what the file holds, with no byte of the data read.
        let f16 = ("token_embd.weight", 1, 1024, 0);
        let q4k = ("output.weight", 12, 512, 2048);
        let fits = |label: &str, tensors: &[(&str, u32, u64, u64)], data: u64| {
            fits_of(label, tensors, data).get(GgufHeader::FITS).cloned()
        };
        assert_eq!(
            fits("whole", &[f16, q4k], 2048 + 288),
            Some(json!(true)),
            "F16 2048 bytes, then Q4_K two blocks of 144: every byte there"
        );
        assert_eq!(
            fits("cut-last", &[f16, q4k], 2048 + 287),
            Some(json!(false)),
            "one byte short of the last tensor: a download that stopped"
        );
        assert_eq!(fits("cut-early", &[f16, q4k], 1000), Some(json!(false)), "the last tensor starts past the end");
        assert_eq!(fits("no-data", &[f16], 0), Some(json!(false)), "a header and no data");
        assert_eq!(
            fits("unsized", &[f16, ("x.weight", 99, 4, 2048)], 2048 + 64),
            None,
            "a kind this reader does not size: not checked"
        );
        assert_eq!(
            fits("unsized-past", &[f16, ("x.weight", 99, 4, 4096)], 2048 + 64),
            Some(json!(false)),
            "a tensor of any kind that starts past the end does not fit"
        );
        assert_eq!(fits("none", &[], 0), Some(json!(true)), "no tensor: nothing lies past the end");
        assert_eq!(GgufHeader::tensor_bytes(12, 300), None, "values that make no whole block are no size");
        assert_eq!(
            (GgufHeader::tensor_bytes(8, 64), GgufHeader::tensor_bytes(30, 3)),
            (Some(68), Some(6)),
            "Q8_0 two blocks of 34; BF16 2 bytes a value"
        );
    }

    /// Issue #763: by this word the last copy of a model may go, so it asks for what llama.cpp's own reader asks of a list of tensors. `FITS` says yes to
    /// most of the files told here as not whole.
    #[test]
    fn a_file_is_whole_only_where_its_tensors_fill_it_one_after_another() {
        let folder = crate::tests::TestFolder::new("gguf-whole");
        let at = folder.path.join("model.gguf");
        let is_whole = |bytes: &[u8]| {
            std::fs::write(&at, bytes).unwrap();
            GgufHeader::is_whole(&File::open(&at).unwrap())
        };
        // 1000 numbers of F16 are 2000 bytes, and 2016 is the next aligned place, 2048 by an alignment of 64; four blocks of Q4_K are 576.
        let (first, second) = (("a", 1, 1000, 0), ("b", 1, 1000, 2016));
        for (why, alignment, tensors, data) in [
            ("the last one padded, as llama.cpp and gguf-py write", None, &[first, second][..], 4032),
            ("the last one not padded", None, &[first, second], 4016),
            ("one tensor", None, &[first], 2016),
            ("of two kinds", None, &[("a", 12, 1024, 0), ("b", 1, 1000, 576)], 2592),
            ("by an alignment of its own", Some(64), &[first, ("b", 1, 1000, 2048)], 4096),
        ] {
            assert!(is_whole(&file_of(alignment, tensors, data)), "{why}");
        }
        for (why, alignment, tensors, data) in [
            ("a byte short", None, &[first, second][..], 4015),
            ("a byte more than the last one", None, &[first, second], 4017),
            ("a byte more than its padding", None, &[first, second], 4033),
            ("two of one place", None, &[("a", 0, 1024, 0), ("b", 0, 1024, 0)], 4096),
            ("one that begins within another", None, &[("a", 0, 1024, 0), ("b", 0, 1024, 2048)], 6144),
            ("a place between them that is nobody's", None, &[first, ("b", 1, 1000, 2048)], 4064),
            ("a place before the first that is nobody's", None, &[("a", 1, 1000, 32)], 2048),
            ("by another alignment than it says", Some(64), &[first, second], 4032),
            ("the last one listed first, which llama.cpp refuses", None, &[second, first], 4032),
            ("a kind nobody sizes here", None, &[first, ("b", 99, 1000, 2016)], 4032),
            ("a tensor of nothing", None, &[("a", 1, 0, 0)], 0),
            ("no tensor", None, &[], 0),
        ] {
            assert!(!is_whole(&file_of(alignment, tensors, data)), "{why}");
        }
        let whole = file_of(None, &[first, second], 4032);
        let (list, data) = (whole.len() - 4032 - 91, whole.len() - 4032);
        for cut in 0..=data {
            assert!(!is_whole(&whole[..cut]), "cut at {cut} of {}", whole.len());
        }
        assert!(!is_whole(&[&whole[..list], &vec![0; data - list], &whole[data..]].concat()), "zeros in place of the list");
    }

    #[test]
    fn a_file_that_is_no_gguf_says_nothing() {
        let path = std::env::temp_dir().join(format!("gguf-none-{}.gguf", std::process::id()));
        std::fs::write(&path, b"not a model at all, and long enough").unwrap();
        assert!(GgufHeader::read(&path).is_empty());
        std::fs::write(&path, b"GGUF").unwrap();
        assert!(GgufHeader::read(&path).is_empty());
        std::fs::remove_file(&path).unwrap();
        assert!(GgufHeader::read(&path).is_empty());
    }
}
