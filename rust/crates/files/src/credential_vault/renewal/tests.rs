//! A renewal with a full disk, and with another program at the same document. Two programs are two vaults here: `flock` holds them apart as it does two
//! processes. The provider and every token are made up.

use super::*;
use crate::followed::FollowedFile;
use rules::{CloudAccounts, CloudProvider, Credentials};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Barrier, Mutex};
use std::time::Instant;

const NOW: i64 = 1_000_000;
/// How long the provider's tokens are good for.
const LASTS: i64 = 3_600;
/// What an asker that is not to stand for a turn does not come near.
const AT_ONCE: Duration = Duration::from_secs(2);

/// A provider that changes both tokens at each renewal, and knows the last one alone.
#[derive(Default)]
struct Provider {
    given: AtomicU32,
    asked: AtomicU32,
}

impl Provider {
    fn renew(&self, form: &[(&str, &str)]) -> io::Result<Value> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let last = self.given.load(Ordering::SeqCst);
        if form[1] != ("refresh_token", format!("r{last}").as_str()) {
            return Err(io::Error::other("the renewal was refused: 400"));
        }
        self.given.store(last + 1, Ordering::SeqCst);
        Ok(json!({"access_token": format!("a{}", last + 1), "refresh_token": format!("r{}", last + 1), "expires_in": LASTS}))
    }

    fn asked(&self) -> u32 {
        self.asked.load(Ordering::SeqCst)
    }
}

/// Stands in the way of every write of a file by this thread: a folder in the place of the file the write goes through first.
struct InTheWay(PathBuf);

impl InTheWay {
    fn of(path: &Path) -> Self {
        let folder = AtomicFile::temporary(path);
        fs::create_dir(&folder).unwrap();
        Self(folder)
    }
}

impl Drop for InTheWay {
    fn drop(&mut self) {
        fs::remove_dir(&self.0).unwrap();
    }
}

/// A document with one signed-in account, and its provider.
struct Place {
    folder: PathBuf,
    provider: Provider,
    /// In the way of the writes that come after the provider has answered.
    in_the_way: RefCell<Option<InTheWay>>,
}

impl Place {
    /// The sign-in in it ends at `ends`.
    fn new(name: &str, ends: i64) -> Self {
        let folder = std::env::temp_dir().join(format!("caravan-renewal-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let place = Self { folder, provider: Provider::default(), in_the_way: RefCell::default() };
        place.put("a0", "r0", ends);
        place
    }

    fn path(&self) -> PathBuf {
        self.folder.join("provider-secrets.json")
    }

    fn sign_in(access: &str, refresh: &str, ends: i64) -> Value {
        json!({"accessToken": access, "refreshToken": refresh, "expiresAt": ends, "email": "nobody@example.invalid"})
    }

    /// Writes the document anew, by hand.
    fn put(&self, access: &str, refresh: &str, ends: i64) {
        let document = json!({"acc": {"oauth": Self::sign_in(access, refresh, ends), "apiKey": "k"}, "other": {"apiKey": "o"}});
        fs::write(self.path(), document.to_string()).unwrap();
    }

    fn written(&self) -> Value {
        serde_json::from_slice(&fs::read(self.path()).unwrap()).unwrap()
    }

    /// The tokens in the file.
    fn tokens(&self) -> [Value; 2] {
        let oauth = &self.written()["acc"]["oauth"];
        [oauth["accessToken"].clone(), oauth["refreshToken"].clone()]
    }

    /// The names of the files beside the document that are no lock.
    fn beside(&self) -> Vec<String> {
        let names = fs::read_dir(&self.folder).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap());
        names.filter(|name| name != "provider-secrets.json" && !name.ends_with(".lock")).collect()
    }

    fn program(&self) -> Program<'_> {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let said = Arc::clone(&lines);
        let say = Box::new(move |words: &str| said.lock().unwrap().push(words.to_string()));
        let mut vault = CredentialVault::over(Arc::new(FollowedFile::new(self.path(), say)));
        vault.patience = Patience { wait: Duration::from_millis(800), turn: Duration::from_millis(5) };
        Program { place: self, vault, lines }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.in_the_way.take();
        fs::remove_dir_all(&self.folder).unwrap();
    }
}

/// One program at the document: the controller or the entry.
struct Program<'a> {
    place: &'a Place,
    vault: CredentialVault,
    lines: Arc<Mutex<Vec<String>>>,
}

