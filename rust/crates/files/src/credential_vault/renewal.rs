//! An account's sign-in renewed. Its provider spends the old one when it gives a new one: a new one that is not kept is a sign-in lost, and a person has to
//! sign in again (issue #772). Three rules stand against that.
//! - With nowhere to write a new one none is asked for: a file of that size is written first, and taken away again. The sign-in there is goes on until its
//!   end, and whoever is refused after it hears why.
//! - One that was given and could not be written stays in the memory of the program that asked. That program goes by it, writes it again every few seconds,
//!   and holds the account's lock meanwhile, so that no other one asks with the spent sign-in.
//! - It is written over the one it follows and over no other: a person who signed in meanwhile, or took the account off, has the last word and waits for
//!   nobody.

use super::memory::{Obstacle, Unsaved};
use super::sign_in::SignIn;
use super::{AuthField, CredentialVault, TokenRequest, VaultError};
use crate::atomic::AtomicFile;
use crate::reading::Unread;
use os::FileLock;
use rules::{CloudProvider, PythonJson};
use serde_json::{Map, Value, json};
use std::io;
use std::sync::Arc;
use std::time::Duration;

/// What is asked of an account's sign-in.
#[derive(Debug, Clone, Copy)]
pub(super) struct Asked<'a> {
    pub(super) account: &'a str,
    /// Where a new one is asked for, and by whom; both empty for an account that does not say it.
    pub(super) token_url: &'a str,
    pub(super) client_id: &'a str,
    /// The provider refused the one there is: another is wanted, whenever that one ends.
    pub(super) force: bool,
    pub(super) now: i64,
}

impl<'a> Asked<'a> {
    /// What a request to `provider` asks at `now`.
    pub(super) fn by_request(provider: &'a CloudProvider, now: i64) -> Self {
        let (token_url, client_id) = (provider.token_url.as_str(), provider.client_id.as_str());
        Self { account: &provider.credential_account_id, token_url, client_id, force: false, now }
    }

    /// Whether a new one is to follow `kept`, and there is something to ask for it with.
    fn wants_another(&self, kept: &SignIn) -> bool {
        (self.force || kept.is_due(self.now)) && !kept.refresh().is_empty() && !self.token_url.is_empty()
    }
}

/// How long an asker stands for an account's turn while another program has it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Patience {
    /// In all, in whole seconds of the asker's clock too: longer than a provider is waited for.
    pub(super) wait: Duration,
    /// Between two attempts.
    pub(super) turn: Duration,
}

impl Patience {
    pub(super) const USUAL: Self = Self { wait: Duration::from_secs(20), turn: Duration::from_millis(100) };
}

/// What standing for an account's turn came to.
enum Turn {
    /// It is the asker's.
    Taken(FileLock),
    /// There is a sign-in to go by without it.
    NotNeeded(SignIn),
}

impl CredentialVault {
    /// How often a sign-in that could not be written is written again.
    pub const SAVE_EVERY: Duration = Duration::from_secs(10);
    /// With more of the old one left than this, in seconds, nobody waits for a new one, nor stands for a turn that another program has. A request that goes
    /// with it has the time to come to its provider: refused there for one that ended on the way, the account would rest for minutes.
    const GOOD_YET: i64 = 15;
    /// How long after one that stood in vain the next askers do not stand at all, in seconds.
    const NOT_STOOD_FOR: i64 = 30;
    /// How long a disk with no room is not tried again, in seconds: not every request writes a file to hear the same.
    const NOT_TRIED_FOR: i64 = 10;

    /// The field a request to `provider` goes with at once although a new sign-in is due: whoever asks for that one may do it beside the request (issue #787).
    /// None where no new one is due, and where the one there is has no more than `GOOD_YET` left: `field_for` has the word then.
    pub fn good_yet(&self, provider: &CloudProvider, now: i64) -> Option<AuthField> {
        if !provider.oauth {
            return None;
        }
        let asked = Asked::by_request(provider, now);
        // absent-ok: a document that has not read once has no sign-in to go by, and `field_for` says why.
        let kept = self.sign_in(asked.account).ok()?;
        (asked.wants_another(&kept) && kept.lasts(now, Self::GOOD_YET)).then(|| kept.field()).flatten()
    }

    /// The account's sign-in to go by, and a new one first when that is about to end.
    pub(super) fn renewed(&self, asked: &Asked<'_>, renew: TokenRequest<'_>) -> Result<SignIn, VaultError> {
        let kept = self.sign_in(asked.account)?;
        if !asked.wants_another(&kept) {
            if self.memory.is_well(asked.account) {
                self.say(asked.account, "there is one to go by again");
            }
            return Ok(kept);
        }
        match self.another(asked, &kept, renew) {
            // Its provider was not asked, so the one there is is as good as it was.
            Err(VaultError::Unread(_) | VaultError::Obstacle(Obstacle::NoRoom(_)))
                if !asked.force && kept.lasts(asked.now, 0) =>
            {
                Ok(kept)
            }
            said => said,
        }
    }

