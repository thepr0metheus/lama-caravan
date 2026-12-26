//! What only the C library can say: this thread's processor time, the local time of a moment, a lock shared with other processes, and a
//! file read past the page cache.
//!
//! The one crate with `unsafe` code (`scripts/check_rust_contract.py` holds it here): the standard library has
//! no per-thread clock and no time zones. Each call fills a value this function owns and checks the answer.
#![allow(unsafe_code)]

pub mod clock;
mod moment_words;

/// What the C library's allocator holds of the memory given back to it.
pub struct Allocator;

impl Allocator {
    /// Hands the free pages of every arena to the system. glibc keeps what a thread's busiest moment took, and a program of a thread to a connection has many such moments: 1.1 GB stayed on the NAS (2026-11-02) after the work was done.
    pub fn give_back() {
        // SAFETY: no pointer passes, and the call only returns pages nothing uses.
        #[cfg(target_env = "gnu")]
        unsafe {
            libc::malloc_trim(0);
        }
    }
}

/// The processor time of the calling thread.
pub struct ThreadCpu;

impl ThreadCpu {
    /// Seconds of processor time this thread has spent, or `None` when the system does not say.
    pub fn seconds() -> Option<f64> {
        let mut spent = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: `spent` is a valid timespec owned by this frame, and the call only writes into it.
        let answer = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &raw mut spent) };
        (answer == 0).then(|| spent.tv_sec as f64 + spent.tv_nsec as f64 / 1e9)
    }
}

/// This machine's name, as the kernel says it right now.
pub struct Host;

impl Host {
    /// The whole name; "" when the system does not say.
    pub fn name() -> String {
        let mut name = [0u8; 256];
        // SAFETY: the buffer is owned by this frame and its length is passed, one byte short so that the name always ends.
        let answer = unsafe { libc::gethostname(name.as_mut_ptr().cast(), name.len() - 1) };
        if answer != 0 {
            return String::new();
        }
        let end = name.iter().position(|byte| *byte == 0).unwrap_or(name.len());
        String::from_utf8_lossy(name.get(..end).unwrap_or_default()).into_owned()
    }

    /// The short name: `socket.gethostname().split(".")[0].strip()`.
    pub fn short_name() -> String {
        Self::name().split('.').next().map_or_else(String::new, |name| name.trim().to_string())
    }
}

/// Reading one socket and writing it: which of the two a relay wants, and which of what it wanted can be done.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ways {
    /// Its bytes read.
    pub read: bool,
    /// Bytes written to it.
    pub write: bool,
}

/// Waiting on two sockets at once: a relay reads whichever speaks first.
pub struct Readiness;

impl Readiness {
    /// Whether each has something to read, after at most `timeout`.
    pub fn of_two<A: std::os::fd::AsRawFd, B: std::os::fd::AsRawFd>(
        first: &A,
        second: &B,
        timeout: std::time::Duration,
    ) -> std::io::Result<(bool, bool)> {
        let reading = Ways { read: true, write: false };
        let (one, other) = Self::of_pair((first, reading), (second, reading), Some(timeout))?;
        Ok((one.read, other.read))
    }

    /// What can be done of what is wanted of each, after at most `timeout`; with none, whenever something can. A connection that broke can do
    /// all that is wanted of it: the read or the write then says how it broke. A socket nothing is wanted of is not looked at, a broken one
    /// neither: it would answer at once each time, and there is nothing to do about it yet.
    pub fn of_pair<A: std::os::fd::AsRawFd, B: std::os::fd::AsRawFd>(
        first: (&A, Ways),
        second: (&B, Ways),
        timeout: Option<std::time::Duration>,
    ) -> std::io::Result<(Ways, Ways)> {
        let mut fds = [Self::asked(first.0.as_raw_fd(), first.1), Self::asked(second.0.as_raw_fd(), second.1)];
        // -1 is this call's word for no limit.
        let millis = timeout.map_or(-1, |limit| libc::c_int::try_from(limit.as_millis()).unwrap_or(libc::c_int::MAX));
        // SAFETY: the array is owned by this frame, and its length is passed.
        let answer = unsafe { libc::poll(fds.as_mut_ptr(), 2, millis) };
        if answer < 0 {
            let error = std::io::Error::last_os_error();
            let interrupted = error.kind() == std::io::ErrorKind::Interrupted;
            return if interrupted { Ok((Ways::default(), Ways::default())) } else { Err(error) };
        }
        let [one, other] = fds;
        let done = |said: libc::pollfd, wanted: Ways| {
            let broken = said.revents & (libc::POLLHUP | libc::POLLERR) != 0;
            Ways {
                read: wanted.read && (broken || said.revents & libc::POLLIN != 0),
                write: wanted.write && (broken || said.revents & libc::POLLOUT != 0),
            }
        };
        Ok((done(one, first.1), done(other, second.1)))
    }

    /// A socket as the system is asked of it. A negative descriptor is passed over: Linux says that a connection has ended to whoever asks
    /// nothing of it too.
    fn asked(descriptor: std::os::fd::RawFd, wanted: Ways) -> libc::pollfd {
        let reading = if wanted.read { libc::POLLIN } else { 0 };
        let writing = if wanted.write { libc::POLLOUT } else { 0 };
        libc::pollfd { fd: if wanted == Ways::default() { -1 } else { descriptor }, events: reading | writing, revents: 0 }
    }

    /// Whether one socket has something to take, after at most `timeout`: a listening one, a connection waiting.
    pub fn of_one<A: std::os::fd::AsRawFd>(socket: &A, timeout: std::time::Duration) -> std::io::Result<bool> {
        let mut fds = [libc::pollfd { fd: socket.as_raw_fd(), events: libc::POLLIN, revents: 0 }];
        let millis = libc::c_int::try_from(timeout.as_millis()).unwrap_or(libc::c_int::MAX);
        // SAFETY: the array is owned by this frame, and its length is passed.
        let answer = unsafe { libc::poll(fds.as_mut_ptr(), 1, millis) };
        if answer < 0 {
            let error = std::io::Error::last_os_error();
            return if error.kind() == std::io::ErrorKind::Interrupted { Ok(false) } else { Err(error) };
        }
        let [one] = fds;
        Ok(one.revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0)
    }
}

