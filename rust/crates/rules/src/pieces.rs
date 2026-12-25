//! Whether two files of one length are one file, told by a few pieces of them (#770). A model is tens of gigabytes, and whoever clears a machine does not wait until all of it is read; and
//! its length says little: room for a file is often taken before its bytes come, and a disk may lose some of them.
//!
//! The controller says the digest of the pieces of its file, and the scout makes the same of its copy. Where the pieces lie, how long they are and in what order they are read is said here alone.
//! Of the bytes between two pieces nobody knows anything: a hole that is shorter than the way between them is not seen.

/// The pieces.
pub struct Pieces;

impl Pieces {
    /// The field of the head of an answer with a file: the digest of its pieces, for whoever asked about a copy of the same length (`Unpaired::COPY_BYTES`). It is not said of a file with a
    /// piece that does not read, nor of one that does not lie at rest; and where it is not said, nobody may take the copy for the file.
    pub const HEAD: &'static str = "X-Caravan-Pieces";
    const LENGTH: usize = 64 << 10;
    /// The beginning of the file, its end, and the rest in equal steps between them.
    const COUNT: u64 = 8;

    /// Where each begins in a file of `bytes`, and how long it is. A file that is shorter than all of them together is read whole.
    fn places(bytes: u64) -> Vec<(u64, usize)> {
        match bytes.checked_sub(Self::LENGTH as u64) {
            Some(last) if bytes >= Self::LENGTH as u64 * Self::COUNT => {
                (0..Self::COUNT).map(|at| (last * at / (Self::COUNT - 1), Self::LENGTH)).collect()
            }
            _ => vec![(0, bytes as usize)],
        }
    }

    /// The digest of the pieces of a file of `bytes`. `read` fills the place it is given with what lies from an offset on; `digest` is the SHA-256 of whoever asks. `Err`: a piece did not read.
    pub fn of<E>(
        bytes: u64,
        read: impl Fn(&mut [u8], u64) -> Result<(), E>,
        digest: impl FnOnce(&[u8]) -> String,
    ) -> Result<String, E> {
        let mut pieces = Vec::new();
        for (from, length) in Self::places(bytes) {
            let mut piece = vec![0; length];
            read(&mut piece, from)?;
            pieces.extend(piece);
        }
        Ok(digest(&pieces))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const KIB: u64 = 1024;

    /// The places read of a file of `bytes`, and how much was digested of it.
    fn read_of(bytes: u64) -> (Vec<(u64, usize)>, usize) {
        let places = RefCell::new(Vec::new());
        let read = |piece: &mut [u8], from: u64| {
            places.borrow_mut().push((from, piece.len()));
            Ok::<(), ()>(())
        };
        let digested = Pieces::of(bytes, read, |all| all.len().to_string()).unwrap();
        (places.into_inner(), digested.parse().unwrap())
    }

    /// Both programs read the same places, or no copy of a model is ever the library's file. A scout of today asks a controller of tomorrow: these stay as they are.
    #[test]
    fn the_pieces_are_the_beginning_the_end_and_six_places_between_them() {
        let piece = 64 << 10;
        for bytes in [0, 1, 64 * KIB - 1, 64 * KIB, 64 * KIB + 1, 512 * KIB - 1] {
            assert_eq!(read_of(bytes), (vec![(0, bytes as usize)], bytes as usize), "{bytes} bytes are read whole");
        }
        let at = |places: [u64; 8]| (places.map(|from| (from, piece)).to_vec(), 8 * piece);
        assert_eq!(read_of(512 * KIB), at([0, 65536, 131_072, 196_608, 262_144, 327_680, 393_216, 458_752]), "one after another");
        assert_eq!(read_of(512 * KIB + 1), at([0, 65536, 131_072, 196_608, 262_144, 327_680, 393_216, 458_753]));
        assert_eq!(read_of(1 << 20), at([0, 140_434, 280_868, 421_302, 561_737, 702_171, 842_605, 983_040]));
        // Five gigabytes and a little: no place is counted in 32 bits.
        let bytes = 5_368_709_123;
        let far = [0, 766_949_083, 1_533_898_167, 2_300_847_251, 3_067_796_335, 3_834_745_419, 4_601_694_503, bytes - 65536];
        assert_eq!(read_of(bytes), at(far));
    }

    #[test]
    fn every_byte_of_a_piece_counts_and_one_between_two_pieces_does_not() {
        let whole = vec![7; 1 << 20];
        let digest = |file: &[u8]| {
            let read = |piece: &mut [u8], from: u64| {
                let from = from as usize;
                piece.copy_from_slice(&file[from..from + piece.len()]);
                Ok::<(), ()>(())
            };
            // Not a digest at all: whatever differs in the pieces differs in this.
            Pieces::of(file.len() as u64, read, |all| format!("{all:?}")).unwrap()
        };
        let with = |at: usize| {
            let mut file = whole.clone();
            file[at] = 8;
            digest(&file)
        };
        for at in [0, 65535, 140_434, 205_969, 561_737, (1 << 20) - 65536, (1 << 20) - 1] {
            assert_ne!(with(at), digest(&whole), "the byte {at} lies in a piece");
        }
        for at in [65536, 140_433, 205_970, (1 << 20) - 65537] {
            assert_eq!(with(at), digest(&whole), "the byte {at} lies between two of them");
        }
    }

    #[test]
    fn a_piece_that_does_not_read_makes_no_digest() {
        let read = |_: &mut [u8], from: u64| if from == 0 { Ok(()) } else { Err("the disk does not read") };
        assert_eq!(Pieces::of(1 << 20, read, |_| "said".to_string()), Err("the disk does not read"));
    }
}
