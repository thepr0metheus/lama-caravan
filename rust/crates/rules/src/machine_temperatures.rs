//! A machine's temperatures: which of its thermometers is a sensor of its own, what part of the machine it measures, and what a report of
//! them keeps (issue #340). One rule for the two programs: the scout makes the list from what its kernel and `nvidia-smi` said (scout
//! machine/thermometers.rs), the controller keeps a report's list as the same rule reads it (admin fleet/reports/record.rs). Its cases are
//! `contract/machine_temperatures.json`.
//!
//! Which sensors count, decided in #340 so that nobody opens it again:
//! - Every part that gives a reading counts: the processor, the cards, the disks, the memory modules, and the network controller and the
//!   board's chipset too. The owner asked for the hottest sensor of the machine; a network controller at 54.5 °C is a part of the machine at
//!   54.5 °C, and leaving it out would hide the part when it is the hottest one. What each part is called on the screen is the screen's (#341).
//! - A part is one sensor, however many fields its driver gives. An NVMe disk's driver gives its Composite and two fields offset from it,
//!   `k10temp` the processor's Tctl and each die's, `coretemp` the package and each core: views of one part. Counted as sensors, the hottest
//!   of the machine would be a figure made of offsets. `ChipKind::TABLE` names the field kept for each such driver.
//! - A driver the table does not name, or names with no field, has fields that are different places as far as anyone here knows (a board's
//!   Super I/O: the socket, the VRM, the chipset): each field that reads is a sensor of its own.
//! - A field that says nothing is no sensor: no number, a fault, switched off, a figure no running machine has. It is left out, never a 0.

use crate::Coerce;
use serde_json::{Value, json};

/// What a part of the machine is: the word a report names it by. The screen says it in its own words (#341).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HeatPart {
    /// The processor: `k10temp`, `coretemp`.
    Processor,
    /// A card: `nvidia-smi`'s, or one with a driver of its own (`amdgpu`).
    Card,
    /// A disk: `nvme`, `drivetemp`.
    Disk,
    /// A memory module: `spd5118`, `jc42`.
    Memory,
    /// A network controller: the PHY of `r8169`, a Wi-Fi card.
    Network,
    /// The board: its chipset, its Super I/O, the firmware's thermal zone.
    Board,
    /// A chip the table does not know.
    Other,
}

impl HeatPart {
    const ALL: [Self; 7] = [Self::Processor, Self::Card, Self::Disk, Self::Memory, Self::Network, Self::Board, Self::Other];

    /// The word a report says.
    pub fn word(self) -> &'static str {
        match self {
            Self::Processor => "processor",
            Self::Card => "card",
            Self::Disk => "disk",
            Self::Memory => "memory",
            Self::Network => "network",
            Self::Board => "board",
            Self::Other => "other",
        }
    }

    /// The part a report's word names; `None` for a word that names none.
    pub fn of_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|part| part.word() == word)
    }
}

/// A driver that registers thermometers: the start of the name its chip says (a PHY's chip is named after its bus, `r8169_0_e00:00`), the
/// part it measures, and — for a driver whose fields are views of that one part — the labels of the field kept, looked for in this order.
/// A driver with no labels here has fields that are places of their own.
struct ChipKind {
    name: &'static str,
    part: HeatPart,
    one_of: &'static [&'static str],
}

