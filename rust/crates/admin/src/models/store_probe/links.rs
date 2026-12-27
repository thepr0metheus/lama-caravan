//! The links a look at a store meets (#787). A build may name its model through one, and whoever asks who needs the file it leads to has to know the link: a
//! row of the listing says the file alone, by the one path it lies at.

use super::{StoreProbeChild, Tally};
use crate::models::walk::Resolved;
use std::path::Path;

impl StoreProbeChild {
    /// The link `name` of `folder`, which is `rel` of the store: where it stands, and its own words. Its target is not looked at.
    ///
    /// One that leads from a place of the model's folder `art` to another place of it is that folder's own, and says nothing to whoever asks of the folder: a
    /// hub's cache keeps every file under one. All of the others are told, however many: one left out would be a model offered under the build that reads it.
    pub(super) fn one_link(folder: &Path, rel: &str, name: &str, art: Option<usize>, tally: &mut Tally) {
        // One gone since the folder was read leads nowhere.
        let Ok(words) = std::fs::read_link(folder.join(name)) else { return };
        let whole = art.and_then(|at| tally.arts.get(at)).and_then(|art| {
            let inner = rel.strip_prefix(art.rel.as_str())?;
            folder.ancestors().nth(inner.matches('/').count())
        });
        if whole.is_none_or(|whole| !Resolved::by_words(&folder.join(&words)).starts_with(whole)) {
            tally.links.push((Self::path(rel, name), words.to_string_lossy().into_owned()));
        }
    }
}
