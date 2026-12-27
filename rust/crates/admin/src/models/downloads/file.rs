//! One file of a download: what the hub calls it and where it lands.

use super::sum::SourceSum;
use rules::Coerce;
use serde_json::{Value, json};

/// One file to fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadFile {
    /// An explicit external source; absent for a hub repository file.
    pub source_url: Option<String>,
    /// Its path in the repository.
    pub path: String,
    /// The name it lands under.
    pub name: String,
    /// The folder it lands in, under the models folder.
    pub dest_dir: String,
    /// Its size, as the hub said it.
    pub size: i64,
    /// What its source publishes for it, size and checksum, held before the file is put into the library (#352); none for a file whose
    /// source publishes none the controller reads by: a hub's file, which its sha256 proves after the job, or an import by link.
    pub sum: Option<SourceSum>,
}

impl DownloadFile {
    /// The library's folder of a file with no quant, under its model and its author.
    pub const NO_QUANT: &'static str = "default";

    /// The file as a request's body says it. A request names no sum: a sum is what the controller read in a source's table, and a page
    /// that could say one could say it wrong.
    pub fn of(raw: &Value) -> Self {
        // absent-ok: `f.get("size", 0)`: a size not said is no promise; the answer's own length says it.
        Self {
            source_url: raw.get("url").and_then(Value::as_str).map(str::to_string),
            path: Coerce::text(raw.get("path")),
            name: Coerce::text(raw.get("name")),
            dest_dir: Coerce::text(raw.get("destDir")),
            size: Coerce::whole(raw.get("size")),
            sum: None,
        }
    }

    /// The file as a manifest kept it (`said`), its sum with it; refused where the kept sum does not read.
    pub fn kept(raw: &Value) -> Result<Self, String> {
        Ok(Self { sum: SourceSum::kept(raw.get("sum"))?, ..Self::of(raw) })
    }

    /// A file whose source publishes its size and checksum: its size is the sum's.
    pub fn summed(source_url: &str, path: &str, dest_dir: &str, name: &str, sum: SourceSum) -> Self {
        Self {
            source_url: Some(source_url.to_string()),
            path: path.to_string(),
            name: name.to_string(),
            dest_dir: dest_dir.to_string(),
            size: i64::try_from(sum.bytes).unwrap_or(i64::MAX), // absent-ok: no file is 8 EiB; one that said so is refused by its size
            sum: Some(sum),
        }
    }

    /// What the file is, wherever it lands: its address, or its path in the repository.
    pub fn origin(&self) -> &str {
        self.source_url.as_deref().unwrap_or(&self.path) // absent-ok: a hub's file has no address of its own
    }

    /// Where this file lands, relative to the models folder, in one spelling: `./a//b/` and `a/b` are one folder, and a running job's partial is
    /// told by this text.
    pub fn dest_path(&self) -> String {
        let folder: Vec<&str> = self.dest_dir.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
        if folder.is_empty() { self.name.clone() } else { format!("{}/{}", folder.join("/"), self.name) }
    }

    /// The file as `of` reads it back: a partial's manifest names the files of its job after it so.
    pub fn said(&self) -> Value {
        let mut said = json!({"path": self.path, "name": self.name, "destDir": self.dest_dir, "size": self.size});
        if let Some(url) = &self.source_url {
            Coerce::put(&mut said, "url", json!(url));
        }
        if let Some(sum) = &self.sum {
            Coerce::put(&mut said, "sum", sum.said());
        }
        said
    }

    /// A name that is one name: it cannot leave the folder it lands in.
    pub fn is_plain_name(name: &str) -> bool {
        !name.is_empty() && name != "." && name != ".." && !name.contains('/')
    }

    /// A folder under the models folder: not from the root, and no step out of it.
    pub fn folder_stays_inside(dest_dir: &str) -> bool {
        !dest_dir.starts_with('/') && !dest_dir.split('/').any(|part| part == "..")
    }

    /// The file lands under the models folder, by a name that is one name.
    pub fn lands_inside(&self) -> bool {
        Self::is_plain_name(&self.name) && Self::folder_stays_inside(&self.dest_dir)
    }

    /// The folder of a file that has none of its own, under its model and its author: its quant, `default` with no quant. Before issue #772 every file of one
    /// name landed there, so it tells none of them (`Namesakes::mark`).
    pub fn shared_folder(quant: &str) -> &str {
        if quant.is_empty() { Self::NO_QUANT } else { quant }
    }

