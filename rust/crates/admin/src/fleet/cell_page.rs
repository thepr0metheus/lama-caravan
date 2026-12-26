//! A cell's own page, reached by its name through this controller (the owner's choice of 2026-11-08; Papyrus `caravan-duplex-https`).
//!
//! PersonaPlex serves its page from the root of its server and finds its files and its WebSocket (`/api/chat`) from the root of the
//! name it is opened at, and a browser gives a microphone to a secure page alone. So the page has an https name of its own on the
//! reverse proxy, which leads to this controller as the board's name does, and the proxy passes the browser's `Host` on as it came (DSM:
//! `proxy_set_header Host $http_host`, with `Upgrade` and `Connection`). A request whose `Host` is the name of a running cell's page
//! goes to that cell whole, whatever its path, its WebSocket too, through the cell's machine's scout (`cell_doorway.rs`): the cell
//! listens on its machine's loopback since 2026-11-08, the machine shows the network its scout's port alone, and the scout's door opens
//! to the fleet token, which this controller holds and a browser does not.
//!
//! The page is open to whoever reaches its name, as it was while the proxy led to the cell's own port; the board's session stays with
//! the board's name, as its cookie does. A request that did not come over https through a reverse proxy (`X-Forwarded-Proto`) is no
//! page's: the page needs https for its microphone anyway, and so a scout, the proxy or a client that asks this controller at an address
//! some page names by mistake is answered as before.

use super::both_ways::BothWays;
use super::cell_doorway::CellDoorway;
use super::cell_talk::RunningCell;
use crate::app::App;
use crate::domain::engine_adds::EngineAdds;
use crate::domain::runner::{LinkedPackages, PageName, RunnerRegistry};
use crate::store::base::{Document, Follower, Store};
use crate::store::topology::Topology;
use crate::web::Exchange;
use plumbing::log::Log;
use rules::{AppError, Coerce};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use wire::RequestHead;

/// The names of the cells' pages, as the last finished change of the admin document left them (issue #735). Every request that came
/// over https asks whether its `Host` names a cell's page, before the board's rules and before the controller's intake
/// (web/admission.rs): through the NAS's reverse proxy that is every request of the board. This copy answers it, with no wait for the
/// document's lock: the document's store tells it every change under that lock (`Follower`), so it is never older than the last change
/// that ended. Which cell takes a page's request is not the copy's to say: `CellPages::way` reads that from the document itself.
pub struct PageIndex {
    /// What says a config's runner, and so the field that holds its page's address.
    runners: Arc<RunnerRegistry>,
    /// The names, as the last finished change left them.
    names: Mutex<Vec<PageName>>,
}

impl PageIndex {
    /// The names of the pages of `store`'s document, told every change from now on (`Store::follow`). Made with the controller, before
    /// its server listens: no request finds the copy before its first.
    pub fn following(store: &Store, runners: Arc<RunnerRegistry>) -> Arc<Self> {
        let index = Arc::new(Self { runners, names: Mutex::default() });
        store.follow(Arc::clone(&index) as Arc<dyn Follower>);
        index
    }

    /// Whether `name` is a cell's page by the last finished change of the document.
    pub fn names(&self, name: &PageName) -> bool {
        self.names.lock().unwrap_or_else(PoisonError::into_inner).contains(name)
    }
}

impl Follower for PageIndex {
    fn saw(&self, doc: &Document) {
        let names = CellPages::pages_in(doc, &self.runners).map(|(_, name)| name).collect();
        *self.names.lock().unwrap_or_else(PoisonError::into_inner) = names;
    }
}

/// The pages of the board's cells, as requests come for them.
pub struct CellPages<'app> {
    app: &'app App,
}

impl<'app> CellPages<'app> {
    /// The field in which the reverse proxy says the scheme the browser asked by.
    const FORWARDED_PROTO: &'static str = "X-Forwarded-Proto";