/// A connection whose other end may be gone with no goodbye: its machine lost its power, or its cable. Nothing tells of that, and a side that
/// only waits would wait for good. The system asks such an end by itself, and a connection whose end says nothing to any of the questions
/// breaks: a wait on it, a read and a write all come back with the error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeepAlive {
    /// How long a connection is silent before the first question.
    pub after: std::time::Duration,
    /// How long until the next one.
    pub every: std::time::Duration,
    /// How many are asked with no answer.
    pub times: u32,
}

impl KeepAlive {
    #[cfg(target_os = "macos")]
    const AFTER: libc::c_int = libc::TCP_KEEPALIVE;
    #[cfg(not(target_os = "macos"))]
    const AFTER: libc::c_int = libc::TCP_KEEPIDLE;

    /// Has the system ask after the other end of `socket` so.
    pub fn set(self, socket: &std::net::TcpStream) -> std::io::Result<()> {
        let seconds = |time: std::time::Duration| libc::c_int::try_from(time.as_secs()).unwrap_or(libc::c_int::MAX);
        let times = libc::c_int::try_from(self.times).unwrap_or(libc::c_int::MAX);
        Self::put(socket, libc::IPPROTO_TCP, Self::AFTER, seconds(self.after))?;
        Self::put(socket, libc::IPPROTO_TCP, libc::TCP_KEEPINTVL, seconds(self.every))?;
        Self::put(socket, libc::IPPROTO_TCP, libc::TCP_KEEPCNT, times)?;
        Self::put(socket, libc::SOL_SOCKET, libc::SO_KEEPALIVE, 1)
    }

    /// How the system asks after the other end of `socket`; `None`: it does not.
    pub fn of(socket: &std::net::TcpStream) -> std::io::Result<Option<Self>> {
        if Self::kept(socket, libc::SOL_SOCKET, libc::SO_KEEPALIVE)? == 0 {
            return Ok(None);
        }
        let seconds =
            |name| Ok::<_, std::io::Error>(std::time::Duration::from_secs(Self::kept(socket, libc::IPPROTO_TCP, name)?.into()));
        Ok(Some(Self {
            after: seconds(Self::AFTER)?,
            every: seconds(libc::TCP_KEEPINTVL)?,
            times: Self::kept(socket, libc::IPPROTO_TCP, libc::TCP_KEEPCNT)?,
        }))
    }

    fn put(socket: &std::net::TcpStream, level: libc::c_int, name: libc::c_int, value: libc::c_int) -> std::io::Result<()> {
        use std::os::fd::AsRawFd;
        let length = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
        // SAFETY: the descriptor is the socket's, open while it is borrowed; the value is owned by this frame, and its length is passed.
        let answer = unsafe { libc::setsockopt(socket.as_raw_fd(), level, name, (&raw const value).cast(), length) };
        if answer == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
    }

    fn kept(socket: &std::net::TcpStream, level: libc::c_int, name: libc::c_int) -> std::io::Result<u32> {
        use std::os::fd::AsRawFd;
        let mut value: libc::c_int = 0;
        let mut length = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
        // SAFETY: the value and its length are owned by this frame, and the call writes at most that length into it.
        let answer = unsafe { libc::getsockopt(socket.as_raw_fd(), level, name, (&raw mut value).cast(), &raw mut length) };
        if answer == 0 { u32::try_from(value).map_err(std::io::Error::other) } else { Err(std::io::Error::last_os_error()) }
    }
}

/// A listening socket handed from one program to the next, open: kept across `exec`, given to a child under a number, taken back by the
/// program that gets it. The controller restarts in its own place so (admin hand_over.rs), and starts its proxy so (proxies/service.rs):
/// connections that come meanwhile wait in the socket's queue, and none is refused.
pub struct Handed;

impl Handed {
    /// Keeps `socket` open in the program an `exec` of this process starts: its close-on-exec flag cleared. Called right before that
    /// `exec`: a child started meanwhile by another thread would get it too.
    pub fn across_exec(socket: &impl std::os::fd::AsRawFd) -> std::io::Result<()> {
        // SAFETY: the descriptor is the socket's, and the call clears its close-on-exec flag alone.
        if unsafe { libc::fcntl(socket.as_raw_fd(), libc::F_SETFD, 0) } == 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }

