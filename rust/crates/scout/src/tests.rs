//! What this crate's tests stand on: a folder of a test's own, a clock in the test's hand, disks that have what the test says, a machine with no tools, and an
//! HTTP server that answers what the test says. Nothing here reaches the network or the machine's real state.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a helper of a test may stop where it found something wrong"
)]

use crate::commands::{Commands, NoAnswer, Ran};
use crate::models::{Space, SpaceUnder, Walk};
use net::Sha256;
use os::clock::Clock;
use rules::{CopiesProbe, Pieces, Unpaired};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::Duration;

#[path = "../../../tests/folder_names.rs"]
mod folder_names;

/// A folder of a test's own, gone when the test ends, whichever way it ends.
pub struct TestFolder {
    /// Where it is.
    pub path: PathBuf,
}

impl TestFolder {
    /// The folder of the test named `name`. Another test that gives this name is stopped: the two would have one folder.
    pub fn new(name: &str) -> Self {
        folder_names::FolderName::take(name);
        let path = std::env::temp_dir().join(format!("caravan-scout-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&path));
        std::fs::create_dir_all(&path).unwrap();
        Self { path: std::fs::canonicalize(&path).unwrap() }
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.path));
    }
}

/// A clock in the test's hand: it stands where it was put.
#[derive(Debug, Default)]
pub struct HandClock {
    millis: AtomicU64,
}

impl HandClock {
    /// Standing at `seconds`.
    pub fn at(seconds: u64) -> Arc<Self> {
        let clock = Self::default();
        clock.millis.store(seconds * 1000, Ordering::SeqCst);
        Arc::new(clock)
    }

    /// Goes on by `seconds`.
    pub fn pass(&self, seconds: u64) {
        self.millis.fetch_add(seconds * 1000, Ordering::SeqCst);
    }
}

impl Clock for HandClock {
    fn epoch(&self) -> f64 {
        self.millis.load(Ordering::SeqCst) as f64 / 1000.0
    }

    fn monotonic(&self) -> f64 {
        self.epoch()
    }

    fn thread_cpu(&self) -> Option<f64> {
        None
    }

    /// A rest passes on this clock, and on no other.
    fn sleep(&self, duration: Duration) {
        self.millis.fetch_add(u64::try_from(duration.as_millis()).unwrap(), Ordering::SeqCst);
    }
}

/// A clock at whose next look something happens on the machine: between two questions, the second of which looks at the clock first.
#[derive(Default)]
pub struct AtNextLook(Mutex<Option<Box<dyn FnOnce() + Send>>>);

impl AtNextLook {
    /// What happens at its next look, once.
    pub fn set(&self, happens: impl FnOnce() + Send + 'static) {
        *self.0.lock().unwrap() = Some(Box::new(happens));
    }
}

impl Clock for AtNextLook {
    fn epoch(&self) -> f64 {
        let happens = self.0.lock().unwrap().take();
        if let Some(happens) = happens {
            happens();
        }
        1_000.0
    }

    fn monotonic(&self) -> f64 {
        self.epoch()
    }

    fn thread_cpu(&self) -> Option<f64> {
        None
    }
}

/// The disks in the test's hand: the disk under a folder the test spoke of is what the test said, and any other is roomy in
/// both its size and its free space — enough for any copy or move a test asks for and for any budget it can name — so that no
/// test is refused for the disk it runs on; 28 of them went red with under 2 GB free in their temporary folder (2026-11-07).
/// The bound over a budget (#164) is read from these figures too, which is why a test says a disk's size and not only its
/// free space: a rule about a limit cannot live in the number of the disk the test happens to run on.
#[derive(Default)]
pub struct HandDisks {
    blocks: Mutex<BTreeMap<PathBuf, u64>>,
    said: Mutex<BTreeMap<PathBuf, Option<Space>>>,
    /// The files whose room comes back once they are gone.
    given_back: Mutex<BTreeMap<PathBuf, u64>>,
}

impl HandDisks {
    /// What a disk nobody spoke of is: big enough for any figure a test names.
    const ROOMY: u64 = 1 << 50;

