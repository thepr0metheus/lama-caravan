//! The number of a message written on a machine's page (`page_messages.rs`). The page draws it and sends it with the message (issue #772): it can ask after a
//! message whose answer was lost, and take back one that has not come yet.

use net::Randomness;
use rules::AppError;
use serde_json::Value;
use std::ops::RangeInclusive;

pub struct MessageNumber;

impl MessageNumber {
    /// How a number begins.
    const HEAD: char = 'm';
    /// How many letters follow: no fewer than 12 random bytes take, for whoever knows a number reads the answer.
    const LETTERS: RangeInclusive<usize> = 16..=64;

    /// Whether `id` is a number a page may give its message.
    pub fn is(id: &str) -> bool {
        let letter = |one: u8| one.is_ascii_alphanumeric() || b"-_".contains(&one);
        id.strip_prefix(Self::HEAD).is_some_and(|letters| Self::LETTERS.contains(&letters.len()) && letters.bytes().all(letter))
    }

    /// The number `body` comes with, taken out of it: it is the message's, and no word of the talk. A page opened before #772 gives none, and one is
    /// drawn for its message.
    pub fn out_of(body: &mut Value) -> Result<String, AppError> {
        match body.as_object_mut().and_then(|fields| fields.remove("id")).filter(|id| !id.is_null()) {
            None => Self::drawn(),
            Some(id) => id
                .as_str()
                .filter(|id| Self::is(id))
                .map(str::to_string)
                .ok_or_else(|| AppError::new("id is the number of a message: m, then 16 to 64 letters, digits, - and _")),
        }
    }

    pub fn drawn() -> Result<String, AppError> {
        let drawn =
            Randomness::token_urlsafe(12).ok_or_else(|| AppError::with_status("the system gives no random bytes", 503))?;
        Ok(format!("{}{drawn}", Self::HEAD))
    }
}
