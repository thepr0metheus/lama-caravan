//! What the controller and a machine say to each other while the machine finds room for the copies of an assembly that joins an on-demand group
//! (issue #763). To find it the machine may have to compare old copies with the library for minutes: it answers at once that it does, and the
//! controller asks again. A scout of before reads no such field, and answers once; a controller of before sends none, and is answered once.

use crate::Said;
use serde_json::Value;

/// The words of that talk.
pub struct GroupCopies;

impl GroupCopies {
    /// The field of the request: within how many seconds the controller wants an answer.
    pub const ANSWER_WITHIN: &'static str = "answerWithin";
    /// The field of an answer that is not the last one: the copy the machine compares now, and how far it came.
    pub const CHECKING: &'static str = "checking";
    /// The field of such an answer where nothing is compared yet: copies asked for the same assembly before are still on their way, and these wait for them.
    pub const COMING: &'static str = "coming";
    /// The key of a refusal for want of room. Its figures are in GiB: `need`, `free`, `reserve` and `missing`.
    pub const NO_ROOM: &'static str = "modelDiskNoRoom";
    /// Of one of a machine that cannot tell whether it has room: the library did not say what has to come, or which copies may go.
    pub const NO_ANSWER: &'static str = "modelLibrarySilent";
    /// Of a model the library has not. `file`: its name there, here and in the next one.
    pub const NOT_IN_LIBRARY: &'static str = "modelFileNotInLibrary";
    /// Of a model folder the library has and hands to no machine.
    pub const NOT_LISTED: &'static str = "modelFolderNotListed";
    /// Of a file or a folder in the place of a copy, which the machine did not bring. `file`: its whole path there.
    pub const NOT_OURS: &'static str = "modelFileNotOurs";
    /// While the machine moves its folder of models.
    pub const MOVING: &'static str = "modelFolderMoving";
    const KEYS: [&'static str; 6] =
        [Self::NO_ROOM, Self::NO_ANSWER, Self::NOT_IN_LIBRARY, Self::NOT_LISTED, Self::NOT_OURS, Self::MOVING];

    /// What a page says a machine's refusal by, read off the body it answered with. `None` of any other refusal, and of one of a scout of before.
    pub fn said(refusal: &Value) -> Option<Said> {
        let named = refusal.get("key")?.as_str()?;
        let key = Self::KEYS.into_iter().find(|key| *key == named)?;
        let params = refusal.get("params")?.as_object()?.iter();
        Some(Said { key, params: params.filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_string()))).collect() })
    }
}
