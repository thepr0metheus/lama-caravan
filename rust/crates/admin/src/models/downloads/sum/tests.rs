//! A source's sum read from a row, and a file held to it. The table's rows are read by sample, a language and a voice of a locale; the
//! files are the test's own, so no number here stands for a real model's.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a helper of a test may stop where it found something wrong")]

use super::*;
use crate::tests::{PackageTable, TestFolder};

fn md5_of(bytes: &[u8]) -> String {
    let mut digest = Md5::new();
    digest.update(bytes);
    digest.hex()
}

fn crc_of(bytes: &[u8]) -> String {
    let mut sum = Crc32c::new();
    sum.update(bytes);
    sum.base64()
}

fn file_with(folder: &TestFolder, bytes: &[u8]) -> std::path::PathBuf {
    let path = folder.path.join("weights.ort");
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn a_row_names_its_algorithm_or_it_is_refused_in_words() {
    let crc = json!({"bytes": 9, "checksum": {"algorithm": "crc32c", "value": "4waSgw=="}});
    assert_eq!(SourceSum::read(&crc).unwrap(), SourceSum { bytes: 9, check: SourceCheck::Crc32c("4waSgw==".to_string()) });
    let md5 = json!({"bytes": 3, "checksum": {"algorithm": "md5", "value": "900150983cd24fb0d6963f7d28e17f72"}});
    assert_eq!(SourceSum::read(&md5).unwrap().check.algorithm(), "md5");
    for (row, words) in [
        (json!({"bytes": 3}), "gives no checksum"),
        (json!({"bytes": 3, "checksum": null}), "gives no checksum"),
        (json!({"bytes": 3, "checksum": {"value": "900150983cd24fb0d6963f7d28e17f72"}}), "names no algorithm"),
        (
            json!({"bytes": 3, "checksum": {"algorithm": "sha1", "value": "a9993e36"}}),
            "by «sha1», which the caravan does not read",
        ),
        (
            json!({"bytes": 3, "checksum": {"algorithm": "md5", "value": "900150983CD24FB0D6963F7D28E17F72"}}),
            "md5 checksum is not one",
        ),
        (json!({"bytes": 3, "checksum": {"algorithm": "md5"}}), "md5 checksum is not one"),
        (json!({"bytes": 3, "checksum": {"algorithm": "sha256", "value": "ba7816bf"}}), "sha256 checksum is not one"),
        (
            json!({"bytes": 3, "checksum": {"algorithm": "git-blob-sha1", "value": "f2ba8f84"}}),
            "git-blob-sha1 checksum is not one",
        ),
        (json!({"bytes": 3, "checksum": {"algorithm": "crc32c", "value": "4waSgwAA"}}), "crc32c checksum is not one"),
        (json!({"checksum": {"algorithm": "crc32c", "value": "4waSgw=="}}), "gives no size"),
        (json!({"bytes": 0, "checksum": {"algorithm": "crc32c", "value": "4waSgw=="}}), "gives no size"),
    ] {
        let refused = SourceSum::read(&row).unwrap_err();
        assert!(refused.contains(words) && refused.ends_with("cannot be checked"), "{row}: {refused}");
    }
}

#[test]
fn hub_sha256_and_git_blob_sha1_check_the_content_and_survive_a_manifest() {
    let folder = TestFolder::new("hub-source-sums");
    let path = file_with(&folder, b"abc");
    for (algorithm, value) in [
        ("sha256", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
        ("git-blob-sha1", "f2ba8f84ab5c1bce84a7b441cb1959cfc7093b7f"),
    ] {
        let row = json!({"bytes": 3, "checksum": {"algorithm": algorithm, "value": value}});
        let sum = SourceSum::read(&row).unwrap();
        assert_eq!(SourceSum::kept(Some(&sum.said())).unwrap().as_ref(), Some(&sum));
        assert_eq!(sum.verify(&path), Ok(()));
        file_with(&folder, b"abd");
        assert_eq!(sum.verify(&path).unwrap_err().state(), "differs");
        file_with(&folder, b"abc");
    }
}

#[test]
fn a_sum_said_reads_back_as_itself_and_a_manifest_without_one_keeps_none() {
    let sum = SourceSum { bytes: 3, check: SourceCheck::Md5(md5_of(b"abc")) };
    assert_eq!(SourceSum::kept(Some(&sum.said())).unwrap(), Some(sum));
    assert_eq!(SourceSum::kept(None).unwrap(), None);
    assert_eq!(SourceSum::kept(Some(&Value::Null)).unwrap(), None);
    let broken = SourceSum::kept(Some(&json!({"bytes": 3}))).unwrap_err();
    assert!(broken.starts_with("the sum its manifest keeps does not read"), "{broken}");
}

#[test]
fn a_file_is_held_to_its_size_then_to_its_checksum() {
    let folder = TestFolder::new("source-sum");
    let body = b"the weights of a voice".to_vec();
    let path = file_with(&folder, &body);
    let by_md5 = SourceSum { bytes: body.len() as u64, check: SourceCheck::Md5(md5_of(&body)) };
    let by_crc = SourceSum { bytes: body.len() as u64, check: SourceCheck::Crc32c(crc_of(&body)) };
    assert_eq!(by_md5.verify(&path), Ok(()));
    assert_eq!(by_crc.verify(&path), Ok(()));
    let mut other = body.clone();
    other[0] ^= 1;
    file_with(&folder, &other);
    let flaw = by_md5.verify(&path).unwrap_err();
    assert_eq!(flaw.state(), "differs");
    assert_eq!(flaw.words(), format!("MD5 {}, its source gives {}", md5_of(&other), md5_of(&body)));
    assert_eq!(
        by_crc.verify(&path).unwrap_err().words(),
        format!("CRC32C {}, its source gives {}", crc_of(&other), crc_of(&body))
    );
    file_with(&folder, &body[1..]);
    let short = by_crc.verify(&path).unwrap_err();
    assert_eq!(
        (short.state(), short.words()),
        ("wrong-size", format!("{} bytes, its source gives {}", body.len() - 1, body.len()))
    );
    let gone = by_crc.verify(&folder.path.join("no such file")).unwrap_err();
    assert_eq!(gone.state(), "unreadable");
}

/// The package's own table, by sample: a language's recognizer and a voice of a locale. Each row names its algorithm and its source,
/// and the source says where and on what date its numbers were read.
#[test]
fn the_moonshine_table_s_rows_read_as_sums_with_their_algorithm_and_dated_source() {
    let table = PackageTable::weights("moonshine");
    let dated = |row: &Value| {
        let source = &table["sources"][row["source"].as_str().unwrap()];
        let date = source["date"].as_str().unwrap();
        assert!(date.len() == 10 && date.bytes().filter(|byte| *byte == b'-').count() == 2, "{row}: {source}");
        assert!(source["from"].as_str().unwrap().starts_with("https://"), "{source}");
    };
    let english = PackageTable::row(&table, "en")["files"].as_array().unwrap();
    assert_eq!(english.len(), 8);
    for row in english {
        assert!(matches!(SourceSum::read(row).unwrap().check, SourceCheck::Crc32c(_)), "{row}");
        dated(row);
    }
    let voice = table["voice_assets"]["locales"]["en-us"]["kokoro_af_heart"].as_array().unwrap();
    assert_eq!(voice.len(), 10, "the voice, the Kokoro model it speaks with and its g2p files");
    for name in voice {
        let row = &table["voice_assets"]["files"][name.as_str().unwrap()];
        assert!(matches!(SourceSum::read(row).unwrap().check, SourceCheck::Md5(_)), "{name}: {row}");
        dated(row);
    }
}
