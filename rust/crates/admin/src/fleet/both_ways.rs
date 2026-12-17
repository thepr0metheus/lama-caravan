//! Bytes passed on between a client's connection and a cell's, both ways, read by nobody here: a live talk's (`cell_live.rs`) and a
//! cell's own page's (`cell_page.rs`). One passer for both, so that a talk and a page end alike.

use os::Readiness;
use os::clock::Clock;
use rules::Coerce;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::time::Duration;

/// The passer, on a clock of its own: what it says of a passing's time is read from it.
pub struct BothWays<'clock> {
    clock: &'clock dyn Clock,
}

impl<'clock> BothWays<'clock> {
    /// Both sides silent this long ends the passing: nothing comes any more.
    const IDLE: f64 = 300.0;
    const TICK: Duration = Duration::from_secs(5);
    const CHUNK: usize = 65536;

    /// The passer on `clock`.
    pub fn on(clock: &'clock dyn Clock) -> Self {
        Self { clock }
    }

    /// Hands `first`, the cell's bytes read already, to the client, then the bytes on both ways until a side ends or both are silent
    /// long enough; both connections are shut at the end. Says how it went: `{up, down, seconds, ended}`, `ended` naming the side that
    /// ended it, "idle", or the error.
    pub fn pass(&self, client: &TcpStream, cell: &TcpStream, first: &[u8]) -> Value {
        let started = self.clock.monotonic();
        let mut last = started;
        let mut count = (0usize, first.len());
        let mut ended = String::new();
        let (mut client_write, mut cell_write) = (client, cell);
        if !first.is_empty()
            && let Err(error) = client_write.write_all(first)
        {
            ended = format!("{error}");
        }
        let mut chunk = vec![0u8; Self::CHUNK];
        while ended.is_empty() {
            let ready = match Readiness::of_two(client, cell, Self::TICK) {
                Ok(ready) => ready,
                Err(error) => {
                    ended = format!("{error}");
                    break;
                }
            };
            if !ready.0 && !ready.1 {
                if self.clock.monotonic() - last >= Self::IDLE {
                    ended = "idle".to_string();
                }
                continue;
            }
            if ready.0
                && let Some(end) = Self::pass_on(client, cell_write, "client", &mut chunk, &mut count.0)
            {
                ended = end;
            } else if ready.1
                && let Some(end) = Self::pass_on(cell, client_write, "cell", &mut chunk, &mut count.1)
            {
                ended = end;
            }
            last = self.clock.monotonic();
        }
        // Either side may have gone already: there is nothing to say about a socket that will not shut.
        drop(cell_write.flush());
        drop(cell.shutdown(Shutdown::Both));
        drop(client.shutdown(Shutdown::Both));
        json!({"up": count.0, "down": count.1, "seconds": Coerce::rounded(self.clock.monotonic() - started, 1), "ended": ended})
    }

    /// One read from `source` handed on to `sink`; the word that ends the passing, when it ended.
    fn pass_on(mut source: &TcpStream, mut sink: &TcpStream, name: &str, chunk: &mut [u8], moved: &mut usize) -> Option<String> {
        match source.read(chunk) {
            Ok(0) => Some(name.to_string()),
            Ok(count) => {
                if let Err(error) = sink.write_all(chunk.get(..count).unwrap_or_default()) {
                    return Some(format!("{error}"));
                }
                *moved += count;
                None
            }
            Err(error) => Some(format!("{error}")),
        }
    }
}