    /// From now on the disk under `folder` is `space`; `None`: it does not say.
    pub fn has(&self, folder: &Path, space: Option<Space>) {
        self.said.lock().unwrap().insert(folder.to_path_buf(), space);
    }

    /// The same disk, roomy, with `free` bytes free for its user — for a test that asks what happens when a disk fills up.
    pub fn has_free(&self, folder: &Path, free: u64) {
        self.has(folder, Some(Space::of(Self::ROOMY, free)));
    }
}

impl HandDisks {
    pub fn allocation(&self, path: &Path, bytes: u64) {
        self.blocks.lock().unwrap().insert(path.to_path_buf(), bytes);
    }

    /// The disk of `path` has as many bytes more once the file is gone.
    pub fn gives_back(&self, path: &Path, bytes: u64) {
        self.given_back.lock().unwrap().insert(path.to_path_buf(), bytes);
    }
}

impl SpaceUnder for HandDisks {
    fn allocation_bytes(&self, path: &Path, meta: &std::fs::Metadata) -> u64 {
        self.blocks.lock().unwrap().get(path).copied().unwrap_or(meta.len())
    }

    fn under(&self, folder: &Path) -> Option<Space> {
        let said = self.said.lock().unwrap();
        // The word on the deepest folder that holds this one.
        let word = said.iter().filter(|(root, _)| folder.starts_with(root)).max_by_key(|(root, _)| root.components().count());
        let (root, space) =
            word.map_or_else(|| (None, Some(Space::of(Self::ROOMY, Self::ROOMY))), |(root, space)| (Some(root), space.clone()));
        let given_back = self.given_back.lock().unwrap();
        // One that stands aside for its last question holds its room all the same (issue #763).
        let aside = |path: &Path| path.with_file_name(format!(".caravan-leaving-{}", path.file_name().unwrap().display()));
        let is_gone = |path: &Path| !path.exists() && !aside(path).exists();
        let back = given_back.iter().filter(|(path, _)| root.is_some_and(|root| path.starts_with(root)) && is_gone(path));
        let back: u64 = back.map(|(_, bytes)| bytes).sum();
        space.map(|space| Space { free: space.free + back, ..space })
    }
}

/// A machine with no tools: whatever a program under test would run is not there, so nothing of the machine is asked — no `ss`, no `lsof`, no `nvidia-smi`.
pub struct NoTools;

impl Commands for NoTools {
    fn run(&self, _argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
        Err(NoAnswer::NotFound)
    }
}

/// The door of a server of a test's own, open until this goes. A listener nobody closes is a file the test program holds to its end. One run of
/// these tests makes several hundred servers, and in GitLab's container that was more files than a program may hold (issue #770).
struct Door {
    at: SocketAddr,
    shut: Arc<AtomicBool>,
}

impl Door {
    /// Open: each connection goes to `take`, one after another, on a thread of the door's own.
    fn open(listener: TcpListener, mut take: impl FnMut(TcpStream) + Send + 'static) -> Self {
        let (at, shut) = (listener.local_addr().unwrap(), Arc::new(AtomicBool::new(false)));
        let seen = Arc::clone(&shut);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if seen.load(Ordering::SeqCst) {
                    break;
                }
                take(stream);
            }
        });
        Self { at, shut }
    }

    fn address(&self) -> String {
        format!("http://{}", self.at)
    }
}

impl Drop for Door {
    /// The thread waits for a connection: this one tells it to look, and it goes with its listener.
    fn drop(&mut self) {
        self.shut.store(true, Ordering::SeqCst);
        drop(TcpStream::connect(self.at));
    }
}

/// An HTTP server that answers what the test says: one request on a connection, the answer's bytes as they are, and then it closes. So an answer can be cut
/// anywhere. It stands in for the controller, for as long as the test holds it.
pub struct StandIn {
    address: String,
    heads: Arc<Mutex<Vec<String>>>,
    probes: Arc<Mutex<Probes>>,
    _door: Door,
}