    /// Starts `command`'s program with `socket` under `number`, which no other child gets: the copy is made in the child alone, between
    /// its fork and its exec.
    pub fn to_child(command: &mut std::process::Command, socket: &impl std::os::fd::AsRawFd, number: std::os::fd::RawFd) {
        use std::os::unix::process::CommandExt;
        let descriptor = socket.as_raw_fd();
        // SAFETY: `dup2` and `fcntl` are async-signal-safe, and the closure touches nothing else between fork and exec. A copy made by
        // `dup2` is open across exec; the descriptor already under its number keeps its flag, which is cleared.
        unsafe {
            command.pre_exec(move || {
                let answer =
                    if descriptor == number { libc::fcntl(number, libc::F_SETFD, 0) } else { libc::dup2(descriptor, number) };
                if answer == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }

    /// The listening socket handed under `number`: taken, closed to the programs this one starts, and checked to be a TCP socket that
    /// listens. A number that holds no such socket is refused and left as it is: taken for one, it would be closed under its owner.
    pub fn listener(number: std::os::fd::RawFd) -> std::io::Result<std::net::TcpListener> {
        use std::os::fd::FromRawFd;
        if Self::option(number, libc::SO_TYPE)? != libc::SOCK_STREAM || !Self::listens(number)? {
            return Err(std::io::Error::other(format!("descriptor {number} is no socket that listens")));
        }
        // SAFETY: the descriptor is open and a listening stream socket (above), handed to this process to own.
        let socket = unsafe { std::net::TcpListener::from_raw_fd(number) };
        // SAFETY: the descriptor is the socket's, and the call sets its close-on-exec flag alone.
        if unsafe { libc::fcntl(number, libc::F_SETFD, libc::FD_CLOEXEC) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        socket.local_addr()?;
        Ok(socket)
    }

    /// Whether the socket under `number` listens: Linux says so.
    #[cfg(target_os = "linux")]
    fn listens(number: std::os::fd::RawFd) -> std::io::Result<bool> {
        Ok(Self::option(number, libc::SO_ACCEPTCONN)? != 0)
    }

    /// Whether the socket under `number` listens. This system does not answer the question (`SO_ACCEPTCONN`): one with no peer is taken
    /// for one that listens, for a connection has a peer.
    #[cfg(not(target_os = "linux"))]
    fn listens(number: std::os::fd::RawFd) -> std::io::Result<bool> {
        // SAFETY: an all-zero `sockaddr_storage` is a valid value of a plain C struct.
        let mut peer: libc::sockaddr_storage = unsafe { std::mem::zeroed() };
        let mut length = libc::socklen_t::try_from(std::mem::size_of_val(&peer)).map_err(std::io::Error::other)?;
        // SAFETY: both pointers are to values of this frame, and the length is the first one's.
        if unsafe { libc::getpeername(number, (&raw mut peer).cast(), &raw mut length) } == 0 {
            return Ok(false);
        }
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::ENOTCONN) { Ok(true) } else { Err(error) }
    }

    /// One of the socket's options, as a number; an error for a descriptor that is no socket.
    fn option(number: std::os::fd::RawFd, name: libc::c_int) -> std::io::Result<libc::c_int> {
        let mut value: libc::c_int = 0;
        let mut length = libc::socklen_t::try_from(std::mem::size_of::<libc::c_int>()).map_err(std::io::Error::other)?;
        // SAFETY: both pointers are to values of this frame, and the length is the value's.
        let answer = unsafe { libc::getsockopt(number, libc::SOL_SOCKET, name, (&raw mut value).cast(), &raw mut length) };
        if answer == 0 { Ok(value) } else { Err(std::io::Error::last_os_error()) }
    }
}

/// How many processors, and how busy.
pub struct Cpu;

impl Cpu {
    /// The processors online: `os.cpu_count()`; 1 when the system does not say.
    pub fn count() -> usize {
        // SAFETY: `sysconf` takes a constant and returns a number.
        let answer = unsafe { libc::sysconf(libc::_SC_NPROCESSORS_ONLN) };
        usize::try_from(answer).ok().filter(|count| *count > 0).unwrap_or(1)
    }

    /// The processors this process may use: on a core-pinned VM its slice, not the host's total.
    pub fn available() -> usize {
        std::thread::available_parallelism().map_or_else(|_| Self::count(), std::num::NonZero::get)
    }

    /// The clock ticks of a second, as `/proc` counts in them.
    pub fn clock_ticks() -> Option<i64> {
        // SAFETY: `sysconf` takes a constant and returns a number.
        let answer = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        Some(answer).filter(|ticks| *ticks > 0)
    }

    /// The load average of the last minute.
    pub fn load_1min() -> Option<f64> {
        Self::load_average().map(|[one, _, _]| one)
    }

    /// The load averages of the last one, five and fifteen minutes.
    pub fn load_average() -> Option<[f64; 3]> {
        let mut load = [0f64; 3];
        // SAFETY: the array is owned by this frame and its length is passed.
        let answer = unsafe { libc::getloadavg(load.as_mut_ptr(), 3) };
        (answer == 3).then_some(load)
    }
}

/// The kernel's memory of a file's pages.
pub struct PageCache;

impl PageCache {
    /// Whether this system can be told to let go of a file's pages.
    pub fn can_drop() -> bool {
        cfg!(target_os = "linux")
    }

    /// Lets go of the clean pages of `file` in this range. Where the system has no such call, nothing is asked and nothing fails.
    pub fn drop_range(file: &std::fs::File, start: u64, length: u64) -> std::io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            use std::os::fd::AsRawFd;
            let start = libc::off_t::try_from(start).map_err(std::io::Error::other)?;
            let length = libc::off_t::try_from(length).map_err(std::io::Error::other)?;
            // SAFETY: the descriptor is the open file's, the call takes numbers and writes nothing.
            let answer = unsafe { libc::posix_fadvise(file.as_raw_fd(), start, length, libc::POSIX_FADV_DONTNEED) };
            if answer != 0 {
                return Err(std::io::Error::from_raw_os_error(answer));
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _nothing_asked = (file, start, length);
        Ok(())
    }

    /// `path` opened to be read past the cache, as a measurement of its disk reads it: on Linux with `O_DIRECT` (the reads go to the disk;
    /// a buffer and offsets aligned to 4096 bytes), on macOS with `F_NOCACHE` (what is read is not kept). Elsewhere, and on a file system
    /// that takes no such reading, an error: read through the cache, a file measures the memory, not its disk.
    pub fn open_past(path: &std::path::Path) -> std::io::Result<std::fs::File> {
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::OpenOptionsExt;
            std::fs::OpenOptions::new().read(true).custom_flags(libc::O_DIRECT).open(path)
        }
        #[cfg(target_os = "macos")]
        {
            use std::os::fd::AsRawFd;
            let file = std::fs::File::open(path)?;
            // SAFETY: the descriptor is the open file's, the call takes numbers and writes nothing.
            let answer = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_NOCACHE, 1) };
            if answer == -1 { Err(std::io::Error::last_os_error()) } else { Ok(file) }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            let _nothing_asked = path;
            Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "this system reads a file only through its cache"))
        }
    }
}

/// What the system says of this program's user and kernel.
pub struct Account;

impl Account {
    /// The user this program runs as.
    pub fn uid() -> u32 {
        // SAFETY: the call takes nothing and cannot fail.
        unsafe { libc::getuid() }
    }

    /// `os.uname().release`; "" when the system does not say.
    pub fn kernel_release() -> String {
        // SAFETY: an all-zero `utsname` is a valid value of a plain C struct of byte arrays.
        let mut names: libc::utsname = unsafe { std::mem::zeroed() };
        // SAFETY: the pointer is to a value owned by this frame; the call keeps nothing.
        if unsafe { libc::uname(&raw mut names) } != 0 {
            return String::new();
        }
        let letters: Vec<u8> = names.release.iter().take_while(|letter| **letter != 0).map(|letter| *letter as u8).collect();
        String::from_utf8_lossy(&letters).into_owned()
    }
}

