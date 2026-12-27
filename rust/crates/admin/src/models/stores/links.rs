//! The links of the libraries, by the last look at each (#787). A build may name its model through one, and the clean-up asks of the file the link leads to.

use super::*;

impl StoreRegistry<'_> {
    /// The links of each library, by its folder: where each stands, and its own words. Nothing is looked at for it: what no look has told yet is not in it. A
    /// library with none is named all the same, for a link may lead into it.
    pub fn links(&self) -> BTreeMap<String, Vec<(String, String)>> {
        let stores = self.stores();
        let cache = self.cache();
        let told = |store: &ModelStore| {
            let (_, status, _) = cache.get(&store.id).filter(|(path, _, _)| *path == store.path)?;
            let rows = status.measured.get(StoreStatus::LINKS)?.as_array()?;
            Some(rows.iter().map(|row| (Coerce::text(row.get(0)), Coerce::text(row.get(1)))).collect())
        };
        let libraries = stores.iter().filter(|store| store.role == "library");
        // absent-ok: of a library no look has listed nobody knows more than its folder.
        libraries.map(|store| (store.path.clone(), told(store).unwrap_or_default())).collect()
    }

    /// Looks now at each library whose last look is out of date, or was never made: since this caravan began, or since a path changed in it (`forget`). A deletion
    /// asks for it before it asks who needs a file: a look alone tells the links, and one may have been made since the page was opened. A library that did not
    /// answer the last time is not waited for again, and the links of the look before are kept.
    pub fn look_again(&self) {
        let now = self.app.now();
        let mut stores = self.stores();
        {
            let cache = self.cache();
            let is_silent = |store: &ModelStore| {
                let last = cache.get(&store.id).filter(|(path, _, _)| *path == store.path);
                last.is_some_and(|(_, status, _)| !Locations::usable(status.state))
            };
            stores.retain(|store| store.role == "library" && Self::stale(&cache, store, now) && !is_silent(store));
        }
        self.measure(&stores, now);
    }
}

impl StoreStatus {
    /// The links of a library, among what was measured of it.
    pub(super) const LINKS: &'static str = "links";

    /// With the links of the look `before` where this one told none: the library does not answer here, or another one is mounted in its place. The machines may
    /// read it all the while, and a build its model through one of them.
    pub(super) fn keeping_links(mut self, before: Option<&Self>) -> Self {
        let known = before.and_then(|before| before.measured.get(Self::LINKS));
        if let Some(links) = known.filter(|_| !self.measured.contains_key(Self::LINKS)) {
            self.measured.insert(Self::LINKS.to_string(), links.clone());
        }
        self
    }
}
