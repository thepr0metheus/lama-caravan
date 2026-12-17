//! The sums a file's source publishes beside it, read over the file's bytes as they stream (#352): CRC32C, as moonshine's catalog
//! and Google Cloud Storage write it, and MD5, as a single-part ETag gives it. Neither is cryptography, and neither stands in for
//! it: a forger meets both. Each says only that the bytes that came are the bytes the source published. Written here by hand, since
//! the library TLS rests on has neither; the standards' own check values hold both below.

/// CRC32C, the Castagnoli polynomial (reflected `0x82F63B78`), over bytes as they come.
pub struct Crc32c {
    state: u32,
}

impl Crc32c {
    const POLYNOMIAL: u32 = 0x82F6_3B78;
    /// The remainder of every byte, worked out by the compiler.
    const TABLE: [u32; 256] = Self::table();

    /// Run by the compiler alone, to build `TABLE`: an index out of range there stops the build, and cannot panic at run time.
    #[allow(clippy::indexing_slicing, reason = "run at build time only: an index out of range stops the build")]
    const fn table() -> [u32; 256] {
        let mut table = [0u32; 256];
        let mut byte = 0;
        while byte < 256 {
            let mut crc = byte as u32;
            let mut bit = 0;
            while bit < 8 {
                crc = if crc & 1 == 1 { (crc >> 1) ^ Self::POLYNOMIAL } else { crc >> 1 };
                bit += 1;
            }
            table[byte] = crc;
            byte += 1;
        }
        table
    }

    /// A sum of nothing yet.
    pub fn new() -> Self {
        Self { state: u32::MAX }
    }

    /// Adds these bytes.
    pub fn update(&mut self, bytes: &[u8]) {
        for byte in bytes {
            let index = usize::from((self.state as u8) ^ *byte);
            // absent-ok: a byte indexes a table of 256 rows, so every lookup lands on one.
            let row = Self::TABLE.get(index).copied().unwrap_or(0);
            self.state = row ^ (self.state >> 8);
        }
    }

    /// The sum.
    pub fn value(&self) -> u32 {
        self.state ^ u32::MAX
    }

    /// Its four bytes, big-endian, in standard base64: the form moonshine's catalog and Google Cloud Storage's `x-goog-hash` write.
    pub fn base64(&self) -> String {
        crate::Base64Std::encode(&self.value().to_be_bytes())
    }
}

impl Default for Crc32c {
    fn default() -> Self {
        Self::new()
    }
}

/// MD5 (RFC 1321) over bytes as they come.
pub struct Md5 {
    state: [u32; 4],
    pending: Vec<u8>,
    length: u64,
}

