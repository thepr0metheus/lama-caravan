//! What a model's maker states as its own numbers, held as a table the guard can read.
//!
//! `modelParams` is prose for a person: 28 of the 59 cards name a value twice — once for the mode with reasoning,
//! once without — so a value read out of prose is a choice, not a fact. This table keeps only what a
//! card states once, and `contract/model_defaults.json` keeps the sentence each value came from: the guard
//! `scripts/check_model_defaults.py` reads every number back out of its own sentence and refuses a sentence that
//! names a mode or a use — "для текста" states its numbers for text, so it is not a fact for the cell. So the values
//! here and the rows there are one fact in two halves, held to each other.
//!
//! A number is said as llama.cpp's flag and its value (#651, plan B7): a build's line is its aliases' commands, and an advice goes to the
//! alias whose command on the build's engine ID writes the same flag (`AdvicePlaces`), never to a field of a cell. Only flags a cell can
//! actually say are in the table. The caravan has no alias for a penalty, so a penalty cannot be a row; and the port, the key, a path
//! and a runner are the cell's facts, not the model's, so they are not here either.

/// The numbers each maker states once, by the model's folder.
pub struct ModelDefaults;

impl ModelDefaults {
    /// Model folder, and its numbers as llama.cpp's flags with their values, in the order `contract/model_defaults.json` lists them.
    const TABLE: [(&'static str, &[(&'static str, &'static str)]); 17] = [
        ("DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF", &[("--temp", "1.0"), ("--top-p", "1.0")]),
        ("Hermes-4-70B-GGUF", &[("--temp", "0.6"), ("--top-p", "0.95"), ("--top-k", "20")]),
        ("Hermes-4-70B-heretic-i1-GGUF", &[("--temp", "0.6"), ("--top-p", "0.95"), ("--top-k", "20")]),
        ("North-Mini-Code-1.0-GGUF", &[("--temp", "1.0"), ("--top-p", "0.95")]),
        ("PhoneLLM-alpha-1-Q4_K_M", &[("--temp", "0")]),
        ("Muse-Glimmer-30B-GGUF", &[("--temp", "1.0"), ("--top-p", "0.95"), ("--top-k", "64")]),
        ("Qwen3-Coder-Next-GGUF", &[("--temp", "1.0"), ("--top-p", "0.95"), ("--top-k", "40"), ("--min-p", "0.01")]),
        (
            "Swift-1.5-Qwen3.8-Flash-Next-GSQ-RCO-GGUF",
            &[("--temp", "1.0"), ("--top-p", "0.95"), ("--top-k", "20"), ("--min-p", "0.0")],
        ),
        ("gemma-4-12B-it-GGUF", &[("--temp", "1.0"), ("--top-p", "0.95"), ("--top-k", "64")]),
        ("gemma-4-31B-it-GGUF", &[("--temp", "1.0"), ("--top-p", "0.95"), ("--top-k", "64")]),
        ("gemma-4-E4B-it-GGUF", &[("--temp", "1.0"), ("--top-p", "0.95"), ("--top-k", "64")]),
        ("google_gemma-4-31B-it-GGUF", &[("--temp", "1.0"), ("--top-p", "0.95"), ("--top-k", "64")]),
        ("Qwen3-Next-80B-A3B-Instruct-GGUF", &[("--temp", "0.7"), ("--top-p", "0.8"), ("--top-k", "20"), ("--min-p", "0")]),
        ("Qwen3-Next-80B-A3B-Thinking-GGUF", &[("--temp", "0.6"), ("--top-p", "0.95"), ("--top-k", "20"), ("--min-p", "0")]),
        ("Qwen3-Coder-30B-A3B-Instruct-GGUF", &[("--temp", "0.7"), ("--top-p", "0.8"), ("--top-k", "20")]),
        ("Qwen3-Coder-30B-A3B-Instruct-1M-GGUF", &[("--temp", "0.7"), ("--top-p", "0.8"), ("--top-k", "20")]),
        ("flint-GGUF", &[("--temp", "1.0"), ("--top-p", "0.95"), ("--top-k", "20")]),
    ];

    /// The flags this table has the right to hold: sampling and the window. `scripts/check_llama_flags.py` holds each flag of the table
    /// to the checked build's help, and `scripts/check_model_defaults.py` each row to this list.
    pub const FLAGS: [&'static str; 6] = ["--temp", "--top-p", "--top-k", "--min-p", "--ctx-size", "--predict"];

    /// The advice of `model`'s maker: each number as its flag and its value, in the table's order; none for a folder the table does
    /// not name.
    pub fn advice(model: &str) -> Vec<Vec<String>> {
        Self::TABLE
            .iter()
            .filter(|(folder, _)| *folder == model)
            .flat_map(|(_, flags)| flags.iter())
            .map(|(flag, value)| vec![flag.to_string(), value.to_string()])
            .collect()
    }

    /// The folders the table names, in its order.
    pub fn folders() -> impl Iterator<Item = &'static str> {
        Self::TABLE.iter().map(|(folder, _)| *folder)
    }
}