    /// The sign-in that follows `kept`: this asker's own renewal, or that of another.
    fn another(&self, asked: &Asked<'_>, kept: &SignIn, renew: TokenRequest<'_>) -> Result<SignIn, VaultError> {
        if let Some(no_room @ Obstacle::NoRoom(_)) = self.memory.refusal(asked.account, asked.now) {
            return Err(no_room.into());
        }
        // One that is not written yet goes to the document before the next is asked for: that is to be kept there too.
        self.settle(asked.account).map_err(|error| self.no_room(asked, error))?;
        // Refused before the lock is made: with the folder gone it would make an empty one in the place that is to come back.
        self.takes_changes()?;
        let turn = match self.turn(asked, kept)? {
            Turn::Taken(turn) => turn,
            Turn::NotNeeded(sign_in) => return Ok(sign_in),
        };
        // absent-ok: with no document there is no account in it, and nothing to renew.
        let document = self.document()?.unwrap_or_default();
        let spent = SignIn::of(document.get(asked.account));
        let is_new = !spent.is(kept) && !spent.is_due(asked.now);
        if is_new || !asked.wants_another(&spent) {
            return Ok(spent);
        }
        self.try_room(asked, &document)?;
        let refresh = spent.refresh();
        let form = [("grant_type", "refresh_token"), ("refresh_token", refresh.as_str()), ("client_id", asked.client_id)];
        let no_token = || io::Error::new(io::ErrorKind::InvalidData, "the renewal returned no access token");
        let given = renew(asked.token_url, &form).and_then(|said| spent.followed_by(&said, asked.now).ok_or_else(no_token));
        match given {
            Ok(given) => Ok(self.put_down(asked.account, Unsaved { given, spent }, turn)),
            Err(why) => {
                // Before the turn is let go: whoever has it next, and stood for this answer, is not to ask again.
                self.memory.fail(asked.account, &why);
                Err(why.into())
            }
        }
    }

    /// The sign-in of `account` as the last look at the document says it. A document that has not read once is the error.
    fn filed(&self, account: &str) -> Result<SignIn, Unread> {
        let look = self.file.look_soon();
        match look.unknown() {
            Some(unread) => Err(unread.clone()),
            None => Ok(SignIn::of(look.document.as_ref().and_then(|document| document.get(account)))),
        }
    }

    /// The sign-in of `account` to go by now: the document's, or the one that follows it and is not written yet.
    fn sign_in(&self, account: &str) -> Result<SignIn, Unread> {
        let Some(unsaved) = self.memory.unsaved(account) else {
            return self.filed(account);
        };
        // The document is asked before every answer: a person may have signed in, or taken the account off.
        if self.filed(account).is_ok_and(|filed| filed.is(&unsaved.spent)) {
            return Ok(unsaved.given);
        }
        match self.settle(account) {
            Ok(Some(filed)) => Ok(filed),
            // Another thread of this program settled it.
            Ok(None) => self.filed(account),
            Err(_) => Ok(unsaved.given),
        }
    }

    /// The account's turn: its lock. It is asked for again and again rather than waited for: whoever has it may have it for as long as the disk is full.
    /// Nothing is held meanwhile. One answer is for all of this program who stand for it, a failure too (issue #787): the next question would take as long.
    fn turn(&self, asked: &Asked<'_>, kept: &SignIn) -> Result<Turn, VaultError> {
        let failures = self.memory.failures(asked.account);
        let stood_in_vain = self.memory.refusal(asked.account, asked.now).is_some();
        // Whoever does not stand goes by the old one to its very end.
        let good_yet = if stood_in_vain { 0 } else { Self::GOOD_YET };
        let mut left = self.patience.wait;
        loop {
            let taken = FileLock::try_exclusive(&self.lock_file(&format!(".{}", asked.account)));
            let taken = taken.map_err(|error| self.no_room(asked, error.into()))?;
            // Looked at with the turn in hand: whoever had it noted its failure before it let the turn go.
            let failed = self.memory.failed_since(asked.account, failures);
            if let (Some(turn), None) = (taken, &failed) {
                return Ok(Turn::Taken(turn));
            }
            // Whoever has it may be a thread of this program, with a new sign-in that is not written; and a person may have signed in.
            let there = self.sign_in(asked.account)?;
            if !there.is(kept) && there.lasts(asked.now, 0) {
                return Ok(Turn::NotNeeded(there));
            }
            if !asked.force && kept.lasts(asked.now, good_yet) {
                return Ok(Turn::NotNeeded(kept.clone()));
            }
            if let Some(why) = failed {
                return Err(why.into());
            }
            if stood_in_vain {
                return Err(Obstacle::Held.into());
            }
            if left.is_zero() {
                let stood = i64::try_from(self.patience.wait.as_secs()).unwrap_or(i64::MAX);
                return Err(self.refused(asked, Obstacle::Held, stood.saturating_add(Self::NOT_STOOD_FOR)));
            }
            let pause = self.patience.turn.min(left);
            std::thread::sleep(pause);
            left -= pause;
        }
    }