    /// The pages of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The page a request asks for: `None` for a request that is no page's — it came by no reverse proxy over https, its `Host` names
    /// no cell's page by the last finished change of the document, or no cell names it any more when its cells are read — and the
    /// board answers it as before.
    pub fn asked(&self, head: &RequestHead) -> Option<PageAsk<'app>> {
        if !Self::over_https(head) {
            return None;
        }
        let name = PageName::of_host(&head.headers.text_of("Host"))?;
        if !self.app.cell_pages.names(&name) {
            return None;
        }
        let way = self.way(&name)?;
        Some(PageAsk { app: self.app, name, way })
    }

    /// Whether the reverse proxy says the browser asked over https: the first scheme it names is the browser's own. The words for an
    /// agent that installs an engine (#714) say the caravan's address by the same reading.
    pub(crate) fn over_https(head: &RequestHead) -> bool {
        let said = head.headers.text_of(Self::FORWARDED_PROTO);
        said.split(',').next().is_some_and(|scheme| scheme.trim().eq_ignore_ascii_case("https"))
    }

    /// The cells of `doc` that serve a page, with the page's name: of the slots with a config, those whose runner serves a page whose
    /// address has the page's form. A runner of a package added by link is the one of `doc`'s own packages, read once for the walk
    /// (`Self::linked_in`). It borrows the configs: it runs at every change of the document, under its lock (`PageIndex`).
    fn pages_in<'doc>(
        doc: &'doc Document,
        runners: &'doc RunnerRegistry,
    ) -> impl Iterator<Item = (&'doc String, PageName)> + 'doc {
        let linked = Self::linked_in(doc, runners);
        let slots = Topology::slots_in(doc).into_iter().flatten();
        slots.filter_map(move |(id, slot)| {
            let config = slot.get("config").and_then(Value::as_object)?;
            let field = runners.for_fields_by(config, &linked).row().page.field;
            if field.is_empty() {
                return None;
            }
            Some((id, PageName::of_address(&Coerce::text(config.get(field)))?))
        })
    }

    /// The packages added by link as `doc` holds them, read once for a walk of its cells: a cell's runner, and so the field of its
    /// page, comes from the document its config is of, never from a reading somebody made of another (the review of !1209, R2-I1). A
    /// set that does not read (`EngineAdds::stored`, which the pages of the engines answer with 500 and its reason) is no package here:
    /// a cell on a package added by link serves no page until the set reads again, in the names and in the way alike, and never by the
    /// reading the set had before.
    fn linked_in(doc: &Document, runners: &RunnerRegistry) -> Arc<LinkedPackages> {
        match EngineAdds::linked(doc, runners) {
            Ok(linked) => linked,
            Err(_) => Arc::new(LinkedPackages::default()),
        }
    }

    /// The way to the one cell that names the page now and runs, or why there is none: none of them runs, or more than one does, and the
    /// page's requests would go to whichever was found first. Every cell of the name and its machine come from one look at the document:
    /// the copy said the name was a page's when the request came, the document says whose it is now, so a cell that lost the name gets
    /// nothing, and two that hold it get nothing either (the review of !1208, R1). `None` when no cell names it any more: the board's.
    fn way(&self, name: &PageName) -> Option<Result<(CellDoorway, String), AppError>> {
        let runners = &self.app.runners;
        let found: Vec<Result<RunningCell, AppError>> = self.app.admin.read(|doc| {
            let named = Self::pages_in(doc, runners).filter(|(_, page)| page == name);
            named.map(|(id, _)| RunningCell::for_people(doc, id)).collect()
        });
        if found.is_empty() {
            return None;
        }
        Some(self.one_of(name, found))
    }

    /// The way to the one running cell of `found`, the cells that name the page, or why there is none. A cell runs when the document
    /// says so (`RunningCell::for_people`), whether or not a way to it can be made: two running cells are refused before a way to either is
    /// made, and the way is made for the one alone, so a machine that has not said its scout's address hides no second cell of the
    /// name (the review of !1209, R2-I2).
    fn one_of(&self, name: &PageName, found: Vec<Result<RunningCell, AppError>>) -> Result<(CellDoorway, String), AppError> {
        let mut running = Vec::new();
        let mut stopped = Vec::new();
        for cell in found {
            match cell {
                Ok(cell) => running.push(cell),
                Err(why) => stopped.push(why),
            }
        }
        if running.len() > 1 {
            let cells: Vec<&str> = running.iter().map(|cell| cell.id.as_str()).collect();
            let words =
                format!("cells {} all serve the page {name}: stop all but one, or give each a name of its own", cells.join(", "));
            return Err(AppError::with_status(words, 409));
        }
        if let Some(cell) = running.pop() {
            let way = cell.way(self.app)?;
            return Ok((way, cell.id));
        }
        if stopped.len() == 1
            && let Some(why) = stopped.pop()
        {
            return Err(why);
        }
        let words: Vec<String> = stopped.into_iter().map(|why| why.message).collect();
        Err(AppError::with_status(format!("no cell that serves the page {name} runs: {}", words.join("; ")), 409))
    }
}

