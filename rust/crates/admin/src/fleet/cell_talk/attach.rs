//! What the window attaches to a message (issue #42): files and pictures pasted into the draft, read from the body with
//! their limits, and whether the cell can read them.
//!
//! A picture goes to the cell only as the cell's own modalities say it reads pictures. A cell that said it does not is
//! refused in words — never sent a picture it would answer as if it saw (`docs/vision-describe.md`: a chat endpoint alone
//! does not promise that its model can see). A cell that said nothing of pictures is left to decide, as the entry leaves a
//! provider whose promise is not said: an unknown promise is not a promise of text alone. A file that is text goes as
//! words named as the file it came from; a file that is neither text nor a picture is refused as what it is. Absence is
//! named, never faked.
//!
//! Values only: the reading, the limits and the three states of "reads pictures" are checked by value in the unit tests
//! below, so the rule cannot drift from what the window is told.

use super::*;

/// One attachment: the name it came under, the type it says it is, and its bytes.
#[derive(Debug)]
pub(super) struct Attachment {
    pub name: String,
    pub kind: String,
    pub data: Vec<u8>,
}

impl Attachment {
    /// Whether it is a picture, by the type it says it is. The bytes are the cell's to read: the board carries them inside
    /// the request as a `data:` URL, the only kind a picture is read from (`media_reading.rs`), and never fetches a link.
    pub fn is_image(&self) -> bool {
        self.kind.starts_with("image/")
    }

    /// The words it carries when it is text: valid UTF-8 that is no picture. `None` for a picture, or for bytes that are
    /// not text — a file the cell cannot read is refused, not guessed at.
    pub fn words(&self) -> Option<String> {
        if self.is_image() {
            return None;
        }
        std::str::from_utf8(&self.data).ok().map(str::to_string)
    }

    /// The part a chat carries a picture as: its bytes inside the request, as a `data:` URL.
    fn image_part(&self) -> Value {
        json!({"type": "image_url", "image_url": {"url": format!("data:{};base64,{}", self.kind, Base64Std::encode(&self.data))}})
    }

    /// The part a chat carries a text file as: its words, named as the file they came from so the model reads them as the
    /// file's content and not as the question itself.
    fn text_part(&self, words: &str) -> Value {
        json!({"type": "text", "text": format!("[file: {}]\n{}", self.name, words)})
    }
}

/// Whether the cell reads pictures, as its own modalities say. Three states kept apart on purpose: a promise, a refusal,
/// and silence are different absences, and drawing them as one word is how a guess gets shipped as a rule
/// (`docs/vision-describe.md`, step 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ReadsImages {
    /// The cell said it reads pictures.
    Yes,
    /// The cell said it does not read pictures.
    No,
    /// The cell said nothing of pictures: not a promise of text alone, the cell's to decide.
    NotSaid,
}

impl ReadsImages {
    /// What a running cell's `modalities` say of pictures. A `vision` flag said true reads; a flag said false does not;
    /// no flag — or no modalities at all — is silence, not a refusal.
    pub fn of(modalities: Option<&Value>) -> Self {
        let Some(mods) = modalities.filter(|mods| mods.is_object()) else {
            return Self::NotSaid;
        };
        match mods.get("vision") {
            Some(said) if Coerce::truthy(Some(said)) => Self::Yes,
            Some(_) => Self::No,
            None => Self::NotSaid,
        }
    }
}

/// The attachments of one message, read from the body and limited. A unit struct as a namespace, as `Consent` and
/// `VoiceList` beside it: the reading is a pure rule with no state of its own, so a class would only hold nothing.
pub(super) struct Attachments;

impl Attachments {
    /// The most bytes one attachment may carry.
    pub const MAX_EACH: usize = 8_000_000;
    /// The most attachments one message may carry.
    pub const MAX_COUNT: usize = 8;
    /// The longest a name is kept: a name is a label, not a payload.
    pub const MAX_NAME: usize = 200;