    /// Refuses with nowhere to write a new sign-in. The file that is tried is larger than the document by the account's entry: a new token may be the longer
    /// one.
    fn try_room(&self, asked: &Asked<'_>, document: &Map<String, Value>) -> Result<(), VaultError> {
        let text = PythonJson::indented_letters(&json!([document, document.get(asked.account)]));
        AtomicFile::room_for(self.file.path(), text.as_bytes()).map_err(|error| self.no_room(asked, error.into()))
    }

    /// The refusal of an asker for whom nothing can be kept. A document that does not read has a refusal of its own.
    fn no_room(&self, asked: &Asked<'_>, error: VaultError) -> VaultError {
        match error {
            VaultError::Failed(why) => self.refused(asked, Obstacle::NoRoom(why.to_string()), Self::NOT_TRIED_FOR),
            other => other,
        }
    }

    /// The refusal of an asker because of `why`: said in the log once, and at once to those who ask in the next `seconds`.
    fn refused(&self, asked: &Asked<'_>, why: Obstacle, seconds: i64) -> VaultError {
        if self.memory.refuse(asked.account, why.clone(), asked.now..asked.now.saturating_add(seconds)) {
            self.say(asked.account, &format!("not renewed: {why}"));
        }
        why.into()
    }

    fn say(&self, account: &str, words: &str) {
        self.file.tell(&format!("sign-in of {account}: {words}"));
    }

    /// What there is to go by once the provider gave a new sign-in. It is written or, while it cannot be, kept here with the turn.
    fn put_down(&self, account: &str, unsaved: Unsaved, turn: FileLock) -> SignIn {
        match self.put_over(account, &unsaved) {
            Ok(filed) => filed,
            Err(error) => {
                let every = Self::SAVE_EVERY.as_secs();
                self.say(
                    account,
                    &format!("the new one is not written ({error}): it is gone by, and written again every {every} s"),
                );
                let given = unsaved.given.clone();
                self.memory.keep(account, unsaved, turn);
                given
            }
        }
    }

    /// Writes a new sign-in over the one it follows; what the document holds then. Another one there stays.
    fn put_over(&self, account: &str, unsaved: &Unsaved) -> Result<SignIn, VaultError> {
        let _held = self.lock_to_change(".write")?;
        // absent-ok: with no document there is no account in it to write to.
        let mut document = self.document()?.unwrap_or_default();
        if !document.get_mut(account).is_some_and(|entry| unsaved.put_into(entry)) {
            return Ok(SignIn::of(document.get(account)));
        }
        self.write_document(document)?;
        Ok(unsaved.given.clone())
    }

    /// Writes the new sign-in of `account` that waits here; what the document holds then, none when nothing waited. The error is why it waits on.
    pub(super) fn settle(&self, account: &str) -> Result<Option<SignIn>, VaultError> {
        let Some(unsaved) = self.memory.unsaved(account) else {
            return Ok(None);
        };
        let filed = self.put_over(account, &unsaved)?;
        if self.memory.let_go(account, &unsaved.given) {
            let is_written = filed.is(&unsaved.given);
            self.say(
                account,
                if is_written { "the new one is written" } else { "the new one is dropped: there is another by now" },
            );
        }
        Ok(Some(filed))
    }

    /// Writes every sign-in that waits here, where it can be: every `SAVE_EVERY`, and once more on the program's way out.
    pub fn save_unsaved(&self) {
        for (account, _) in self.memory.all_unsaved() {
            // What waits on was said when it began to.
            drop(self.settle(&account));
        }
    }

    /// The document to go by, a new sign-in in the place of the one it follows. None for no document, and for one that has not read once.
    pub fn in_force(&self) -> Option<Arc<Value>> {
        let mut document = self.file.look().document?;
        for (account, unsaved) in self.memory.all_unsaved() {
            if let Some(entry) = Arc::make_mut(&mut document).get_mut(&account) {
                unsaved.put_into(entry);
            }
        }
        Some(document)
    }
}

#[cfg(test)]
mod tests;
