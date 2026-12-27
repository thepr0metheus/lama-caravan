//! Why a provider refused a request, in the caravan's words.
//!
//! Each provider words its refusals in its own way, and a program that asks a model through the caravan reads the caravan's: the reason, sorted into the few
//! that a program or a person can act on (issue #772). Programs know a reason by its code or by a phrase, and some act on it by themselves: a conversation that
//! does not fit is shortened by Codex on the code `context_length_exceeded` of a 400, by OpenCode on that code or on the words, and a picture that is not taken is
//! left out by Claude Code on the words alone. So a code that programs know is told as it is, and the words here hold the phrases that are looked for. A reason
//! that is not known here is told with the provider's own sentence: a program may know it.

mod files;
mod sentence;
mod signs;
mod words;

use crate::coerce::Coerce;
use crate::openai_error::OpenAiError;
use files::Files;
use sentence::Sentence;
use serde_json::{Map, Value, json};
use signs::{Sign, Why};
use words::OwnWords;

/// One refusal, sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderRefusal {
    model: String,
    /// The status it came with; none for one told in a stream already open.
    status: Option<u16>,
    why: Why,
    /// The code it is told by.
    code: Option<&'static str>,
    /// How many tokens the model reads, and how many it was sent.
    window: Option<(u64, u64)>,
    /// Which files it speaks of, and of how many at most.
    files: Files,
    /// How long the provider asks to wait, as it says it.
    wait: Option<String>,
    /// What it says, for a reason that is not known here.
    sentence: Option<String>,
    /// The field of the request it is about.
    field: Option<String>,
}

impl ProviderRefusal {
    /// Where an answer holds its variants.
    const CHOICES: &str = "/choices";

    /// The refusal that a whole answer of 200 is when it tells of a failure, as some providers do: its status, the one the failure names or that of its reason,
    /// and the failure as the body of a refusal, of which the first `kept` bytes are read, as of any. `None` for an answer that tells of none, and for one of
    /// several variants of which any came: its client reads there why another did not (issue #793).
    pub fn within(answer: &[u8], kept: usize) -> Option<(u16, String)> {
        let mut read: Value = serde_json::from_slice(answer).ok()?;
        let places = Self::places(&read);
        let failed = places.iter().filter(|place| place.starts_with(Self::CHOICES)).count();
        let came = read.pointer(Self::CHOICES).and_then(Value::as_array).is_some_and(|choices| failed < choices.len());
        let place = places.into_iter().next().filter(|place| !(came && place.starts_with(Self::CHOICES)))?;
        let error = read.pointer(&place)?;
        let named = Self::status_named(error);
        // One that is there and holds no words has them beside it.
        let body = if error.is_boolean() { read } else { json!({"error": read.pointer_mut(&place)?.take()}) }.to_string();
        let body = String::from_utf8_lossy(body.as_bytes().get(..kept).unwrap_or(body.as_bytes())).into_owned();
        Some((named.unwrap_or_else(|| Self::status_of(&body)), body))
    }

    /// The status of a refusal that names none: the one its reason is told with, and that of a provider that failed when it gives no reason.
    fn status_of(body: &str) -> u16 {
        let read = OwnWords::read(body);
        let sorted = Self::sorted("", None, Self::error_in(&read), &OwnWords::of(&read));
        // This one is told as a failure of the caravan's own, and is its provider's 401.
        if sorted.why == Why::SignIn { 401 } else { sorted.error().status }
    }

    /// The error in the body of a refusal, or the body when the words are in it.
    fn error_in(body: &Value) -> &Value {
        body.get("error").filter(|error| error.is_object()).unwrap_or(body)
    }

    /// Where `said` tells of a failure: at its top, in the response that an event of a stream holds, in its choices.
    fn places(said: &Value) -> Vec<String> {
        let mut places = vec!["/error".to_string(), "/response/error".to_string()];
        if let Some(Value::Array(choices)) = said.pointer(Self::CHOICES) {
            places.extend((0..choices.len()).map(|at| format!("{}/{at}/error", Self::CHOICES)));
        }
        places.retain(|place| said.pointer(place).is_some_and(Self::says_something));
        places
    }

