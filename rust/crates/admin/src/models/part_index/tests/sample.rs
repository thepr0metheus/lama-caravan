//! Negative cases from the independent review of #659. All files are synthetic.
use super::*;
use std::io::{Seek, SeekFrom, Write};

pub(crate) struct Sample;

impl Sample {
    pub(super) fn gguf(path: &Path, pairs: &[(&str, u32, u32)], dims: &[u64], code: u32, offset: u64, pad: usize, bytes: usize) {
        Self::named(path, "expert", pairs, dims, code, offset, (pad, bytes));
    }

    pub(super) fn shard(path: &Path, name: &str, pairs: &[(&str, u32, u32)]) {
        let mut fields = vec![("general.alignment", 4, 64)];
        fields.extend_from_slice(pairs);
        Self::named(path, name, &fields, &[32], 0, 0, (64, 128));
    }

    fn named(
        path: &Path,
        name: &str,
        pairs: &[(&str, u32, u32)],
        dims: &[u64],
        code: u32,
        offset: u64,
        (pad, bytes): (usize, usize),
    ) {
        let mut out = b"GGUF".to_vec();
        out.extend(3u32.to_le_bytes());
        out.extend(1u64.to_le_bytes());
        out.extend((pairs.len() as u64).to_le_bytes());
        for (key, kind, n) in pairs {
            out.extend((key.len() as u64).to_le_bytes());
            out.extend(key.as_bytes());
            out.extend(kind.to_le_bytes());
            if *kind == 2 {
                out.extend((*n as u16).to_le_bytes());
            } else {
                out.extend(n.to_le_bytes());
            }
        }
        out.extend((name.len() as u64).to_le_bytes());
        out.extend(name.as_bytes());
        out.extend((dims.len() as u32).to_le_bytes());
        for dim in dims {
            out.extend(dim.to_le_bytes());
        }
        out.extend(code.to_le_bytes());
        out.extend(offset.to_le_bytes());
        out.resize(out.len().next_multiple_of(pad) + bytes, 0);
        fs::write(path, out).unwrap();
    }

    pub(super) fn measure(path: &Path) -> Value {
        let source = Source::at(path.parent().unwrap(), path.file_name().unwrap().to_str().unwrap());
        source
            .and_then(|s| s.read())
            .map_or_else(|| json!({"pieces":null,"bytes":null}), |i| i.size(&part(json!(["expert*", "expert"]))))
    }

    // Lay out the table and sparse payload independently of the parser.
    pub(crate) fn pack(path: &Path, sections: &[(&str, u64, u64)], meta_at: u64) {
        Self::with_meta(path, sections, meta_at, br#"{"gguf_kv":{}}"#);
    }
    pub(crate) fn with_meta(path: &Path, sections: &[(&str, u64, u64)], meta_at: u64, meta: &[u8]) {
        let mut table = vec![0u8; 65536];
        table[..8].copy_from_slice(b"BASALTMF");
        table[8..12].copy_from_slice(&2u32.to_le_bytes());
        table[12..16].copy_from_slice(&((sections.len() + 1) as u32).to_le_bytes());
        table[16..24].copy_from_slice(&(meta_at + meta.len() as u64).to_le_bytes());
        for (i, (name, start, bytes)) in sections.iter().copied().chain([("meta", meta_at, meta.len() as u64)]).enumerate() {
            let entry = 64 + i * 128;
            table[entry..entry + name.len()].copy_from_slice(name.as_bytes());
            table[entry + 64..entry + 72].copy_from_slice(&start.to_le_bytes());
            table[entry + 72..entry + 80].copy_from_slice(&bytes.to_le_bytes());
        }
        let mut file = fs::File::create(path).unwrap();
        file.write_all(&table).unwrap();
        file.seek(SeekFrom::Start(meta_at)).unwrap();
        file.write_all(meta).unwrap();
    }
}