impl ChipKind {
    const TABLE: [Self; 18] = [
        Self { name: "k10temp", part: HeatPart::Processor, one_of: &["Tctl", "Tdie"] },
        Self { name: "zenpower", part: HeatPart::Processor, one_of: &["Tdie", "Tctl"] },
        Self { name: "coretemp", part: HeatPart::Processor, one_of: &["Package id"] },
        Self { name: "cpu_thermal", part: HeatPart::Processor, one_of: &[] },
        Self { name: "nvme", part: HeatPart::Disk, one_of: &["Composite"] },
        Self { name: "drivetemp", part: HeatPart::Disk, one_of: &[] },
        Self { name: "amdgpu", part: HeatPart::Card, one_of: &["edge"] },
        Self { name: "radeon", part: HeatPart::Card, one_of: &[] },
        Self { name: "nouveau", part: HeatPart::Card, one_of: &[] },
        Self { name: "spd5118", part: HeatPart::Memory, one_of: &[] },
        Self { name: "jc42", part: HeatPart::Memory, one_of: &[] },
        Self { name: "r8169", part: HeatPart::Network, one_of: &[] },
        Self { name: "iwlwifi", part: HeatPart::Network, one_of: &[] },
        Self { name: "acpitz", part: HeatPart::Board, one_of: &[] },
        Self { name: "asus", part: HeatPart::Board, one_of: &[] },
        Self { name: "nct6", part: HeatPart::Board, one_of: &[] },
        Self { name: "it8", part: HeatPart::Board, one_of: &[] },
        Self { name: "pch_", part: HeatPart::Board, one_of: &[] },
    ];

    /// The row of a chip's name; `None` for a driver the table does not know.
    fn of(name: &str) -> Option<&'static Self> {
        Self::TABLE.iter().find(|kind| name.starts_with(kind.name))
    }
}

/// A figure in degrees a running machine can say: above −40 °C and below 125 °C, to one place. A field that says 127 °C or −128 °C is a
/// sensor with nothing on it (a Super I/O input with no wire), not a part that hot: no part runs at 125 °C, every one has shut down before.
struct Celsius;

impl Celsius {
    const LOWEST: f64 = -40.0;
    const HIGHEST: f64 = 125.0;

    fn read(degrees: f64) -> Option<f64> {
        let possible = degrees.is_finite() && degrees > Self::LOWEST && degrees < Self::HIGHEST;
        possible.then(|| format!("{degrees:.1}").parse().ok()).flatten()
    }
}

/// One temperature field of a chip, `tempN_*`, as the kernel's files said it: each file's text, `None` for a file not there or not read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HwmonField {
    /// N of `tempN_*`.
    pub number: u32,
    /// `tempN_label`: what the driver calls the field, `Composite`.
    pub label: Option<String>,
    /// `tempN_input`: the reading in thousandths of a degree.
    pub input: Option<String>,
    /// `tempN_fault`: `1` when the driver knows the sensor is broken or has no wire.
    pub fault: Option<String>,
    /// `tempN_enable`: `0` when the field is switched off.
    pub enable: Option<String>,
}

impl HwmonField {
    /// What it reads, in degrees; `None` when it reads nothing a running machine can say.
    fn celsius(&self) -> Option<f64> {
        if self.fault.as_deref() == Some("1") || self.enable.as_deref() == Some("0") {
            return None;
        }
        let thousandths = self.input.as_deref()?.trim().parse::<i64>().ok()?;
        Celsius::read(thousandths as f64 / 1000.0)
    }

    /// Its name in a sensor's: the driver's label, or `tempN` where the driver gives none.
    fn word(&self) -> String {
        self.label.clone().unwrap_or_else(|| format!("temp{}", self.number))
    }

    /// Whether the driver calls it by one of `labels`: `Package id` names `Package id 0`.
    fn called(&self, label: &str) -> bool {
        self.label.as_deref().is_some_and(|said| said.starts_with(label))
    }
}

/// One chip of the kernel's `hwmon` class, `/sys/class/hwmon/hwmonN`, as its files said it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HwmonChip {
    /// Its folder's name, `hwmon3`: what names a chip that hangs on no device. The kernel numbers the folders in the order the drivers
    /// came up, so it is the last resort of a name and never the first.
    pub folder: String,
    /// What its `name` says: the driver's word, `nvme`.
    pub name: String,
    /// The name of the device it hangs on (`nvme0`, `0000:00:18.3`): what tells two chips of one driver apart. `None` when it hangs on none.
    pub device: Option<String>,
    /// Its temperature fields, by N.
    pub fields: Vec<HwmonField>,
}

