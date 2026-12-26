//! A move inside one store (issue #216): one path renamed where it lies. The owner chose one order for every model (#178, path A), and a folder
//! that does not say what it holds reaches it by a new name in the same library; the move that copies between stores cannot give one, so `as`
//! names the new path and the mover renames — no copy, no byte of the file changes. Everything is checked here before anything changes, by
//! the store's listing: a page's request does not look at a share itself, and the mover looks again when it renames.
//!
//! What it does not do, and says so: rename a model's own folder (the owner's notes, ratings and marks are kept by its name), rename in or
//! into a hub's cache (the library keeps one whole, issue #436), move or take a folder a package's table of models names (its runner finds
//! the model by that path, #437), rename one part of a split model (its parts find each other by name), take a model file's ending away
//! (the listings know a model by it, issue #238), or go between stores.

use super::*;
use crate::models::downloads::Downloads;
use crate::models::model_tables::ModelTables;
use crate::models::moves::follow::MoveFollow;
use rules::ModelFiles;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

impl<'app> MovePlanner<'app> {
    /// The plan of renaming the one path of `wanted` to `to` inside `source`, or the refusal that says why not.
    pub(super) fn plan_rename(
        &self,
        source: &End,
        wanted: &[String],
        to: &str,
        busy: &BTreeSet<String>,
    ) -> Result<MoveJob, MoveRefused> {
        let [asked] = wanted else {
            return Err(StoreRefused::refused("a move inside one store renames one path at a time", "one-path", 400));
        };
        let (Some(from), Some(to)) = (StorePath::clean(asked), StorePath::clean(to)) else {
            return Err(StoreRefused::refused(
                format!("{asked} → {to}: a path inside the store has no empty, `.`, `..` or hidden part"),
                "bad-path",
                400,
            ));
        };
        if from == to {
            return Err(Self::already_there());
        }
        if StorePath::lies_in(&to, &from) {
            return Err(StoreRefused::refused(format!("{from} cannot go inside itself: {to}"), "into-itself", 400));
        }
        self.stays_in_its_model(&from, &to)?;
        if !source.usable() {
            return Err(StoreRefused::refused(
                source.state_words("the store it lies in"),
                &format!("source-{}", source.state),
                409,
            ));
        }
        let (files, root) = self.source_files(source)?;
        let (folder, size) = Self::what_lies_at(source, &files, &from)?;
        Self::free_at(source, &files, &root, &to)?;
        Self::keeps_its_ending(&from, &to, folder)?;
        if source.kind == "local" && Path::new(&root).join(&from).is_symlink() {
            return Err(StoreRefused::refused(format!("a link, not a model: {from}"), "link", 409));
        }
        self.nobody_else_at(source, busy, &root, &from, &to)?;
        let there: Vec<String> =
            files.iter().map(|file| Coerce::text(file.get("path"))).filter(|path| StorePath::lies_in(path, &from)).collect();
        if let Some(refused) = MoveFollow::of(self.app).held(source.kind, &from, &to, &there) {
            return Err(refused);
        }
        self.job(source.said(&root), source.said(&root), vec![MoveItem::renamed(&from, &to, folder, size)])
    }

    /// A rename keeps its model's folder, the first part of its path, and keeps out of a hub's caches: a cache is one model of the library,
    /// whole — its snapshots are links into its blobs by their names —, and a folder renamed into a cache's name would be read as one
    /// (`ModelFiles::in_hub_cache`, issue #436). It keeps off the folders the packages' tables of models name too, whether this library
    /// holds them or not (`table-path`, #437): a runner finds its model by that path, and a folder renamed into one would be read as it.
    fn stays_in_its_model(&self, from: &str, to: &str) -> Result<(), MoveRefused> {
        let model = |path: &str| path.split_once('/').map(|(model, _)| model.to_string());
        if model(from).is_none_or(|here| model(to).as_ref() != Some(&here)) {
            return Err(StoreRefused::refused(
                format!(
                    "{from} → {to}: a rename stays inside its model's folder; the notes, ratings and marks on a model are kept by that folder's name"
                ),
                "other-model",
                400,
            ));
        }
        if let Some(cache) = [from, to].into_iter().find(|path| ModelFiles::in_hub_cache(path)) {
            return Err(StoreRefused::refused(
                format!(
                    "{cache} is a hub cache or lies in one: the library keeps a cache whole, as the hub laid it out — no rename in it or into it"
                ),
                "hub-cache",
                400,
            ));
        }
        if let Some(table) = ModelTables::new(&self.app.runners).touched_by(from, to) {
            return Err(StoreRefused::refused(
                format!("{from} → {to}: {} finds its model by its library path", table.name),
                "table-path",
                400,
            ));
        }
        Ok(())
    }

    /// Whether `from` is a folder, and what lies at it weighs, by the listing; a refusal when no model lies there, or when it names one part
    /// of a split model, whose parts find each other by their names.
    fn what_lies_at(source: &End, files: &[Value], from: &str) -> Result<(bool, i64), MoveRefused> {
        let path_of = |file: &Value| Coerce::text(file.get("path"));
        let inside: Vec<&Value> = files.iter().filter(|file| StorePath::lies_in(&path_of(file), from)).collect();
        if inside.is_empty() {
            return Err(StoreRefused::refused(format!("no model lies at {from} in {}", source.place()), "unknown-file", 404));
        }
        let itself = inside.iter().find(|file| path_of(file) == from);
        if let Some(file) = itself.filter(|file| !Coerce::truthy(file.get("kind"))) {
            if Coerce::text(file.get("group")) != from {
                return Err(StoreRefused::refused(
                    format!("{from} is one part of a split model: rename the folder it lies in, and its parts go together"),
                    "split-part",
                    400,
                ));
            }
            // absent-ok: every row was made with its size.
            return Ok((false, Coerce::i64_or_zero(file.get("sizeBytes"))));
        }
        // absent-ok: as above.
        Ok((true, inside.iter().map(|file| Coerce::i64_or_zero(file.get("sizeBytes"))).sum()))
    }

