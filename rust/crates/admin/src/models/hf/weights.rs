//! The weights of a format the caravan does not read (issue #483): what a repository with no checkpoint holds besides its GGUF files and
//! its documents, offered on /hf to be downloaded as it is. The live acceptance found them in the folded grey list, beside the licence and
//! without a box to tick: unsloth/Qwen4-35B-A3B-GGUF keeps its Engram tables and its importance matrix there, 83.8 GB of `.gguf_file`.

use super::*;

/// The words of the weight formats a file's name can end in: the caravan's own (GGUF, a checkpoint's safetensors, the formats the
/// packages declare) and the frameworks' (`HubBrowser::DUPLICATE_WEIGHTS`). A framework's word names a weight of another format as it
/// stands and with a tail. The caravan's own word names one only with a tail: as it stands the caravan reads it — `.gguf` and a
/// package's word are rows of `files`, `.safetensors` a checkpoint's plan — while unsloth names its Engram tables and its importance
/// matrix `.gguf_file` so that nothing takes them for a model, and an ONNX export keeps its weights beside its graph in `.onnx_data`.
/// A tail stands behind `_` or `-`; a word inside a longer ending is another word: `.ptx` is CUDA's code, `.binary` no `.bin`. A format
/// no list knows (`.strata`, `.ninfer`) names no weight here, until a package declares it (#435) or the operator adds the ending (#722),
/// and it becomes a row of `files`.
pub(super) struct OtherWeights {
    /// The caravan's own words, in small letters.
    own: Vec<String>,
    /// The frameworks' words, in small letters, without their dots.
    frameworks: Vec<String>,
}

impl OtherWeights {
    /// The words of the caravan's formats, the declared ones among them as `formats` says them, and the frameworks'.
    pub(super) fn of(formats: &WeightFormats) -> Self {
        let mut own = vec![WeightFormats::OWN.to_string(), WeightFormats::FOLDER.to_string()];
        own.extend(formats.declared().iter().cloned());
        let frameworks = HubBrowser::DUPLICATE_WEIGHTS.iter().map(|ending| ending.trim_start_matches('.').to_string()).collect();
        Self { own, frameworks }
    }

    /// Whether a file of this name, read in any case, is a weight of a format the caravan does not read.
    pub(super) fn holds(&self, name: &str) -> bool {
        let lower = name.to_lowercase();
        // A name with no stem before its last dot is a dotfile, not a file of a format.
        let Some((_, ending)) = lower.rsplit_once('.').filter(|(stem, _)| !stem.is_empty()) else {
            return false;
        };
        let tail =
            |word: &String| ending.strip_prefix(word.as_str()).filter(|rest| rest.is_empty() || rest.starts_with(['_', '-']));
        self.frameworks.iter().any(|word| tail(word).is_some())
            || self.own.iter().any(|word| tail(word).is_some_and(|rest| !rest.is_empty()))
    }

    /// The rows of `rows` whose name is a weight of another format, and the rest, each in the order given.
    pub(super) fn split(&self, rows: Vec<Value>) -> (Vec<Value>, Vec<Value>) {
        rows.into_iter().partition(|row| self.holds(&Coerce::text(row.get("name"))))
    }
}