impl Program<'_> {
    fn account() -> CloudProvider {
        let account = json!({
            "id": "acc", "type": "openai-subscription", "accountType": "openai-subscription", "authMode": "oauth",
            "oauthConfig": {"tokenUrl": "https://auth.invalid/token", "clientId": "app"},
        });
        CloudAccounts::read(Some(&json!([account]))).provider("acc", &Credentials::default()).unwrap()
    }

    /// The token a client's request goes with at `now`.
    fn token(&self, now: i64) -> Result<Option<String>, VaultError> {
        let renew = |_: &str, form: &[(&str, &str)]| self.place.provider.renew(form);
        let field = self.vault.field_for(&Self::account(), now, &renew)?;
        Ok(field.map(|(_, bearer)| bearer.trim_start_matches("Bearer ").to_string()))
    }

    /// The token the board's own question goes with at `now`.
    fn board(&self, now: i64, force: bool) -> Result<String, VaultError> {
        let renew = |_: &str, form: &[(&str, &str)]| self.place.provider.renew(form);
        let oauth = self.vault.oauth("acc", ("https://auth.invalid/token", "app"), force, now, &renew)?;
        Ok(rules::Coerce::text(oauth.get("accessToken")))
    }

    /// Renews at `now`, with the disk full as soon as the provider has answered.
    fn renews_and_the_disk_is_full(&self, now: i64) {
        let renew = |_: &str, form: &[(&str, &str)]| {
            let given = self.place.provider.renew(form);
            *self.place.in_the_way.borrow_mut() = Some(InTheWay::of(&self.place.path()));
            given
        };
        let field = self.vault.field_for(&Self::account(), now, &renew).unwrap();
        assert_eq!(field.map(|(_, bearer)| bearer), Some("Bearer a1".to_string()), "whoever asked goes by it at once");
        assert_eq!(self.place.tokens(), ["a0", "r0"], "and it is not in the file");
    }

    fn said(&self) -> Vec<String> {
        std::mem::take(&mut self.lines.lock().unwrap())
    }

    /// Whether another program could take the account's turn now.
    fn turn_is_free(&self) -> bool {
        FileLock::try_exclusive(&self.vault.lock_file(".acc")).unwrap().is_some()
    }
}

fn no_room(refused: VaultError) -> bool {
    matches!(refused, VaultError::Obstacle(Obstacle::NoRoom(why)) if why.contains("directory"))
}

/// Asked with no room for the answer, the provider spent the sign-in there was, and the new one was lost: a person had to sign in again (issue #772).
#[test]
fn with_nowhere_to_write_a_new_one_none_is_asked_for_and_the_old_one_goes_on_to_its_end() {
    let place = Place::new("no-room", NOW + 59);
    let entry = place.program();
    let in_the_way = InTheWay::of(&place.path());
    for now in [NOW, NOW + 1, NOW + 58] {
        assert_eq!(entry.token(now).unwrap().as_deref(), Some("a0"), "{now}");
        assert_eq!(entry.board(now, false).unwrap(), "a0", "{now}");
    }
    assert!(no_room(entry.board(NOW + 58, true).unwrap_err()), "one the provider refused is no answer, whenever it ends");
    let refused = entry.token(NOW + 59).unwrap_err();
    assert_eq!(refused.to_string(), "there is nowhere to keep a new one (Is a directory (os error 21))");
    assert!(no_room(entry.board(NOW + 59, false).unwrap_err()));
    assert_eq!(entry.said(), ["sign-in of acc: not renewed: there is nowhere to keep a new one (Is a directory (os error 21))"]);
    assert!(entry.turn_is_free());
    drop(in_the_way);
    assert!(no_room(entry.token(NOW + 67).unwrap_err()), "a disk is not tried for every request");
    assert_eq!((place.provider.asked(), place.tokens()), (0, ["a0", "r0"].map(Value::from)));
    assert_eq!(entry.token(NOW + 68).unwrap().as_deref(), Some("a1"), "negative: with room again it is renewed as ever");
    assert_eq!((place.provider.asked(), place.tokens(), place.beside()), (1, ["a1", "r1"].map(Value::from), vec![]));
    entry.token(NOW + 69).unwrap();
    assert_eq!(entry.said(), ["sign-in of acc: there is one to go by again"]);
}