    /// An error that is there and says nothing is none.
    fn says_something(error: &Value) -> bool {
        let is_word = |value: &Value| !Coerce::stripped(Some(value)).is_empty();
        match error {
            Value::Object(fields) => fields.values().any(is_word),
            Value::String(_) => is_word(error),
            other => *other == Value::Bool(true),
        }
    }

    /// The status an error names as its code.
    fn status_named(error: &Value) -> Option<u16> {
        error
            .get("code")
            .and_then(Value::as_u64)
            .and_then(|code| u16::try_from(code).ok())
            .filter(|code| (400..600).contains(code))
    }

    /// The refusal of `status` and `body` that the provider behind `model` gave the request `asked`.
    pub fn of(model: &str, status: u16, body: &str, asked: &Value) -> Self {
        let read = OwnWords::read(body);
        let (error, own) = (Self::error_in(&read), OwnWords::of(&read));
        let mut sorted = Self::sorted(model, Some(status), error, &own);
        sorted.field = Self::field_named(error, &own, asked);
        sorted
    }

    fn sorted(model: &str, status: Option<u16>, error: &Value, own: &OwnWords) -> Self {
        // absent-ok: an error that names no code or no type has none to be known by.
        let [code, kind] = ["code", "type"].map(|name| error.get(name).and_then(Value::as_str).unwrap_or_default());
        // absent-ok: nor does one whose words have no code before them.
        let label = own.find(OwnWords::label).unwrap_or_default();
        let (why, code) = Sign::read(status, [code, kind, &label], own);
        let files = Files::of(own);
        let code = if why == Why::TooManyFiles { files.code() } else { code };
        let window = own.find(Self::window).filter(|_| why == Why::Context);
        let (wait, sentence) = (own.find(Self::wait), own.find(Sentence::of));
        Self { model: model.to_string(), status, why, code, window, files, wait, sentence, field: None }
    }

    /// The refusal as the client is told it.
    pub fn error(&self) -> OpenAiError {
        let Self { model, status, why, .. } = self;
        // These say the reason by themselves, and what else is said of it is the operator's to read.
        if let Some(status @ (401 | 403 | 429 | 500..)) = *status
            && (status, *why) != (403, Why::Policy)
        {
            return OpenAiError::upstream(status, model, "", None);
        }
        let by = format!("provider behind the model `{model}`");
        let (own_status, words) = match why {
            Why::SignIn => return OpenAiError::upstream(401, model, "", None),
            Why::Limit => (429, self.busy()),
            Why::Failed => (502, self.in_its_words(format!("The {by} failed while it answered. Try again later."))),
            Why::Context => (400, self.too_long()),
            Why::Quota => (
                402,
                format!(
                    "The account behind the model `{model}` has nothing left to pay its provider with. The operator must top it up, or give the model another account."
                ),
            ),
            Why::NoModel => (
                404,
                format!(
                    "The {by} does not have it, or does not open it to the caravan's account. The operator must set another one."
                ),
            ),
            Why::Policy => (400, format!("The {by} refused the request by its content policy.")),
            Why::TooLarge => (413, format!("The request body is too large for the {by}. Send less in one request.")),
            Why::TooManyFiles => (400, self.files.too_many(&by)),
            Why::BigPicture => (400, format!("The image exceeds the maximum size that the {by} takes. Send a smaller one.")),
            Why::BadPicture => (
                400,
                format!(
                    "Could not process image. The image data you provided does not represent a valid image: the {by} cannot read it."
                ),
            ),
            Why::BadThinking => (
                400,
                format!(
                    "Invalid signature in thinking block: the {by} does not take the earlier thoughts in the request as its own."
                ),
            ),
            Why::NotNow => {
                (status.unwrap_or(409), format!("The {by} did not take the request{}. Send it again.", self.of_status()))
            }
            Why::NotValid => (status.unwrap_or(400), self.in_its_words(self.not_valid())),
        };
        OpenAiError {
            code: self.code.map(str::to_string),
            param: if *why == Why::NoModel { Some("model".to_string()) } else { self.field.clone() },
            retry_after: (*why == Why::Limit).then_some(30),
            ..OpenAiError::new(own_status, words)
        }
    }

