//! The one request a trial asks, by the job the engine does (the vocabulary of `model-jobs`, `contract/model_jobs.json`), and how its
//! answer is read. A chat answers words, embeddings a vector, a recognizer the text of a short sound the trial carries, a voice the
//! bytes of a sound, a translator a line in another language. A job not in the table — a voice chat, a speech translation, a robot's
//! policy — has no trial request: the controller refuses its trial in words, and no request is made up for it.
//!
//! The sound is one second of a quiet tone (`TrialWav`), made here: no file of anybody's voice lies in the caravan. A recognizer may hear
//! nothing in it, so its answer is read for a text field, empty or not — that it read the sound and answered as a recognizer answers.

use crate::coerce::Coerce;
use serde_json::{Map, Value, json};

/// How an answer is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialExpect {
    /// A chat's: words in its first choice, or the reasoning before them.
    Chat,
    /// Embeddings': a vector of numbers.
    Vector,
    /// A recognizer's: a text field, which may be empty — the trial's sound is a tone.
    Heard,
    /// A translator's: a text field with words in it.
    Translated,
    /// A voice's: the bytes of a sound.
    Audio,
}

impl TrialExpect {
    /// Its word, as the verdict says what was asked.
    pub fn word(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Vector => "vector",
            Self::Heard => "heard",
            Self::Translated => "translated",
            Self::Audio => "audio",
        }
    }
}

/// One second of a tone, as a WAV a recognizer reads: 16 kHz, one channel, 16 bits.
pub struct TrialWav;

impl TrialWav {
    const RATE: u32 = 16_000;
    const HERTZ: f64 = 440.0;
    /// A tenth of the loudest a sample can be: a tone, not a blast.
    const LOUDNESS: f64 = 3276.0;

    /// The bytes.
    pub fn tone() -> Vec<u8> {
        let samples: Vec<i16> = (0..Self::RATE)
            .map(|at| {
                let phase = 2.0 * std::f64::consts::PI * Self::HERTZ * f64::from(at) / f64::from(Self::RATE);
                // The product stays within a tenth of i16's range: the cast cannot overflow.
                (phase.sin() * Self::LOUDNESS).round() as i16
            })
            .collect();
        let data = u32::try_from(samples.len() * 2).unwrap_or(u32::MAX);
        let mut out = Vec::with_capacity(44 + samples.len() * 2);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&Self::RATE.to_le_bytes());
        out.extend_from_slice(&(Self::RATE * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data.to_le_bytes());
        for sample in samples {
            out.extend_from_slice(&sample.to_le_bytes());
        }
        out
    }
}

/// The request of one job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrialAsk {
    /// The path it goes to.
    pub path: &'static str,
    /// Its body's type.
    pub content_type: String,
    /// Its body.
    pub body: Vec<u8>,
    /// How its answer is read.
    pub expect: TrialExpect,
}

