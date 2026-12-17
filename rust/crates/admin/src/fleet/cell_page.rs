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
use super::cell_talk::CellTalk;
use crate::app::App;
use crate::domain::build_fields::BuildFields;
use crate::domain::runner::PageName;
use crate::store::topology::Topology;
use crate::web::Exchange;
use plumbing::log::Log;
use rules::{AppError, Coerce};
use serde_json::json;
use std::io::{BufRead, Write};
use std::time::Duration;
use wire::RequestHead;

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

    /// The page a request asks for: `None` for a request that is no page's — it came by no reverse proxy over https, or its `Host`
    /// names no cell's page — and the board answers it as before.
    pub fn asked(&self, head: &RequestHead) -> Option<PageAsk<'app>> {
        if !Self::over_https(head) {
            return None;
        }
        let name = PageName::of_host(&head.headers.text_of("Host"))?;
        let cells = self.named(&name);
        if cells.is_empty() {
            return None;
        }
        let way = self.way(&name, &cells);
        Some(PageAsk { app: self.app, name, way })
    }

    /// Whether the reverse proxy says the browser asked over https: the first scheme it names is the browser's own.
    fn over_https(head: &RequestHead) -> bool {
        let said = head.headers.text_of(Self::FORWARDED_PROTO);
        said.split(',').next().is_some_and(|scheme| scheme.trim().eq_ignore_ascii_case("https"))
    }

    /// The cells whose page has `name`, by their names: of the cells the board keeps a config of, those whose runner serves a page.
    fn named(&self, name: &PageName) -> Vec<String> {
        let runners = &self.app.runners;
        let pages: Vec<(String, String)> = self.app.admin.change(|doc| {
            let mut topology = Topology::of(doc);
            let paged = topology.slots().iter().filter_map(|(id, slot)| {
                let config = BuildFields::of_value(slot.get("config").filter(|config| config.is_object())?);
                let field = runners.for_config(&config).row().page.field;
                (!field.is_empty()).then(|| (id.clone(), Coerce::text(config.get_named(field))))
            });
            paged.collect()
        });
        let named = pages.into_iter().filter(|(_, address)| PageName::of_address(address).as_ref() == Some(name));
        named.map(|(id, _)| id).collect()
    }

    /// The way to the one cell of `cells` that runs, or why there is none: none of them runs, or more than one does, and the page's
    /// requests would go to whichever was found first.
    fn way(&self, name: &PageName, cells: &[String]) -> Result<(CellDoorway, String), AppError> {
        let talk = CellTalk::of(self.app);
        let mut running = Vec::new();
        let mut stopped = Vec::new();
        for cell in cells {
            match talk.cell(cell) {
                Ok((way, _)) => running.push((way, cell.clone())),
                Err(why) => stopped.push(why),
            }
        }
        if running.len() > 1 {
            let cells: Vec<&str> = running.iter().map(|(_, cell)| cell.as_str()).collect();
            let words =
                format!("cells {} all serve the page {name}: stop all but one, or give each a name of its own", cells.join(", "));
            return Err(AppError::with_status(words, 409));
        }
        if let Some(found) = running.pop() {
            return Ok(found);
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
    const KEPT_HERE: [&'static str; 2] = ["host", "x-caravan-token"];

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

#[cfg(test)]
mod tests;