#[test]
fn one_that_was_given_and_not_written_is_gone_by_and_written_once_it_can_be() {
    let place = Place::new("unsaved", NOW + 59);
    let entry = place.program();
    entry.renews_and_the_disk_is_full(NOW);
    let not_written =
        "sign-in of acc: the new one is not written (Is a directory (os error 21)): it is gone by, and written again every 10 s";
    for now in [NOW, NOW + 59, NOW + LASTS - 60] {
        assert_eq!(
            (entry.token(now).unwrap().as_deref(), entry.board(now, false).unwrap().as_str()),
            (Some("a1"), "a1"),
            "{now}"
        );
        entry.vault.save_unsaved();
    }
    let document = entry.vault.in_force().unwrap();
    assert_eq!(document["acc"]["oauth"]["accessToken"], "a1", "the program's other questions go by it too");
    assert_eq!((&document["acc"]["apiKey"], &document["other"]["apiKey"]), (&json!("k"), &json!("o")));
    let shown = format!("{:?}", entry.vault);
    assert!(!["a0", "r0", "a1", "r1"].iter().any(|token| shown.contains(token)), "{shown}");
    assert_eq!((entry.said(), entry.turn_is_free()), (vec![not_written.to_string()], false));
    place.in_the_way.take();
    entry.vault.save_unsaved();
    assert_eq!((place.tokens(), place.provider.asked()), (["a1", "r1"].map(Value::from), 1));
    assert_eq!(place.written()["acc"]["oauth"]["email"], "nobody@example.invalid", "what the provider did not say stays");
    assert_eq!((entry.said(), entry.turn_is_free()), (vec!["sign-in of acc: the new one is written".to_string()], true));
    assert_eq!(entry.token(NOW + LASTS).unwrap().as_deref(), Some("a2"), "and the next one follows it");
}

/// The next one is to be kept too: with the first one still not in the file, nobody asks for it.
#[test]
fn one_that_waits_goes_on_to_its_own_end_and_is_written_before_the_next_is_asked_for() {
    let place = Place::new("unsaved-due", NOW + 59);
    let entry = place.program();
    entry.renews_and_the_disk_is_full(NOW);
    let ends = NOW + LASTS;
    assert_eq!(entry.token(ends - 1).unwrap().as_deref(), Some("a1"));
    assert!(no_room(entry.token(ends).unwrap_err()));
    assert_eq!((place.provider.asked(), place.tokens()), (1, ["a0", "r0"].map(Value::from)));
    place.in_the_way.take();
    assert_eq!(entry.token(ends + 10).unwrap().as_deref(), Some("a2"));
    assert_eq!((place.provider.asked(), place.tokens()), (2, ["a2", "r2"].map(Value::from)));
}

/// The file breaks while the provider is asked, by the hand of a person who edits it.
#[test]
fn one_that_waits_is_kept_while_its_file_does_not_read() {
    for (name, repaired, answer) in [("as-it-was", ("a0", "r0"), "a1"), ("another", ("p", "p"), "p")] {
        let place = Place::new(&format!("unread-{name}"), NOW + 59);
        let entry = place.program();
        let renew = |_: &str, form: &[(&str, &str)]| {
            fs::write(place.path(), "{\"acc\": ").unwrap();
            place.provider.renew(form)
        };
        let bearer = |now| entry.vault.field_for(&Program::account(), now, &renew).unwrap().map(|(_, bearer)| bearer);
        assert_eq!((bearer(NOW).as_deref(), bearer(NOW + 59).as_deref()), (Some("Bearer a1"), Some("Bearer a1")), "{name}");
        entry.vault.save_unsaved();
        assert_eq!(fs::read_to_string(place.path()).unwrap(), "{\"acc\": ", "{name}: nobody writes over it");
        place.put(repaired.0, repaired.1, NOW + LASTS);
        entry.vault.save_unsaved();
        assert_eq!(
            (entry.token(NOW + 60).unwrap().as_deref(), place.tokens()[0].as_str()),
            (Some(answer), Some(answer)),
            "{name}"
        );
        assert!(entry.turn_is_free(), "{name}");
    }
}

/// Two programs, one document. The one that could not write the new sign-in has the account's turn, and the other knows the spent one alone.
#[test]
fn another_program_does_not_ask_with_the_sign_in_the_first_one_has_spent() {
    let place = Place::new("held", NOW + 59);
    let (entry, controller) = (place.program(), place.program());
    entry.renews_and_the_disk_is_full(NOW);
    let began = Instant::now();
    assert_eq!(controller.token(NOW).unwrap().as_deref(), Some("a0"), "good for a while yet, it is gone by at once");
    assert_eq!(controller.board(NOW + 43, false).unwrap(), "a0", "16 s of it are left");
    assert!(began.elapsed() < controller.vault.patience.wait, "nobody stood for the turn: {:?}", began.elapsed());
    let refused = controller.board(NOW + 44, false).unwrap_err();
    assert!(matches!(refused, VaultError::Obstacle(Obstacle::Held)), "{refused:?}");
    assert_eq!(controller.token(NOW + 45).unwrap().as_deref(), Some("a0"), "who does not stand goes by it to its very end");
    assert!(matches!(controller.token(NOW + 59).unwrap_err(), VaultError::Obstacle(Obstacle::Held)));
    place.in_the_way.take();
    entry.vault.save_unsaved();
    assert_eq!(controller.token(NOW + 60).unwrap().as_deref(), Some("a1"), "written, it is the other's too");
    assert_eq!((place.provider.asked(), place.tokens()), (1, ["a1", "r1"].map(Value::from)));
    let held = "sign-in of acc: not renewed: it is being renewed in another place of the caravan, or a new one waits there to be written";
    assert_eq!(controller.said(), [held, "sign-in of acc: there is one to go by again"]);
}

