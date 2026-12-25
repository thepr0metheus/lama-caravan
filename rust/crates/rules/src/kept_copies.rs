//! What a machine says of the copies of models it did not delete because the library could not bring them again: a scout deletes by itself only what the library
//! has. The controller hands these words on as they are, and the pages have their own for them. A scout of before says none of it, and deletes such copies too.

use crate::Said;
use serde_json::Value;

/// The words of it.
pub struct KeptCopies;

impl KeptCopies {
    /// The field of the machine's report that says it goes by this rule. A page promises nothing about the last copy of a model where it is not said.
    pub const RULE: &'static str = "keepsLastCopies";
    /// The field of the answer to a clearing: the models that stay, each by its `name` and its `sizeBytes`.
    pub const FIELD: &'static str = "kept";
    /// The field of one of them: why it stays, by one of the words below `THERE`. A window that asks about one copy is told `THERE` by it too.
    pub const PAIR: &'static str = "pair";
    /// The library has the file: the copy can be brought again.
    pub const THERE: &'static str = "there";
    /// The library has no such file.
    pub const NONE: &'static str = "none";
    /// The library has another file under its name, or one that is not known to be whole.
    pub const OTHER: &'static str = "other";
    /// The library's file was written less than ten minutes ago: it may be written still.
    pub const WRITTEN: &'static str = "written";
    /// The folder of the copies is a library's, or lies in one: what is a copy here is the library's own file.
    pub const ITSELF: &'static str = "itself";
    /// The library did not say whether it has the file.
    pub const UNKNOWN: &'static str = "unknown";
    /// The key of the refusal to leave a folder with such copies in it. Its params are these words, each with the names of the models that stay for it, the biggest first, and `+3` for three more.
    pub const FOLDER_KEEPS: &'static str = "modelFolderKeepsCopies";
    /// The key of the refusal of a folder that is a library's: for the copies, or to delete the files in it that the scout did not download. Its one param is `FOLDER`.
    pub const FOLDER_IS_LIBRARY: &'static str = "modelFolderIsLibrary";
    /// The key of the refusal to delete such files while nobody can say whether they are the library's.
    pub const FOLDER_UNASKED: &'static str = "modelFolderUnasked";
    /// The folder a refusal is about.
    pub const FOLDER: &'static str = "folder";
    /// The file at the top of a folder of copies where a scout writes down what it downloaded there.
    pub const RECORD: &'static str = ".caravan-downloads.json";

    /// What a page says such a refusal by, read off the body the machine answered with. `None` of any other.
    pub fn said(refusal: &Value) -> Option<Said> {
        Said::read(refusal, &[Self::FOLDER_KEEPS, Self::FOLDER_IS_LIBRARY, Self::FOLDER_UNASKED])
    }
}
