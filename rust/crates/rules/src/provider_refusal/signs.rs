//! What a provider's refusal is known by: the code it names, the phrases of its words, its status.

use super::files::Files;
use super::words::OwnWords;

/// What a refusal comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Why {
    /// The conversation is longer than the model reads.
    Context,
    /// The account's money or its plan is spent.
    Quota,
    /// Too many requests or tokens for now.
    Limit,
    /// The caravan's key or sign-in is not taken.
    SignIn,
    /// The provider has no such model, or not for this account.
    NoModel,
    /// The provider's rules on what may be asked.
    Policy,
    /// The bytes of the request.
    TooLarge,
    /// The pictures or other files of the request, by their number.
    TooManyFiles,
    /// A picture of more bytes or more dots than the provider takes.
    BigPicture,
    /// A picture that is none.
    BadPicture,
    /// The earlier thoughts of a model, which their provider signs.
    BadThinking,
    /// Any other request the provider does not take.
    NotValid,
    /// A request the provider does not take at this moment.
    NotNow,
    /// The provider's own failure.
    Failed,
}

/// One reason and its signs.
pub(super) struct Sign {
    why: Why,
    /// The codes that mean it. A refusal known by its words is told by the first of them.
    codes: &'static [&'static str],
    /// Pieces of the words, in small letters; `*` stands for a few words between two of them, `#` for one file of any kind.
    phrases: &'static [&'static str],
}

impl Sign {
    /// The most letters a `*` stands for: two pieces further apart are of two different sentences.
    const GAP: usize = 120;
    /// The status of a request with too many bytes.
    const TOO_LARGE: u16 = 413;
    /// The status of an account that a provider does not let in.
    const NOT_LET_IN: u16 = 403;

