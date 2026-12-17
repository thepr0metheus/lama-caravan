//! What the cards say of their own links beyond what the bus shows: the generation now, the most the card takes, the most its slot takes, and how two
//! cards reach each other. `nvidia-smi`'s word; a card it does not name is left to the bus's own figures.

use super::Facts;
use crate::commands::Commands;
use rules::Coerce;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// The cards' links and the paths between them.
pub struct CardLinks;

impl CardLinks {
    const TIMEOUT: Duration = Duration::from_secs(5);
    const FORMAT: &'static str = "--format=csv,noheader,nounits";
    /// The whole question, then the one an older driver answers: `gpumax` and `hostmax` came later, and a field a driver does not know refuses all of it.
    const QUERIES: [&'static str; 2] = [
        "--query-gpu=index,name,pci.bus_id,pcie.link.gen.current,pcie.link.gen.max,pcie.link.width.current,pcie.link.width.max,pcie.link.gen.gpumax,pcie.link.gen.hostmax",
        "--query-gpu=index,name,pci.bus_id,pcie.link.gen.current,pcie.link.gen.max,pcie.link.width.current,pcie.link.width.max",
    ];
    /// The figures after index, name and bus, in the order both questions ask them.
    const FIGURES: [&'static str; 6] = ["genNow", "genMax", "widthNow", "widthMax", "genCardMax", "genSlotMax"];
    const PATHS: [&'static str; 3] = ["nvidia-smi", "topo", "-m"];
    const READS: [&'static str; 4] = ["nvidia-smi", "topo", "-p2p", "r"];

    /// `{cards: [{index, name, address, genNow, genMax, widthNow, widthMax, genCardMax, genSlotMax}], peers: [{cards: [a, b], path, p2pRead}]}`; `None`
    /// with no `nvidia-smi` or no card. `genMax` is the most the card and its slot both take: the generation now drops while a card idles.
    pub fn read(commands: &dyn Commands) -> Option<Value> {
        let cards = Self::cards(commands);
        if cards.is_empty() {
            return None;
        }
        Some(json!({"cards": cards, "peers": Self::peers(commands)}))
    }

    fn cards(commands: &dyn Commands) -> Vec<Value> {
        for query in Self::QUERIES {
            let asked = commands.run(&["nvidia-smi", query, Self::FORMAT], Self::TIMEOUT);
            if let Some(ran) = asked.ok().filter(|ran| ran.ok()) {
                return ran.stdout.lines().filter_map(Self::card).collect();
            }
        }
        Vec::new()
    }

    /// A figure that is no number (`[N/A]`) is left out.
    fn card(line: &str) -> Option<Value> {
        let parts: Vec<&str> = line.split(',').map(Coerce::strip).collect();
        let [index, name, bus, figures @ ..] = parts.as_slice() else {
            return None;
        };
        let mut card = Facts::new();
        card.put("index", Some(*index));
        card.put("name", Some(*name).filter(|name| !name.is_empty()));
        card.put("address", Self::address(bus));
        for (key, figure) in Self::FIGURES.iter().zip(figures) {
            card.put(key, figure.parse::<u64>().ok());
        }
        Some(card.value())
    }

    /// `00000000:01:00.0` as the kernel writes it: `0000:01:00.0`.
    fn address(bus: &str) -> Option<String> {
        let (domain, rest) = bus.split_once(':')?;
        let domain = domain.get(domain.len().checked_sub(4)?..)?;
        Some(format!("{domain}:{rest}").to_lowercase())
    }

    /// Each pair of cards: how the path between them goes (`PHB` through the processor, `PIX` one switch, `NV2` two NVLinks…) and whether one reads the
    /// other's memory directly (`OK`, `NS` not supported…). What neither table says stays out.
    fn peers(commands: &dyn Commands) -> Vec<Value> {
        let paths = Self::table(commands, &Self::PATHS);
        let reads = Self::table(commands, &Self::READS);
        let pairs: BTreeSet<&(String, String)> = paths.keys().chain(reads.keys()).filter(|(one, other)| one < other).collect();
        pairs
            .into_iter()
            .map(|pair| {
                let mut peer = Facts::new();
                peer.put("cards", Some(json!([pair.0, pair.1])));
                peer.put("path", paths.get(pair).cloned());
                peer.put("p2pRead", reads.get(pair).cloned());
                peer.value()
            })
            .collect()
    }

    /// A table of `nvidia-smi topo`, by the indexes of the two cards; not asked or not read, it has no cells.
    fn table(commands: &dyn Commands, argv: &[&str]) -> BTreeMap<(String, String), String> {
        let Some(ran) = commands.run(argv, Self::TIMEOUT).ok().filter(|ran| ran.ok()) else {
            return BTreeMap::new();
        };
        Self::cells(&Self::plain(&ran.stdout))
    }

    /// The header names the columns (`GPU0 GPU1`, then others), each row starts with its card, and the legend under them starts with none.
    fn cells(text: &str) -> BTreeMap<(String, String), String> {
        let mut lines = text.lines().filter(|line| !line.trim().is_empty());
        let Some(header) = lines.next() else {
            return BTreeMap::new();
        };
        let columns: Vec<Option<String>> = header.split('\t').map(|cell| Self::card_of(cell.trim())).collect();
        let mut cells = BTreeMap::new();
        for line in lines {
            let row: Vec<&str> = line.split('\t').map(str::trim).collect();
            let Some(card) = row.first().and_then(|first| Self::card_of(first)) else {
                continue;
            };
            for (column, cell) in columns.iter().zip(&row) {
                if let Some(other) = column.as_ref().filter(|other| **other != card && !cell.is_empty()) {
                    cells.insert((card.clone(), other.clone()), (*cell).to_string());
                }
            }
        }
        cells
    }

    /// `GPU12` is card 12; any other word is none.
    fn card_of(word: &str) -> Option<String> {
        let index = word.strip_prefix("GPU")?;
        (!index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit())).then(|| index.to_string())
    }

    /// The text without the terminal's codes: `nvidia-smi` underlines its header even into a pipe.
    fn plain(text: &str) -> String {
        let mut plain = String::with_capacity(text.len());
        let mut chars = text.chars();
        while let Some(char) = chars.next() {
            if char == '\u{1b}' {
                for code in chars.by_ref() {
                    if code.is_ascii_alphabetic() {
                        break;
                    }
                }
            } else {
                plain.push(char);
            }
        }
        plain
    }
}
