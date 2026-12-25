//! How a cell's own words are read. One vocabulary for the words a cell writes, whoever carries them to the board.
//!
//! What a start died of is NOT here (issue #161). It used to be: four buckets by needle, a `kind` sent to the board, and one fixed sentence
//! of the page per bucket — so every load that failed fell into «model» and was told to the operator as «model file missing or unreadable,
//! re-download it», an architecture this llama.cpp does not know included. The board carries the log's lines now, and
//! `static/js/topology-nodes.js classifyLlamaError` says what they name, in the reader's language. A bucket is a guess the page cannot
//! correct with the line in front of it; the crash kinds and the progress stages stay, because those the page shows as they are said.

/// The vocabulary.
pub struct CellWords;

type Needles = (&'static str, &'static [&'static str]);

impl CellWords {
    const PROGRESS: [Needles; 7] = [
        ("starting API", &["starting vllm api server", "uvicorn running", "application startup complete"]),
        ("capturing CUDA graphs", &["capturing cuda graph", "cudagraph", "graph capturing finished"]),
        ("compiling kernels", &["torch.compile", "dynamo bytecode", "compiling", "inductor"]),
        ("loading weights", &["loading safetensors", "model loading took", "loading weights", "load_tensors", "loading model"]),
        ("downloading model", &["downloading", "fetching ", "%|"]),
        ("provisioning venv", &["provisioning vllm venv"]),
        ("warming up", &["warming up", "kv cache", "encoder cache"]),
    ];
    const CRASH: [Needles; 4] = [
        ("gpu-hang", &["the launch timed out", "unspecified launch failure", "gpu is probably locked", "xid"]),
        ("gpu-oom", &["out of memory", "cudamalloc", "erroroutofdevicememory"]),
        ("assert", &["ggml_assert", "ggml_abort", "assertion"]),
        ("killed", &["killed", "out of memory: killed process", "oom-killer", "sigkill"]),
    ];

    fn first_named(table: &[Needles], text: &str) -> Option<&'static str> {
        let low = text.to_lowercase();
        table.iter().find(|(_, needles)| needles.iter().any(|needle| low.contains(needle))).map(|(name, _)| *name)
    }

    /// The latest stage its lines name; empty for none.
    pub fn progress_note(text: &str) -> &'static str {
        text.lines().rev().find_map(|line| Self::first_named(&Self::PROGRESS, line)).unwrap_or("")
    }

    /// gpu-hang, gpu-oom, assert, killed; or "crash".
    pub fn crash_kind(text: &str) -> &'static str {
        Self::first_named(&Self::CRASH, text).unwrap_or("crash")
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_s_words_name_what_happened() {
        assert_eq!(CellWords::crash_kind("GGML_ASSERT failed"), "assert");
        assert_eq!(CellWords::crash_kind("x"), "crash");
        assert_eq!(CellWords::progress_note("Loading weights\nwarming up\nnothing"), "warming up");
        assert_eq!(CellWords::progress_note(""), "");
    }
}