/// What a made-up controller says of the file a scout puts into its folder of copies for a moment (`CopiesProbe`): that no library sees it, until a test says another. It is answered for every test
/// alike, and counted by itself.
#[derive(Default)]
struct Probes {
    /// The folder of its library, when that lies on this disk.
    library: Option<PathBuf>,
    /// Whether it says that nobody can tell.
    is_unsure: bool,
    heard: usize,
}

impl Probes {
    /// The answer; `None`: another question.
    fn answer(&mut self, head: &str) -> Option<Vec<u8>> {
        let query = head.split_whitespace().nth(1)?.strip_prefix("/api/models/download?path=")?;
        let name = query.split('&').next().filter(|name| CopiesProbe::is(name))?;
        self.heard += 1;
        let is_seen = self
            .library
            .as_ref()
            .is_some_and(|library| Walk::entries(library).iter().any(|path| path.file_name().is_some_and(|found| found == name)));
        let mut above = self.library.iter().flat_map(|library| library.ancestors().skip(1));
        let holds = if above.any(|above| above.join(name).is_file()) { ", \"holdsLibrary\": true" } else { "" };
        let word = match (self.is_unsure, is_seen) {
            (true, _) => Unpaired::Unknown,
            (false, true) => Unpaired::Moved,
            (false, false) => Unpaired::GoesFirst,
        };
        let body = format!("{{\"ok\": false, \"error\": \"no library has it\", \"unpaired\": \"{}\"{holds}}}", word.word());
        Some(StandIn::answer("404 Not Found", body.as_bytes()))
    }
}

/// What a controller says of the pieces of a file of these bytes.
pub fn pieces_of(bytes: &[u8]) -> String {
    let read = |piece: &mut [u8], from: u64| {
        let from = from as usize;
        piece.copy_from_slice(&bytes[from..from + piece.len()]);
        Ok::<(), ()>(())
    };
    Pieces::of(bytes.len() as u64, read, Sha256::of).unwrap()
}

impl StandIn {
    /// The answer of a controller whose library has the file of a copy, of these bytes, at rest and all of it.
    pub fn has(bytes: &[u8]) -> Vec<u8> {
        let head = format!(
            "206 Partial Content\r\nX-Caravan-Source: one\r\nX-Caravan-At-Rest: yes\r\nX-Caravan-Pieces: {}\r\nContent-Range: bytes 0-0/{}",
            pieces_of(bytes),
            bytes.len()
        );
        Self::answer(&head, &bytes[..1])
    }

    /// Serving: `answer` takes the head of a request, as it came, and gives the bytes that go back.
    pub fn serving(answer: impl Fn(&str) -> Vec<u8> + Send + 'static) -> Self {
        Self::on(TcpListener::bind("127.0.0.1:0").unwrap(), answer)
    }

    /// The same on a port the test took itself.
    pub fn on(listener: TcpListener, answer: impl Fn(&str) -> Vec<u8> + Send + 'static) -> Self {
        let (heads, probes) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Probes::default())));
        let (kept, probed) = (Arc::clone(&heads), Arc::clone(&probes));
        // The answers of the test are made one after another, on a thread of their own: what a scout does while it waits for one may ask about its folder.
        let (to_answer, asked) = mpsc::channel::<(TcpStream, String)>();
        std::thread::spawn(move || {
            for (mut stream, head) in asked {
                kept.lock().unwrap().push(head.clone());
                drop(stream.write_all(&answer(&head)));
            }
        });
        let door = Door::open(listener, move |mut stream| {
            let mut head = vec![0u8; 16 * 1024];
            let read = stream.read(&mut head).unwrap_or(0);
            let head = String::from_utf8_lossy(&head[..read]).into_owned();
            let said = probed.lock().unwrap().answer(&head);
            match said {
                Some(said) => drop(stream.write_all(&said)),
                None => drop(to_answer.send((stream, head))),
            }
        });
        Self { address: door.address(), heads, probes, _door: door }
    }

    /// The models of its library lie in `folder` on this disk.
    pub fn has_its_library_in(&self, folder: &Path) {
        self.probes.lock().unwrap().library = Some(folder.to_path_buf());
    }

    /// It cannot tell whether the folder of the copies is a library's.
    pub fn is_unsure_of_the_folder(&self) {
        self.probes.lock().unwrap().is_unsure = true;
    }

    /// How often it was asked about the folder of the copies.
    pub fn probed(&self) -> usize {
        self.probes.lock().unwrap().heard
    }

    /// A whole answer's bytes.
    pub fn answer(status: &str, body: &[u8]) -> Vec<u8> {
        let mut out = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
        out.extend_from_slice(body);
        out
    }

    /// The address it listens at, with no slash at its end.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The head of each request so far, in their order, but for the questions about the folder of the copies.
    pub fn asked(&self) -> Vec<String> {
        self.heads.lock().unwrap().clone()
    }

    /// The target of each request so far.
    pub fn targets(&self) -> Vec<String> {
        self.asked().iter().map(|head| head.split_whitespace().nth(1).unwrap_or_default().to_string()).collect()
    }
}