/// A child that outlives this program's session.
pub struct Detached;

impl Detached {
    /// The command starts in a session of its own: a restart of this program leaves it running.
    pub fn in_own_session(command: &mut std::process::Command) {
        use std::os::unix::process::CommandExt;
        // SAFETY: `setsid` is async-signal-safe, and the closure touches nothing else between fork and exec.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }

    /// Whether this child of ours has exited, reaped here: one left alone lingers as a zombie that signal 0 still finds.
    pub fn exited(pid: i64) -> bool {
        let Ok(pid) = libc::pid_t::try_from(pid) else {
            return false;
        };
        // SAFETY: a null status pointer is allowed, and WNOHANG returns at once.
        unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) == pid }
    }
}

/// A folder mounted through FUSE: the connection to the kernel, and who takes the mount off. `fusermount3` is the one program that may mount for a user: it opens `/dev/fuse`, mounts, and passes the open file
/// back over a socket.
pub struct FuseLink {
    /// The connection: the kernel's questions are read from it, and answered on it.
    pub device: std::fs::File,
    /// Waits for this process's end, however it ends, and takes the mount off: a folder whose program is gone answers every look with an error. `fusermount3`'s own `auto_unmount` leaves it standing
    /// (seen on 3.14, 2026-11-03).
    watcher: std::process::Child,
}

impl FuseLink {
    /// Whether this machine can do it: the device, and the helper that mounts.
    pub fn available() -> bool {
        std::path::Path::new("/dev/fuse").exists()
            && std::process::Command::new("fusermount3").arg("-V").output().is_ok_and(|done| done.status.success())
    }

    /// Lets go of a mount of `folder`, one whose program is gone too. Nothing mounted there is no failure anyone needs to hear of.
    pub fn unmount(folder: &std::path::Path) {
        // absent-ok: no helper means nothing was mounted by it.
        drop(std::process::Command::new("fusermount3").args(["-u", "-z", "--"]).arg(folder).output());
    }

    /// Mounts `folder` read-only under `name`: the link, or the helper's words.
    #[cfg(target_os = "linux")]
    pub fn mount(folder: &std::path::Path, name: &str) -> Result<Self, String> {
        use std::os::fd::AsRawFd;
        use std::os::unix::process::CommandExt;
        use std::process::{Command, Stdio};
        let (ours, theirs) = std::os::unix::net::UnixStream::pair().map_err(|error| error.to_string())?;
        let passed = theirs.as_raw_fd();
        // SAFETY: the descriptor is this frame's, and the call clears its close-on-exec flag alone: the helper reads its number from `_FUSE_COMMFD`.
        if unsafe { libc::fcntl(passed, libc::F_SETFD, 0) } != 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let helper = Command::new("fusermount3")
            .arg("-o")
            .arg(format!("ro,nosuid,nodev,fsname={name},subtype=caravan"))
            .arg("--")
            .arg(folder)
            .env("_FUSE_COMMFD", passed.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .map_err(|error| format!("fusermount3: {error}"))?;
        drop(theirs);
        let Some(device) = Self::received(&ours).map_err(|error| error.to_string())? else {
            return Err(String::from_utf8_lossy(&helper.stderr).trim().to_string());
        };
        // Its input is held by this process alone, and ends with it. In a group of its own: what stops this process's group is not to stop it.
        let watcher = Command::new("sh")
            .arg("-c")
            .arg("cat >/dev/null; exec fusermount3 -u -z -- \"$0\"")
            .arg(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|error| format!("sh: {error}"))?;
        Ok(Self { device, watcher })
    }

    /// The parts for whoever answers the mount: the connection, and what is to live as long as the answering does.
    pub fn parts(self) -> (std::fs::File, std::process::Child) {
        (self.device, self.watcher)
    }

    /// No such thing off Linux: this scout's release runs on Linux, and a build for another system says so.
    #[cfg(not(target_os = "linux"))]
    pub fn mount(_folder: &std::path::Path, _name: &str) -> Result<Self, String> {
        Err("FUSE is read on Linux only".to_string())
    }

    /// The file the helper passed, `None` when it passed nothing: it failed, and its words are elsewhere.
    #[cfg(target_os = "linux")]
    fn received(socket: &std::os::unix::net::UnixStream) -> std::io::Result<Option<std::fs::File>> {
        use std::os::fd::{AsRawFd, FromRawFd};
        let mut byte = [0u8; 1];
        let mut place = libc::iovec { iov_base: byte.as_mut_ptr().cast(), iov_len: byte.len() };
        // Room for the control message of one descriptor, aligned as one must be.
        let mut control = [0u64; 8];
        // SAFETY: an all-zero `msghdr` is a valid value of a plain C struct.
        let mut message: libc::msghdr = unsafe { std::mem::zeroed() };
        message.msg_iov = &raw mut place;
        message.msg_iovlen = 1;
        message.msg_control = control.as_mut_ptr().cast();
        // The field's width is the C library's: `as` says the same on all of them.
        message.msg_controllen = std::mem::size_of_val(&control) as _;
        // SAFETY: every pointer in `message` is to a value of this frame, and the call keeps none of them.
        if unsafe { libc::recvmsg(socket.as_raw_fd(), &raw mut message, libc::MSG_CMSG_CLOEXEC) } < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: the call above filled `message`.
        let header = unsafe { libc::CMSG_FIRSTHDR(&raw const message) };
        if header.is_null() {
            return Ok(None);
        }
        // SAFETY: the header is not null, and lies in `control`.
        let (level, kind) = unsafe { ((*header).cmsg_level, (*header).cmsg_type) };
        if level != libc::SOL_SOCKET || kind != libc::SCM_RIGHTS {
            return Ok(None);
        }
        // SAFETY: a message of SCM_RIGHTS carries descriptors, and its data need not be aligned for one.
        let descriptor = unsafe { std::ptr::read_unaligned(libc::CMSG_DATA(header).cast::<libc::c_int>()) };
        // SAFETY: the kernel made this descriptor for this process just now, and nothing else owns it.
        Ok(Some(unsafe { std::fs::File::from_raw_fd(descriptor) }))
    }
}

/// The disk a path lives on.
pub struct Disk;

impl Disk {
    /// `os.access(path, os.W_OK)`: whether this process may write there.
    pub fn writable(path: &std::path::Path) -> bool {
        use std::os::unix::ffi::OsStrExt;
        let Ok(text) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
            return false;
        };
        // SAFETY: the pointer is to a string owned by this frame; access keeps nothing.
        unsafe { libc::access(text.as_ptr(), libc::W_OK) == 0 }
    }