    /// The library's folder of a repository's file: `<model>/<author>/<quant>`, `default` with no quant, `unknown` with no author; the
    /// folder of its own (`variant`, `Namesakes`) where another file of the repository has its name. It is the /hf page's rule
    /// (`HfDownloads.destDir`, static/js/hf-downloads.js), here for a download the controller places itself (an agent's, issue #291):
    /// both copies run the one table of cases, `scripts/fixtures/hf-dest-dir-cases.json`.
    pub fn library_folder(repo: &str, variant: &str, quant: &str) -> String {
        let author = if repo.contains('/') { repo.split('/').next().unwrap_or("") } else { "unknown" };
        // absent-ok: a split yields at least one part, so the repository itself never stands in.
        let model = repo.rsplit('/').next().unwrap_or(repo);
        let folder = if variant.is_empty() { Self::shared_folder(quant) } else { variant };
        format!("{model}/{author}/{folder}")
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn a_file_lands_under_its_folder() {
        let file = DownloadFile::of(&json!({"path": "p", "name": "n", "destDir": "/a/b/", "size": 3}));
        assert_eq!(file.dest_path(), "a/b/n");
        assert_eq!(DownloadFile::of(&json!({"name": "n"})).dest_path(), "n");
        for spelled in ["./f/acme/Q4", "f/acme//Q4", "f/./acme/Q4", "/f/acme/Q4/", "f/acme/Q4"] {
            assert_eq!(DownloadFile::of(&json!({"name": "n", "destDir": spelled})).dest_path(), "f/acme/Q4/n", "{spelled}");
        }
        assert_eq!(DownloadFile::of(&json!({"name": "n", "destDir": "."})).dest_path(), "n");
    }

    #[test]
    fn a_name_is_one_name() {
        for good in ["x.gguf", "a..b", ".hidden"] {
            assert!(DownloadFile::is_plain_name(good), "{good}");
        }
        for bad in ["", ".", "..", "../x", "a/b", "/x"] {
            assert!(!DownloadFile::is_plain_name(bad), "{bad}");
        }
    }

    #[test]
    fn a_folder_stays_under_the_models_folder_and_a_file_lands_there_by_one_name() {
        for inside in ["", ".", "m", "f/acme/Q4", "./f//acme/", "a..b", "f/..x"] {
            assert!(DownloadFile::folder_stays_inside(inside), "{inside}");
        }
        for outside in ["/m", "..", "../m", "m/..", "f/../../x", "/"] {
            assert!(!DownloadFile::folder_stays_inside(outside), "{outside}");
        }
        let at = |name: &str, dest: &str| DownloadFile::of(&json!({"path": "p", "name": name, "destDir": dest})).lands_inside();
        assert!(at("x.gguf", "f/acme/Q4"));
        assert!(!at("../x.gguf", "f") && !at("x.gguf", "/etc") && !at("", "f") && !at("x.gguf", "f/.."));
    }

    const FOLDER_CASES: &str = include_str!("../../../../../../scripts/fixtures/hf-dest-dir-cases.json");

    /// The page's table of where a file lands, read by the controller's copy of the rule: a case changed for one copy reddens the other.
    #[test]
    fn a_file_lands_in_the_library_by_the_cases_the_page_is_held_to() {
        let cases: Value = serde_json::from_str(FOLDER_CASES).unwrap();
        let cases = cases["cases"].as_array().unwrap();
        assert!(cases.len() >= 5, "the table is read, not skipped");
        for case in cases {
            let variant = case["variant"].as_str().unwrap_or_default();
            let said = DownloadFile::library_folder(case["repo"].as_str().unwrap(), variant, case["quant"].as_str().unwrap());
            assert_eq!(said, case["folder"].as_str().unwrap(), "{case}");
        }
    }

    #[test]
    fn a_file_said_is_read_back_as_itself() {
        let file = DownloadFile {
            source_url: None,
            path: "q/x.gguf".to_string(),
            name: "x.gguf".to_string(),
            dest_dir: "f/acme/Q4".to_string(),
            size: 7,
            sum: None,
        };
        assert_eq!(DownloadFile::of(&file.said()), file);
        let sum = SourceSum::read(&json!({"bytes": 7, "checksum": {"algorithm": "crc32c", "value": "4waSgw=="}})).unwrap();
        let summed = DownloadFile::summed("https://example.org/x.ort", "x.ort", "x/acme/default", "x.ort", sum);
        assert_eq!(DownloadFile::kept(&summed.said()).unwrap(), summed, "a manifest keeps the sum, and a resume reads it back");
        assert_eq!(DownloadFile::of(&summed.said()).sum, None, "a request's body cannot say one");
        let mut broken = summed.said();
        broken["sum"]["checksum"] = json!({"algorithm": "md5"});
        assert!(DownloadFile::kept(&broken).unwrap_err().contains("does not read"));
    }
}
