//! A paused job keeps its worker and file cursor. The worker releases the HTTP body and parks until a command wakes it.

use super::*;

impl Downloads<'_> {
    const PAUSING: &str = "pausing";
    const PAUSED: &str = "paused";

    fn is_stopping(job: &Value) -> bool {
        Coerce::truthy(job.get("done")) || Coerce::truthy(job.get("cancel"))
    }

    fn status_is(job: &Value, status: &str) -> bool {
        job.get("status").and_then(Value::as_str) == Some(status)
    }

    pub(super) fn is_pausing(&self, job_id: &str) -> bool {
        self.jobs().get(job_id).is_some_and(|job| Self::status_is(job, Self::PAUSING))
    }

    pub(super) fn retry_state(&self, job_id: &str, status: &str, error: Value) {
        if let Some(job) = self.jobs().get_mut(job_id).filter(|job| !Self::status_is(job, Self::PAUSING)) {
            job["status"] = json!(status);
            job["error"] = error;
        }
    }

    pub(super) fn wait_if_paused(&self, job_id: &str, partial: &Path) -> Result<(), Stop> {
        let mut jobs = self.jobs();
        loop {
            let job = jobs.get_mut(job_id).filter(|job| !Self::is_stopping(job)).ok_or(Stop::Cancelled)?;
            if Self::status_is(job, Self::PAUSING) {
                // Between files there may be a manifest already but no bytes yet. Leave a scan entry for a restart.
                let bytes = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(partial)
                    .and_then(|file| file.metadata())
                    .map_err(|error| Stop::Failed(HttpError::Io(error)))?
                    .size() as i64;
                // absent-ok: the record initializes both byte counters before the worker starts.
                let completed =
                    Coerce::i64_or_zero(job.get("total_bytes_done")) - Coerce::i64_or_zero(job.get("file_bytes_done"));
                job["file_bytes_done"] = json!(bytes);
                job["total_bytes_done"] = json!(completed + bytes);
                job["status"] = json!(Self::PAUSED);
                job["error"] = Value::Null;
            }
            if !Self::status_is(job, Self::PAUSED) {
                return Ok(());
            }
            jobs = self.app.downloads.continued.wait(jobs).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Requests a pause. The worker reports `paused` once it has stopped writing.
    pub fn pause(&self, job_id: &str) -> Option<String> {
        let mut jobs = self.jobs();
        let job = jobs.get_mut(job_id).filter(|job| !Self::is_stopping(job))?;
        match job.get("status").and_then(Value::as_str)? {
            "running" | "retrying" => job["status"] = json!(Self::PAUSING),
            Self::PAUSING | Self::PAUSED => {}
            _ => return None,
        }
        job.get("status")?.as_str().map(str::to_owned)
    }

    /// Continues the same job and leaves its progress counters in place.
    pub fn resume_paused(&self, job_id: &str, accepted: impl FnOnce(&str, &mut Value)) -> bool {
        let mut jobs = self.jobs();
        let Some(job) = jobs.get_mut(job_id).filter(|job| !Self::is_stopping(job) && Self::status_is(job, Self::PAUSED)) else {
            return false;
        };
        accepted(job_id, job);
        job["status"] = json!("running");
        self.app.downloads.continued.notify_all();
        true
    }

    /// Deletes only the current partial of a parked worker. The job retains ownership of its paths until cancellation finishes.
    pub fn discard_paused(&self, models_dir: &str, job_id: &str) -> Result<i64, String> {
        let mut jobs = self.jobs();
        let job = jobs
            .get_mut(job_id)
            .filter(|job| !Self::is_stopping(job) && Self::status_is(job, Self::PAUSED))
            .ok_or_else(|| "job is not paused".to_string())?;
        let path = job.get("current_path").and_then(Value::as_str).ok_or_else(|| "job has no current file".to_string())?;
        let partial = Path::new(models_dir).join(format!("{path}.part"));
        let freed = Self::remove_partial(Path::new(models_dir), &partial)?;
        job["cancel"] = json!(true);
        self.app.downloads.continued.notify_all();
        Ok(freed)
    }

    /// Asks a running job to stop; the job as it stands, none when it is gone or done.
    pub fn cancel(&self, job_id: &str) -> Option<Value> {
        let mut jobs = self.jobs();
        let job = jobs.get_mut(job_id).filter(|job| !Coerce::truthy(job.get("done")))?;
        job["cancel"] = json!(true);
        self.app.downloads.continued.notify_all();
        Some(job.clone())
    }
}
