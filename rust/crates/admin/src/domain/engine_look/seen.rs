//! What a scout says it saw of a repository (#224, `POST /api/engines/inspect` of the scout): its tags, the tag looked at and its commit,
//! the root's files, and the texts of its own package, its licence and its README. Read strictly: an answer that does not say the tag and
//! its commit is no look, and is said so — the controller never drafts a package from a look it cannot read.

use rules::{AppError, Coerce, PinForms};
use serde_json::Value;

/// One file a scout read: its name, its text, and whether the text is whole or its first part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenFile {
    /// Its name at the root.
    pub file: String,
    /// Its text, as much as the scout read.
    pub text: String,
}

/// The look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoSeen {
    /// The repository's address, as the person gave it.
    pub url: String,
    /// The tag looked at.
    pub tag: String,
    /// The commit it stands at.
    pub commit: String,
    /// The tags the scout said, newest first: `{tag, commit}` each.
    pub tags: Vec<Value>,
    /// How many more there are.
    pub more_tags: u64,
    /// The root's files, by name.
    pub files: Vec<String>,
    /// The engine's own package, `caravan-engine.toml`.
    pub package: Option<SeenFile>,
    /// Its licence file.
    pub license: Option<SeenFile>,
    /// Its README.
    pub readme: Option<SeenFile>,
}

impl RepoSeen {
    /// The look at `url` that the scout's answer `said` says.
    pub fn read(url: &str, said: &Value) -> Result<Self, AppError> {
        let word = |key: &str| Coerce::stripped(said.get(key));
        let (tag, commit) = (word("tag"), word("commit"));
        if tag.is_empty() || !PinForms::commit(&commit) {
            return Err(AppError::with_status("the scout's look says no tag and commit: it is not read", 502));
        }
        let file = |key: &str| {
            let part = said.get(key).filter(|part| part.is_object())?;
            Some(SeenFile { file: Coerce::stripped(part.get("file")), text: Coerce::text(part.get("text")) })
        };
        let files = said.get("files").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str);
        Ok(Self {
            url: url.to_string(),
            tag,
            commit,
            tags: said.get("tags").and_then(Value::as_array).cloned().unwrap_or_default(), // absent-ok: a look that lists no tags lists none.
            more_tags: said.get("moreTags").and_then(Value::as_u64).unwrap_or_default(),   // absent-ok: none said, none more.
            files: files.map(str::to_string).collect(),
            package: file("package"),
            license: file("license"),
            readme: file("readme"),
        })
    }

    /// The repository's own name: the last part of its address, without `.git`.
    pub fn name(&self) -> String {
        let path = self.url.trim_end_matches('/');
        let last = path.rsplit(['/', ':']).next().unwrap_or(path);
        let name = last.strip_suffix(".git").unwrap_or(last);
        if name.is_empty() { "engine".to_string() } else { name.to_string() }
    }
}
