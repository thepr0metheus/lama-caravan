//! What llama.cpp says when it could not load a model file, read in one place (issue #155, part 2). The owner's MiniCPM-o-4_5 F16 passed
//! the check of its header (its tensors lie within the file) and died in llama.cpp's loader: «done_getting_tensors: wrong number of
//! tensors» — the architecture's loader wants other tensors than the file holds, which nothing but llama.cpp itself can tell.
//!
//! Whatever stops llama.cpp's loader ends in one line, `llama_model_load: error loading model: <cause>`, and the cause says what failed.
//! Some causes are the file's as a build reads it — its tensors, its architecture, its vocabulary, its keys — and the next start of the
//! same file with the same build fails the same way: those are the table (`CAUSES`). The others are the start's around the file — memory
//! to put it in («unable to allocate CUDA0 buffer»), a path the machine could not open — and another start may well load it: they name
//! nothing here. Neither does a cause the table does not know, nor the log of an engine that writes no such line: what is not known is not
//! guessed, and nothing is remembered of it.

use rules::Coerce;

/// A load that failed for its file, as the log said it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadError {
    /// What failed, in the table's words: «wrong number of tensors».
    pub cause: &'static str,
    /// The log's line that says it, as it stands (its first `LINE_LETTERS` letters).
    pub line: String,
}

/// llama.cpp's load-error lines and the causes that are the file's.
pub struct LoadErrors;

impl LoadErrors {
    /// What llama.cpp's loader writes before the cause of any model it could not load (src/llama.cpp, `llama_model_load`).
    const MARK: &'static str = "error loading model: ";
    /// The causes that are the file's as a build reads it: what the cause says, then the words it is remembered by. The first that the cause
    /// holds names it, so a narrower one stands before a wider one it shares words with («key not found in model» before «' not found»).
    const CAUSES: [(&'static str, &'static str); 11] = [
        ("wrong number of tensors", "wrong number of tensors"),
        ("missing tensor", "missing tensor"),
        ("key not found in model", "key not found in model"),
        ("' not found", "tensor not found"),
        ("has wrong shape", "tensor has wrong shape"),
        ("unknown model architecture", "unknown model architecture"),
        ("unknown pre-tokenizer type", "unknown pre-tokenizer type"),
        ("unknown tokenizer", "unknown tokenizer"),
        ("not within the file bounds", "tensor data is not within the file bounds"),
        ("is duplicated", "tensor is duplicated"),
        ("unexpectedly reached end of file", "unexpectedly reached end of file"),
    ];
    /// How much of the log's line is kept: a line names a path, and a path is long.
    const LINE_LETTERS: usize = 300;

    /// The load error the words of a failed start name, read from `texts` in their order — the log's last lines first, then what the scout
    /// made of them (its reason, the crash note's): the first of them that holds llama.cpp's line decides, by the last such line in it.
    /// `None` when none holds one, and when the cause it says is not the file's or not in the table.
    pub fn of(texts: &[&str]) -> Option<LoadError> {
        let line = texts.iter().find_map(|text| text.lines().rev().find(|line| line.contains(Self::MARK)))?;
        let at = line.find(Self::MARK)? + Self::MARK.len();
        let cause = line.get(at..)?.to_lowercase();
        let (_, words) = Self::CAUSES.iter().find(|(says, _)| cause.contains(says))?;
        Some(LoadError { cause: words, line: Coerce::first_letters(Coerce::strip(line), Self::LINE_LETTERS).to_string() })
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;

    /// The log of the owner's MiniCPM-o-4_5 F16 on llama.cpp (issue #155), as the scout keeps its last lines: the fit of the window loads the
    /// model once and fails, the start loads it again and fails the same way.
    const MINICPM: &str = "load_tensors: loading model tensors, this can take a while... (mmap = true)
llama_model_load: error loading model: done_getting_tensors: wrong number of tensors; expected 1105, got 1097
llama_model_load_from_file_impl: failed to load model
common_fit_params: encountered an error while trying to fit params to free device memory: failed to load model
llama_model_load: error loading model: done_getting_tensors: wrong number of tensors; expected 1105, got 1097
llama_model_load_from_file_impl: failed to load model
common_init_from_params: failed to load model '/home/sierra/llama.cpp/models/MiniCPM-o-4_5-gguf/openbmb/F16/MiniCPM-o-4_5-F16.gguf'
srv    load_model: failed to load model, '/home/sierra/llama.cpp/models/MiniCPM-o-4_5-gguf/openbmb/F16/MiniCPM-o-4_5-F16.gguf'
server_run_i: exiting due to model loading error";

    fn cause(text: &str) -> Option<&'static str> {
        LoadErrors::of(&[text]).map(|error| error.cause)
    }

