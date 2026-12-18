//! An icon fetched by the address the operator wrote (#723). The address is read strictly before the first request is made and
//! again after every redirect; at most three redirects are taken, only a code of 200 is a picture, the whole of one fetch has 15
//! seconds, and at most 2 MiB arrive — more is refused out loud, not cut. The words of a refusal name a code and a size and never
//! what a foreign server said, and no raw address goes any further than this file.

use super::EngineIcon;
use os::clock::Clock;
use plumbing::{HttpClient, HttpError};
use rules::{AppError, BaseUrl};
use std::io::Read;
use std::time::Duration;

/// The address of a picture, read strictly: the pieces the caravan may knock on, and nothing that was written beside them.
/// `pub(crate)` so that the tests read an address and ask it back, without a server to knock on.
pub(crate) struct Address {
    host: String,
    port: u16,
    secure: bool,
    target: String,
}

impl Address {
    /// The longest an address may be, in bytes as it is sent.
    const MOST: usize = 2048;

    /// The port an address of this scheme goes to when it names none. Read here and written from here, for one rule is both: a port
    /// the scheme already has is left out of what goes out, and the one to knock on is then the client's own, the same number. The
    /// same two numbers stand in `rules::BaseUrl` for a provider's address; nothing joins them, and #723 leaves them apart on purpose.
    fn own_port(secure: bool) -> u16 {
        if secure { 443 } else { 80 }
    }

    /// Reading an address as it was written. Twice called: once to what the person wrote, once to the address of every redirect,
    /// and each time the whole rule, never a part of it. The tail behind `#` is cut off before anything is looked at, so a mark
    /// never reaches the request line or the journal. What comes out is a value; the address as it came is not passed on.
    ///
    /// A refusal, not a repair: an address of one slash after the scheme is a try, not a typing mistake, and to mend it is to guess.
    pub(crate) fn read(written: &str) -> Result<Self, AppError> {
        let (whole, _) = written.split_once('#').unwrap_or((written, ""));
        if whole.len() > Self::MOST || whole.chars().any(|letter| letter.is_whitespace() || letter.is_control()) {
            return Err(EngineIcon::web_address());
        }
        let lower = whole.to_ascii_lowercase();
        let (secure, scheme) = if lower.starts_with("https://") {
            (true, "https://".len())
        } else if lower.starts_with("http://") {
            (false, "http://".len())
        } else {
            return Err(EngineIcon::web_address());
        };
        let rest = whole.get(scheme..).ok_or_else(EngineIcon::web_address)?;
        // absent-ok: an address of no path: nothing is left after the authority but the address itself.
        let apart = rest.find(['/', '?']).unwrap_or(rest.len());
        let authority = rest.get(..apart).ok_or_else(EngineIcon::web_address)?;
        let target = rest.get(apart..).ok_or_else(EngineIcon::web_address)?;
        if authority.is_empty() || authority.contains('@') {
            return Err(EngineIcon::web_address());
        }
        let (host, said) = Self::node_port(authority).ok_or_else(EngineIcon::web_address)?;
        let port = match said {
            None => Self::own_port(secure),
            Some(said) => said.parse::<u16>().map_err(|_| EngineIcon::web_address())?,
        };
        if host.is_empty() || port == 0 {
            return Err(EngineIcon::web_address());
        }
        Ok(Self { host: host.to_string(), port, secure, target: target.to_string() })
    }

    /// The node and the port said after it, apart; nothing where the authority does not read. A node in brackets is a numeric
    /// address of six groups and keeps its brackets, for that is how a request names it.
    fn node_port(authority: &str) -> Option<(&str, Option<&str>)> {
        if let Some(without) = authority.strip_prefix('[') {
            let closed = without.find(']')?;
            let six = without.get(..closed)?;
            if six.is_empty() || !six.contains(':') {
                return None;
            }
            let after = without.get(closed + 1..)?;
            let said = match after {
                "" => None,
                _ => Some(after.strip_prefix(':')?),
            };
            return authority.get(..closed + 2).map(|host| (host, said));
        }
        match authority.split_once(':') {
            Some((_, "")) => None,
            Some((host, said)) => Some((host, Some(said))),
            None => Some((authority, None)),
        }
    }

    /// The address as a request is made to it: only what was read, put together again. A tail that was cut is gone, and a pair of
    /// user and password could not have been read at all. A port the scheme already has is left out, and with it out of `Host`: a
    /// relay or a load-spreader answers `example.org:443` with an error or a forward, and the forward is built here again, so its
    /// count would speak of redirects nobody sent (#723). A tail that is only a query gets the slash that parts it from the node.
    pub(crate) fn request(&self) -> String {
        let port = if self.port == Self::own_port(self.secure) { String::new() } else { format!(":{}", self.port) };
        let target = if self.target.starts_with('?') { format!("/{}", self.target) } else { self.target.clone() };
        format!("{}://{}{port}{target}", if self.secure { "https" } else { "http" }, self.host)
    }
}

/// The picture behind an address.
pub(crate) struct EngineIconDownload;