impl HwmonChip {
    /// Its sensors: one for a part whose driver the table names a field of, else one for each field that reads.
    fn readings(&self) -> Vec<Temperature> {
        let kind = ChipKind::of(&self.name);
        // absent-ok: a driver the table does not know measures a part nobody named.
        let part = kind.map_or(HeatPart::Other, |kind| kind.part);
        let place = format!("{}@{}", self.name, self.device.as_deref().unwrap_or(&self.folder)); // absent-ok: the folder names a chip of no device
        if let Some(kind) = kind.filter(|kind| !kind.one_of.is_empty()) {
            let field = self.principal(kind);
            return field.and_then(|field| Temperature::new(place, part, field.celsius()?)).into_iter().collect();
        }
        let alone = self.fields.len() == 1;
        let sensor = |field: &HwmonField| if alone { place.clone() } else { format!("{place}/{}", field.word()) };
        self.fields.iter().filter_map(|field| Temperature::new(sensor(field), part, field.celsius()?)).collect()
    }

    /// The field that stands for the whole part: the first label of the table it has, else `temp1`, the field these drivers put the part's
    /// own reading in. The others are views of it, and a principal that reads nothing leaves the part with no sensor: an offset field does
    /// not stand in for it.
    fn principal(&self, kind: &ChipKind) -> Option<&HwmonField> {
        let labelled = kind.one_of.iter().find_map(|label| self.fields.iter().find(|field| field.called(label)));
        labelled.or_else(|| self.fields.iter().find(|field| field.number == 1))
    }
}

/// One sensor of a machine: its name, stable while the machine keeps its parts, the part it measures and the degrees it said.
#[derive(Clone, Debug, PartialEq)]
pub struct Temperature {
    sensor: String,
    part: HeatPart,
    celsius: f64,
}

impl Temperature {
    /// How long a sensor's name may be: a driver's word, a device's and a field's are far shorter.
    const SENSOR_MOST: usize = 160;

    /// A sensor by its name; `None` for a name that is empty or too long to be one, or degrees no running machine says.
    fn new(sensor: String, part: HeatPart, celsius: f64) -> Option<Self> {
        if sensor.trim().is_empty() || sensor.chars().count() > Self::SENSOR_MOST {
            return None;
        }
        Some(Self { sensor, part, celsius: Celsius::read(celsius)? })
    }

    /// A card of `nvidia-smi`'s as the scout reports it (`machine/gpus.rs`): `gpu@<index>`, the index the board names the card by. A card
    /// `nvidia-smi` gives no temperature, or one `lspci` named, has none.
    fn of_card(card: &Value) -> Option<Self> {
        let index = Coerce::text(card.get("index"));
        if index.is_empty() {
            return None;
        }
        Self::new(format!("gpu@{index}"), HeatPart::Card, Coerce::float(card.get("temperatureC")?)?)
    }

    /// A row of a report's list as this rule reads it; `None` for one it would not have written.
    fn read(row: &Value) -> Option<Self> {
        let sensor = row.get("sensor").and_then(Value::as_str)?;
        let part = HeatPart::of_word(row.get("part").and_then(Value::as_str)?)?;
        Self::new(sensor.to_string(), part, row.get("tempC").and_then(Value::as_f64)?)
    }

    /// `{sensor, part, tempC}`.
    fn to_json(&self) -> Value {
        json!({"sensor": self.sensor, "part": self.part.word(), "tempC": self.celsius})
    }
}

/// A machine's sensors, each part once, the processor first, then the cards, the disks, the memory, the network and the board.
#[derive(Clone, Debug, PartialEq)]
pub struct Temperatures {
    readings: Vec<Temperature>,
}

impl Temperatures {
    /// How many a report carries at most: a machine with more parts than this is one nobody here has.
    const MOST: usize = 64;

