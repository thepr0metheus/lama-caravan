//! Copying the machine's memory to one NVIDIA card and back: the gauge the delivery builds beside the scout (`gauges/card_bandwidth.c`), run
//! for one card at a time. A card a program computes on is not measured: the copies would slow the model on it, and the model would spoil
//! the figure. Whether one does, `nvidia-smi` says just before; when it cannot say, the card is not measured either.

use super::step::{Gauge, Reading};
use crate::commands::Commands;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// A card's link read by copies.
pub struct CardCopy {
    gauge: PathBuf,
    address: String,
    seconds: f64,
    commands: Arc<dyn Commands>,
}

impl CardCopy {
    /// How long `nvidia-smi` may take to say what computes where.
    const ASK: Duration = Duration::from_secs(10);
    /// The copies take their seconds; the driver's start and the buffers take a few more.
    const SPARE: f64 = 20.0;

    /// The card at `address` measured by the program `gauge` for `seconds`, half each way.
    pub fn new(gauge: PathBuf, address: String, seconds: f64, commands: Arc<dyn Commands>) -> Self {
        Self { gauge, address, seconds, commands }
    }

    /// `0000:01:00.0` and `00000000:01:00.0` name one card: the domain read as a number, the rest letter for letter, whatever the case.
    pub fn same_card(one: &str, other: &str) -> bool {
        let split = |address: &str| {
            let (domain, rest) = address.trim().split_once(':')?;
            Some((u32::from_str_radix(domain, 16).ok()?, rest.to_ascii_lowercase()))
        };
        split(one).is_some_and(|one| Some(one) == split(other))
    }

    /// The programs computing on this card, as `nvidia-smi` names them; an error when it cannot say.
    fn computing(&self) -> Result<Vec<String>, String> {
        let asked = ["nvidia-smi", "--query-compute-apps=gpu_bus_id,process_name", "--format=csv,noheader"];
        let ran = self
            .commands
            .run(&asked, Self::ASK)
            .map_err(|_| "nvidia-smi is not there to say whether a program computes on it".to_string())?;
        if ran.code != Some(0) {
            return Err("nvidia-smi did not say whether a program computes on it".to_string());
        }
        Ok(ran
            .stdout
            .lines()
            .filter_map(|line| line.split_once(','))
            .filter(|(bus, _)| Self::same_card(bus, &self.address))
            .filter_map(|(_, program)| program.trim().rsplit('/').next().map(str::to_string))
            .collect())
    }

    /// GB/s of one way of the gauge's answer.
    fn way(said: &Value, key: &str) -> Option<(u64, f64)> {
        let way = said.get(key)?;
        Some((way.get("bytes")?.as_u64()?, way.get("seconds")?.as_f64()?)).filter(|(bytes, seconds)| *bytes > 0 && *seconds > 0.0)
    }
}

impl Gauge for CardCopy {
    fn read(&self) -> Result<Reading, String> {
        let busy = self.computing()?;
        if !busy.is_empty() {
            return Err(format!("a program computes on it ({}): measured once it is free", busy.join(", ")));
        }
        let program = self.gauge.to_string_lossy().to_string();
        let seconds = format!("{}", self.seconds);
        let ran = self
            .commands
            .run(&[&program, &self.address, &seconds], Duration::from_secs_f64(self.seconds + Self::SPARE))
            .map_err(|_| "the card gauge did not run".to_string())?;
        let said: Value =
            serde_json::from_str(ran.stdout.trim()).map_err(|_| "the card gauge said nothing it could read".to_string())?;
        if said.get("ok") != Some(&json!(true)) {
            // absent-ok: a refusal without words is said as one.
            return Err(said.get("error").and_then(Value::as_str).unwrap_or("the card gauge refused").to_string());
        }
        let (bytes, took) = Self::way(&said, "toCard").ok_or_else(|| "the card gauge said no copy to the card".to_string())?;
        let mut reading = Reading::new(bytes, took);
        if let Some((back, back_took)) = Self::way(&said, "fromCard") {
            reading.said.insert("fromCardGbs".to_string(), json!((back as f64 / back_took / 1e9 * 1000.0).round() / 1000.0));
        }
        Ok(reading)
    }
}
