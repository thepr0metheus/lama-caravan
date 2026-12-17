//! The built-in speech tabs keep their order until the editor takes tab positions from packages (#382): each by the field its package's
//! cells keep their model in.

use super::PackageRunner;
use crate::domain::runner::{PackageRefusal, PackageShelf, Runner};

pub(in crate::domain::runner) struct SpeechTabs;

impl SpeechTabs {
    pub(in crate::domain::runner) fn all(shelf: &mut PackageShelf) -> Result<Vec<Box<dyn Runner>>, PackageRefusal> {
        Ok(vec![
            Box::new(PackageRunner::tab(shelf.take_field("WHISPER_MODEL")?)?),
            Box::new(PackageRunner::tab(shelf.take_field("MOONSHINE_MODEL")?)?),
            Box::new(PackageRunner::in_tab(shelf, "transcribe")?),
            Box::new(PackageRunner::in_tab(shelf, "seamless")?),
            Box::new(PackageRunner::tab(shelf.take_field("TRANSLATE_MODEL")?)?),
        ])
    }
}