    /// The provider's own sentence and nothing beside it, as programs look for some of them; `ours` when it said none.
    fn in_its_words(&self, ours: String) -> String {
        self.sentence.clone().unwrap_or(ours)
    }

    /// Both ways programs know it by its words are here: the window that is exceeded, and the length that is to be reduced. A sentence about the room that is left
    /// for the answer goes on in it: Claude Code asks for a shorter answer by its numbers.
    fn too_long(&self) -> String {
        let of_how_many = match (&self.sentence, self.window) {
            (Some(said), _) if said.contains("`max_tokens` exceed context limit") => format!(": {said}"),
            (_, Some((holds, sent))) => {
                format!(": this model's maximum context length is {holds} tokens, and the request holds {sent}")
            }
            _ => String::new(),
        };
        format!(
            "The request exceeds the context window of the model `{}`{of_how_many}. Please reduce the length of the messages.",
            self.model
        )
    }

    fn busy(&self) -> String {
        let when = self.wait.as_ref().map_or_else(|| "later".to_string(), |wait| format!("in {wait}"));
        format!("The model `{}` is busy. Try again {when}.", self.model)
    }

    fn of_status(&self) -> String {
        self.status.map_or_else(String::new, |status| format!(" (HTTP {status})"))
    }

    /// A reason that neither the caravan knows nor its provider tells: whoever has to find it out is told where the provider's words are.
    fn not_valid(&self) -> String {
        let status = self.of_status();
        let what = self.code.map(|code| code.replace('_', " "));
        let field = self.field.as_ref().map(|field| format!("`{field}`"));
        let about: Vec<String> = what.into_iter().chain(field).collect();
        let about = if about.is_empty() { String::new() } else { format!(": {}", about.join(", ")) };
        format!(
            "The provider behind the model `{}` refused the request as not valid{status}{about}. The operator can read the provider's own words in the caravan's journal.",
            self.model
        )
    }

    /// The field the refusal is about, as far as the request of the client itself has it: a name the client sent, and nothing else.
    fn field_named(error: &Value, own: &OwnWords, asked: &Value) -> Option<String> {
        match error.get("param").and_then(Value::as_str) {
            Some(named) => Self::field_sent(named, asked),
            None => own.find(|words| Self::field_sent(words.split_once(':')?.0, asked)),
        }
    }

    fn field_sent(path: &str, asked: &Value) -> Option<String> {
        let (mut at, mut told) = (asked, String::new());
        for step in path.split(['.', '[', ']']).filter(|step| !step.is_empty()) {
            let (next, said) = match at {
                Value::Array(items) => (step.parse().ok().and_then(|place: usize| items.get(place)), format!("[{step}]")),
                _ => (at.get(step), if told.is_empty() { step.to_string() } else { format!(".{step}") }),
            };
            let Some(next) = next else { break };
            told.push_str(&said);
            at = next;
        }
        (!told.is_empty()).then_some(told)
    }

    /// What the model reads and what it was sent: the two numbers of a refusal that says two, the smaller first. A number inside a name counts for none,
    /// nor does one no window comes to.
    fn window(words: &str) -> Option<(u64, u64)> {
        const COUNTS: std::ops::Range<u64> = 1_000..100_000_000;
        let bare = |word: &str| word.trim_matches(|letter: char| letter.is_ascii_punctuation()).replace(',', "");
        let mut tokens: Vec<u64> =
            words.split_whitespace().filter_map(|word| bare(word).parse().ok()).filter(|count| COUNTS.contains(count)).collect();
        tokens.sort_unstable();
        match tokens.as_slice() {
            [holds, sent] if holds < sent => Some((*holds, *sent)),
            _ => None,
        }
    }

    /// `11.054s` of «try again in 11.054s», `1m30s` of «try again in 1m30s».
    fn wait(words: &str) -> Option<String> {
        const LONGEST: usize = 12;
        let (_, after) = words.split_once("try again in ")?;
        let wait: String =
            after.chars().take_while(|letter| letter.is_ascii_digit() || matches!(letter, '.' | 'h' | 'm' | 's')).collect();
        let wait = wait.trim_end_matches('.');
        (wait.starts_with(|first: char| first.is_ascii_digit()) && wait.ends_with(['s', 'm', 'h']) && wait.len() <= LONGEST)
            .then(|| wait.to_string())
    }
}

