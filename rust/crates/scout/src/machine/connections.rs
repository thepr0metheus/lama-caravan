//! The ports the system keeps TCP connections on (issue #757). A server that goes leaves its connections behind: Linux keeps a closed one for 60 s, and
//! one cut amid an answer for as long as its far end holds it. Nothing listens on the port any more, and yet the system refuses it to a server that
//! asks for it another way than the one before did — `SO_REUSEADDR` after `SO_REUSEPORT`, or the other way round —, and engines differ in that.

use std::collections::BTreeSet;
use std::path::Path;

/// The connections of this machine, as its kernel says them.
pub struct Connections;

impl Connections {
    /// Its tables, of the two kinds of address.
    const TABLES: [&'static str; 2] = ["net/tcp", "net/tcp6"];
    /// The state of a socket that listens, in the kernel's word.
    const LISTENS: &'static str = "0A";

    /// The ports of this machine's end of every connection there is, whatever its state. No port for its listening alone: that is another question
    /// (`Listeners`), and its answer goes to readers a closed connection says nothing to. `None` where the kernel keeps no such tables: a Mac keeps
    /// none, and gives such a port to either kind of server.
    pub fn ports(proc_root: &Path) -> Option<BTreeSet<i64>> {
        let said: Vec<String> =
            Self::TABLES.iter().filter_map(|table| std::fs::read_to_string(proc_root.join(table)).ok()).collect();
        (!said.is_empty()).then(|| said.iter().flat_map(|table| table.lines()).filter_map(Self::port_of).collect())
    }

    /// The port of a row, `0: 0100007F:55F1 0100007F:C350 06 …`: its number, this end, the far end, the state.
    fn port_of(row: &str) -> Option<i64> {
        let mut words = row.split_whitespace().skip(1);
        let (here, _far, state) = (words.next()?, words.next()?, words.next()?);
        let (_, port) = here.rsplit_once(':')?;
        i64::from_str_radix(port, 16).ok().filter(|_| state != Self::LISTENS)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::tests::TestFolder;

    /// A row as the kernel writes one: this end, the far end, the state.
    fn row(at: usize, here: &str, far: &str, state: &str) -> String {
        format!("{at:4}: {here} {far} {state} 00000000:00000000 03:000016F2 00000000     0        0 0 3 0000000000000000\n")
    }

    /// `net/tcp` of a machine in the minute after a stop. 22001 is `55F1`.
    #[test]
    fn the_port_of_this_end_of_every_connection_is_said() {
        let folder = TestFolder::new("connections");
        assert_eq!(Connections::ports(&folder.path), None, "no table there: nothing is known, and not that no port is kept");
        std::fs::create_dir_all(folder.path.join("net")).unwrap();
        let head = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n";
        let said = [
            row(0, "0100007F:55F1", "0100007F:C350", "06"),
            row(1, "0100007F:55F1", "0100007F:C351", "06"),
            row(2, "0100007F:55F2", "0100007F:C352", "05"),
            row(3, "0100007F:55F3", "0100007F:C353", "08"),
            row(4, "0100007F:55F4", "0100007F:C354", "09"),
            row(5, "0100007F:55F5", "00000000:0000", "0A"),
            row(6, "0100007F:C355", "0100007F:55F6", "01"),
        ];
        std::fs::write(folder.path.join("net/tcp"), format!("{head}{}", said.concat())).unwrap();
        assert_eq!(
            Connections::ports(&folder.path),
            Some(BTreeSet::from([22001, 22002, 22003, 22004, 50005])),
            "closed, cut amid an answer, left by its far end, closing; not 22005, which listens, nor 22006, which is the far end"
        );
        let sixth = "0000000000000000FFFF00000100007F";
        std::fs::write(
            folder.path.join("net/tcp6"),
            format!("{head}{}", row(0, &format!("{sixth}:55F7"), &format!("{sixth}:C356"), "06")),
        )
        .unwrap();
        let both = Connections::ports(&folder.path).unwrap();
        assert!(both.contains(&22007) && both.contains(&22001), "a server that listens on both kinds of address too: {both:?}");
    }
}