    #[test]
    fn the_issue_s_log_names_its_cause_and_keeps_its_line() {
        let error = LoadErrors::of(&[MINICPM, "server_run_i: exiting due to model loading error"]).unwrap();
        assert_eq!(error.cause, "wrong number of tensors");
        assert_eq!(
            error.line,
            "llama_model_load: error loading model: done_getting_tensors: wrong number of tensors; expected 1105, got 1097"
        );
        assert_eq!(
            LoadErrors::of(&["", "server_run_i: exiting due to model loading error", MINICPM]).unwrap().cause,
            "wrong number of tensors",
            "a text that holds no such line passes the word to the next"
        );
    }

    /// The table of cases: each cause of the file as llama.cpp words it, and each that is not the file's — which names nothing.
    #[test]
    fn each_cause_of_the_file_is_named_and_none_other() {
        let cases: [(&str, Option<&str>); 17] = [
            ("llama_model_load: error loading model: missing tensor 'blk.0.attn_q.weight'", Some("missing tensor")),
            (
                "llama_model_load: error loading model: error loading model hyperparameters: key not found in model: qwen3.context_length",
                Some("key not found in model"),
            ),
            (
                "llama_model_load: error loading model: check_tensor_dims: tensor 'output.weight' not found",
                Some("tensor not found"),
            ),
            (
                "llama_model_load: error loading model: check_tensor_dims: tensor 'token_embd.weight' has wrong shape; expected  4096, 151936, got  4096, 151680,     1,     1",
                Some("tensor has wrong shape"),
            ),
            (
                "llama_model_load: error loading model: error loading model architecture: unknown model architecture: 'minicpmo'",
                Some("unknown model architecture"),
            ),
            (
                "llama_model_load: error loading model: error loading model vocabulary: unknown pre-tokenizer type: 'joyai-llm'",
                Some("unknown pre-tokenizer type"),
            ),
            (
                "llama_model_load: error loading model: error loading model vocabulary: unknown tokenizer: 'plamo3'",
                Some("unknown tokenizer"),
            ),
            (
                "llama_model_load: error loading model: tensor 'blk.39.ffn_down.weight' data is not within the file bounds, model is corrupted or incomplete",
                Some("tensor data is not within the file bounds"),
            ),
            (
                "llama_model_load: error loading model: invalid model: tensor 'blk.3.attn_k.weight' is duplicated",
                Some("tensor is duplicated"),
            ),
            ("llama_model_load: error loading model: unexpectedly reached end of file", Some("unexpectedly reached end of file")),
            (
                "0.01.218.004 E llama_model_load: error loading model: done_getting_tensors: wrong number of tensors; expected 5, got 4",
                Some("wrong number of tensors"),
            ),
            // Not the file's: memory to put it in, a path the machine could not open — another start may load the same file.
            ("llama_model_load: error loading model: unable to allocate CUDA0 buffer", None),
            ("llama_model_load: error loading model: failed to open /models/a.gguf: No such file or directory", None),
            // A cause the table does not know is not guessed at.
            ("llama_model_load: error loading model: something llama.cpp says tomorrow", None),
            // The cause's words outside llama.cpp's line are no word of its loader.
            ("main: wrong number of tensors in the summary", None),
            // Another engine's log: a Python traceback of vLLM.
            ("ValueError: There is no module or parameter named 'model.vision_tower' in Qwen3ForCausalLM", None),
            ("", None),
        ];
        for (text, want) in cases {
            assert_eq!(cause(text), want, "{text}");
        }
    }

    #[test]
    fn the_last_line_of_the_first_text_that_holds_one_decides() {
        let memory_last = "llama_model_load: error loading model: missing tensor 'x'\nllama_model_load: error loading model: unable to allocate CUDA0 buffer";
        assert_eq!(
            cause(memory_last),
            None,
            "negative: the last load error was the start's memory, and an older line of the log does not stand for it"
        );
        let file_last = "llama_model_load: error loading model: unable to allocate CUDA0 buffer\nllama_model_load: error loading model: missing tensor 'x'";
        assert_eq!(cause(file_last), Some("missing tensor"));
        let tail = "llama_model_load: error loading model: unable to allocate CUDA0 buffer";
        assert_eq!(
            LoadErrors::of(&[tail, MINICPM]),
            None,
            "negative: the log's own lines come first; what a later text says does not overrule them"
        );
    }

    #[test]
    fn a_line_is_kept_bounded_and_trimmed() {
        let long = format!("  llama_model_load: error loading model: missing tensor '{}'  ", "x".repeat(400));
        let error = LoadErrors::of(&[&long]).unwrap();
        assert_eq!(error.line.chars().count(), 300);
        assert!(error.line.starts_with("llama_model_load:"), "{}", error.line);
    }
}
