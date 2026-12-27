//! What it takes to reach a provider outside a request's own leg: the connection's trust, the field a request goes with, a renewed token and
//! an account's usage page.

use crate::clock::Clock;
use crate::drain::{Drain, OpenConnection};
use crate::log::Log;
use crate::pool_steps::{PageMiss, UsagePages};
use crate::upstream::UpstreamCall;
use files::{AuthField, CredentialVault, FollowedFile, Settings, VaultError};
use net::{Dial, Stream, Target, TlsError, TrustedRoots};
use rules::{BaseUrl, CloudProvider, Credentials};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{self, BufReader, Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use wire::{AnswerBody, AnswerHeadReader, Percent};

/// The credential document, the trusted certificates, the clock and this process's way out.
pub struct ProviderAccess {
    vault: CredentialVault,
    /// The certificates, or why there are none: said at start, and said again by each provider's leg that needs them.
    roots: Result<TrustedRoots, TlsError>,
    clock: Arc<dyn Clock>,
    drain: Arc<Drain>,
    /// When a new sign-in was asked for beside the requests last, by its account.
    asked_beside: Mutex<BTreeMap<String, i64>>,
}

impl ProviderAccess {
    const USAGE_PATH: &'static str = "/backend-api/wham/usage";
    /// How long the usage page is waited for.
    const PAGE_TIMEOUT: Duration = Duration::from_secs(10);
    /// How long a token's renewal is waited for.
    const RENEW_TIMEOUT: Duration = Duration::from_secs(15);
    /// How long after a new sign-in was asked for beside the requests it is not asked for again, in seconds: one that does not come is not asked for by each of
    /// them.
    const ASKED_BESIDE_EVERY: i64 = 15;
    /// The most read of either answer.
    const ANSWER_MAX: u64 = 1 << 20;

    /// The access through the document in `secrets`, trusting `cert_file` or the system's certificates. `drain` does not let this process end over a renewal.
    pub fn new(secrets: Arc<FollowedFile>, cert_file: Option<PathBuf>, clock: Arc<dyn Clock>, drain: Arc<Drain>) -> Self {
        let roots = TrustedRoots::read(cert_file);
        match &roots {
            Ok(roots) => Log::line(&format!("caravan-proxy: {}", roots.said())),
            Err(error) => Log::line(&format!("caravan-proxy: no provider can be reached over TLS: {}", error.0)),
        }
        Self { vault: CredentialVault::over(secrets), roots, clock, drain, asked_beside: Mutex::default() }
    }

    /// A connection to `target` for a request, over TLS where its address says so, within the time any connection of a request may take.
    /// `look_around` runs at each turn of a wait: it says whether to go on.
    pub fn dial<E: From<io::Error>>(&self, target: &Target, look_around: &mut dyn FnMut() -> Result<(), E>) -> Result<Stream, E> {
        if target.tls {
            return UpstreamCall::DIAL.secured(self.roots()?, &target.host, target.port, look_around);
        }
        UpstreamCall::DIAL.open(&target.host, target.port, look_around).map(Stream::Plain)
    }

    /// The certificates a provider's is checked against.
    fn roots(&self) -> io::Result<&TrustedRoots> {
        self.roots.as_ref().map_err(|error| io::Error::new(io::ErrorKind::NotFound, error.0.clone()))
    }

    /// The field a request to `provider` goes with; `None`: no usable credential. A sign-in near its end goes at once, and the one that is to follow it is asked
    /// for beside the request: its provider may take 15 s to answer, or never do (issue #787). One that ended, or is just about to, is waited for, and the error
    /// is why there is no new one.
    pub fn field_for(self: &Arc<Self>, provider: &CloudProvider) -> Result<Option<AuthField>, VaultError> {
        let now = self.clock.epoch() as i64;
        match self.vault.good_yet(provider, now) {
            Some(field) if self.renews_beside(provider, now) => Ok(Some(field)),
            _ => self.renewed(provider, now, &self.drain.connection()),
        }
    }

    /// The field of the sign-in there is once a new one that is due has come. This process does not end meanwhile, `_held` by its way out: the provider spends
    /// the old sign-in as it gives the new one, and one that nobody was left to write would be lost (issue #772).
    fn renewed(&self, provider: &CloudProvider, now: i64, _held: &OpenConnection) -> Result<Option<AuthField>, VaultError> {
        self.vault.field_for(provider, now, &|url, form| self.renew(url, form))
    }

    /// Asks for the new sign-in of `provider` in a thread of its own, unless one did a moment ago. Whether a request may go without it: one no thread could be
    /// started for asks itself.
    fn renews_beside(self: &Arc<Self>, provider: &CloudProvider, now: i64) -> bool {
        let account = &provider.credential_account_id;
        {
            let mut asked = self.asked_beside.lock().unwrap_or_else(PoisonError::into_inner);
            if asked.get(account).is_some_and(|at| (*at..*at + Self::ASKED_BESIDE_EVERY).contains(&now)) {
                return true;
            }
            asked.insert(account.clone(), now);
        }
        let (access, provider, held) = (Arc::clone(self), provider.clone(), self.drain.connection());
        let asker = std::thread::Builder::new().name("sign-in".into()).spawn(move || {
            // The vault says the other reasons itself. Of this one the kind alone is said: its words may name the provider's address.
            if let Err(VaultError::Failed(why)) = access.renewed(&provider, now, &held) {
                let account = &provider.credential_account_id;
                Log::line(&format!(
                    "caravan-proxy: sign-in of {account}: no new one yet ({}), the one there is goes on",
                    why.kind()
                ));
            }
        });
        if let Err(error) = &asker {
            Log::line(&format!("caravan-proxy: no thread to ask for a new sign-in: {error}"));
        }
        asker.is_ok()
    }

    /// Writes the new sign-ins that could not be written when they were given, again and again until the process ends: a proxy on its way out finishes its
    /// requests by them, and no other one asks for another meanwhile.
    pub fn keep_sign_ins(self: &Arc<Self>) {
        let access = Arc::clone(self);
        let keeper = std::thread::Builder::new().name("sign-ins".into()).spawn(move || {
            loop {
                std::thread::sleep(CredentialVault::SAVE_EVERY);
                access.save_sign_ins();
            }
        });
        if let Err(error) = keeper {
            Log::line(&format!("caravan-proxy: no thread to write a new sign-in again: {error}"));
        }
    }

    /// One more attempt at every new sign-in that is not written.
    pub fn save_sign_ins(&self) {
        self.vault.save_unsaved();
    }

    fn renew(&self, url: &str, form: &[(&str, &str)]) -> io::Result<Value> {
        let place =
            BaseUrl::read(url).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the token's address does not read"))?;
        let body: Vec<String> = form.iter().map(|(name, value)| format!("{name}={}", Percent::encode(value))).collect();
        let fields =
            [("Content-Type", "application/x-www-form-urlencoded".to_string()), ("Accept", "application/json".to_string())];
        let stream = self.connect(&place, Self::RENEW_TIMEOUT)?;
        let (status, answer) = Self::ask(stream, &place, "POST", &place.path, &fields, body.join("&").as_bytes())?;
        if status >= 400 {
            return Err(io::Error::other(format!("the renewal was refused: {status}")));
        }
        serde_json::from_slice(&answer).map_err(io::Error::other)
    }

    /// A connection of one question's own, each wait on it `timeout` long at the most.
    fn connect(&self, place: &BaseUrl, timeout: Duration) -> io::Result<Stream> {
        let socket = Dial { turn: timeout, limit: timeout }.open::<io::Error>(&place.host, place.port, &mut || Ok(()))?;
        socket.set_read_timeout(Some(timeout))?;
        socket.set_write_timeout(Some(timeout))?;
        if place.tls {
            return self.roots()?.wrap::<io::Error>(socket, &place.host, &mut || {
                Err(io::Error::new(io::ErrorKind::TimedOut, "the handshake timed out"))
            });
        }
        Ok(Stream::Plain(socket))
    }

    /// One question on `stream`, and its whole answer.
    fn ask(
        mut stream: Stream,
        place: &BaseUrl,
        method: &str,
        path: &str,
        fields: &[(&str, String)],
        body: &[u8],
    ) -> io::Result<(u16, Vec<u8>)> {
        let mut head =
            format!("{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAccept-Encoding: identity\r\n", place.netloc);
        for (name, value) in fields {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        if !body.is_empty() {
            head.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        head.push_str("\r\n");
        stream.write_all(head.as_bytes())?;
        stream.write_all(body)?;
        stream.flush()?;
        let mut source = BufReader::new(stream);
        let answer_head = AnswerHeadReader::new().read(&mut source)?;
        let mut out = Vec::new();
        AnswerBody::new(source, &answer_head, method).take(Self::ANSWER_MAX).read_to_end(&mut out)?;
        Ok((answer_head.status, out))
    }
}

/// `Arc<ProviderAccess>` as the pools' way to a usage page: both the pools and the requests hold the one access.
pub struct SharedAccess(pub Arc<ProviderAccess>);

impl UsagePages for SharedAccess {
    fn page(&self, settings: &Settings, provider: &CloudProvider) -> Result<Value, PageMiss> {
        let access = &self.0;
        let (_, auth) = access.field_for(provider).ok().flatten().ok_or(PageMiss::Unread)?;
        let place = BaseUrl::read(&provider.base_url).ok_or(PageMiss::Unread)?;
        // absent-ok: a token that names no account goes with an empty field.
        let account = auth.strip_prefix("Bearer ").and_then(Credentials::account_claim).unwrap_or_default();
        let mut fields = vec![
            ("Accept", "application/json".to_string()),
            ("Authorization", auth),
            ("originator", "pi".to_string()),
            ("chatgpt-account-id", account),
        ];
        if let Some(name) = settings.client_name.word() {
            fields.push(("User-Agent", name.to_string()));
        }
        let stream = access.connect(&place, ProviderAccess::PAGE_TIMEOUT).map_err(|_| PageMiss::Unreached)?;
        let said = ProviderAccess::ask(stream, &place, "GET", ProviderAccess::USAGE_PATH, &fields, &[]);
        let (status, answer) = said.map_err(|_| PageMiss::Unread)?;
        if status >= 400 {
            return Err(PageMiss::Unread);
        }
        serde_json::from_slice(&answer).map_err(|_| PageMiss::Unread)
    }
}

#[cfg(test)]
mod tests;
