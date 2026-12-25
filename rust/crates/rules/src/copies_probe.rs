//! How a machine learns that the folder it keeps its copies of models in and a library are one folder, or that one of the two lies in the other: the controller runs on that machine, or a share with
//! the library is mounted there. The scout puts an empty file of a name nobody else has into its folder and asks the controller about it, as it asks about any copy; a controller that sees the file
//! sees the folder. Both programs know the file by this name.

/// The file.
pub struct CopiesProbe;

impl CopiesProbe {
    /// The field of the controller's answer about it, `true` alone: the file lies above the controller's folder of models, so the folder of the copies holds that one.
    pub const HOLDS: &'static str = "holdsLibrary";
    const PREFIX: &'static str = "caravan-probe-";
    /// The ending of what is still being written: neither a scout nor a library takes it for a model.
    const ENDING: &'static str = ".tmp";

    /// Its name, of these random letters.
    pub fn named(random: &str) -> String {
        format!("{}{random}{}", Self::PREFIX, Self::ENDING)
    }

    /// Whether what is asked about by the name `rel` is such a file.
    pub fn is(rel: &str) -> bool {
        rel.starts_with(Self::PREFIX) && rel.ends_with(Self::ENDING) && !rel.contains('/')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_known_again_and_no_model_has_one_like_it() {
        assert!(CopiesProbe::is(&CopiesProbe::named("0f3a")));
        for other in ["", "caravan-probe-0f3a.gguf", "org/caravan-probe-0f3a.tmp", "caravan-probe-0f3a/a.tmp", "a.tmp"] {
            assert!(!CopiesProbe::is(other), "{other:?}");
        }
    }
}