/// What a test waits for on another thread. It looks every few milliseconds; how long it is ready to wait only says when a test that will not
/// pass gives up.
pub struct Soon;

impl Soon {
    const LOOKS: usize = 4_000;

    /// Until `came` says yes; the test stops here, with `what` never having come.
    pub fn until(what: &str, came: impl FnMut() -> bool) {
        assert!(Self::comes(came), "this never came: {what}");
    }

    /// Whether `came` says yes in time.
    pub fn comes(mut came: impl FnMut() -> bool) -> bool {
        (0..Self::LOOKS).any(|_| {
            let here = came();
            if !here {
                std::thread::sleep(Duration::from_millis(5));
            }
            here
        })
    }
}

/// A cell stopped in its tracks: it takes no connection, and the queue at its port is full.
pub struct StoppedCell {
    listener: TcpListener,
    /// Those who stand in the queue.
    standing: Vec<TcpStream>,
}

impl StoppedCell {
    /// One at a port of its own.
    pub fn new() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let (mut standing, mut unanswered) = (Vec::new(), 0);
        // One that is not answered may only have had no time of the machine: three after one another say that there is no room left.
        while unanswered < 3 {
            match TcpStream::connect_timeout(&address, Duration::from_millis(250)) {
                Ok(one) => (unanswered, _) = (0, standing.push(one)),
                Err(_) => unanswered += 1,
            }
            assert!(standing.len() < 8_192, "the queue has no end");
        }
        Self { listener, standing }
    }

    /// The port it has.
    pub fn port(&self) -> u16 {
        self.listener.local_addr().unwrap().port()
    }

    /// It goes on: whoever stood in the queue is gone, and it takes connections.
    pub fn goes_on(self) -> TcpListener {
        drop(self.standing);
        self.listener
    }
}

/// A controller whose files come only as far as the test lets them, each request on a thread of its own: a copy, or a comparison, stays under
/// way for as long as the test needs it there. A file the test does not hold comes whole at once, and a question for a few bytes of one is always
/// answered: about a copy too, that the file is whole and lies there for good.
pub struct HeldController {
    address: String,
    gate: Arc<(Mutex<HeldFiles>, Condvar)>,
    _door: Door,
}

#[derive(Default)]
struct HeldFiles {
    files: BTreeMap<String, Vec<u8>>,
    /// The model folders, by their listings.
    listings: BTreeMap<String, String>,
    /// How far each held file may come: `None` is not even its head.
    upto: BTreeMap<String, Option<usize>>,
    /// Whether it says nothing at all, whatever it is asked.
    mute: bool,
    closed: bool,
    /// The head of each request, in their order.
    heads: Vec<String>,
    /// The files whose asker hung up before their end.
    abandoned: Vec<String>,
}

impl HeldFiles {
    /// Whether the file `path`, sent up to `at`, waits for the test's word; `begun`: its head went.
    fn waits(&self, path: &str, at: usize, begun: bool) -> bool {
        !self.closed && (self.mute || self.upto.get(path).is_some_and(|upto| upto.is_none_or(|upto| begun && upto <= at)))
    }
}

