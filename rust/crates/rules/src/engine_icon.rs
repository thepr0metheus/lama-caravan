//! The size and file name a package icon may have, shared by the scout and controller.

/// The package icon's file envelope.
pub struct EngineIconFile;

impl EngineIconFile {
    /// Maximum encoded file size before transfer as base64.
    pub const BYTES: usize = 64 * 1024;

    /// A regular file beside the manifest. No paths or Git revision syntax cross the file-reading boundary.
    pub fn accepts(name: &str) -> bool {
        let Some((stem, extension)) = name.rsplit_once('.') else { return false };
        !stem.is_empty()
            && !stem.starts_with('.')
            && stem.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
            && ["png", "webp", "svg"].iter().any(|kind| extension.eq_ignore_ascii_case(kind))
    }
}