impl Md5 {
    const BLOCK: usize = 64;
    /// Each of the 64 steps of a block: its constant (the integer part of |sin(step + 1)| · 2³²) and how far it turns.
    const STEPS: [(u32, u32); 64] = [
        (0xd76a_a478, 7),
        (0xe8c7_b756, 12),
        (0x2420_70db, 17),
        (0xc1bd_ceee, 22),
        (0xf57c_0faf, 7),
        (0x4787_c62a, 12),
        (0xa830_4613, 17),
        (0xfd46_9501, 22),
        (0x6980_98d8, 7),
        (0x8b44_f7af, 12),
        (0xffff_5bb1, 17),
        (0x895c_d7be, 22),
        (0x6b90_1122, 7),
        (0xfd98_7193, 12),
        (0xa679_438e, 17),
        (0x49b4_0821, 22),
        (0xf61e_2562, 5),
        (0xc040_b340, 9),
        (0x265e_5a51, 14),
        (0xe9b6_c7aa, 20),
        (0xd62f_105d, 5),
        (0x0244_1453, 9),
        (0xd8a1_e681, 14),
        (0xe7d3_fbc8, 20),
        (0x21e1_cde6, 5),
        (0xc337_07d6, 9),
        (0xf4d5_0d87, 14),
        (0x455a_14ed, 20),
        (0xa9e3_e905, 5),
        (0xfcef_a3f8, 9),
        (0x676f_02d9, 14),
        (0x8d2a_4c8a, 20),
        (0xfffa_3942, 4),
        (0x8771_f681, 11),
        (0x6d9d_6122, 16),
        (0xfde5_380c, 23),
        (0xa4be_ea44, 4),
        (0x4bde_cfa9, 11),
        (0xf6bb_4b60, 16),
        (0xbebf_bc70, 23),
        (0x289b_7ec6, 4),
        (0xeaa1_27fa, 11),
        (0xd4ef_3085, 16),
        (0x0488_1d05, 23),
        (0xd9d4_d039, 4),
        (0xe6db_99e5, 11),
        (0x1fa2_7cf8, 16),
        (0xc4ac_5665, 23),
        (0xf429_2244, 6),
        (0x432a_ff97, 10),
        (0xab94_23a7, 15),
        (0xfc93_a039, 21),
        (0x655b_59c3, 6),
        (0x8f0c_cc92, 10),
        (0xffef_f47d, 15),
        (0x8584_5dd1, 21),
        (0x6fa8_7e4f, 6),
        (0xfe2c_e6e0, 10),
        (0xa301_4314, 15),
        (0x4e08_11a1, 21),
        (0xf753_7e82, 6),
        (0xbd3a_f235, 10),
        (0x2ad7_d2bb, 15),
        (0xeb86_d391, 21),
    ];

    /// A digest of nothing yet.
    pub fn new() -> Self {
        Self { state: [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476], pending: Vec::with_capacity(Self::BLOCK), length: 0 }
    }

    /// Adds these bytes.
    pub fn update(&mut self, bytes: &[u8]) {
        self.length = self.length.wrapping_add(bytes.len() as u64);
        let mut rest = bytes;
        if !self.pending.is_empty() {
            let (head, tail) = rest.split_at((Self::BLOCK - self.pending.len()).min(rest.len()));
            self.pending.extend_from_slice(head);
            rest = tail;
            if self.pending.len() < Self::BLOCK {
                return;
            }
            for block in self.pending.as_chunks::<{ Self::BLOCK }>().0 {
                Self::compress(&mut self.state, block);
            }
            self.pending.clear();
        }
        let (blocks, remainder) = rest.as_chunks::<{ Self::BLOCK }>();
        for block in blocks {
            Self::compress(&mut self.state, block);
        }
        self.pending.extend_from_slice(remainder);
    }