#[test]
fn nobody_stands_for_a_turn_longer_than_told_and_the_next_do_not_stand_at_all() {
    assert_eq!((Patience::USUAL.wait, CredentialVault::NOT_STOOD_FOR), (Duration::from_secs(20), 30));
    let place = Place::new("patience", NOW + 59);
    let (entry, controller) = (place.program(), place.program());
    entry.renews_and_the_disk_is_full(NOW);
    let wait = controller.vault.patience.wait;
    let ended = NOW + 59;
    // Whether it stood, at the end of the old one and at each of the seconds after it.
    let stood = |ask: &dyn Fn() -> VaultError| {
        let began = Instant::now();
        let refused = ask();
        assert!(matches!(refused, VaultError::Obstacle(Obstacle::Held)), "{refused:?}");
        assert!(began.elapsed() < wait + AT_ONCE, "{:?}", began.elapsed());
        began.elapsed() >= wait
    };
    for (at, stands) in [(0, true), (0, false), (1, false), (29, false), (30, true), (31, false)] {
        assert_eq!(stood(&|| controller.token(ended + at).unwrap_err()), stands, "{at} s after its end");
    }
    let forced = place.program();
    for (at, stands) in [(0, true), (1, false), (30, true)] {
        assert_eq!(stood(&|| forced.board(NOW - LASTS + at, true).unwrap_err()), stands, "asked for by force, {at} s later");
    }
    assert_eq!(place.provider.asked(), 1);
}

/// A person who signs in anew or takes the account off waited for the renewal of another program, and a renewal that ended later wrote over what they did.
#[test]
fn a_person_has_the_last_word_over_a_renewal_and_waits_for_nobody() {
    /// What the person does by the board of `controller`, and what the entry goes by after it.
    type Deed = (&'static str, fn(&CredentialVault), Option<&'static str>);
    let deeds: [Deed; 3] = [
        (
            "signs in",
            |vault| vault.take_oauth("acc", rules::Coerce::fields(&Place::sign_in("p", "q", NOW + LASTS))).unwrap(),
            Some("p"),
        ),
        // A provider may leave one of the two tokens as it was.
        (
            "half anew",
            |vault| vault.take_oauth("acc", rules::Coerce::fields(&Place::sign_in("p", "r0", NOW + LASTS))).unwrap(),
            Some("p"),
        ),
        ("takes it off", |vault| drop(vault.delete("acc").unwrap()), None),
    ];
    for (deed, does, left) in deeds {
        // While the new one waits to be written.
        let place = Place::new("person", NOW + 59);
        let (entry, controller) = (place.program(), place.program());
        entry.renews_and_the_disk_is_full(NOW);
        // The person's own write is of another thread, and has room.
        let took = std::thread::scope(|scope| {
            let vault = &controller.vault;
            scope
                .spawn(move || {
                    let began = Instant::now();
                    does(vault);
                    began.elapsed()
                })
                .join()
                .unwrap()
        });
        assert!(took < AT_ONCE, "{deed}: {took:?}");
        assert!(!entry.turn_is_free(), "{deed}: the entry has the turn all the while");
        assert_eq!(entry.token(NOW + 1).unwrap().as_deref(), left, "{deed}");
        assert!(entry.turn_is_free(), "{deed}: and lets it go as soon as it sees that");
        place.in_the_way.take();
        entry.vault.save_unsaved();
        assert_eq!(place.written()["acc"]["oauth"]["accessToken"].as_str(), left, "{deed}");
        let dropped = "sign-in of acc: the new one is dropped: there is another by now";
        assert_eq!(entry.said().last().map(String::as_str), Some(dropped), "{deed}");

        // While the provider is asked.
        let place = Place::new("person-meanwhile", NOW + 59);
        let (entry, controller) = (place.program(), place.program());
        let renew = |_: &str, form: &[(&str, &str)]| {
            does(&controller.vault);
            place.provider.renew(form)
        };
        let field = entry.vault.field_for(&Program::account(), NOW, &renew).unwrap();
        assert_eq!(field.map(|(_, bearer)| bearer), left.map(|token| format!("Bearer {token}")), "{deed} meanwhile");
        assert_eq!(place.written()["acc"]["oauth"]["accessToken"].as_str(), left, "{deed} meanwhile");
        assert_eq!(place.written()["other"]["apiKey"], "o");
    }
}

