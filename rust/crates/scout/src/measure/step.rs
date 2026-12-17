//! One step of a measurement: what it measures, in the words the page reads, and the gauge that measures it.

use serde_json::{Map, Value};

/// What one gauge read: `bytes` in `took` seconds, and what else it learned (the network card a pull went by).
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The bytes it moved.
    pub bytes: u64,
    /// The seconds it took.
    pub took: f64,
    /// What else it learned, put beside the figures.
    pub said: Map<String, Value>,
}

impl Reading {
    /// `bytes` in `took` seconds.
    pub fn new(bytes: u64, took: f64) -> Self {
        Self { bytes, took, said: Map::new() }
    }

    /// GB/s; none for a reading of nothing, or of no time.
    pub fn gbs(&self) -> Option<f64> {
        (self.bytes > 0 && self.took > 0.0).then(|| self.bytes as f64 / self.took / 1e9)
    }
}

/// What measures one link.
pub trait Gauge: Send + Sync {
    /// Its reading, or why there is none.
    fn read(&self) -> Result<Reading, String>;
}

/// A step: what it measures (`kind`, its `target`, its `mount`, its `seconds`…) and the gauge that measures it. A step that has nothing to
/// measure, known when the measurement is laid out, carries why in place of a gauge.
pub struct Step {
    /// What it measures, as the page reads it.
    pub said: Map<String, Value>,
    /// Its gauge, or why it has none.
    pub gauge: Result<Box<dyn Gauge>, String>,
}

impl Step {
    /// A step of these words and this gauge.
    pub fn new(said: Map<String, Value>, gauge: Result<Box<dyn Gauge>, String>) -> Self {
        Self { said, gauge }
    }
}