    /// One block of 64 bytes into the state.
    fn compress(state: &mut [u32; 4], block: &[u8; Self::BLOCK]) {
        let mut words = [0u32; 16];
        for (word, bytes) in words.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_le_bytes(*bytes);
        }
        let [mut a, mut b, mut c, mut d] = *state;
        for (step, (constant, turn)) in Self::STEPS.iter().enumerate() {
            let (mixed, at) = match step / 16 {
                0 => ((b & c) | (!b & d), step),
                1 => ((d & b) | (!d & c), (5 * step + 1) % 16),
                2 => (b ^ c ^ d, (3 * step + 5) % 16),
                _ => (c ^ (b | !d), (7 * step) % 16),
            };
            // absent-ok: `at` is a remainder of 16, so it names one of the block's sixteen words.
            let word = words.get(at).copied().unwrap_or(0);
            let turned = mixed.wrapping_add(a).wrapping_add(*constant).wrapping_add(word).rotate_left(*turn);
            (a, d, c) = (d, c, b);
            b = b.wrapping_add(turned);
        }
        for (kept, worked) in state.iter_mut().zip([a, b, c, d]) {
            *kept = kept.wrapping_add(worked);
        }
    }

    /// The digest: the bytes padded to a whole block, with the message's length in bits last.
    pub fn finish(mut self) -> [u8; 16] {
        let bits = self.length.wrapping_mul(8);
        let used = (self.pending.len() + 1) % Self::BLOCK;
        let zeros = if used <= 56 { 56 - used } else { Self::BLOCK + 56 - used };
        let mut tail = vec![0x80u8];
        tail.extend(std::iter::repeat_n(0u8, zeros));
        tail.extend_from_slice(&bits.to_le_bytes());
        self.update(&tail);
        let mut out = [0u8; 16];
        for (bytes, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(self.state) {
            *bytes = word.to_le_bytes();
        }
        out
    }

    /// The digest in lower-case hexadecimal, as an ETag and `hexdigest()` write it.
    pub fn hex(self) -> String {
        self.finish().iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

impl Default for Md5 {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crc(bytes: &[u8]) -> Crc32c {
        let mut sum = Crc32c::new();
        sum.update(bytes);
        sum
    }

    fn md5(bytes: &[u8]) -> String {
        let mut digest = Md5::new();
        digest.update(bytes);
        digest.hex()
    }

    /// A body of `size` bytes that is not all one byte.
    fn body(size: usize) -> Vec<u8> {
        (0..size).map(|at| ((at * 31 + 7) % 251) as u8).collect()
    }

    #[test]
    fn crc32c_gives_the_check_values_of_rfc_3720() {
        assert_eq!(crc(b"123456789").value(), 0xe306_9283);
        assert_eq!(crc(b"").value(), 0);
        assert_eq!(crc(&[0u8; 32]).value(), 0x8a91_36aa);
        assert_eq!(crc(&[0xffu8; 32]).value(), 0x62a8_ab43);
        let ascending: Vec<u8> = (0..32).collect();
        assert_eq!(crc(&ascending).value(), 0x46dd_794e);
    }

    #[test]
    fn crc32c_is_written_as_moonshine_and_cloud_storage_write_it() {
        assert_eq!(crc(b"123456789").base64(), "4waSgw==");
        assert_eq!(crc(&body(1000)).base64(), "WZm2cQ==", "python's google_crc32c gives the same");
    }

    #[test]
    fn md5_gives_the_test_suite_of_rfc_1321() {
        assert_eq!(md5(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5(b"a"), "0cc175b9c0f1b6a831c399e269772661");
        assert_eq!(md5(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(md5(b"message digest"), "f96b697d7cb7938d525a2f31aaf161d0");
        assert_eq!(md5(b"abcdefghijklmnopqrstuvwxyz"), "c3fcd3d76192e4007dfb496cca67e13b");
        assert_eq!(md5(b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"), "d174ab98d277d9f5a5611c2c9f419d9f");
        assert_eq!(md5(&b"1234567890".repeat(8)), "57edf4a22be3c955ac49da2e2107b67a");
    }

    #[test]
    fn md5_pads_every_length_around_a_block_as_hashlib_does() {
        for (size, hex) in [
            (55, "d39f7454bbe034082797e66c125a31ad"),
            (56, "8e9dbcce67719f0304ad52c59ff3d743"),
            (63, "19a31d9b1afbd6867266fd6cf4c8821f"),
            (64, "8d9cfa334d4e690843fa68e59c798b84"),
            (65, "72d8b171f7f46898ee558ad1a86fb907"),
            (119, "ae6c390e7155118a1660c98861bc0d69"),
            (120, "b4a4ce125f8932c19665e554892473c4"),
            (1000, "e722bbb0c3185d08f1a31567e66a825b"),
        ] {
            assert_eq!(md5(&body(size)), hex, "{size} bytes");
        }
    }

    #[test]
    fn a_sum_in_pieces_is_the_sum_of_the_whole() {
        let whole = body(1000);
        for cut in [1, 7, 63, 64, 65, 333] {
            let (mut digest, mut sum) = (Md5::new(), Crc32c::new());
            for piece in whole.chunks(cut) {
                digest.update(piece);
                sum.update(piece);
            }
            assert_eq!(digest.hex(), md5(&whole), "MD5 in pieces of {cut}");
            assert_eq!(sum.value(), crc(&whole).value(), "CRC32C in pieces of {cut}");
        }
    }
}