    /// Refuses a file whose new name drops the ending it has (issue #238): a listing knows a model file by its ending, byte for byte
    /// (`StorePath::keeps_ending`), and a file renamed out of it would vanish from every list while the cells that name it followed it. A
    /// folder is listed by what it holds, not by its name's ending.
    fn keeps_its_ending(from: &str, to: &str, folder: bool) -> Result<(), MoveRefused> {
        if folder || StorePath::keeps_ending(from, to) {
            return Ok(());
        }
        Err(StoreRefused::refused(
            format!(
                "{from} → {to}: a model file keeps its ending \"{}\": the listings know a model by it, and the file would drop out of them",
                StorePath::ending(from)
            ),
            "other-ending",
            400,
        ))
    }

    /// Refuses a new path something already takes: a model the listing knows there or under it, a file the listing knows on the way to it,
    /// and on this controller's own disk whatever the disk itself holds there.
    fn free_at(source: &End, files: &[Value], root: &str, to: &str) -> Result<(), MoveRefused> {
        let taken = files
            .iter()
            .map(|file| (Coerce::text(file.get("path")), Coerce::truthy(file.get("kind"))))
            .find(|(path, folder)| StorePath::lies_in(path, to) || (!*folder && StorePath::lies_in(to, path)));
        let on_disk = source.kind == "local" && Path::new(root).join(to).symlink_metadata().is_ok();
        if let Some(path) = taken.map(|(path, _)| path).or_else(|| on_disk.then(|| to.to_string())) {
            return Err(StoreRefused::refused(format!("{to} is taken: {path} is there"), "name-taken", 409));
        }
        Ok(())
    }

    /// Refuses a rename another move, a download or another store has a hand in: a move holding either path, a download writing into either,
    /// and a store that holds something at either path too — a machine keeps a copy by its path alone, whichever store the controller served
    /// it from (`rules::StorePath`), so its copies would be either store's, and following them would be a guess. A store whose files cannot
    /// be read now is no store that holds nothing: it is a refusal too.
    fn nobody_else_at(&self, source: &End, busy: &BTreeSet<String>, root: &str, from: &str, to: &str) -> Result<(), MoveRefused> {
        if let Some(path) = [from, to].into_iter().find(|path| Self::held(busy, path)) {
            return Err(StoreRefused::refused(format!("already moving: {path}"), "busy", 409));
        }
        if let Some(path) = self.download_at(root, from, to) {
            return Err(StoreRefused::refused(format!("a download writes there: {path}"), "busy", 409));
        }
        let rows = StoreRegistry::of(self.app).statuses(false);
        for id in rows.iter().map(|row| Coerce::text(row.get("id"))).filter(|id| *id != source.id) {
            let other = End::of(&rows, &id, "other")?;
            let Some(theirs) = self.holdings(&other) else {
                return Err(StoreRefused::refused(
                    format!("whether {} holds {from} too cannot be read now: a rename waits until it can", other.place()),
                    "other-store",
                    409,
                ));
            };
            let both = theirs
                .into_iter()
                .find(|path| [from, to].iter().any(|place| StorePath::lies_in(path, place) || StorePath::lies_in(place, path)));
            if let Some(path) = both {
                return Err(StoreRefused::refused(
                    format!("{} holds {path} too: a machine's copy of it could be either store's", other.place()),
                    "other-store",
                    409,
                ));
            }
        }
        Ok(())
    }

    /// The paths another store holds, by its listing; `None` while the listing cannot say: a library whose look did not come back, or one
    /// cut short, or a models disk that does not read. A models disk that is not there holds nothing.
    fn holdings(&self, other: &End) -> Option<Vec<String>> {
        let paths = |files: &[Value]| files.iter().map(|file| Coerce::text(file.get("path"))).collect();
        if other.kind == "local" {
            if !self.app.models_dir().exists() {
                return Some(Vec::new());
            }
            let listing = ModelGc::of(self.app).list_unused();
            return Coerce::truthy(listing.get("ok")).then(|| paths(&Coerce::list(listing.get("files"))));
        }
        let rows = StoreRegistry::of(self.app).library_files(false, true);
        let row = rows.iter().find(|row| Coerce::text(row.get("id")) == other.id)?;
        let read = matches!(Coerce::text(row.get("state")).as_str(), "ok" | "low-space" | "read-only");
        let whole = Coerce::i64_or_zero(row.get("more")) == 0;
        (read && whole).then(|| paths(&Coerce::list(row.get("files"))))
    }

    /// A download still writing at either path, by its destination on this controller's disk: a rename under it would leave its next file in
    /// a folder of the old name.
    fn download_at(&self, root: &str, from: &str, to: &str) -> Option<String> {
        let models_dir = self.app.models_dir();
        let places = [Path::new(root).join(from), Path::new(root).join(to)];
        Downloads::of(self.app)
            .all()
            .values()
            .filter(|job| !Coerce::truthy(job.get("done")))
            // absent-ok: a job is made with its paths; one without names nowhere it writes.
            .flat_map(|job| job.get("filePaths").and_then(Value::as_array).cloned().unwrap_or_default())
            .map(|path| Coerce::text(Some(&path)))
            .find(|path| places.iter().any(|place| models_dir.join(path).starts_with(place)))
    }
}
