//! A cell's answer to a question of what it is, told from no answer.

use crate::common::misc::TtlCache;

/// What a cell answers when it is asked what it is.
#[derive(Clone)]
pub struct CellAnswer<Words> {
    /// What it says it is; of one that has not said, what is known without it.
    pub words: Words,
    /// Whether it has said, be it that it says none. One that did not answer, loads its model or failed at the page has not: the same question gets
    /// other words later (issue #769).
    pub said: bool,
    /// The process that was asked: the next run of the cell may be of another model.
    pub pid: Option<i64>,
}

impl<Words: Clone> CellAnswer<Words> {
    /// How long a cell that has not said is let be, in seconds: as long as a word on its health stands (`RemoteCells::llama_health`). Remembered like an
    /// answer, one question it was silent to hid for a minute what it takes.
    const UNSAID_STANDS: f64 = 3.0;

    /// What is remembered of the process `pid` of the cell `key`, while it stands: for `life` seconds what it said.
    pub fn remembered(memory: &TtlCache<String, Self>, key: &String, pid: Option<i64>, now: f64, life: f64) -> Option<Self> {
        let fresh = memory.get(key, now, Some(Self::UNSAID_STANDS));
        fresh.or_else(|| memory.get(key, now, Some(life)).filter(|held| held.said)).filter(|held| held.pid == pid)
    }
}