impl HeldController {
    /// Serving these files.
    pub fn of(files: &[(&str, &[u8])]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let files = files.iter().map(|(path, bytes)| ((*path).to_string(), bytes.to_vec())).collect();
        let gate = Arc::new((Mutex::new(HeldFiles { files, ..HeldFiles::default() }), Condvar::new()));
        let shared = Arc::clone(&gate);
        let door = Door::open(listener, move |stream| {
            let gate = Arc::clone(&shared);
            std::thread::spawn(move || Self::answer(stream, &gate));
        });
        Self { address: door.address(), gate, _door: door }
    }

    /// The same, with the model folder `path` of this listing.
    pub fn with_listing(self, path: &str, listing: &serde_json::Value) -> Self {
        self.gate.0.lock().unwrap().listings.insert(path.to_string(), listing.to_string());
        self
    }

    /// The library has these bytes under the name `path` from now on.
    pub fn has(&self, path: &str, bytes: &[u8]) {
        self.moves(|held| held.files.insert(path.to_string(), bytes.to_vec()));
    }

    /// The file `path` comes up to `bytes` bytes, and there its copy stands.
    pub fn holds(&self, path: &str, bytes: usize) {
        self.moves(|held| held.upto.insert(path.to_string(), Some(bytes)));
    }

    /// Whoever asks for the file `path` hears nothing: not even the head of an answer.
    pub fn is_silent(&self, path: &str) {
        self.moves(|held| held.upto.insert(path.to_string(), None));
    }

    /// Whoever asks for anything hears nothing.
    pub fn is_mute(&self) {
        self.moves(|held| held.mute = true);
    }

    /// The file `path` comes to its end.
    pub fn lets_go(&self, path: &str) {
        self.moves(|held| held.upto.remove(path));
    }

    /// Everything comes to its end.
    pub fn lets_all_go(&self) {
        self.moves(|held| (held.mute, held.upto) = (false, BTreeMap::new()));
    }