impl TrialAsk {
    /// The jobs a trial has a request for, in the vocabulary's order.
    pub const JOBS: [&'static str; 5] = ["llm", "embed", "asr", "tts", "translate"];
    /// What a chat is asked: a question every chat model answers the same, and the word its answer must hold, whatever its case (#315).
    /// A chat that answered with any words passed before: an embedding model run as a chat said «user友友 user:user:…», and passed.
    pub const QUESTION: &'static str = "What is the capital of France? Answer with one word.";
    /// The word the answer to `QUESTION` holds.
    pub const ANSWER: &'static str = "Paris";
    /// How many tokens a chat may answer with: room for a thinking model to reach the word in its reasoning.
    const CHAT_TOKENS: u32 = 128;
    /// The text spoken, translated and turned into a vector.
    const LINE: &'static str = "The caravan tries an engine.";
    const BOUNDARY: &'static str = "caravan-trial-7f3a9c";
    /// How many letters of an answer the verdict keeps.
    const SHOWN: usize = 200;
    /// The least a sound weighs: a header and a few milliseconds.
    const LEAST_SOUND: usize = 1024;

    /// The first of an engine's jobs (`jobs`, the vocabulary's words) that a trial has a request for; none where none has one.
    pub fn first_of<'a>(jobs: &[&'a str]) -> Option<&'a str> {
        jobs.iter().copied().find(|job| Self::JOBS.contains(job))
    }

    /// What a model of `job` does, as a refusal says it: «no model in the library is known to chat» (#313). None for a job with no
    /// trial request.
    pub fn doing(job: &str) -> Option<&'static str> {
        match job {
            "llm" => Some("chat"),
            "embed" => Some("make embeddings"),
            "asr" => Some("recognize speech"),
            "tts" => Some("speak"),
            "translate" => Some("translate"),
            _ => None,
        }
    }

    /// The request of `job`, its model named `model` where the engine's runner names one; none for a job with no trial request.
    pub fn of(job: &str, model: Option<&str>) -> Option<Self> {
        let named = |mut body: Map<String, Value>| {
            if let Some(model) = model {
                body.insert("model".to_string(), json!(model));
            }
            Value::Object(body).to_string().into_bytes()
        };
        let json_type = "application/json".to_string();
        let ask = match job {
            "llm" => Self {
                path: "/v1/chat/completions",
                content_type: json_type,
                body: named(Coerce::fields(
                    &json!({"messages": [{"role": "user", "content": Self::QUESTION}], "max_tokens": Self::CHAT_TOKENS, "stream": false}),
                )),
                expect: TrialExpect::Chat,
            },
            "embed" => Self {
                path: "/v1/embeddings",
                content_type: json_type,
                body: named(Coerce::fields(&json!({"input": Self::LINE}))),
                expect: TrialExpect::Vector,
            },
            "asr" => Self::transcription(model),
            "tts" => Self {
                path: "/v1/audio/speech",
                content_type: json_type,
                body: named(Coerce::fields(&json!({"input": Self::LINE, "response_format": "wav"}))),
                expect: TrialExpect::Audio,
            },
            "translate" => Self {
                path: "/v1/translate",
                content_type: json_type,
                body: named(Coerce::fields(&json!({"text": Self::LINE}))),
                expect: TrialExpect::Translated,
            },
            _ => return None,
        };
        Some(ask)
    }

    /// A recognizer's request: the tone as a form's file, as OpenAI's transcriptions take it.
    fn transcription(model: Option<&str>) -> Self {
        let mut body = Vec::new();
        let mut field = |name: &str, value: &str| {
            let part = format!("--{}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n", Self::BOUNDARY);
            body.extend_from_slice(part.as_bytes());
        };
        if let Some(model) = model {
            field("model", model);
        }
        field("response_format", "json");
        let head = format!(
            "--{}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"trial.wav\"\r\nContent-Type: audio/wav\r\n\r\n",
            Self::BOUNDARY
        );
        body.extend_from_slice(head.as_bytes());
        body.extend_from_slice(&TrialWav::tone());
        body.extend_from_slice(format!("\r\n--{}--\r\n", Self::BOUNDARY).as_bytes());
        Self {
            path: "/v1/audio/transcriptions",
            content_type: format!("multipart/form-data; boundary={}", Self::BOUNDARY),
            body,
            expect: TrialExpect::Heard,
        }
    }

    /// What the answer says, in a few words for the verdict; why it is no answer of the job, in words: a status of 300 or more, a body that
    /// is not what the job answers, a chat whose words do not answer its question (`QUESTION`, `ANSWER`).
    pub fn read(&self, status: u16, content_type: &str, body: &[u8]) -> Result<String, String> {
        let head = Coerce::first_letters(&String::from_utf8_lossy(body), Self::SHOWN).to_string();
        if status >= 300 {
            return Err(format!("the engine answered {status}: {head}"));
        }
        if self.expect == TrialExpect::Audio {
            return Self::sound(content_type, body);
        }
        let doc: Value = serde_json::from_slice(body).map_err(|_| format!("the engine answered no JSON: {head}"))?;
        let words = self.words_of(&doc).ok_or_else(|| format!("{}: {head}", self.missing()))?;
        if self.expect == TrialExpect::Chat && !words.to_lowercase().contains(&Self::ANSWER.to_lowercase()) {
            return Err(format!(
                "the chat did not answer the trial's question «{}»: no «{}» in its answer «{words}»",
                Self::QUESTION,
                Self::ANSWER
            ));
        }
        Ok(words)
    }

    /// What a JSON answer says, in a few words; none where it says nothing the job answers.
    fn words_of(&self, doc: &Value) -> Option<String> {
        let shown = |text: &str| Coerce::first_letters(Coerce::strip(text), Self::SHOWN).to_string();
        let text = doc.get("text").and_then(Value::as_str);
        match self.expect {
            TrialExpect::Chat => Some(Self::chat_words(doc)).filter(|words| !words.trim().is_empty()).map(|words| shown(&words)),
            TrialExpect::Vector => Self::vector(doc),
            TrialExpect::Heard => {
                text.map(|text| if text.trim().is_empty() { "(heard nothing in the tone)".to_string() } else { shown(text) })
            }
            TrialExpect::Translated => text.filter(|text| !text.trim().is_empty()).map(shown),
            TrialExpect::Audio => None,
        }
    }

    /// What the answer lacked, in words.
    fn missing(&self) -> &'static str {
        match self.expect {
            TrialExpect::Chat => "the chat answered no words",
            TrialExpect::Vector => "the answer holds no vector",
            TrialExpect::Heard => "the answer holds no text",
            TrialExpect::Translated => "the answer holds no translated line",
            TrialExpect::Audio => "the answer is no sound",
        }
    }

    /// The words of a chat's first choice: its content, as a text or as parts, else the reasoning a model writes before it — a short answer
    /// of a thinking model ends inside its reasoning.
    fn chat_words(doc: &Value) -> String {
        let choice = doc.get("choices").and_then(Value::as_array).and_then(|choices| choices.first());
        let message = choice.and_then(|choice| choice.get("message"));
        let content = match message.and_then(|message| message.get("content")) {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Array(parts)) => parts.iter().filter_map(|part| part.get("text").and_then(Value::as_str)).collect(),
            _ => String::new(),
        };
        if !content.trim().is_empty() {
            return content;
        }
        let reasoning = ["reasoning_content", "reasoning"].iter().find_map(|key| message?.get(*key)?.as_str());
        let text = choice.and_then(|choice| choice.get("text")).and_then(Value::as_str);
        reasoning.or(text).map_or_else(String::new, str::to_string)
    }

    fn vector(doc: &Value) -> Option<String> {
        let first = doc.get("data")?.as_array()?.first()?.get("embedding")?.as_array()?;
        (!first.is_empty() && first.iter().all(Value::is_number)).then(|| format!("a vector of {} numbers", first.len()))
    }

    /// A sound: its type says audio, or its first bytes are a sound's (WAV, MP3, Ogg, FLAC), and it weighs more than a header.
    fn sound(content_type: &str, body: &[u8]) -> Result<String, String> {
        let kind = Coerce::strip(content_type.split(';').next().unwrap_or(content_type)).to_lowercase();
        let marked = [&b"RIFF"[..], b"ID3", b"OggS", b"fLaC", b"\xff\xfb", b"\xff\xf3"].iter().any(|mark| body.starts_with(mark));
        if body.len() < Self::LEAST_SOUND || !(kind.starts_with("audio/") || marked) {
            let shown = if kind.is_empty() { "no type".to_string() } else { kind };
            return Err(format!("the answer is no sound: {} bytes of {shown}", body.len()));
        }
        Ok(format!("{} KiB of sound", body.len().div_ceil(1024)))
    }
}
