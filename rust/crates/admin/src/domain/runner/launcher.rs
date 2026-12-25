//! The package launchers in the order of the editor's tabs.

use super::{PackageRefusal, PackageRunner, PackageShelf, Runner};

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// The family, in the registry's order.
pub struct LauncherRunners;

impl LauncherRunners {
    /// The cell of InferSSD, with the row of its package (`engines/inferssd/engine.toml`, #229): it stands beside Strata's DeepSeek cell,
    /// the other server of the same model.
    pub fn inferssd(shelf: &mut PackageShelf) -> Result<Box<dyn Runner>, PackageRefusal> {
        Ok(Box::new(PackageRunner::in_tab(shelf, "inferssd")?))
    }

    /// All but the last, which stands after the voice-clone cell in the editor: see `after_voice_clone`. Their rows are their packages'
    /// (#229), `engines/<id>/engine.toml`, taken from `shelf` in the order of the editor's tabs.
    pub fn all(shelf: &mut PackageShelf) -> Result<Vec<Box<dyn Runner>>, PackageRefusal> {
        ["personaplex", "lfm-audio", "step-audio2", "qwen3-omni", "qwen3-tts"]
            .into_iter()
            .map(|id| PackageRunner::in_tab(shelf, id).map(|runner| Box::new(runner) as Box<dyn Runner>))
            .collect()
    }

    /// The cell of MiniCPM-o: its row is its package's (#229), `engines/minicpm-omni/engine.toml`.
    pub fn after_voice_clone(shelf: &mut PackageShelf) -> Result<Box<dyn Runner>, PackageRefusal> {
        Ok(Box::new(PackageRunner::in_tab(shelf, "minicpm-omni")?))
    }
}