/// A request for a cell's page: the way to the cell that serves it, or why there is none.
pub struct PageAsk<'app> {
    app: &'app App,
    name: PageName,
    way: Result<(CellDoorway, String), AppError>,
}

impl PageAsk<'_> {
    /// How long the scout gets to take the connection.
    const CONNECT: Duration = Duration::from_secs(10);
    /// The fields that stay here: the page's name is this controller's to read, and the door opens to its token alone.
    const KEPT_HERE: [&'static str; 3] = ["host", "x-caravan-token", "x-caravan-host"];

    /// Answers the request: passed on to the cell whole — its body, then the cell's answer, or a WebSocket's talk both ways — or
    /// refused in words. The connection ends with it, as the scout's door ends its own.
    pub fn answer(self, h: &mut Exchange<'_>) {
        let Self { app, name, way } = self;
        h.close = true;
        let opened = way.and_then(|(way, cell)| {
            let mut scout = way.dial(Self::CONNECT)?;
            scout
                .write_all(&Self::head_for_door(h.head(), &way))
                .map_err(|error| AppError::with_status(format!("the {} broke off the request: {error}", way.named()), 502))?;
            Ok((way, cell, scout))
        });
        let (way, cell, scout) = match opened {
            Ok(opened) => opened,
            Err(why) => {
                Log::line(&format!("cell-page {name}: {}", why.message));
                h.send_json(&json!({"error": why.message}), why.status);
                return;
            }
        };
        // A WebSocket's talk is said in the log, its start and its end; a page's files are not.
        let target = &h.head().target;
        let talk = h.head().headers.has("Upgrade").then(|| target.split('?').next().unwrap_or(target).to_string());
        let (source, client) = h.socket();
        // What came after the head with it is the request's too: a body's first bytes.
        let early = source.buffer().to_vec();
        source.consume(early.len());
        let mut to_scout = &scout;
        if let Err(error) = to_scout.write_all(&early) {
            Log::line(&format!("cell-page {name}: the {} broke off the request: {error}", way.named()));
            return;
        }
        if let Some(path) = &talk {
            Log::line(&format!("cell-page {cell} ({name}) {path} through {} opened", way.address()));
        }
        let moved = BothWays::on(app.clock.as_ref()).pass(client, &scout, &[]);
        if let Some(path) = &talk {
            Log::line(&format!(
                "cell-page {cell} {path} ended ({}): {} B up, {} B down, {} s",
                Coerce::text(moved.get("ended")),
                Coerce::str_of(moved.get("up")),
                Coerce::str_of(moved.get("down")),
                Coerce::str_of(moved.get("seconds")),
            ));
        }
    }

    /// The head as the scout's door takes it: the cell's door with the request's own path and query, the scout's address, the fleet
    /// token, and every other field as the browser said it, a WebSocket's `Upgrade` and `Connection` among them.
    fn head_for_door(head: &RequestHead, way: &CellDoorway) -> Vec<u8> {
        let mut out =
            format!("{} {} HTTP/1.1\r\nHost: {}\r\n", head.method, way.target(&head.target), way.address()).into_bytes();
        for (name, value) in way.fields() {
            out.extend_from_slice(format!("{name}: {value}\r\n").as_bytes());
        }
        let passed = head.headers.iter().filter(|field| !Self::KEPT_HERE.contains(&field.name.to_ascii_lowercase().as_str()));
        for field in passed {
            out.extend_from_slice(field.name.as_bytes());
            out.extend_from_slice(b": ");
            out.extend_from_slice(&field.value);
            out.extend_from_slice(b"\r\n");
        }
        out.extend_from_slice(b"\r\n");
        out
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