/// A provider's stream on its way to a client: an event that tells of a failure tells it in the caravan's words, any other goes as it came.
#[derive(Debug, Clone)]
pub struct ProviderStream {
    model: String,
    /// The event whose name was just said is an error, whatever its data look like.
    error_named: bool,
}

impl ProviderStream {
    const WORD: &'static [u8] = b"\"error\"";
    /// What stands beside a failure and is told with it: the fields by which programs know an event of any stream.
    const BESIDE: [&'static str; 10] =
        ["id", "object", "created", "model", "choices", "usage", "type", "sequence_number", "response", "error"];

    /// Of so many failures in one event the words are read: a program asks for no more answers at once, by OpenAI's API. One after them is told by its code alone.
    const READ: usize = 128;

    /// The stream of the provider behind `model`.
    pub fn new(model: &str) -> Self {
        Self { model: model.to_string(), error_named: false }
    }

    /// What goes to the client in the place of `line`; `None` for the line itself. `kept` are the words as a journal keeps them, with no key in them.
    pub fn retold(&mut self, line: &[u8], kept: impl Fn(&str) -> String) -> Option<Vec<u8>> {
        if let Some(name) = line.strip_prefix(b"event:") {
            self.error_named = name.trim_ascii() == b"error";
            return None;
        }
        let said = line.strip_prefix(b"data:")?;
        let named = std::mem::take(&mut self.error_named);
        if !named && !said.windows(Self::WORD.len()).any(|piece| piece == Self::WORD) {
            return None;
        }
        // absent-ok: what an event named an error holds may be no JSON at all.
        let mut event: Value = serde_json::from_str(&kept(&String::from_utf8_lossy(said))).unwrap_or(Value::Null);
        let places = ProviderRefusal::places(&event);
        for (before, place) in places.iter().enumerate() {
            if let Some(error) = event.pointer_mut(place) {
                let own = if before < Self::READ { OwnWords::of(error) } else { OwnWords::none() };
                *error = self.told(error, &own);
            }
        }
        if let (false, Some(fields)) = (places.is_empty(), event.as_object_mut()) {
            fields.retain(|name, _| Self::BESIDE.contains(&name.as_str()));
        } else if named || event.get("type").and_then(Value::as_str) == Some("error") {
            // The event itself is the error: `{"type": "error", "code": …, "message": …}`.
            event = self.told_flat(&event);
        } else {
            return None;
        }
        let mut out = format!("data: {event}").into_bytes();
        out.extend(line.iter().filter(|letter| matches!(letter, b'\r' | b'\n')));
        Some(out)
    }

    /// `error`, whose words are `own`, in the shape it has, in the caravan's words: programs look for each of its fields where the provider puts it.
    fn told(&self, error: &Value, own: &OwnWords) -> Value {
        let refusal = ProviderRefusal::sorted(&self.model, ProviderRefusal::status_named(error), error, own);
        let told = refusal.error();
        let Some(fields) = error.as_object() else {
            return json!(told.message);
        };
        let mut out = Map::new();
        for (name, value) in fields {
            let said = match name.as_str() {
                "message" => json!(told.message),
                "code" if value.is_number() => value.clone(),
                "code" => json!(told.code),
                "type" => json!(value.as_str().and_then(Sign::known).unwrap_or(told.kind())),
                "param" => Value::Null,
                _ => continue,
            };
            out.insert(name.clone(), said);
        }
        out.entry("message").or_insert_with(|| json!(told.message));
        Value::Object(out)
    }

    fn told_flat(&self, event: &Value) -> Value {
        let mut told = self.told(event, &OwnWords::of(event));
        if let Some(fields) = told.as_object_mut() {
            fields.insert("type".to_string(), json!("error"));
            if let Some(number) = event.get("sequence_number").filter(|number| number.is_number()) {
                fields.insert("sequence_number".to_string(), number.clone());
            }
            return told;
        }
        json!({"error": {"message": told}})
    }
}

#[cfg(test)]
mod tests;