    /// In the order they are asked: words may bear the signs of two reasons, and the narrower one stands first. Three programs act on some of the reasons by
    /// themselves, and what they know those by is here: OpenCode (`packages/ai/src/provider-error.ts`), Codex (`codex-api/src/error.rs`) and Claude Code
    /// (<https://code.claude.com/docs/en/llm-gateway-protocol>). What is not here is told with the provider's own sentence, and they find in it what they know.
    const ALL: [Self; 12] = [
        // An answer longer than the model writes at once: a conversation cut shorter changes nothing about it.
        Self { why: Why::NotValid, codes: &[], phrases: &["max_tokens must be less than", "max tokens must be less than"] },
        Self {
            why: Why::Limit,
            codes: &["rate_limit_exceeded", "rate_limit_error", "usage_limit_reached", "too_many_requests"],
            phrases: &[
                "rate limit",
                "rate increased too quickly",
                "too many requests",
                "too many tokens, please wait",
                "too many tokens per day, please wait",
            ],
        },
        Self {
            why: Why::TooManyFiles,
            codes: &Files::CODES,
            phrases: &[
                "too many #s",
                "too much media",
                "# count exceeds",
                "number of #s* exceed",
                "number of the input # (* exceed",
                "maximum number of #s",
                "contains * #s, exceeding",
                "#s exceed the api limit",
                "at most * new #s",
                "#(s) may be provided",
                "may include one #",
            ],
        },
        Self { why: Why::BigPicture, codes: &["image_too_large"], phrases: &["image exceeds", "image dimensions exceed"] },
        Self {
            why: Why::TooLarge,
            codes: &["request_too_large"],
            phrases: &[
                "request entity too large",
                "payload too large",
                "request too large",
                "request body too large",
                "request body is too large",
                "body exceeds",
                "message size * exceeds",
                "bodies must be at most",
                "request size exceeds the limit",
                "exceeds the body size limit",
                "request exceeds the maximum size",
                "use a smaller request size",
            ],
        },
        Self {
            why: Why::Context,
            codes: &["context_length_exceeded"],
            phrases: &[
                "context length exceeded",
                "context_length_exceeded",
                "context_window_exceeded",
                "context window exceed",
                "context window limit",
                "context limit",
                "context is too long",
                "context too long",
                "exceeds the context window",
                "maximum context length",
                "context length is only",
                "greater than the context length",
                "longer than the model* context length",
                "input length * exceeds * context length",
                "available context size",
                "configured context size",
                "prompt is too long",
                "prompt too long",
                "prompt exceeds max length",
                "prompt 超长",
                "input is too long for",
                "configured input limit",
                "input token count * exceeds the maximum",
                "number of input tokens exceeds",
                "tokens in request more than max tokens allowed",
                "maximum prompt length is",
                "reduce the length of the messages",
                "exceeds maximum input length",
                "maximum allowed input length",
                "token count of * exceeds the limit of",
                "`inputs` tokens + `max_new_tokens`",
                "exceeded model token limit",
                "range of input length should be",
                "too many tokens",
                "token limit exceeded",
            ],
        },
        Self {
            why: Why::Quota,
            codes: &[
                "insufficient_quota",
                "usage_not_included",
                "credit_balance_exhausted",
                "billing_error",
                "api_key_spend_limit_exceeded",
                "project_spend_limit_exceeded",
                "organization_spend_limit_exceeded",
                // OpenCode's own gateway names it so, in the type.
                "GoUsageLimitError",
                "BudgetLimitError",
                "CreditLimitExceeded",
                "FreeUsageLimitError",
                "FreeLimitGoActiveError",
            ],
            phrases: &[
                "insufficient quota",
                "insufficient_quota",
                "insufficient balance",
                "insufficient credit",
                "insufficient funds",
                "credit balance is too low",
                "exceeded your current quota",
                "requires more credits",
                "quota exceeded",
            ],
        },
        Self {
            why: Why::SignIn,
            codes: &["invalid_api_key", "authentication_error", "permission_error", "permission_denied"],
            phrases: &["incorrect api key", "invalid api key", "api key not valid", "api_key_invalid", "invalid x-api-key"],
        },
        Self {
            why: Why::NoModel,
            codes: &["model_not_found"],
            phrases: &[
                "model* does not exist",
                "model* not found",
                "model not exist",
                "model is not supported",
                "model_not_available",
                "not_found_error",
                "not a valid model",
                "no endpoints found",
                "unknown model",
                "invalid model",
            ],
        },
        Self {
            why: Why::Policy,
            codes: &[
                "content_policy_violation",
                "cyber_policy",
                "bio_policy",
                "misalignment_policy_violation",
                "image_content_policy_violation",
                "content_filter",
                "content_moderation",
                "moderation_blocked",
            ],
            phrases: &[
                "content policy",
                "content_policy",
                "content management policy",
                "responsibleaipolicyviolation",
                "usage policy",
                "our terms of use",
                "content filter",
                "content-moderated",
                "content_blocked",
                "prohibited_content",
                "safety system",
                "was flagged",
                "been flagged",
                "sensitive content",
                "sensitive_words_detected",
                "inappropriate content",
                "datainspectionfailed",
            ],
        },
        Self {
            why: Why::BadPicture,
            codes: &["invalid_image", "invalid_image_format", "image_parse_error", "invalid_image_url", "invalid_base64_image"],
            phrases: &["does not represent a valid image", "could not process image", "unsupported image"],
        },
        Self { why: Why::BadThinking, codes: &[], phrases: &["invalid *signature* in *thinking* block"] },
    ];

    /// The codes that say what is not valid, or what failed, and mean no reason of the table above. They are told as they are.
    const PLAIN: [&'static str; 29] = [
        "invalid_prompt",
        "unsupported_parameter",
        "unsupported_value",
        "unknown_parameter",
        "missing_required_parameter",
        "invalid_type",
        "invalid_value",
        "string_above_max_length",
        "string_below_min_length",
        "integer_above_max_value",
        "integer_below_min_value",
        "decimal_above_max_value",
        "decimal_below_min_value",
        "array_above_max_length",
        "invalid_function_parameters",
        "budget_reached",
        "audio_too_large",
        "audio_too_short",
        "invalid_audio",
        "invalid_audio_data",
        "invalid_audio_format",
        "missing_audio_sample_rate",
        "server_error",
        "server_is_overloaded",
        "slow_down",
        "overloaded_error",
        "timeout_error",
        "user_request_timeout",
        "flex_unavailable",
    ];