    /// (its size, what is free for this user), in bytes, as `shutil.disk_usage` says them; `None` when the system will not say.
    pub fn usage(path: &std::path::Path) -> Option<(u64, u64)> {
        use std::os::unix::ffi::OsStrExt;
        let name = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
        // SAFETY: an all-zero `statvfs` is a valid value of a plain C struct of integers.
        let mut figures: libc::statvfs = unsafe { std::mem::zeroed() };
        // SAFETY: both pointers are to values owned by this frame; the call keeps neither.
        let answer = unsafe { libc::statvfs(name.as_ptr(), &raw mut figures) };
        if answer != 0 {
            return None;
        }
        // The fields' width is the system's: `as` says the same on all of them.
        let unit = figures.f_frsize as u64;
        Some((figures.f_blocks as u64 * unit, figures.f_bavail as u64 * unit))
    }

    /// Whether the disk `path` lies on spins — an HDD — as Linux says it in `/sys`; `None` where it does not say: another system, a network share, a FUSE mount, a file system of no block device.
    pub fn rotational(path: &std::path::Path) -> Option<bool> {
        let device = Self::block_folder(path)?;
        let read = |folder: &std::path::Path| std::fs::read_to_string(folder.join("queue/rotational")).ok();
        // A partition says nothing of itself: the disk it is a part of does.
        let said = read(&device).or_else(|| device.parent().and_then(read))?;
        match said.trim() {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        }
    }

    /// The block device `path` lies on, by the name the kernel gives it in `/sys/block` — a partition (`nvme0n1p2`), an array
    /// (`md127`), a mapped volume (`dm-0`) — the same name the machine's list of disks and arrays says (#502), so that a folder
    /// can be found there. `None` where Linux does not say: another system, a network share, a FUSE mount, a file system of no
    /// block device of its own.
    pub fn device(path: &std::path::Path) -> Option<String> {
        Self::block_folder(path)?.file_name().map(|name| name.to_string_lossy().into_owned())
    }

    /// The folder of the file system `path` lies in: the nearest folder up from it that is a mount point (`is_mount`), the
    /// root at the end. Asked of the real path, a link followed, as the system mounts it. `None` for a path that is not there.
    pub fn mount_point(path: &std::path::Path) -> Option<std::path::PathBuf> {
        let real = std::fs::canonicalize(path).ok()?;
        real.ancestors().find(|folder| Self::is_mount(folder)).map(std::path::Path::to_path_buf)
    }

    /// The folder `/sys` keeps for the block device `path` lies on; `None` where there is none to find.
    fn block_folder(path: &std::path::Path) -> Option<std::path::PathBuf> {
        use std::os::unix::fs::MetadataExt;
        let (major, minor) = Self::device_numbers(std::fs::metadata(path).ok()?.dev());
        std::fs::canonicalize(format!("/sys/dev/block/{major}:{minor}")).ok()
    }

    /// `os.path.ismount`: whether `path` is a mount point — another device than its parent's, or the root itself. A link is none: what it
    /// points at is.
    pub fn is_mount(path: &std::path::Path) -> bool {
        use std::os::unix::fs::MetadataExt;
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            return false;
        };
        if meta.file_type().is_symlink() {
            return false;
        }
        std::fs::symlink_metadata(path.join("..")).is_ok_and(|parent| parent.dev() != meta.dev() || parent.ino() == meta.ino())
    }

    /// (major, minor) of a device number, split as glibc's `major` and `minor` split it.
    pub fn device_numbers(dev: u64) -> (u64, u64) {
        ((dev >> 8) & 0xfff | (dev >> 32) & 0xffff_f000, dev & 0xff | (dev >> 12) & 0xffff_ff00)
    }
}

/// Signals to a process.
pub struct Signals;