    /// Everything comes to its end when this goes, so that a test that fails half way is red and does not wait for its own threads for ever.
    pub fn held(&self) -> HeldForTest<'_> {
        HeldForTest(self)
    }

    fn moves<T>(&self, change: impl FnOnce(&mut HeldFiles) -> T) {
        drop(change(&mut self.gate.0.lock().unwrap()));
        self.gate.1.notify_all();
    }

    /// The address it listens at, with no slash at its end.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// How many questions it heard, of any kind.
    pub fn heard(&self) -> usize {
        self.gate.0.lock().unwrap().heads.len()
    }

    /// The files it was asked to send, in their order: a question for a few bytes asks for none.
    pub fn sent(&self) -> Vec<String> {
        self.asked_for(|last| last.is_none())
    }

    /// The files it was asked one byte of, in their order.
    pub fn probed(&self) -> Vec<String> {
        self.asked_for(|last| last == Some(0))
    }

    /// The files whose asker hung up before their end, in their order.
    pub fn abandoned(&self) -> Vec<String> {
        self.gate.0.lock().unwrap().abandoned.clone()
    }

    fn asked_for(&self, which: fn(Option<usize>) -> bool) -> Vec<String> {
        let held = self.gate.0.lock().unwrap();
        held.heads.iter().filter(|head| which(Self::range_of(head).1)).filter_map(|head| Self::path_of(head)).collect()
    }

    /// The first byte asked for, and the last when it says one.
    fn range_of(head: &str) -> (Option<usize>, Option<usize>) {
        let said = head.split("Range: bytes=").nth(1).and_then(|said| said.split("\r\n").next()?.split_once('-'));
        said.map_or((None, None), |(from, last)| (from.parse().ok(), last.parse().ok()))
    }

    fn path_of(head: &str) -> Option<String> {
        let query = head.split_whitespace().nth(1)?.strip_prefix("/api/models/download?path=")?;
        query.split('&').next().map(str::to_string)
    }

    fn answer(mut stream: TcpStream, gate: &(Mutex<HeldFiles>, Condvar)) {
        let mut said = vec![0u8; 16 * 1024];
        let read = stream.read(&mut said).unwrap_or(0);
        let head = String::from_utf8_lossy(&said[..read]).into_owned();
        if let Some(said) = Probes::default().answer(&head) {
            return drop(stream.write_all(&said));
        }
        gate.0.lock().unwrap().heads.push(head.clone());
        let listing = head.split_whitespace().nth(1).and_then(|target| target.strip_prefix("/api/models/folder?path="));
        if let Some(path) = listing {
            Self::waited(&stream, gate, path, 0, false);
            let known = gate.0.lock().unwrap().listings.get(path).cloned();
            let answer =
                known.map_or_else(|| StandIn::answer("404 Not Found", b""), |text| StandIn::answer("200 OK", text.as_bytes()));
            return drop(stream.write_all(&answer));
        }
        let path = Self::path_of(&head).unwrap_or_default();
        let Some(file) = gate.0.lock().unwrap().files.get(&path).cloned() else {
            return drop(stream.write_all(&StandIn::answer("404 Not Found", b"")));
        };
        let (from, last) = Self::range_of(&head);
        let end = last.map_or(file.len(), |last| file.len().min(last + 1));
        let mut at = from.unwrap_or(0);
        let words = match from {
            Some(from) => format!("206 Partial Content\r\nContent-Range: bytes {from}-{}/{}", end - 1, file.len()),
            None => "200 OK".to_string(),
        };
        let settled = match head.split("&copyBytes=").nth(1).and_then(|said| said.split(['&', ' ']).next()) {
            Some(copy) if copy == file.len().to_string() => {
                format!("X-Caravan-At-Rest: yes\r\n{}: {}\r\n", Pieces::HEAD, pieces_of(&file))
            }
            Some(_) => "X-Caravan-At-Rest: yes\r\nX-Caravan-Settled: yes\r\n".to_string(),
            None => String::new(),
        };
        let mut next = format!(
            "HTTP/1.1 {words}\r\nContent-Length: {}\r\nX-Caravan-Source: revision\r\n{settled}Connection: close\r\n\r\n",
            end - at
        )
        .into_bytes();
        while !next.is_empty() || at < end {
            // Whoever asks for a few bytes hears them whatever is held: only a controller that says nothing at all says nothing to them.
            let held_as = if last.is_some() { "" } else { path.as_str() };
            let Some(upto) = Self::waited(&stream, gate, held_as, at, next.is_empty()) else { return };
            let upto = upto.clamp(at, end);
            next.extend_from_slice(&file[at..upto]);
            if stream.write_all(&next).is_err() {
                return;
            }
            (at, next) = (upto, Vec::new());
        }
    }

    /// Whether the asker hung up: with something unread it is a break of the connection, not its end.
    fn is_gone(stream: &TcpStream) -> bool {
        match stream.peek(&mut [0]) {
            Ok(came) => came == 0,
            Err(error) => !matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut),
        }
    }

    /// How far the file `path` may come, once the test's word lets it past `at`; `None` when its asker hung up first, or the test ended.
    fn waited(stream: &TcpStream, gate: &(Mutex<HeldFiles>, Condvar), path: &str, at: usize, begun: bool) -> Option<usize> {
        const TURN: Duration = Duration::from_millis(5);
        stream.set_read_timeout(Some(Duration::from_millis(1))).unwrap();
        let mut held = gate.0.lock().unwrap();
        while held.waits(path, at, begun) {
            held = gate.1.wait_timeout(held, TURN).unwrap().0;
            if held.waits(path, at, begun) && Self::is_gone(stream) {
                held.abandoned.push(path.to_string());
                return None;
            }
        }
        (!held.closed).then(|| held.upto.get(path).copied().flatten().unwrap_or(usize::MAX))
    }
}

/// What a held controller holds, for as long as the test looks at it.
pub struct HeldForTest<'a>(&'a HeldController);

impl Drop for HeldForTest<'_> {
    fn drop(&mut self) {
        self.0.lets_all_go();
    }
}

impl Drop for HeldController {
    fn drop(&mut self) {
        self.moves(|held| held.closed = true);
    }
}

/// The words the controller refuses a start of a cell in while the record of it this scout keeps waits there (the review's finding 2 on
/// !1149): the record was not taken, and why (the controller's `KeptCells::refusal`).
pub const RECORD_WAITS: &str =
    "the record its scout keeps was not taken: no engine id E999 — the cell waits until its settings are saved again";

