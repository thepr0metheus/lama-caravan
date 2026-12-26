//! The model facts a participant contributes to the nomination sources.

use super::naming::{Naming, Way};
use crate::models::walk::RelPath;

pub(super) struct OurModel {
    name: String,
    repos: Vec<String>,
}

impl OurModel {
    /// A saved launch still names its own repository after its file leaves the library.
    pub(super) fn participant(file: &str) -> Self {
        let repo = RelPath::repository(file);
        let repos = if repo.is_empty() { Vec::new() } else { vec![repo] };
        Self { name: file.split('/').next().unwrap_or(file).to_string(), repos }
    }

    /// The cards behind the participant and the name those cards support.
    pub(super) fn way(&self, naming: &Naming<'_>) -> Way {
        naming.of_folder(&self.name, &self.repos)
    }
}