    /// The sensors of the kernel's `chips` and of the `cards` the scout reports.
    pub fn of(chips: &[HwmonChip], cards: &[Value]) -> Self {
        let mut readings: Vec<Temperature> =
            cards.iter().filter_map(Temperature::of_card).chain(chips.iter().flat_map(HwmonChip::readings)).collect();
        readings.sort_by(|one, other| (one.part, &one.sensor).cmp(&(other.part, &other.sensor)));
        // A name said twice is one sensor: two readings under one name would be two answers to one question.
        readings.dedup_by(|one, other| one.sensor == other.sensor);
        readings.truncate(Self::MOST);
        Self { readings }
    }

    /// `[{sensor, part, tempC}]`: empty when nothing read — a machine whose kernel gives no thermometer to a user, a Mac.
    pub fn to_json(&self) -> Value {
        Value::Array(self.readings.iter().map(Temperature::to_json).collect())
    }

    /// What a controller keeps of a report's list: the rows this rule reads. `None` where the report says no list — a scout before 2.68.0,
    /// which does not know the machine's sensors, and that is not a machine with none.
    pub fn kept(raw: Option<&Value>) -> Option<Value> {
        let rows = raw?.as_array()?;
        Some(Value::Array(rows.iter().filter_map(Temperature::read).take(Self::MOST).map(|reading| reading.to_json()).collect()))
    }
}

/// Why a machine's list of temperatures is empty, said by the scout that read it (issue #371): the scout knows where it reads from, and
/// a page that guessed it from the system's name would say one fact the measurer did not. Said beside an empty list only (`unreadWord`
/// in a report, `temperaturesUnread`); a list that reads needs no reason, and a report with an empty list and no reason is a scout from
/// before the word (2.68–2.70), which is a word of its own on the page, not «no sensors».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemperaturesUnread {
    /// The kernel's thermometers and the cards were read, and none gave a number: the machine has no sensor to read.
    NoSensors,
    /// Linux, and no `/sys/class/hwmon` to read (a container, a kernel without it).
    NoHwmon,
    /// macOS: the system gives its thermometers to root alone (`powermetrics`), and the scout runs without root. The degrees are there.
    RootOnly,
    /// Another system: the scout reads thermometers on Linux alone.
    NoReader,
}

impl TemperaturesUnread {
    /// Every reason with its word, the one vocabulary of the scout, the controller and the page (`contract/machine_temperatures.json`).
    const WORDS: [(Self, &'static str); 4] = [
        (Self::NoSensors, "no-sensors"),
        (Self::NoHwmon, "no-hwmon"),
        (Self::RootOnly, "root-only"),
        (Self::NoReader, "no-reader"),
    ];

    /// The reason a scout says for a list it read empty: on `linux`, by whether its `hwmon` folder is there; on a `mac`, root's alone.
    pub fn of(linux: bool, mac: bool, hwmon: bool) -> Self {
        match (linux, mac, hwmon) {
            (true, _, true) => Self::NoSensors,
            (true, _, false) => Self::NoHwmon,
            (false, true, _) => Self::RootOnly,
            (false, false, _) => Self::NoReader,
        }
    }

    /// Its word in a report.
    pub fn word(self) -> &'static str {
        Self::WORDS.iter().find(|(reason, _)| *reason == self).map_or("", |(_, word)| word) // absent-ok: every reason has its row
    }

    /// The words, in the table's order.
    pub fn words() -> Vec<&'static str> {
        Self::WORDS.iter().map(|(_, word)| *word).collect()
    }

    /// What a controller keeps of a report's reason: a word of this vocabulary, and only beside a list it kept empty (`list`, as
    /// `Temperatures::kept` keeps it). A word it does not know is not kept: a newer scout's reason it cannot say is no reason here.
    pub fn kept(raw: Option<&Value>, list: Option<&Value>) -> Option<Value> {
        let empty = list.and_then(Value::as_array).is_some_and(Vec::is_empty);
        let word = raw?.as_str()?;
        (empty && Self::WORDS.iter().any(|(_, known)| *known == word)).then(|| json!(word))
    }
}