impl EngineIconDownload {
    /// The most bytes a picture may arrive as by address (#723): the ceiling of what is read, the byte that says it was passed, and
    /// the number the refusal says. A picture the operator picked is held to the smaller shared 64 KiB in `EngineIcon::file`; a
    /// fetched one has to be bigger than that to leave room for the shrinking the caravan does itself.
    pub(crate) const BYTES: usize = 2 * 1024 * 1024;
    /// The seconds the whole of one fetch has, its redirects included.
    const SECONDS: f64 = 15.0;
    /// The seconds one request has, and never more than what the fetch has left.
    const REQUEST: f64 = 5.0;
    /// The redirects to take; the fourth is refused, whatever the answer would say next.
    const REDIRECTS: usize = 3;
    /// The bytes read off an answer at a time, so that the fetch looks at its own clock between the pieces.
    const PIECE: usize = 64 * 1024;

    /// The bytes behind `asked`, or the refusal that says why they did not come. Nothing of the answer is read but its code, its
    /// `Location` and its body; the clock is a parameter, so that a test drives the waiting.
    pub(crate) fn bytes(http: &HttpClient, clock: &dyn Clock, asked: &str) -> Result<Vec<u8>, AppError> {
        let started = clock.monotonic();
        let mut at = Address::read(asked)?;
        let mut taken = 0;
        loop {
            let left = Self::SECONDS - (clock.monotonic() - started);
            if left <= 0.0 {
                return Err(Self::waited(clock, started));
            }
            let answer = http
                .answer("GET", &at.request(), &[], &[], Duration::from_secs_f64(left.min(Self::REQUEST)))
                .map_err(|error| Self::silence(&error, clock, started))?;
            match answer.head.status {
                200 => return Self::read(answer.body, clock, started),
                300..=399 => {
                    let next = answer.head.headers.get("Location").ok_or_else(|| Self::answered(answer.head.status))?;
                    if taken == Self::REDIRECTS {
                        return Err(Self::redirects());
                    }
                    taken += 1;
                    // The joining is the format's own, and the whole rule is asked of what it makes: the join knows nothing of
                    // length and nothing of a pair of user and password.
                    at = Address::read(&BaseUrl::joined(&at.request(), &next).ok_or_else(EngineIcon::web_address)?)?;
                }
                status => return Err(Self::answered(status)),
            }
        }
    }

    /// The body of an answer, a piece at a time: the clock is looked at between the pieces, and a piece that comes past the ceiling
    /// is refused, not cut.
    fn read(mut body: impl Read, clock: &dyn Clock, started: f64) -> Result<Vec<u8>, AppError> {
        let mut got = Vec::new();
        let mut piece = vec![0u8; Self::PIECE];
        loop {
            let read = body.read(&mut piece).map_err(|error| Self::silence(&HttpError::from(error), clock, started))?;
            if read == 0 {
                break;
            }
            // absent-ok: an answer says how many bytes it put into the piece, and never more than the piece holds.
            got.extend_from_slice(piece.get(..read).unwrap_or(&piece));
            if got.len() > Self::BYTES {
                return Err(Self::too_big());
            }
            if clock.monotonic() - started >= Self::SECONDS {
                return Err(Self::waited(clock, started));
            }
        }
        Ok(got)
    }

    /// Nothing answered while the fetch waited: the refusal says how long the wait was.
    fn waited(clock: &dyn Clock, started: f64) -> AppError {
        let seconds = (clock.monotonic() - started).ceil().max(1.0) as i64;
        AppError::new(format!("the icon's address answered nothing in {seconds} s"))
            .said("engineIconUrlTimeout", [("seconds", seconds.to_string())])
    }

    /// The answer was neither a picture nor a move elsewhere: the refusal names its code, and nothing of what the answer carried.
    fn answered(status: u16) -> AppError {
        AppError::new(format!("the icon's address answered {status}")).said("engineIconUrlStatus", [("code", status.to_string())])
    }

    /// The fourth redirect: waiting ends here whatever the address would answer next.
    fn redirects() -> AppError {
        AppError::new(format!("the icon's address redirects more than {} times", Self::REDIRECTS))
            .said("engineIconUrlRedirects", [("most", Self::REDIRECTS.to_string())])
    }

    /// More than the ceiling arrived. Said out loud, for a picture cut in half is a corrupt one, and the operator would be told
    /// the wrong thing about his own picture.
    fn too_big() -> AppError {
        let mib = Self::BYTES / (1024 * 1024);
        AppError::new(format!("the icon's picture is bigger than {mib} MiB")).said("engineIconUrlBig", [("mib", mib.to_string())])
    }

    /// The request came to nothing. A wait that ended is the keyed refusal; an address that does not read even now is refused as an
    /// address, without saying it back; the system's other words about a socket are their own.
    fn silence(error: &HttpError, clock: &dyn Clock, started: f64) -> AppError {
        match error {
            HttpError::Io(fault) if fault.kind() == std::io::ErrorKind::TimedOut => Self::waited(clock, started),
            HttpError::BadAddress(_) => EngineIcon::web_address(),
            other => AppError::new(format!("the icon's address answered nothing: {other}")),
        }
    }
}