    /// The attachments the body names, refused when they are not what a message can carry. Absent or null is none.
    pub fn read(raw: Option<&Value>) -> Result<Vec<Attachment>, AppError> {
        let Some(raw) = raw.filter(|raw| !raw.is_null()) else {
            return Ok(Vec::new());
        };
        let list = raw.as_array().ok_or_else(|| AppError::new("attachments must be a list"))?;
        if list.len() > Self::MAX_COUNT {
            return Err(AppError::with_status(format!("a message carries at most {} attachments", Self::MAX_COUNT), 413));
        }
        let mut out = Vec::new();
        for (at, item) in list.iter().enumerate() {
            let name = Coerce::stripped(item.get("name"));
            if name.is_empty() {
                return Err(AppError::new(format!("attachments[{at}] must have a name")));
            }
            let name: String = name.chars().take(Self::MAX_NAME).collect();
            let kind = Coerce::stripped(item.get("type"));
            let data = Base64Std::decode(&Coerce::str_of(item.get("data")))
                .ok_or_else(|| AppError::new(format!("attachments[{at}].data is not base64")))?;
            if data.is_empty() {
                return Err(AppError::new(format!("attachments[{at}] ({name}) is empty")));
            }
            if data.len() > Self::MAX_EACH {
                return Err(AppError::with_status(
                    format!("attachments[{at}] ({name}) is larger than {} bytes", Self::MAX_EACH),
                    413,
                ));
            }
            out.push(Attachment { name, kind, data });
        }
        Ok(out)
    }

