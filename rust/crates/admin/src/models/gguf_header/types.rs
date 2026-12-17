//! Sizes of known GGML blocks, used for truncation and span checks.
use super::{GgufHeader, NoHeader};

impl GgufHeader {
    /// A quantization block belongs to a single row, even when the element count of the whole tensor divides evenly.
    pub(super) fn tensor_shape(&mut self, pos: u64, strict: bool) -> Result<(Option<u64>, u64, u64), NoHeader> {
        let dims = u64::from(self.u32_at(pos)?);
        if strict && !(1..=4).contains(&dims) {
            return Err(NoHeader);
        }
        let mut elements = Some(1u64);
        for dim in 0..dims {
            let length = self.u64_at(pos + 4 + 8 * dim)?;
            if strict && (length == 0 || length > i64::MAX as u64) {
                return Err(NoHeader);
            }
            elements = elements.and_then(|held| held.checked_mul(length));
        }
        let at = pos + 4 + 8 * dims;
        let code = self.u32_at(at)?;
        if strict && Self::tensor_bytes(code, self.u64_at(pos + 4)?).is_none() {
            return Err(NoHeader);
        }
        let bytes = elements.and_then(|values| Self::tensor_bytes(code, values));
        Ok((bytes, self.u64_at(at + 4)?, at + 12))
    }

    /// The bytes of a tensor of ggml type `code` holding `elements` values: whole blocks of a type's values times the bytes of a block, as
    /// ggml lays them; none for a type this reader does not size, or values that make no whole block.
    pub(super) fn tensor_bytes(code: u32, elements: u64) -> Option<u64> {
        let (block, bytes) = match code {
            0 => (1, 4),
            1 | 30 => (1, 2),
            2 => (32, 18),
            3 => (32, 20),
            6 => (32, 22),
            7 => (32, 24),
            8 => (32, 34),
            9 => (32, 36),
            10 => (256, 84),
            11 => (256, 110),
            12 => (256, 144),
            13 => (256, 176),
            14 => (256, 210),
            15 => (256, 292),
            16 => (256, 66),
            17 => (256, 74),
            18 => (256, 98),
            19 => (256, 50),
            20 => (32, 18),
            21 => (256, 110),
            22 => (256, 82),
            23 => (256, 136),
            24 => (1, 1),
            25 => (1, 2),
            26 => (1, 4),
            27 | 28 => (1, 8),
            29 => (256, 56),
            34 => (256, 54),
            35 => (256, 66),
            39 => (32, 17),
            _ => return None,
        };
        elements.is_multiple_of(block).then(|| elements / block).and_then(|blocks| blocks.checked_mul(bytes))
    }
}