    /// What the words before it call a refusal of no other kind.
    const NOT_VALID: &'static str = "invalid_request_error";

    /// The reason of a refusal and the code it is told by. `named` is what the provider calls it, its code, its type and the code before its words; `own` are its
    /// words. No `status`: it was told in a stream already open.
    pub(super) fn read(status: Option<u16>, named: [&str; 3], own: &OwnWords) -> (Why, Option<&'static str>) {
        // A provider that counts tokens by the minute calls a request that never fits a limit too: it is not to be sent again.
        let asked = || Self::ALL.iter().filter(|sign| status != Some(Self::TOO_LARGE) || sign.why != Why::Limit);
        let mut own = own.in_small_letters();
        // The words of this one are of the account, «it was flagged» as well: only a code among them says that the request is refused for what it holds.
        own.retain(|words| status != Some(Self::NOT_LET_IN) || !words.contains(' '));
        let is_said = |sign: &&Self| sign.phrases.iter().any(|phrase| own.iter().any(|words| Self::says(words, phrase)));
        let by_words = || asked().find(is_said);
        // A gateway calls a request of too many bytes a conversation too long.
        let of_bytes = || asked().filter(|sign| sign.why == Why::TooLarge).any(|sign| is_said(&sign));
        let coded = |name: &str| {
            let sign = asked().find_map(|sign| Some((sign.why, Some(Self::among(sign.codes, name)?))));
            sign.filter(|(why, _)| *why != Why::Context || !of_bytes())
        };
        let by_status = || {
            let why = match status? {
                402 => Why::Quota,
                Self::TOO_LARGE => Why::TooLarge,
                _ => return None,
            };
            asked().find(|sign| sign.why == why)
        };
        let first_code = |sign: &Self| (sign.why, sign.codes.first().copied());
        named.into_iter().find_map(coded).or_else(|| by_words().or_else(by_status).map(first_code)).unwrap_or_else(|| {
            let why = match status {
                // The three a client is to send again by HTTP itself: it was not in time, or something else was under way.
                Some(408 | 409 | 425) => Why::NotNow,
                Some(_) => Why::NotValid,
                None if named.contains(&Self::NOT_VALID) => Why::NotValid,
                None => Why::Failed,
            };
            // What a client is to send again it sends again by the status, and a code may tell it otherwise.
            (why, named.into_iter().find_map(|name| Self::among(&Self::PLAIN, name)).filter(|_| why != Why::NotNow))
        })
    }

    /// `name` as a program may read it: one of the words known here, and no other.
    pub(super) fn known(name: &str) -> Option<&'static str> {
        let codes = Self::ALL.iter().flat_map(|sign| sign.codes).chain(&Self::PLAIN);
        codes.chain([&Self::NOT_VALID]).find(|code| **code == name).copied()
    }

    fn among(codes: &[&'static str], name: &str) -> Option<&'static str> {
        codes.iter().find(|code| **code == name).copied()
    }

    /// Whether `text` holds the pieces of `phrase` one after another.
    fn says(text: &str, phrase: &str) -> bool {
        if phrase.contains('#') {
            return Files::names().any(|file| Self::says(text, &phrase.replace('#', file)));
        }
        let mut pieces = phrase.split('*');
        let first = pieces.next().unwrap_or(phrase);
        let rest: Vec<&str> = pieces.collect();
        text.match_indices(first).any(|(at, _)| {
            let mut from = at + first.len();
            rest.iter().all(|piece| {
                // absent-ok: a place inside the text it was found in is always there.
                let ahead = text.get(from..).unwrap_or_default();
                let Some(gap) = ahead.find(piece).filter(|gap| *gap <= Self::GAP) else { return false };
                from += gap + piece.len();
                true
            })
        })
    }
}
