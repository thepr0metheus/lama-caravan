//! What the journal of actions learns from a download job (issue #488): the one record its end leaves, which no route waits to write.

use super::*;
use crate::store::journal::{Journal, Said};
use crate::web::journal::Journalled;

impl Downloads<'_> {
    /// Generate the reason from the error type, without the remote body, redirect or file-system diagnostic.
    pub(super) fn journal_failure(&self, error: &HttpError) -> Value {
        match error {
            HttpError::Status(status, _) => json!(format!("http {status}")),
            HttpError::Io(error) => json!(format!("downloadIo.{:?}", error.kind())),
            HttpError::BadAddress(address) => {
                let hub = self.app.hub();
                // Only a plain configured host is public. Never copy the failing address or its path.
                if !hub.is_empty()
                    && hub.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
                    && address.strip_prefix(hub).is_some_and(|rest| rest.starts_with('/'))
                {
                    return json!(format!("unknown url type: {hub}"));
                }
                json!("invalidDownloadAddress")
            }
        }
    }

    /// The journal's record of a job that ended (issue #488): a second record beside the one its start made, never a change of it. No
    /// route waits for a download — this is the only place that knows how one ended — and the record says which job it is by its ID, the
    /// same ID the route's record carries.
    pub(super) fn journal_ended(&self, job_id: &str, reason: Option<Value>) {
        // absent-ok: a job forgotten between its last byte and this moment has nothing more to say.
        let Some(job) = self.job(job_id) else {
            return;
        };
        let status = Coerce::text(job.get("status"));
        let mut outcome = json!({
            "ok": status == "done",
            // The word the page calls a failed job `error`; the journal says what happened to the download.
            "finished": if status == "error" { "failed" } else { status.as_str() },
        });
        if status == "error" {
            // Only the caller's typed reason can be public. The job's original error stays with the job.
            let public = reason.as_ref().map_or_else(|| json!("downloadFailed"), Journalled::failure_words);
            Coerce::put(&mut outcome, "error", public);
        }
        Journal::of(self.app).record(&Said {
            at: Coerce::whole(job.get("finished_at")),
            kind: Journal::DOWNLOAD,
            route: None,
            author: Self::author_of_job(&job),
            target: Self::target_of_job(job_id, &job),
            outcome,
        });
    }

    /// Who asked for the job, in the journal's words, from the `author` it carries: none where it names no one. The /hf page's download
    /// carries the operator who asked, or a `user` of none when nobody was proved — the same absence, said the same way.
    fn author_of_job(job: &Value) -> Value {
        let author = job.get("author").filter(|author| author.is_object());
        match author.and_then(|author| author.get("kind")).and_then(Value::as_str) {
            Some("operator") if author.and_then(|author| author.get("user")).is_none_or(Value::is_null) => Value::Null,
            Some("operator") | Some("agent") => author.cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        }
    }

    /// What the job was aimed at, in the journal's words: the job, its repository, its files and their bytes, as the job holds them.
    pub(crate) fn target_of_job(job_id: &str, job: &Value) -> Value {
        Journalled::cleared_for_the_record(&json!({
            "jobId": job_id,
            "repo": job.get("repo").cloned().unwrap_or(Value::Null),
            "fileNames": job.get("fileNames").cloned().unwrap_or_else(|| json!([])),
            "totalBytes": Coerce::i64_or_zero(job.get("total_bytes")),
        }))
    }
}