impl Signals {
    /// The name of a signal: what "exited (code -11)" hides.
    pub fn name(number: i32) -> Option<&'static str> {
        const NAMES: [(i32, &str); 15] = [
            (libc::SIGHUP, "SIGHUP"),
            (libc::SIGINT, "SIGINT"),
            (libc::SIGQUIT, "SIGQUIT"),
            (libc::SIGILL, "SIGILL"),
            (libc::SIGTRAP, "SIGTRAP"),
            (libc::SIGABRT, "SIGABRT"),
            (libc::SIGBUS, "SIGBUS"),
            (libc::SIGFPE, "SIGFPE"),
            (libc::SIGKILL, "SIGKILL"),
            (libc::SIGUSR1, "SIGUSR1"),
            (libc::SIGSEGV, "SIGSEGV"),
            (libc::SIGUSR2, "SIGUSR2"),
            (libc::SIGPIPE, "SIGPIPE"),
            (libc::SIGALRM, "SIGALRM"),
            (libc::SIGTERM, "SIGTERM"),
        ];
        NAMES.iter().find(|(said, _)| *said == number).map(|(_, name)| *name)
    }

    /// The number of the signal no process can catch.
    pub const KILL: i32 = libc::SIGKILL;

    /// Whether a process runs: a signal of nothing tells. One that is another user's still runs.
    pub fn alive(pid: i64) -> bool {
        let Ok(pid) = libc::pid_t::try_from(pid) else {
            return false;
        };
        // SAFETY: signal 0 only asks; the call takes two numbers.
        let answer = unsafe { libc::kill(pid, 0) };
        answer == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }

    /// Asks a process to end: SIGTERM.
    pub fn terminate(pid: i64) -> std::io::Result<()> {
        Self::send(pid, libc::SIGTERM)
    }

    /// Ends a process: SIGKILL.
    pub fn kill(pid: i64) -> std::io::Result<()> {
        Self::send(pid, libc::SIGKILL)
    }

    fn send(pid: i64, signal: libc::c_int) -> std::io::Result<()> {
        let pid = libc::pid_t::try_from(pid).map_err(std::io::Error::other)?;
        // SAFETY: the call takes two numbers.
        let answer = unsafe { libc::kill(pid, signal) };
        if answer == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
    }

    /// SIGTERM alone, as a set.
    fn terminate_set() -> std::io::Result<libc::sigset_t> {
        // SAFETY: an all-zero `sigset_t` is a valid value of a plain C type, and `sigemptyset` makes it empty whatever it held.
        let mut set: libc::sigset_t = unsafe { std::mem::zeroed() };
        // SAFETY: the pointer is to a value of this frame, and the calls keep nothing.
        if unsafe { libc::sigemptyset(&raw mut set) } != 0 || unsafe { libc::sigaddset(&raw mut set, libc::SIGTERM) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(set)
    }

    /// Holds SIGTERM back in the calling thread and in every thread it starts from then on: it is waited for (`wait_terminate`), not
    /// taken by the system's default, which ends the process at once and cuts what it answers. Called first, before any other thread starts.
    pub fn hold_terminate() -> std::io::Result<()> {
        let set = Self::terminate_set()?;
        // SAFETY: the set is this frame's; the old mask is not asked for.
        let answer = unsafe { libc::pthread_sigmask(libc::SIG_BLOCK, &raw const set, std::ptr::null_mut()) };
        if answer == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(answer)) }
    }

    /// Returns once a SIGTERM comes. It must be held back in every thread of the process (`hold_terminate`), or a thread that does not
    /// hold it takes it the default way.
    pub fn wait_terminate() -> std::io::Result<()> {
        let set = Self::terminate_set()?;
        let mut came: libc::c_int = 0;
        loop {
            // SAFETY: both pointers are to values of this frame, and the call keeps neither.
            let answer = unsafe { libc::sigwait(&raw const set, &raw mut came) };
            if answer != 0 && answer != libc::EINTR {
                return Err(std::io::Error::from_raw_os_error(answer));
            }
            if answer == 0 && came == libc::SIGTERM {
                return Ok(());
            }
        }
    }

    /// Sends SIGTERM to the calling thread alone: what a test of `wait_terminate` asks with, the rest of its process untouched.
    pub fn terminate_this_thread() -> std::io::Result<()> {
        // SAFETY: `pthread_self` names the calling thread, which runs.
        let answer = unsafe { libc::pthread_kill(libc::pthread_self(), libc::SIGTERM) };
        if answer == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(answer)) }
    }
}

/// A lock on a file (`flock`), so that two processes wait for each other. Dropped, it is let go.
#[derive(Debug)]
pub struct FileLock {
    file: std::fs::File,
}

impl FileLock {
    /// Waits for the lock on `path`, making the file when there is none.
    pub fn exclusive(path: &std::path::Path) -> std::io::Result<Self> {
        Self::asked(path, libc::LOCK_EX)
    }

    /// The same without the wait: `None` while somebody has the lock, another holder in this process too.
    pub fn try_exclusive(path: &std::path::Path) -> std::io::Result<Option<Self>> {
        match Self::asked(path, libc::LOCK_EX | libc::LOCK_NB) {
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => Ok(None),
            answer => answer.map(Some),
        }
    }

    fn asked(path: &std::path::Path, how: libc::c_int) -> std::io::Result<Self> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let file = std::fs::OpenOptions::new().append(true).create(true).open(path)?;
        loop {
            // SAFETY: the descriptor belongs to `file`, alive for the call; flock touches no memory of this process.
            let answer = unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&file), how) };
            if answer == 0 {
                return Ok(Self { file });
            }
            let error = std::io::Error::last_os_error();
            if error.kind() != std::io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        // SAFETY: the descriptor belongs to `self.file`, alive for the call. A failed unlock changes nothing: closing the file lets go too.
        unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&self.file), libc::LOCK_UN) };
    }
}

/// A moment on the local clock of the time zone `TZ` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    /// The year.
    pub year: i32,
    /// The month, 1 to 12.
    pub month: u32,
    /// The day of the month.
    pub day: u32,
    /// The hour.
    pub hour: u32,
    /// The minute.
    pub minute: u32,
    /// The second.
    pub second: u32,
    /// The day of the week, Monday being 0.
    pub weekday: u32,
    /// The zone's offset from UTC at this moment, in minutes.
    pub offset_minutes: i64,
}

impl LocalTime {
    fn parts_of(epoch: i64) -> Option<libc::tm> {
        let moment: libc::time_t = epoch;
        // SAFETY: an all-zero `tm` is a valid value of a plain C struct of integers and a pointer never read here.
        let mut parts: libc::tm = unsafe { std::mem::zeroed() };
        // SAFETY: both pointers are to values owned by this frame; localtime_r keeps neither.
        let answer = unsafe { libc::localtime_r(&raw const moment, &raw mut parts) };
        (!answer.is_null()).then_some(parts)
    }

