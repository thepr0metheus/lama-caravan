//! What the body of a request asked the icon of an engine to become (#723). This is read outside the lock of the state, and every
//! slow thing happens here: a picture by address is fetched, decoded and made to size, so that what goes under the lock is one
//! value that is ready and nothing else.

use super::download::EngineIconDownload;
use super::{EngineIcon, EngineIcons};
use crate::store::base::Document;
use os::clock::Clock;
use plumbing::HttpClient;
use rules::AppError;
use serde_json::Value;

/// Where an icon field is read, which decides whether a picture by address is taken.
#[derive(Clone, Copy)]
pub enum ByAddress {
    /// The editor of an engine: a picture by address is fetched.
    Editor,
    /// Adding an engine: an address is refused, for the icon by address is set in the editor (#723).
    Adding,
}

/// The icon field of a body: read, checked, made to size, ready to store.
#[derive(Debug)]
pub enum IconGiven {
    /// The body says nothing about the icon: what is kept stays kept.
    Kept,
    /// `null`: back to the picture the package itself chooses.
    Cleared,
    /// A choice the person made, ready to store as it is.
    Chosen(EngineIcon),
}

impl IconGiven {
    /// The `icon` field of `body`. It has five forms and no more: no field, `null`, an emoji, `{"data": …}` of a file, `{"url": …}`
    /// of an address; an object is always exactly one field, so a file and an address cannot be mixed. `at` says whether the address
    /// form is taken here. Whatever must be fetched is fetched and made to size before this returns — the state lock is not taken
    /// for a network, and a slow address cannot stop the board behind it.
    pub fn of(body: &Value, http: &HttpClient, clock: &dyn Clock, at: ByAddress) -> Result<Self, AppError> {
        let Some(field) = body.get("icon") else { return Ok(Self::Kept) };
        match field {
            Value::Null => Ok(Self::Cleared),
            Value::String(text) => EngineIcon::emoji(text).map(Self::Chosen).ok_or_else(EngineIcon::refusal),
            Value::Object(fields) if fields.len() == 1 => match fields.keys().next().map(String::as_str) {
                Some("data") => EngineIcon::file(field.get("data")).map(Self::Chosen),
                Some("url") if matches!(at, ByAddress::Editor) => Self::by_address(field.get("url"), http, clock),
                Some("url") => Err(EngineIcon::address_not_here()),
                _ => Err(EngineIcon::refusal()),
            },
            _ => Err(EngineIcon::refusal()),
        }
    }

    /// Writing the choice next to its engine: what the person asked for is already a value, and under the lock only this is done.
    pub fn store(self, doc: &mut Document, id: &str) {
        match self {
            // Absence is named: a body that says nothing about the icon leaves the icon of the engine alone, so a rename cannot
            // wipe a picture away.
            Self::Kept => {}
            Self::Cleared => EngineIcons::put(doc, id, None),
            Self::Chosen(icon) => EngineIcons::put(doc, id, Some(icon)),
        }
    }

    /// A picture by address: fetched, then prepared as a file is. An empty field, and one of spaces only, is refused with the words
    /// about an address and not kept as silence: a person who chose the way «by address» has to learn the icon was not set.
    fn by_address(asked: Option<&Value>, http: &HttpClient, clock: &dyn Clock) -> Result<Self, AppError> {
        let asked = asked.and_then(Value::as_str).ok_or_else(EngineIcon::web_address)?;
        EngineIconDownload::bytes(http, clock, asked).and_then(|bytes| EngineIcon::image(&bytes)).map(Self::Chosen)
    }
}