    /// The parts the cell is sent for these attachments, or the refusal why one cannot go. A picture needs the cell to
    /// read pictures (a cell that said it does not is refused; one that said nothing is left to decide); a text file goes
    /// as words; anything else is refused as what it is. The whole message is carried or none of it is.
    pub fn parts(attachments: &[Attachment], reads: ReadsImages, cell: &str) -> Result<Vec<Value>, AppError> {
        let mut parts = Vec::new();
        for attachment in attachments {
            if attachment.is_image() {
                if reads == ReadsImages::No {
                    return Err(AppError::new(format!("cell {cell} does not read pictures: its model said it takes no images")));
                }
                parts.push(attachment.image_part());
            } else {
                match attachment.words() {
                    Some(words) => parts.push(attachment.text_part(&words)),
                    None => {
                        return Err(AppError::new(format!(
                            "cell {cell} cannot read {}: it is neither text nor a picture",
                            attachment.name
                        )));
                    }
                }
            }
        }
        Ok(parts)
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;

    fn attachment(name: &str, kind: &str, data: &[u8]) -> Attachment {
        Attachment { name: name.to_string(), kind: kind.to_string(), data: data.to_vec() }
    }

    #[test]
    fn reads_images_keeps_a_promise_a_refusal_and_silence_apart() {
        assert_eq!(ReadsImages::of(Some(&json!({"vision": true}))), ReadsImages::Yes);
        assert_eq!(ReadsImages::of(Some(&json!({"vision": 1}))), ReadsImages::Yes);
        assert_eq!(ReadsImages::of(Some(&json!({"vision": false}))), ReadsImages::No);
        assert_eq!(
            ReadsImages::of(Some(&json!({"audio": true}))),
            ReadsImages::NotSaid,
            "no vision flag is silence, not a refusal"
        );
        assert_eq!(ReadsImages::of(Some(&json!({}))), ReadsImages::NotSaid);
        assert_eq!(ReadsImages::of(Some(&Value::Null)), ReadsImages::NotSaid);
        assert_eq!(ReadsImages::of(None), ReadsImages::NotSaid);
    }

    #[test]
    fn an_attachment_is_read_with_its_name_type_and_bytes() {
        let read = Attachments::read(Some(&json!([{"name": "shot.png", "type": "image/png", "data": "UklGRg=="}]))).unwrap();
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].name, "shot.png");
        assert_eq!(read[0].kind, "image/png");
        assert_eq!(read[0].data, b"RIFF");
        assert!(read[0].is_image());
        assert_eq!(read[0].words(), None, "a picture is not words");
        assert!(Attachments::read(None).unwrap().is_empty());
        assert!(Attachments::read(Some(&Value::Null)).unwrap().is_empty());
    }

    #[test]
    fn a_text_file_is_words_and_a_binary_file_is_not() {
        let text = attachment("notes.txt", "text/plain", "hello\nworld".as_bytes());
        assert!(!text.is_image());
        assert_eq!(text.words().as_deref(), Some("hello\nworld"));
        let binary = attachment("blob.bin", "application/octet-stream", &[0xff, 0xfe, 0x00]);
        assert_eq!(binary.words(), None, "bytes that are not text are not guessed at");
    }

    #[test]
    fn attachments_are_refused_when_they_are_not_what_a_message_can_carry() {
        assert!(Attachments::read(Some(&json!("nope"))).unwrap_err().message.contains("must be a list"));
        assert!(
            Attachments::read(Some(&json!([{"type": "image/png", "data": "UklGRg=="}])))
                .unwrap_err()
                .message
                .contains("must have a name")
        );
        assert!(Attachments::read(Some(&json!([{"name": "x", "data": "!!"}]))).unwrap_err().message.contains("not base64"));
        assert!(Attachments::read(Some(&json!([{"name": "x", "data": ""}]))).unwrap_err().message.contains("is empty"));
        let too_many: Vec<Value> =
            (0..=Attachments::MAX_COUNT).map(|i| json!({"name": format!("f{i}"), "data": "QQ=="})).collect();
        assert_eq!(Attachments::read(Some(&json!(too_many))).unwrap_err().status, 413);
        let big = Base64Std::encode(&vec![0u8; Attachments::MAX_EACH + 1]);
        let refused = Attachments::read(Some(&json!([{"name": "big.png", "type": "image/png", "data": big}]))).unwrap_err();
        assert_eq!(refused.status, 413);
        assert!(refused.message.contains("larger than"));
    }

    #[test]
    fn a_picture_goes_only_as_the_cell_says_it_reads_pictures() {
        let picture = attachment("shot.png", "image/png", b"RIFF");
        // A cell that reads pictures gets the bytes inside the request, as a data: URL.
        let parts = Attachments::parts(&[picture], ReadsImages::Yes, "c1").unwrap();
        assert_eq!(parts[0]["type"], "image_url");
        assert_eq!(parts[0]["image_url"]["url"], "data:image/png;base64,UklGRg==");
        // A cell that said nothing is left to decide, as a provider whose promise is not said.
        assert!(Attachments::parts(&[attachment("shot.png", "image/png", b"RIFF")], ReadsImages::NotSaid, "c1").is_ok());
        // A cell that said it does not read pictures is refused in words, never sent the picture.
        let refused = Attachments::parts(&[attachment("shot.png", "image/png", b"RIFF")], ReadsImages::No, "c1").unwrap_err();
        assert!(refused.message.contains("c1 does not read pictures"));
    }

    #[test]
    fn a_text_file_goes_as_words_and_a_binary_file_is_refused_as_what_it_is() {
        let parts = Attachments::parts(&[attachment("notes.txt", "text/plain", "hi".as_bytes())], ReadsImages::No, "c1").unwrap();
        assert_eq!(parts[0]["type"], "text");
        assert_eq!(parts[0]["text"], "[file: notes.txt]\nhi");
        let refused = Attachments::parts(&[attachment("blob.bin", "application/octet-stream", &[0xff])], ReadsImages::Yes, "c1")
            .unwrap_err();
        assert!(refused.message.contains("cannot read blob.bin"));
        assert!(refused.message.contains("neither text nor a picture"));
    }
}