    /// `epoch` seconds on the local clock; `None` when the system cannot place them.
    pub fn of(epoch: i64) -> Option<Self> {
        let parts = Self::parts_of(epoch)?;
        Some(Self {
            year: parts.tm_year + 1900,
            month: u32::try_from(parts.tm_mon + 1).ok()?,
            day: u32::try_from(parts.tm_mday).ok()?,
            hour: u32::try_from(parts.tm_hour).ok()?,
            minute: u32::try_from(parts.tm_min).ok()?,
            second: u32::try_from(parts.tm_sec).ok()?,
            weekday: u32::try_from((parts.tm_wday + 6) % 7).ok()?,
            offset_minutes: parts.tm_gmtoff / 60,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_that_somebody_has_is_given_to_nobody_else_and_is_not_waited_for() {
        let folder = std::env::temp_dir().join(format!("caravan-lock-taken-{}", std::process::id()));
        let path = folder.join("deep").join("document.lock");
        let first = FileLock::try_exclusive(&path).unwrap().expect("nobody has it, and its folder is made");
        assert!(FileLock::try_exclusive(&path).unwrap().is_none(), "another holder in one process is another holder");
        assert!(FileLock::try_exclusive(&folder.join("another.lock")).unwrap().is_some(), "negative: another file");
        drop(first);
        let second = FileLock::exclusive(&path).unwrap();
        assert!(FileLock::try_exclusive(&path).unwrap().is_none());
        drop(second);
        assert!(FileLock::try_exclusive(&path).unwrap().is_some());
        assert!(FileLock::try_exclusive(&folder).is_err(), "a folder is no file to lock");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_device_number_splits_as_the_system_makes_it() {
        // glibc's `makedev`: the low twelve bits of the major and eight of the minor in the low word, the rest above.
        let made = |major: u64, minor: u64| (major & 0xfff) << 8 | (major & !0xfff) << 32 | minor & 0xff | (minor & !0xff) << 12;
        assert_eq!(made(8, 2), 0x802, "sda2, as `stat` says it");
        for (major, minor) in [(8, 2), (259, 2), (253, 0), (0x1234, 0x5_6789), (4095, 255), (4096, 256)] {
            assert_eq!(Disk::device_numbers(made(major, minor)), (major, minor), "{major}:{minor}");
        }
    }

    #[test]
    fn a_disk_that_does_not_say_whether_it_spins_says_nothing() {
        assert_eq!(Disk::rotational(std::path::Path::new("/no/such/folder")), None);
    }

    #[test]
    fn a_folder_lies_in_the_file_system_of_its_nearest_mount_point() {
        // The root is a mount point of itself, and every folder lies under one: the walk up ends there at the latest.
        assert_eq!(Disk::mount_point(std::path::Path::new("/")), Some(std::path::PathBuf::from("/")));
        let here = std::env::temp_dir();
        let mount = Disk::mount_point(&here).unwrap();
        assert!(std::fs::canonicalize(&here).unwrap().starts_with(&mount), "{} under {}", here.display(), mount.display());
        assert!(Disk::is_mount(&mount));
        // Negative: a path that is not there lies in no file system, and none is named for it.
        assert_eq!(Disk::mount_point(std::path::Path::new("/no/such/folder")), None);
        assert_eq!(Disk::device(std::path::Path::new("/no/such/folder")), None);
    }

    #[test]
    fn a_thread_that_works_spends_processor_time() {
        let before = ThreadCpu::seconds().unwrap();
        let mut sum = 0u64;
        for at in 0..3_000_000u64 {
            sum = sum.wrapping_add(at.wrapping_mul(at));
        }
        std::hint::black_box(sum);
        let spent = ThreadCpu::seconds().unwrap() - before;
        assert!(spent > 0.0 && spent < 30.0, "{spent} seconds for a short loop");
    }

    #[test]
    fn the_words_of_a_moment_read_as_python_writes_them() {
        let moment = LocalTime { year: 2026, month: 3, day: 9, hour: 7, minute: 5, second: 2, weekday: 0, offset_minutes: 240 };
        assert_eq!(moment.date(), "2026-03-09");
        assert_eq!(moment.iso(), "2026-03-09T07:05:02");
    }

    #[test]
    fn a_moment_is_placed_on_some_local_clock() {
        // The middle of a month and of a day: the same month and year on every clock on Earth.
        let moment = LocalTime::of(1_781_524_800).unwrap();
        assert_eq!((moment.year, moment.month), (2026, 6));
        assert!((14..=16).contains(&moment.day), "{moment:?}");
        assert_eq!(moment.weekday, (moment.day + 6) % 7, "the 15th is a Monday, the first day of the week: {moment:?}");
        assert!(moment.hour < 24 && moment.minute < 60 && moment.second < 60, "{moment:?}");
    }

    #[test]
    fn a_lock_waits_for_the_one_who_holds_it() {
        let path = std::env::temp_dir().join(format!("caravan-lock-{}", std::process::id()));
        let held = FileLock::exclusive(&path).unwrap();
        let (told, heard) = std::sync::mpsc::channel();
        let second = path.clone();
        let waiting = std::thread::spawn(move || {
            let lock = FileLock::exclusive(&second).unwrap();
            told.send(()).unwrap();
            drop(lock);
        });
        assert!(heard.recv_timeout(std::time::Duration::from_millis(100)).is_err(), "it is held");
        drop(held);
        assert!(heard.recv_timeout(std::time::Duration::from_secs(5)).is_ok(), "let go, it is the other's");
        waiting.join().unwrap();
        std::fs::remove_file(&path).unwrap();
    }

    fn knocked(address: std::net::SocketAddr) -> bool {
        std::net::TcpStream::connect_timeout(&address, std::time::Duration::from_secs(2)).is_ok()
    }

    #[test]
    fn a_handed_socket_is_taken_and_anything_else_is_refused_and_left_open() {
        use std::os::fd::{AsRawFd, IntoRawFd};
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = socket.local_addr().unwrap();
        let taken = Handed::listener(socket.try_clone().unwrap().into_raw_fd()).unwrap();
        drop(socket);
        assert_eq!(taken.local_addr().unwrap(), address);
        let knock = std::thread::spawn(move || knocked(address));
        assert!(taken.accept().is_ok() && knock.join().unwrap(), "it answers on the handed socket");
        let file = std::fs::File::open("/dev/null").unwrap();
        assert!(Handed::listener(file.as_raw_fd()).is_err(), "a file is no socket");
        let connection = std::net::TcpStream::connect(address).unwrap();
        assert!(Handed::listener(connection.as_raw_fd()).is_err(), "a connection does not listen");
        assert!(Handed::listener(9_999).is_err(), "nothing is open under that number");
        drop((file, connection));
    }

    /// A connection to `address` that waits in its socket's queue, nobody accepting it: there is one only while somebody holds the socket.
    fn queued(address: std::net::SocketAddr) -> Option<std::net::TcpStream> {
        let client = std::net::TcpStream::connect_timeout(&address, std::time::Duration::from_secs(2)).ok()?;
        client.set_read_timeout(Some(std::time::Duration::from_secs(5))).ok()?;
        Some(client)
    }

    /// Whether a queued connection was let go with its socket: the system resets it once the last holder of the socket is gone. One that
    /// still waits after the read's patience is in a socket somebody else holds. A new knock on the port could not tell: a port let go may
    /// be another socket's by then.
    fn let_go(client: &std::net::TcpStream) -> bool {
        use std::io::Read;
        let mut byte = [0u8; 1];
        match (&*client).read(&mut byte) {
            Ok(read) => read == 0,
            Err(error) => !matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut),
        }
    }

    /// The child of `command`, holding `socket` after this process lets go of it; then its end, and whether the socket ended with it.
    fn held_by_the_child_alone(mut command: std::process::Command, socket: std::net::TcpListener) -> (bool, bool) {
        let address = socket.local_addr().unwrap();
        let mut child = command.spawn().unwrap();
        drop(socket);
        let waiting = queued(address);
        child.kill().unwrap();
        child.wait().unwrap();
        (waiting.is_some(), waiting.as_ref().is_some_and(let_go))
    }

    // One test for both ways, the one after the other: a socket made open across exec would go to a child another test starts meanwhile,
    // and that child would hold it as long as it runs.
    #[test]
    fn a_socket_goes_to_a_child_under_a_number_or_across_exec_and_ends_with_its_last_holder() {
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut command = std::process::Command::new("sleep");
        command.arg("30");
        Handed::to_child(&mut command, &socket, 3);
        assert_eq!(
            held_by_the_child_alone(command, socket),
            (true, true),
            "given under a number: held by the child, ended with it"
        );
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        Handed::across_exec(&socket).unwrap();
        let mut command = std::process::Command::new("sleep");
        command.arg("30");
        assert_eq!(held_by_the_child_alone(command, socket), (true, true), "kept across exec: in the program the child started");
    }

    #[test]
    fn a_pair_says_what_can_be_done_of_what_is_wanted_and_a_socket_nothing_is_wanted_of_is_not_waited_on() {
        use std::io::{Read, Write};
        let pair = || {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let near = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            (near, listener.accept().unwrap().0)
        };
        let ((near, mut far), (other, other_far)) = (pair(), pair());
        let (none, read, write) = (Ways::default(), Ways { read: true, write: false }, Ways { read: false, write: true });
        let both = Ways { read: true, write: true };
        let now = |first, second| {
            Readiness::of_pair((&near, first), (&other, second), Some(std::time::Duration::from_millis(50))).unwrap()
        };
        assert_eq!(now(both, both), (write, write), "there is room to write, and nothing to read");
        assert_eq!(now(read, read), (none, none));
        let mut later = far.try_clone().unwrap();
        let writing = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(100));
            later.write_all(b"x").unwrap();
        });
        let came = Readiness::of_pair((&near, read), (&other, none), None).unwrap();
        assert_eq!(came, (read, none), "with no limit it is waited for until it comes");
        writing.join().unwrap();
        assert_eq!((now(both, read), now(write, none), now(none, none)), ((both, none), (write, none), (none, none)));
        near.set_nonblocking(true).unwrap();
        let mut chunk = vec![7u8; 1 << 20];
        // What was written moves on to the other end for a moment, and leaves room behind it.
        let is_full = (0..1_000).any(|_| {
            while (&near).write(&chunk).is_ok() {}
            now(write, none) == (none, none)
        });
        assert!(is_full, "a socket its other end does not read has no room in the end");
        far.set_read_timeout(Some(std::time::Duration::from_millis(200))).unwrap();
        while far.read(&mut chunk).is_ok() {}
        let room = Readiness::of_pair((&near, write), (&other, none), Some(std::time::Duration::from_secs(20))).unwrap();
        assert_eq!(room, (write, none), "and has room again once it was read");
        drop(other_far);
        let ended = Readiness::of_pair((&near, none), (&other, read), None).unwrap();
        assert_eq!(ended, (none, read), "an end is something to read");
        // Ended both ways, it would answer at once whatever is asked of it, and a loop that waits for the other would never rest.
        other.shutdown(std::net::Shutdown::Write).unwrap();
        let clock = clock::SystemClock::new();
        let began = clock::Clock::monotonic(&clock);
        assert_eq!(now(none, none), (none, none));
        assert!(
            clock::Clock::monotonic(&clock) - began > 0.04,
            "negative: the wait goes to its end where nothing is wanted of it"
        );
        // A Mac says nothing of such a socket however it is asked: there only what it is asked tells.
        assert_eq!([none, read, write].map(|wanted| Readiness::asked(7, wanted).fd), [-1, 7, 7]);
    }

    #[test]
    fn the_system_asks_after_the_other_end_as_it_was_told_and_not_before() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        assert_eq!(KeepAlive::of(&socket).unwrap(), None);
        let (after, every) = (std::time::Duration::from_secs(120), std::time::Duration::from_secs(30));
        let asking = KeepAlive { after, every, times: 6 };
        asking.set(&socket).unwrap();
        assert_eq!(KeepAlive::of(&socket).unwrap(), Some(asking));
    }

    #[test]
    fn a_listening_socket_is_ready_once_a_connection_waits() {
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let quiet = std::time::Duration::from_millis(20);
        assert!(!Readiness::of_one(&socket, quiet).unwrap(), "nobody came");
        let _client = std::net::TcpStream::connect(socket.local_addr().unwrap()).unwrap();
        assert!(Readiness::of_one(&socket, std::time::Duration::from_secs(2)).unwrap(), "a connection waits");
    }

    #[test]
    fn a_held_sigterm_is_waited_for_and_does_not_end_the_process() {
        let waited = std::thread::spawn(|| {
            Signals::hold_terminate().unwrap();
            Signals::terminate_this_thread().unwrap();
            Signals::wait_terminate()
        });
        assert!(waited.join().unwrap().is_ok());
    }
}
