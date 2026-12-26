//! The files of one download, each at a place of its own (issue #772).

use super::DownloadFile;
use std::collections::BTreeMap;
use std::path::Path;

/// What a download is started with, and nothing else is (`Downloads::start_with`, `Downloads::claim`). So whoever asks — the /hf page, an agent, an import, the
/// resume of a job — is refused two files at one place by the one rule. The page alone asked for it: an agent's second file was written over the first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Landing {
    files: Vec<DownloadFile>,
}

impl Landing {
    /// `files` as one download; two of them at one place are a refusal in words that name both. One file said twice is one file.
    pub fn of(files: Vec<DownloadFile>) -> Result<Self, String> {
        let mut landed: BTreeMap<String, &DownloadFile> = BTreeMap::new();
        for file in &files {
            let place = file.dest_path();
            let other = |first: &&DownloadFile| first.path != file.path || first.source_url != file.source_url;
            if let Some(first) = landed.insert(place.clone(), file).filter(other) {
                return Err(format!("two files of the request land at one place, {place}: {} and {}", first.path, file.path));
            }
        }
        Ok(Self { files })
    }

    /// One file: nothing lands beside it.
    pub fn one(file: DownloadFile) -> Self {
        Self { files: vec![file] }
    }

    /// Those of them that `wanted` takes: a part of such files is such files.
    pub fn only(mut self, wanted: impl Fn(&DownloadFile) -> bool) -> Self {
        self.files.retain(wanted);
        self
    }

    /// The files, in the order they were said.
    pub fn files(&self) -> &[DownloadFile] {
        &self.files
    }

    /// Their places under the models folder `root` that already hold a file.
    pub fn taken(&self, root: &Path) -> Vec<String> {
        let mut out: Vec<String> =
            self.files.iter().map(DownloadFile::dest_path).filter(|rel| root.join(rel).is_file()).collect();
        out.sort();
        out
    }

    pub(super) fn into_files(self) -> Vec<DownloadFile> {
        self.files
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn two_files_of_one_download_never_land_at_one_place() {
        let file = |path: &str, dest: &str| DownloadFile::of(&json!({"path": path, "name": "unet.gguf", "destDir": dest}));
        let refused = |files: Vec<DownloadFile>| Landing::of(files).err();
        assert_eq!(refused(vec![file("full/unet.gguf", "m/acme/full"), file("small/unet.gguf", "m/acme/small")]), None);
        assert_eq!(
            refused(vec![file("full/unet.gguf", "m/acme/default"), file("small/unet.gguf", "./m//acme/default/")]).unwrap(),
            "two files of the request land at one place, m/acme/default/unet.gguf: full/unet.gguf and small/unet.gguf"
        );
        assert_eq!(
            refused(vec![file("full/unet.gguf", "m"), file("full/unet.gguf", "m")]),
            None,
            "one file said twice is one file"
        );
        let link = |from: &str| DownloadFile { source_url: Some(from.to_string()), ..file("unet.gguf", "m") };
        assert!(refused(vec![link("https://one.example/x"), link("https://two.example/x")]).is_some(), "two links are two files");
        assert_eq!(refused(Vec::new()), None);
    }

    #[test]
    fn a_part_of_a_download_keeps_the_order_it_was_said_in() {
        let file = |name: &str| DownloadFile::of(&json!({"path": name, "name": name, "destDir": "m"}));
        let all = Landing::of(vec![file("c"), file("a"), file("b")]).unwrap();
        assert_eq!(all.clone().only(|one| one.name != "a").files(), [file("c"), file("b")]);
        assert_eq!(all.into_files().len(), 3);
        assert_eq!(Landing::one(file("a")).files(), [file("a")]);
    }
}