/// A controller's list of the cells of a machine of more cells than a scout keeps (`KnownCells::MAX`, the review's I2 on !1149), in the
/// controller's order, by id: 500 cells `c00000001` … `c000001f4`, then `last`; each with the start refusal `refused` gives its place
/// (from 1), none elsewhere.
pub fn cells_past_the_cut(last: &str, refused: &[(usize, &str)]) -> serde_json::Value {
    let ids = (1..=500_u32).map(|number| format!("c{number:08x}")).chain([last.to_string()]);
    let cells = ids.enumerate().map(|(at, id)| {
        let words = refused.iter().find(|(place, _)| *place == at + 1).map(|(_, words)| *words);
        serde_json::json!({"id": id, "modelPath": "m.gguf", "config": {"MODEL_FILE": "m.gguf"}, "startRefused": words})
    });
    serde_json::Value::Array(cells.collect())
}

/// The cells of a machine of the test's own, whose controller is a stand-in of the test's: no tool, the test's clock, its disks.
pub struct TestCells {
    /// The scout's state.
    pub state: Arc<crate::state::ScoutState>,
    /// The cells.
    pub cells: Arc<crate::cells::Cells>,
}

impl TestCells {
    /// The cells kept in `folder`, their controller at `controller`.
    pub fn of(folder: &TestFolder, controller: &str) -> Self {
        Self::with(folder, controller, Arc::new(NoTools), HandClock::at(1000))
    }

    /// The same, of a machine of these tools and this clock. Its `llama-server`, where a test lays one, is `bin/llama-server`.
    pub fn with(folder: &TestFolder, controller: &str, commands: Arc<dyn Commands>, clock: Arc<dyn Clock>) -> Self {
        let said = serde_json::json!({"modelsBasePath": folder.path.join("cache"), "controllerUrl": controller, "hostId": "the box",
            "llamaServerBin": folder.path.join("bin").join("llama-server")});
        std::fs::write(folder.path.join("config.json"), said.to_string()).unwrap();
        let config = Arc::new(crate::config::ScoutConfig::load(&folder.path.join("config.json")).unwrap());
        let paths = crate::paths::ScoutPaths {
            root: folder.path.clone(),
            server_cells: folder.path.join("server-cells"),
            proc_root: folder.path.join("proc"),
            meminfo: folder.path.join("meminfo"),
            hwmon: PathBuf::from("/no/such/hwmon"),
            home: folder.path.clone(),
        };
        let state = Arc::new(crate::state::ScoutState::load(&folder.path.join("state.json"), 0));
        let cells = crate::cells::Cells::new(crate::cells::CellsParts {
            machine: Arc::new(crate::machine::Machine::new(
                Arc::clone(&config),
                Arc::clone(&commands),
                Arc::clone(&clock),
                &paths,
            )),
            config,
            state: Arc::clone(&state),
            commands,
            http: Arc::new(crate::http_client::HttpClient::new()),
            clock,
            paths: Arc::new(paths),
            patterns: Arc::new(crate::process::LogPatterns::new().unwrap()),
            splits: Arc::new(crate::models::files::SplitGguf::new().unwrap()),
            disks: Arc::new(HandDisks::default()),
        });
        Self { state, cells: Arc::new(cells) }
    }
}

/// Issue #772: two tests that gave one name to their folders failed now and then, when they met. The second is stopped also when they do not.
#[test]
fn a_folder_has_one_test() {
    let asked_by = |test: &str| {
        let thread = std::thread::Builder::new().name(test.to_string());
        thread.spawn(|| drop(TestFolder::new("of-one-test"))).unwrap().join()
    };
    assert!(asked_by("the-first").is_ok() && asked_by("the-first").is_ok(), "a test takes its own folder again");
    let words = asked_by("another").unwrap_err().downcast::<String>().unwrap();
    assert!(["`of-one-test`", "`the-first`", "`another`"].iter().all(|said| words.contains(said)), "{words}");
    assert!(
        std::thread::spawn(|| drop(TestFolder::new("of-one-test"))).join().is_ok(),
        "negative: a thread with no name of a test"
    );
}
