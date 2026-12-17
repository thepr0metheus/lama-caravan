//! How much of a Mac's memory is used, as `vm_stat` counts it: one rule for the two programs that say it. A machine's scout reports it
//! as the machine's `usedGb` (scout machine/resources.rs), and a controller that runs on a Mac as its own `usedMiB` (admin
//! monitoring/machine.rs). While the controller kept a rule of its own, the total less the free, speculative, inactive and purgeable
//! pages, it said about 1 GB less than the scout of the same Mac (until 2026-11-15).

/// A Mac's memory as `vm_stat` counts it: the pages its used memory is made of, the pages nobody holds, and the size of a page.
///
/// Used is what the kernel could not hand out now, the rule a Linux keeps with `MemTotal − MemAvailable`, so a page cache of models is
/// not memory taken. On a Mac that comes close to what Activity Monitor calls Memory Used, App Memory + Wired Memory + Compressed:
///
/// `used = (anonymous − purgeable + wired + compressed) × page size`
///
/// - anonymous less purgeable: the programs' own memory, less what they have marked as the system's to throw away when it needs room;
/// - wired: what the kernel holds in memory for itself and for the chip's graphics, and never pages out;
/// - compressed: the pages the compressor occupies ("Pages occupied by compressor"), not the larger count it holds unpacked ("Pages
///   stored in compressor").
///
/// File-backed pages are a cache of files, a model's weights among them: the kernel hands them out when a program asks for room, as a
/// Linux hands out its page cache, so they are not used. Free and speculative pages are not either.
#[derive(Debug, PartialEq)]
pub struct VmStat {
    page_bytes: f64,
    anonymous: f64,
    purgeable: f64,
    wired: f64,
    compressed: f64,
    free: f64,
    speculative: f64,
}

impl VmStat {
    /// `vm_stat`'s words: the page size in its first line, "Mach Virtual Memory Statistics: (page size of 16384 bytes)", then a count of
    /// pages to a line, "Pages wired down:   133478.". `None` when the page size, or one of the counts this reads, is not there or is no
    /// whole number: a figure that was not read is not guessed.
    pub fn of(text: &str) -> Option<Self> {
        let page = text.lines().next()?.split_once("page size of ")?.1.split_whitespace().next()?;
        let count = |name: &str| -> Option<f64> {
            let said = text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
            said.trim().trim_end_matches('.').parse::<u64>().ok().map(|count| count as f64)
        };
        Some(Self {
            page_bytes: page.parse::<u64>().ok().filter(|bytes| *bytes > 0)? as f64,
            anonymous: count("Anonymous pages")?,
            purgeable: count("Pages purgeable")?,
            wired: count("Pages wired down")?,
            compressed: count("Pages occupied by compressor")?,
            free: count("Pages free")?,
            speculative: count("Pages speculative")?,
        })
    }

    /// The bytes in use, by the formula above.
    pub fn used_bytes(&self) -> f64 {
        ((self.anonymous - self.purgeable).max(0.0) + self.wired + self.compressed) * self.page_bytes
    }

    /// The bytes nobody holds: the free and the speculative pages. Not what a program can have: that is the total less what is used, for
    /// the kernel hands out the cache of files too.
    pub fn free_bytes(&self) -> f64 {
        (self.free + self.speculative) * self.page_bytes
    }
}

#[cfg(test)]
mod tests {
    //! On what a MacBook Air with Apple M1 and 16 GB said at work (`tables/vm-stat-mac.txt`; the tool names no machine, serial number or
    //! address). The scout's tests and the controller's read the same file, and hold their figures for it to this rule's.

    #![allow(clippy::unwrap_used, reason = "a test stops where it found something wrong")]

    use super::VmStat;

    const SAMPLE: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tables/vm-stat-mac.txt"));

    /// The sample without the line that starts with `name`.
    fn without(name: &str) -> String {
        SAMPLE.lines().filter(|line| !line.starts_with(name)).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn vm_stat_is_read_for_its_page_size_and_the_counts_this_reads() {
        let read = VmStat::of(SAMPLE).unwrap();
        let counts = VmStat {
            page_bytes: 16_384.0,
            anonymous: 344_146.0,
            purgeable: 1_712.0,
            wired: 133_478.0,
            compressed: 378_090.0,
            free: 5_019.0,
            speculative: 270.0,
        };
        assert_eq!(read, counts);
    }

    #[test]
    fn used_is_app_memory_wired_and_compressed_and_not_the_cache_of_files() {
        // (344146 anonymous − 1712 purgeable + 133478 wired + 378090 the compressor occupies) pages of 16 KiB. Not in it: the 152217
        // file-backed pages, the 741507 the compressor holds unpacked, the free and the speculative ones.
        assert_eq!(VmStat::of(SAMPLE).unwrap().used_bytes(), 854_002.0 * 16_384.0);
    }

    #[test]
    fn free_is_the_free_and_the_speculative_pages() {
        // 5019 free + 270 speculative pages of 16 KiB. Not in it: the 247424 inactive ones, which hold a program's memory or a file's.
        assert_eq!(VmStat::of(SAMPLE).unwrap().free_bytes(), 5_289.0 * 16_384.0);
    }

    #[test]
    fn a_page_is_the_size_vm_stat_names() {
        let small = VmStat::of(&SAMPLE.replace("page size of 16384 bytes", "page size of 4096 bytes")).unwrap();
        assert_eq!((small.used_bytes(), small.free_bytes()), (854_002.0 * 4_096.0, 5_289.0 * 4_096.0));
    }

    #[test]
    fn a_vm_stat_in_words_this_does_not_read_is_not_read() {
        let unread = [
            String::new(),
            without("Mach Virtual Memory Statistics"),
            SAMPLE.replace("(page size of 16384 bytes)", "(page size unknown)"),
            SAMPLE.replace("page size of 16384 bytes", "page size of 0 bytes"),
            without("Anonymous pages"),
            without("Pages purgeable"),
            without("Pages wired down"),
            without("Pages occupied by compressor"),
            without("Pages free"),
            without("Pages speculative"),
            SAMPLE.replace("133478.", "many."),
            SAMPLE.replace("133478.", "-133478."),
            SAMPLE.replace("133478.", "133478.5"),
        ];
        for text in unread {
            assert_eq!(VmStat::of(&text), None, "{text}");
        }
    }
}