/// The program that has the new one takes the account off itself: what is ended at the provider is the new one, for the other is spent.
#[test]
fn an_account_taken_off_gives_back_the_sign_in_that_waited() {
    let place = Place::new("taken-off", NOW + 59);
    let entry = place.program();
    entry.renews_and_the_disk_is_full(NOW);
    assert!(matches!(entry.vault.delete("acc"), Err(VaultError::Failed(_))), "the disk is full yet");
    assert_eq!((entry.token(NOW + 1).unwrap().as_deref(), entry.turn_is_free()), (Some("a1"), false), "and the account is whole");
    place.in_the_way.take();
    let removed = entry.vault.delete("acc").unwrap().unwrap();
    assert_eq!((&removed["oauth"]["refreshToken"], &removed["apiKey"]), (&json!("r1"), &json!("k")));
    assert_eq!((entry.token(NOW + 1).unwrap(), entry.turn_is_free()), (None, true));
    entry.vault.put_back("acc", &removed).unwrap();
    assert_eq!((entry.token(NOW + 1).unwrap().as_deref(), place.provider.asked()), (Some("a1"), 1));
}

/// Two requests of one program find the sign-in at its end. The new one is not written and keeps the turn it was asked for in: the other request, which stands
/// for that turn, goes by it.
#[test]
fn whoever_stands_for_a_turn_takes_what_its_own_program_was_given_meanwhile() {
    let place = Place::new("own-program", NOW);
    let mut vault = CredentialVault::over(Arc::new(FollowedFile::new(place.path(), Box::new(|_| {}))));
    vault.patience.turn = Duration::from_millis(5);
    let vault = &vault;
    let bearer = |renew: TokenRequest<'_>| vault.field_for(&Program::account(), NOW, renew).unwrap().unwrap().1;
    let answers = std::thread::scope(|scope| {
        let other = RefCell::new(None);
        let renew = |_: &str, form: &[(&str, &str)]| {
            // The turn is taken by now.
            *other.borrow_mut() = Some(scope.spawn(move || bearer(&|_, _| panic!("the provider is asked twice"))));
            std::thread::sleep(Duration::from_millis(100));
            let given = place.provider.renew(form);
            *place.in_the_way.borrow_mut() = Some(InTheWay::of(&place.path()));
            given
        };
        let first = bearer(&renew);
        [first, other.take().unwrap().join().unwrap()]
    });
    assert_eq!((answers, place.tokens()), (["Bearer a1"; 2].map(String::from), ["a0", "r0"].map(Value::from)));
}

/// Both programs find the sign-in at its end, with several requests in each.
#[test]
fn of_two_programs_that_renew_at_once_one_asks() {
    for round in 0..5 {
        let place = Place::new(&format!("at-once-{round}"), NOW);
        let vaults = [(); 2].map(|()| {
            let mut vault = CredentialVault::over(Arc::new(FollowedFile::new(place.path(), Box::new(|_| {}))));
            vault.patience.turn = Duration::from_millis(5);
            vault
        });
        let (provider, start) = (&place.provider, Barrier::new(8));
        let answers: Vec<Option<String>> = std::thread::scope(|scope| {
            let askers: Vec<_> = (0..8)
                .map(|number| {
                    let (vault, start) = (&vaults[number % 2], &start);
                    scope.spawn(move || {
                        let renew = |_: &str, form: &[(&str, &str)]| {
                            std::thread::sleep(Duration::from_millis(50));
                            provider.renew(form)
                        };
                        start.wait();
                        vault.field_for(&Program::account(), NOW, &renew).unwrap().map(|(_, bearer)| bearer)
                    })
                })
                .collect();
            askers.into_iter().map(|asker| asker.join().unwrap()).collect()
        });
        assert_eq!(answers, vec![Some("Bearer a1".to_string()); 8], "round {round}");
        assert_eq!((provider.asked(), place.tokens()), (1, ["a1", "r1"].map(Value::from)), "round {round}");
    }
}
