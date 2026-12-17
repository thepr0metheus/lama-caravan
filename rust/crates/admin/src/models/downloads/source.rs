//! Source-specific publication and measured length receipts. External imports neither replace a working file nor borrow a hub credential.
//! A file whose source publishes its size and checksum (#352) is held to both before it counts: one fetched, before it is put into the
//! library; one already at its place, before the job takes it as its own. Each such file's verdict stays on the job, under `sums`.

use super::sum::{SourceSum, SumFlaw};
use super::*;

impl Downloads<'_> {
    pub(super) fn publish_file(file: &DownloadFile, partial: &Path, destination: &Path) -> Result<(), Stop> {
        if file.source_url.is_some() {
            std::fs::hard_link(partial, destination).map_err(|error| Stop::Failed(HttpError::Io(error)))?;
            std::fs::remove_file(partial).map_err(|error| Stop::Failed(HttpError::Io(error)))
        } else {
            std::fs::rename(partial, destination).map_err(|error| Stop::Failed(HttpError::Io(error)))
        }
    }

    pub(super) fn remember_length(file: &DownloadFile, partial: &Path, total: i64) {
        if file.source_url.is_some() && total > 0 {
            let mut manifest = Self::read_manifest(partial);
            if manifest.is_object() {
                Coerce::put(&mut manifest, "size", json!(total));
                drop(std::fs::write(Self::manifest_path(partial), PythonJson::spaced(&manifest)));
            }
        }
    }

    /// A fetched file with its source's sum, held to it before it is put into the library. Bytes that are not the source's go with their
    /// manifest, since a resume would start from them, and the job ends saying the file, its library folder and both figures. A file
    /// with no sum goes on as it came: its source publishes none the controller reads by.
    pub(super) fn hold_fetched(&self, job_id: &str, file: &DownloadFile, partial: &Path) -> Result<(), Stop> {
        let Some(sum) = &file.sum else { return Ok(()) };
        match sum.verify(partial) {
            Ok(()) => {
                self.held_to_sum(job_id, file, "same", true);
                Ok(())
            }
            Err(flaw) => {
                drop(std::fs::remove_file(partial));
                Self::drop_manifest(partial);
                self.held_to_sum(job_id, file, flaw.state(), true);
                Err(Self::sum_refusal(file, &flaw, "it is not put into the library"))
            }
        }
    }

    /// A file with its source's sum that already lies at its place counts only once it reads to the sum: it is then the job's, its bytes
    /// done. One that does not is left as it is, never written over, and the job ends saying so.
    pub(super) fn hold_present(&self, job_id: &str, file: &DownloadFile, sum: &SourceSum, place: &Path) -> Result<(), Stop> {
        match sum.verify(place) {
            Ok(()) => {
                let done = self.figure(job_id, "total_bytes_done") + file.size;
                self.update(job_id, json!({"total_bytes_done": done}));
                self.held_to_sum(job_id, file, "same", false);
                Ok(())
            }
            Err(flaw) => {
                self.held_to_sum(job_id, file, flaw.state(), false);
                Err(Self::sum_refusal(file, &flaw, "it lies there already, and the job does not write over it"))
            }
        }
    }

    /// The words a job ends with when a file is not its source's: the file, its folder in the library, what differs.
    fn sum_refusal(file: &DownloadFile, flaw: &SumFlaw, what: &str) -> Stop {
        let place = file.dest_path();
        let folder = place.rsplit_once('/').map_or(".", |(folder, _)| folder);
        let words = format!("{} in the library folder {folder}: {}; {what}", file.name, flaw.words());
        Stop::Failed(HttpError::Io(std::io::Error::other(words)))
    }

    /// The verdict on one file of a job held to sums: `same`, or the state its flaw names; `fetched`, whether this job brought its bytes.
    fn held_to_sum(&self, job_id: &str, file: &DownloadFile, state: &str, fetched: bool) {
        let mut jobs = self.jobs();
        let sums = jobs.get_mut(job_id).and_then(|job| job.get_mut("sums")).and_then(Value::as_object_mut);
        if let Some(sums) = sums {
            sums.insert(file.dest_path(), json!({"state": state, "fetched": fetched}));
        }
    }
}
