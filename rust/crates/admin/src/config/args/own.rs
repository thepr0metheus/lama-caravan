//! The switches a start adds by itself where a field says nothing (#324): `--jinja` or `--no-jinja`, `--no-webui`, `--metrics`; and
//! `--device`, which names again the cards the process already sees alone (`CUDA_VISIBLE_DEVICES` of the field `DEVICE`); and the place of a
//! projector, `--mmproj-offload` or `--no-mmproj-offload` (#758), which `ProjectorSwitch` reads by this rule.
//! llama.cpp's own server and Prism's know every one of them. A fork added by link (#322) adds only those whose field its package names:
//! a version of a fork may not know a switch — ik_llama.cpp's one tag, t0002 of July 2025, has no `--jinja`, `--no-jinja` or
//! `--no-webui`, and leaves at the first word it does not know —, and a field its package does not name is a field its version was not
//! said to have. ik_llama.cpp t0002 has no `--device` either: its cards are the ones it sees. Any other field an operator set is not
//! this rule's: the start passes it as said, and a flag the version does not know is refused by the server in its own words. A check
//! of the flags against the version's `--help` was tried and left: a fork's help does not name every word its parser takes (t0002 takes
//! `--n-gpu-layers` and `--alias`, and its help names neither), and such a check refuses starts that run.

/// Which of the switches a start adds by itself it may add.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnSwitches {
    /// Every one: llama.cpp's own server, Prism's.
    Every,
    /// Only those whose field is one of these: the fields a fork's package names.
    Named(Vec<&'static str>),
}

impl OwnSwitches {
    /// Whether the switch of `field` is added where `field` says nothing.
    pub fn adds(&self, field: &str) -> bool {
        match self {
            Self::Every => true,
            Self::Named(fields) => fields.contains(&field),
        }
    }
}
