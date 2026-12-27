//! Refusals as providers word them, and what a program hears. What OpenCode, Codex and Claude Code know a reason by is written out here (`Programs`), so that a
//! change of the words here is a change they are seen to take.

use super::*;
use crate::upstream_failure::UpstreamFailure;

/// What the three programs make of a refusal, by the code and the words they look for.
struct Programs;

impl Programs {
    /// OpenCode sees a conversation too long, and shortens it (`packages/ai/src/provider-error.ts`).
    fn opencode_shortens(status: u16, told: &Value) -> bool {
        let (code, words) = (&told["error"]["code"], told["error"]["message"].as_str().unwrap().to_lowercase());
        let excluded =
            ["rate limit", "too many requests", "max_tokens must be less than"].iter().any(|word| words.contains(word));
        let by_words =
            !excluded && (words.contains("exceeds the context window") || words.contains("reduce the length of the messages"));
        (400..500).contains(&status) && (code == "context_length_exceeded" || (status != 429 && by_words))
    }

    /// Codex sees the same: the code alone, of a 400 alone (`codex-api/src/error.rs`).
    fn codex_shortens(status: u16, told: &Value) -> bool {
        status == 400 && told["error"]["code"] == "context_length_exceeded"
    }

    /// How many files of which kinds OpenCode leaves in the request that it sends again: the kinds the words name, all four when they name none, and the number
    /// after a maximum or before a kind (`packages/core/src/session/media-limit.ts`).
    fn opencode_leaves(words: &str) -> (Vec<&'static str>, Option<u32>) {
        let words = words.to_lowercase();
        let known: [&'static str; 4] = ["image", "pdf", "video", "audio"];
        let named: Vec<&str> = known.into_iter().filter(|kind| words.contains(kind)).collect();
        let after = |lead: &str| words.split_once(lead)?.1.split(' ').next()?.parse().ok();
        (if named.is_empty() { known.to_vec() } else { named }, after("a maximum of ").or_else(|| after("at most ")))
    }

    /// Claude Code asks again for so many tokens fewer (`input length and `max_tokens` exceed context limit: A + B > C`).
    fn claude_code_asks_for_less(words: &str) -> Option<[u32; 3]> {
        let (_, numbers) = words.split_once("input length and `max_tokens` exceed context limit: ")?;
        let mut numbers = numbers.split(|letter: char| !letter.is_ascii_digit()).filter_map(|number| number.parse().ok());
        Some([numbers.next()?, numbers.next()?, numbers.next()?])
    }

    /// Claude Code takes the picture out and asks again.
    fn claude_code_drops_the_picture(words: &str) -> bool {
        (words.contains("image exceeds") && words.contains("maximum")) || words.contains("Could not process image")
    }
}

/// A word of the provider's own, which no client is told.
const OWN: &str = "org-ours req_7f3 https://console.provider.invalid";

/// The refusal of `status` with `body`, as a client that asked for `x` is told it.
fn told(status: u16, body: &str) -> (u16, Value) {
    let asked = json!({"model": "x", "temperature": 3, "tools": [{"function": {"name": "f"}}]});
    let error = ProviderRefusal::of("x", status, body, &asked).error();
    (error.status, error.payload())
}

/// A provider's body in OpenAI's shape.
fn body(code: &str, kind: &str, message: &str) -> String {
    json!({"error": {"message": message, "type": kind, "param": null, "code": if code.is_empty() { Value::Null } else { json!(code) }}}).to_string()
}

#[test]
fn a_conversation_too_long_is_known_however_its_provider_words_it() {
    let words = [
        "prompt is too long: 213462 tokens > 200000 maximum",
        "Your input exceeds the context window of this model. Please adjust your input and try again.",
        "Requested token count exceeds the model's maximum context length of 131072 tokens",
        "litellm.ContextWindowExceededError: Context Window exceeded for given call.",
        "Input length (265330) exceeds model's maximum context length (262144).",
        "The input token count (1196265) exceeds the maximum number of tokens allowed (1048575)",
        "This model's maximum prompt length is 131072 but the request contains 537812 tokens",
        "Please reduce the length of the messages or completion. Current length is 134000 while limit is 131072",
        "This endpoint's maximum context length is 131072 tokens. However, you requested about 140000 tokens",
        "Input length 140000 exceeds the maximum allowed input length of 131072 tokens.",
        "The input (140000 tokens) is longer than the model's context length (131072 tokens).",
        "the request exceeds the available context size, try increasing it",
        "tokens to keep from the initial prompt is greater than the context length",
        "prompt token count of 130000 exceeds the limit of 128000",
        "invalid params, context window exceeds limit",
        "Your request exceeded model token limit: 8192 (requested: 9000)",
        "Prompt has 9,000 tokens, but the configured context size is 8,192 tokens",
        "Prompt contains 9000 tokens and 0 draft tokens, too large for model with 8192 maximum context length",
        "Prompt too long",
        "Prompt exceeds max length",
        "Range of input length should be [1, 30720]",
        "prompt too long; exceeded max context length by 812 tokens",
        "input length and `max_tokens` exceed context limit: 188240 + 21333 > 200000, decrease input length or `max_tokens` and try again",
        "`inputs` tokens + `max_new_tokens` must be <= 4096. Given: 4000 `inputs` tokens and 512 `max_new_tokens`",
        "Input is too long for requested model.",
        "Input tokens exceed the configured input limit of 272000 tokens.",
        "Requested input length 5000 exceeds maximum input length 4096",
        "Too many tokens",
        "the context is too long",
        "Context too long for this model",
        "Invalid 'input': maximum context length is 8192 tokens.",
    ];
    for (at, words) in words.into_iter().enumerate() {
        // The code of one that names it, of one that names another thing, and of one that names nothing.
        for code in ["", "1261", "invalid_request_error", "context_length_exceeded"] {
            let (status, said) = told(400, &body(code, "invalid_request_error", words));
            assert!(Programs::codex_shortens(status, &said), "{at} {code}: {words} → {said}");
            assert!(Programs::opencode_shortens(status, &said), "{at} {code}: {words} → {said}");
        }
    }
    // By its words alone, for a program that does not look at the code.
    let (status, mut said) = told(413, r#"{"detail": "prompt is too long: 213462 tokens > 200000 maximum"}"#);
    assert_eq!(said["error"]["code"].take(), "context_length_exceeded");
    assert!(Programs::opencode_shortens(status, &said), "{said}");
    let words = said["error"]["message"].as_str().unwrap();
    assert!(
        words.contains("maximum context length is 200000 tokens, and the request holds 213462."),
        "how much too long: {words}"
    );
}

#[test]
fn each_reason_is_told_by_its_status_its_code_and_the_caravan_s_words() {
    /// What the provider said: its status, its code, its type, its words. What is told: the status, the code, a piece of the words, none when the provider's
    /// own are told.
    type Row = (u16, &'static str, &'static str, &'static str, u16, Option<&'static str>, &'static str);
    let rows: [Row; 45] = [
        (
            400,
            "invalid_api_key",
            "invalid_request_error",
            "Incorrect API key provided.",
            502,
            Some("upstream_auth"),
            "must sign in again",
        ),
        (400, "", "", "API key not valid. Please pass a valid API key.", 502, Some("upstream_auth"), "must sign in again"),
        (400, "", "permission_denied", "Your plan does not open it.", 502, Some("upstream_auth"), "must sign in again"),
        (
            400,
            "",
            "invalid_request_error",
            "Your credit balance is too low to access the API.",
            402,
            Some("insufficient_quota"),
            "nothing left to pay",
        ),
        (
            402,
            "",
            "",
            "This request requires more credits, or fewer max_tokens.",
            402,
            Some("insufficient_quota"),
            "nothing left to pay",
        ),
        (402, "", "", "Payment Required", 402, Some("insufficient_quota"), "nothing left to pay"),
        (400, "billing_error", "", "No plan.", 402, Some("billing_error"), "nothing left to pay"),
        (400, "rate_limit_exceeded", "", "Slow down.", 429, Some("rate_limit_exceeded"), "is busy. Try again later."),
        (
            400,
            "",
            "",
            "Rate limit reached: limit 30000, used 22999. Please try again in 11.054s.",
            429,
            Some("rate_limit_exceeded"),
            "Try again in 11.054s.",
        ),
        (
            400,
            "",
            "",
            "ThrottlingException: Too many tokens, please wait before trying again.",
            429,
            Some("rate_limit_exceeded"),
            "is busy",
        ),
        (
            404,
            "model_not_found",
            "invalid_request_error",
            "The model `y` does not exist or you do not have access to it.",
            404,
            Some("model_not_found"),
            "does not have it",
        ),
        (400, "", "invalid_request_error", "Model Not Exist", 404, Some("model_not_found"), "does not have it"),
        (404, "", "not_found_error", "model: y", 404, Some("model_not_found"), "does not have it"),
        (400, "", "", "y is not a valid model ID", 404, Some("model_not_found"), "does not have it"),
        (
            400,
            "",
            "",
            "The 'y' model is not supported when using it with this account.",
            404,
            Some("model_not_found"),
            "does not have it",
        ),
        (404, "", "", "No endpoints found for y.", 404, Some("model_not_found"), "does not have it"),
        (400, "content_policy_violation", "", "Rejected.", 400, Some("content_policy_violation"), "content policy"),
        (400, "cyber_policy", "", "Rejected.", 400, Some("cyber_policy"), "content policy"),
        (
            400,
            "invalid_prompt",
            "",
            "Your prompt was flagged as potentially violating our usage policy.",
            400,
            Some("content_policy_violation"),
            "content policy",
        ),
        (400, "DataInspectionFailed", "", "The input does not pass.", 400, Some("content_policy_violation"), "content policy"),
        (400, "", "", "Rejected by our content management policy.", 400, Some("content_policy_violation"), "content policy"),
        (400, "invalid_prompt", "", "The prompt does not read.", 400, Some("invalid_prompt"), ""),
        (413, "", "", "", 413, Some("request_too_large"), "request body is too large"),
        (
            413,
            "",
            "request_too_large",
            "Request exceeds the maximum size",
            413,
            Some("request_too_large"),
            "request body is too large",
        ),
        (
            413,
            "rate_limit_exceeded",
            "tokens",
            "Request too large: limit 6000 tokens a minute, requested 9000.",
            413,
            Some("request_too_large"),
            "request body is too large",
        ),
        (400, "", "", "decoded body exceeds 50331648 bytes", 413, Some("request_too_large"), "request body is too large"),
        (400, "too_many_images", "", "No more than 5.", 400, Some("too_many_images"), "too many images"),
        (400, "", "", "At most 1 image(s) may be provided in one request.", 400, Some("too_many_images"), "too many images"),
        (
            400,
            "",
            "",
            "The image data you provided does not represent a valid image.",
            400,
            Some("invalid_image"),
            "Could not process image. The image data you provided does not represent a valid image: the provider behind the model `x` cannot read it.",
        ),
        (
            400,
            "",
            "invalid_request_error",
            "messages.0.content.1.image.source.base64: image exceeds 5 MB maximum: 6291456 bytes > 5242880 bytes",
            400,
            Some("image_too_large"),
            "The image exceeds the maximum size that the provider behind the model `x` takes. Send a smaller one.",
        ),
        (
            400,
            "",
            "invalid_request_error",
            "At least one of the image dimensions exceed max allowed size for many-image requests: 2000 pixels",
            400,
            Some("image_too_large"),
            "The image exceeds the maximum size that the provider behind the model `x` takes. Send a smaller one.",
        ),
        // The words are asked before this one code: a gateway gives it to a request of too many bytes as well.
        (
            413,
            "context_length_exceeded",
            "",
            "Request bodies must be at most 64 MiB.",
            413,
            Some("request_too_large"),
            "request body is too large",
        ),
        (400, "", "", "Request rate increased too quickly.", 429, Some("rate_limit_exceeded"), "is busy. Try again later."),
        (
            400,
            "",
            "invalid_request_error",
            "messages.1.content.0: Invalid `signature` in `thinking` block",
            400,
            None,
            "Invalid signature in thinking block",
        ),
        (400, "", "", "max_tokens must be less than or equal to 8192: too many tokens", 400, None, ""),
        // Two sentences that hold the words of one sign between them.
        (
            400,
            "",
            "",
            "The model takes no `seed` with these settings, and what stands there by default is in force for the account until a person changes it. The file was not found.",
            400,
            None,
            "",
        ),
        (
            400,
            "unsupported_parameter",
            "invalid_request_error",
            "Unsupported parameter: 'max_tokens' is not supported with this model.",
            400,
            Some("unsupported_parameter"),
            "",
        ),
        (400, "a_code_of_its_own", "invalid_request_error", "What it is, nobody knows.", 400, None, ""),
        (400, "budget_reached", "", "The budget is spent.", 400, Some("budget_reached"), ""),
        (404, "", "", "Not Found", 404, None, ""),
        (408, "", "", "It took too long.", 408, None, "Send it again."),
        (409, "", "", "Another one is under way.", 409, None, "Send it again."),
        (422, "", "", "Unprocessable", 422, None, ""),
        (451, "", "", "<html>Unavailable</html>", 451, None, "not valid (HTTP 451)."),
        (400, "", "", "", 400, None, "not valid (HTTP 400)."),
    ];
    for (status, code, kind, words, told_status, told_code, piece) in rows {
        let ours = format!("{words} {OWN}");
        let bodies = [
            body(code, kind, &ours),
            // The same refusal nested otherwise, or no JSON at all.
            json!({"code": code, "message": ours, "type": kind}).to_string(),
            json!({"detail": format!("{code} {kind} {ours}")}).to_string(),
            format!("{code} {kind} {ours}"),
        ];
        for (shape, body) in bodies.iter().enumerate() {
            let (status_now, said) = told(status, body);
            let case = format!("{status} {code} {kind}, shape {shape}: {words} → {status_now} {said}");
            let message = said["error"]["message"].as_str().unwrap();
            assert!(!OWN.split(' ').any(|word| said.to_string().contains(word)), "{case}");
            // A code in the midst of words is none, and what is known by it alone is not known then.
            let as_said = message.ends_with(&format!("{words} … … …"));
            assert!(as_said || (message.contains("`x`") && !message.contains("`y`")), "{case}");
            let elsewhere = message.ends_with(". The operator can read the provider's own words in the caravan's journal.");
            assert_eq!(
                elsewhere,
                message.contains("as not valid"),
                "where more is said of a reason that is no more than that: {case}"
            );
            if shape < 2 {
                assert_eq!((status_now, said["error"]["code"].as_str()), (told_status, told_code), "{case}");
                assert!(message.contains(piece) && as_said == piece.is_empty(), "{case}");
            }
        }
    }
}

/// OpenCode leaves as many files of the kind as the provider takes and asks again, and only the words tell it which and how many.
#[test]
fn a_refusal_over_too_many_files_names_their_kind_and_the_limit() {
    let zen = "Upstream request failed: ";
    for (words, kind, most) in [
        ("Too many images in request: 35 > 30".to_string(), "images", Some((30, "images in one request"))),
        (
            format!("{zen}[invalid_request_error] request contains 52 images, exceeding the maximum of 50 allowed per request"),
            "images",
            Some((50, "images in one request")),
        ),
        ("Total number of images exceeds the maximum allowed of 20.".into(), "images", Some((20, "images in one request"))),
        ("At most 8 image(s) may be provided in one prompt.".into(), "images", Some((8, "images in one request"))),
        (
            format!("{zen}[invalid_parameter] Image count exceeds limit: 101 (max: 100)"),
            "images",
            Some((100, "images in one request")),
        ),
        ("Exceeded maximum number of images (50) allowed in the request.".into(), "images", Some((50, "images in one request"))),
        (
            "The request failed because the number of the input image (54) exceeds the limit (50).".into(),
            "images",
            Some((50, "images in one request")),
        ),
        (
            format!("{zen}[bad_request] This turn adds 111 images; this model takes at most 4 new images per turn."),
            "images",
            Some((4, "images per turn")),
        ),
        (format!("{zen}[invalid_request_error] Too many PDFs in request: 6 > 3"), "PDFs", Some((3, "PDFs in one request"))),
        (
            format!("{zen}[too_many_videos] A request may include one video, earlier messages included."),
            "videos",
            Some((1, "video in one request")),
        ),
        ("A request may include one video, earlier messages included.".into(), "videos", Some((1, "video in one request"))),
        ("At most 2 video(s) may be provided in one prompt.".into(), "videos", Some((2, "videos in one request"))),
        ("At most 1 audio(s) may be provided in one prompt.".into(), "audios", Some((1, "audio in one request"))),
        // Of two kinds, so of none that is known.
        (
            "Too much media: 0 document pages + 102 images > 100".into(),
            "media files (too much media)",
            Some((100, "media files in one request")),
        ),
        ("Too many media files.".into(), "media files (too much media)", None),
        // Two numbers, one of them the limit, and two limits, of which the smaller one holds; a number inside a name; the other ways to say a maximum.
        ("Too many images: you sent 52, and at most 50 images fit".into(), "images", Some((50, "images in one request"))),
        (
            "Too many images: at most 100 in a conversation, at most 20 in a request".into(),
            "images",
            Some((20, "images in one request")),
        ),
        ("Too many images for vision-3 2024-11-20, at most 10".into(), "images", Some((10, "images in one request"))),
        ("Too many images. Maximum number of images is 16.".into(), "images", Some((16, "images in one request"))),
        ("Too many images: at most one image per message".into(), "images", Some((1, "image per message"))),
        ("101 images exceed the API limit of 100. See the documentation.".into(), "images", Some((100, "images in one request"))),
        ("Too many images: at most 50 images in 1 request".into(), "images", Some((50, "images in one request"))),
        ("Too many images: the maximum for one request is 16".into(), "images", Some((16, "images in one request"))),
        // A number that is no limit of files: what was sent, a size, a place in the request, what stands after the end of a sentence.
        ("Image count exceeds limit: 101".into(), "images", None),
        ("Too many images: 52".into(), "images", None),
        ("Too many images. Each may be at most 5 MB.".into(), "images", None),
        ("messages.24.content: too many images".into(), "images", None),
        ("Too many images, the most of them old. 52 were sent.".into(), "images", None),
        ("Too many images: the maximum that this model reads at once stands in section 5".into(), "images", None),
        ("Too many images: the messages include 52 images".into(), "images", None),
        ("Too many images. Max tokens: 8192".into(), "images", None),
        ("Too many images were sent. Your plan's limit resets in 1 hour".into(), "images", None),
    ] {
        let takes = most.map_or_else(
            || ". Send fewer in one request.".to_string(),
            |(most, files)| {
                let at_most = if kind.starts_with("media") { "a maximum of" } else { "at most" };
                format!(": it takes {at_most} {most} {files}.")
            },
        );
        let expected = format!("The request holds too many {kind} for the provider behind the model `x`{takes}");
        let code = (!kind.starts_with("media")).then(|| format!("too_many_{}", kind.to_lowercase()));
        let (status, said) = told(400, &body("", "invalid_request_error", &words));
        let error = &said["error"];
        assert_eq!((status, error["message"].as_str()), (400, Some(expected.as_str())), "{words}");
        assert_eq!(error["code"].as_str(), code.as_deref(), "{words}");
        // The same to a program that reads them, and in a stream.
        let of_all = vec!["image", "pdf", "video", "audio"];
        let left = if code.is_some() { vec![kind.trim_end_matches('s')] } else { of_all };
        let left: Vec<String> = left.into_iter().map(str::to_lowercase).collect();
        assert_eq!(Programs::opencode_leaves(&expected), (left.iter().map(String::as_str).collect(), most.map(|(most, _)| most)));
        assert_eq!(retold(&json!({"error": {"message": words}})).unwrap()["error"]["message"], expected, "{words}");
    }
}

/// The kinds are in the words, and it is the pages of one file that are too many, or its size.
#[test]
fn what_is_too_much_of_one_file_is_not_too_many_files() {
    for words in [
        "Too many PDF pages: max 100",
        "PDF has 501 pages, and a maximum of 100 PDF pages may be provided.",
        "The number of image tokens (9000) exceeds the maximum allowed",
        "Image total pixels exceeds the limit",
        "The image requires 47628 patches, and at most 8192 may be used",
        "The model writes at most 8192 output tokens for images",
        "Unknown parameter: 'metadata[too_many_images]'",
    ] {
        let (_, said) = told(400, &body("", "invalid_request_error", words));
        assert!(!said.to_string().contains("holds too many"), "{words} → {said}");
        assert_eq!(said["error"]["code"], Value::Null, "{words}");
    }
}

#[test]
fn claude_code_goes_on_without_a_picture_that_is_not_taken() {
    for words in [
        "messages.0.content.1.image.source.base64.data: Could not process image",
        "messages.0.content.1.image.source.base64: image exceeds 5 MB maximum: 6291456 bytes > 5242880 bytes",
        "At least one of the image dimensions exceed max allowed size for many-image requests: 2000 pixels",
    ] {
        let (_, said) = told(400, &body("", "invalid_request_error", words));
        assert!(Programs::claude_code_drops_the_picture(said["error"]["message"].as_str().unwrap()), "{words} → {said}");
    }
}

/// Codex goes by the code alone, and looks for most of them at a 400 (`codex-api/src/error.rs`, `codex-core/src/api_bridge.rs`).
#[test]
fn a_code_codex_acts_on_comes_through_with_the_status_it_is_looked_for_at() {
    let codes = [
        "context_length_exceeded",
        "content_policy_violation",
        "cyber_policy",
        "bio_policy",
        "misalignment_policy_violation",
        "invalid_prompt",
        "budget_reached",
        "audio_too_large",
        "audio_too_short",
        "invalid_audio",
        "invalid_audio_data",
        "invalid_audio_format",
        "missing_audio_sample_rate",
    ];
    for code in codes {
        let (status, said) = told(400, &body(code, "invalid_request_error", OWN));
        assert_eq!((status, said["error"]["code"].as_str()), (400, Some(code)), "{said}");
    }
    let (status, said) = told(400, &body("model_not_found", "invalid_request_error", OWN));
    assert_eq!((status, &said["error"]["code"]), (404, &json!("model_not_found")), "looked for at 400, 403 and 404");
    let (_, said) = told(400, &body("invalid_value", "", "The image data you provided does not represent a valid image."));
    assert!(
        said.to_string().contains("The image data you provided does not represent a valid image"),
        "looked for by its words: {said}"
    );
}

/// OpenCode goes by these names alone: at the first five, which its own gateway has for a spent account, it stops, and at the last it leaves files out. A failure
/// that it does not know it sends again ten times.
#[test]
fn a_name_that_opencode_acts_on_is_told_as_it_is() {
    for name in ["GoUsageLimitError", "BudgetLimitError", "CreditLimitExceeded", "FreeUsageLimitError", "FreeLimitGoActiveError"]
    {
        // One of them has the words of a limit.
        let spent = json!({"type": "error", "error": {"type": name, "message": "Rate limit exceeded. Please try again later."}});
        let said = retold(&spent).unwrap();
        assert_eq!(said["error"]["type"], name);
        assert!(said["error"]["message"].as_str().unwrap().contains("nothing left to pay"), "{said}");
        let (status, said) = told(402, &spent.to_string());
        assert_eq!((status, said["error"]["code"].as_str()), (402, Some(name)), "{said}");
        // Within the words of a refusal it is no name of it: they may say a conversation back.
        let busy = json!({"error": {"message": format!("Too many requests: «what is a {name}?»")}});
        assert_eq!(retold(&busy).unwrap(), json!({"error": {"message": "The model `x` is busy. Try again later."}}));
        let (status, said) = told(400, &busy.to_string());
        assert_eq!((status, said["error"]["code"].as_str()), (429, Some("rate_limit_exceeded")), "{said}");
        // Nor is it one in words that name no reason.
        let (status, said) = told(400, &body("", "", &format!("Unknown field: «what is a {name}?»")));
        assert_eq!((status, &said["error"]["code"]), (400, &Value::Null), "{said}");
    }
    let late = json!({"error": {"code": "user_request_timeout", "message": "Request Timeout"}});
    assert_eq!(retold(&late).unwrap(), late);
    let (status, said) = told(408, &late.to_string());
    // With this status it is sent again whatever its code is, as it always was.
    assert_eq!((status, said["error"]["code"].as_str()), (408, None), "{said}");
}

/// Of these the caravan had words of its own before.
#[test]
fn a_status_that_says_all_is_told_as_it_always_was() {
    for status in [401, 403, 429, 500, 502, 503, 504, 529] {
        for words in ["prompt is too long: 213462 tokens > 200000 maximum", "", OWN] {
            let refusal = ProviderRefusal::of("x", status, &body("insufficient_quota", "", words), &Value::Null);
            assert_eq!(refusal.error(), OpenAiError::upstream(status, "x", "", None), "{status} {words}");
        }
    }
}

/// A code of the provider's rules on content is about the request, and to sign in again changes nothing about it. Words are not asked: they speak of the
/// account as well.
#[test]
fn a_403_over_the_provider_s_rules_is_no_matter_of_the_sign_in() {
    let by_type = json!({"error": {"code": 403, "message": OWN, "metadata": {"error_type": "content_policy_violation"}}});
    for refusal in [body("content_policy_violation", "", OWN), by_type.to_string()] {
        let (status, said) = told(403, &refusal);
        assert_eq!((status, said["error"]["code"].as_str()), (400, Some("content_policy_violation")), "{said}");
    }
    let said = retold(&by_type).unwrap();
    assert!(said["error"]["message"].as_str().unwrap().contains(" by its content policy."), "{said}");
    let flagged = body("", "", "Your account was flagged.");
    assert_eq!(ProviderRefusal::of("x", 403, &flagged, &Value::Null).error(), OpenAiError::upstream(403, "x", "", None));
}

#[test]
fn the_field_a_refusal_is_about_is_named_when_the_client_sent_it() {
    let about = |param: Value, words: &str| {
        let body = json!({"error": {"message": words, "param": param, "code": "invalid_value"}}).to_string();
        let said = told(400, &body).1["error"].clone();
        (said["param"].as_str().map(str::to_string), said["message"].as_str().unwrap().to_string())
    };
    let (field, message) = about(json!("temperature"), "Expected");
    assert_eq!(field.as_deref(), Some("temperature"));
    assert!(message.contains(" as not valid (HTTP 400): invalid value, `temperature`. The operator can "), "{message}");
    let (field, message) = about(json!("temperature"), "Expected a value <= 2.");
    assert_eq!((field.as_deref(), message.as_str()), (Some("temperature"), "Expected a value <= 2."));
    assert_eq!(about(json!("tools[0].function.name"), "").0.as_deref(), Some("tools[0].function.name"));
    assert_eq!(
        about(json!("tools[0].function.parameters"), "").0.as_deref(),
        Some("tools[0].function"),
        "as far as the client sent it"
    );
    assert_eq!(
        about(Value::Null, "tools.0.function: it does not read").0.as_deref(),
        Some("tools[0].function"),
        "or as its words begin"
    );
    for (param, words) in [(json!("tools[7]"), ""), (json!(OWN), ""), (json!(5), ""), (Value::Null, ""), (Value::Null, OWN)] {
        let (field, message) = about(param.clone(), words);
        let whole = if param == "tools[7]" { Some("tools") } else { None };
        assert_eq!(field.as_deref(), whole, "{param} {words}: {message}");
    }
}

#[test]
fn how_much_too_long_and_how_long_to_wait_are_told_when_they_are_said_plainly() {
    let words = |words: &str| told(400, &body("", "", words)).1["error"]["message"].as_str().unwrap().to_string();
    let how_much = |said: &str| words(said).split_once("maximum context length is ").map(|(_, rest)| rest.to_string());
    let ending = |holds: u32, sent: u32| {
        Some(format!("{holds} tokens, and the request holds {sent}. Please reduce the length of the messages."))
    };
    assert_eq!(how_much("prompt is too long: 213,462 tokens > 200,000 maximum"), ending(200_000, 213_462));
    assert_eq!(how_much("Input length (265330) exceeds model's maximum context length (262144)."), ending(262_144, 265_330));
    assert_eq!(
        how_much("claude-20241022: prompt is too long: 9000 tokens > 8192"),
        ending(8_192, 9_000),
        "a number in a name is no count"
    );
    for one in [
        "prompt is too long: 9000 tokens",
        "prompt is too long for 731000000001: 9000 tokens",
        "prompt is too long: 9000 + 100 > 8192, 4000 left",
    ] {
        assert_eq!(how_much(one), None, "{one}");
    }
    let wait =
        |said: &str| words(&format!("Rate limit reached. {said}")).split_once("Try again ").map(|(_, rest)| rest.to_string());
    for (said, told) in [
        ("Please try again in 1m30s.", "in 1m30s."),
        ("Try again later", "later."),
        ("try again in a while", "later."),
        ("try again in 5", "later."),
    ] {
        assert_eq!(wait(said).as_deref(), Some(told), "{said}");
    }
}

/// What may stand in a conversation or in an answer of a model: a sign of every reason, and all that JSON writes in a way of its own.
const SPOKEN: &str = "show \"rate limit\" and 'quota exceeded', {\"message\": \"the context is too long\"} \\ ünknown 🙂, unknown model: \
    our terms of use, invalid api key, payload too large, too many images, could not process image";

/// Refusals of a request that is not valid, with `SPOKEN` where servers put a value of the request or an answer of the model.
fn saying_it_back() -> Vec<(u16, Value)> {
    // FastAPI's own, and so Mistral's.
    let of_a_field = |input: Value| {
        let error = json!({"type": "extra_forbidden", "loc": ["body", "messages", 1], "msg": "Extra inputs are not permitted", "input": input, "ctx": {"error": SPOKEN}});
        json!({"detail": [error]})
    };
    // Groq's.
    let generated = json!({"error": {"message": "Failed to call a function. Please adjust your prompt. See 'failed_generation' for more details.",
        "type": "invalid_request_error", "code": "tool_use_failed", "failed_generation": SPOKEN}});
    // With fields that nobody here knows.
    let unknown = json!({"error": {"message": "It does not read.", "type": "invalid_request_error", "seen": SPOKEN}, "request": {"message": SPOKEN}});
    // A reseller has the answer of its provider beside its own words, or in them.
    let resold = |raw: &Value| json!({"error": {"message": "Provider returned error", "code": 400, "metadata": {"raw": raw.to_string(), "provider_name": "Another"}}});
    let worded = |words: String| json!({"error": {"message": words, "type": "BadRequestError", "param": null, "code": 400}});
    let sentences = [
        format!("litellm.BadRequestError: GroqException - {generated}"),
        format!("litellm.BadRequestError: MistralException - {}", of_a_field(json!(SPOKEN))),
        // A reseller of another: the quotes of the inner answer stand behind backslashes.
        format!("litellm.BadRequestError: OpenrouterException - {}", resold(&of_a_field(json!(SPOKEN)))),
        format!("litellm.BadRequestError: OpenrouterException - {}", resold(&generated)),
        format!("Error code: 400 - {{'error': {{'message': 'Failed to call a function.', 'failed_generation': '{SPOKEN}'}}}}"),
        // vLLM lists its errors as Python writes them, and another may as Python writes JSON; pydantic and Fireworks name the value after its field.
        format!(
            "[{{'type': 'extra_forbidden', 'loc': ('body', 'seed'), 'msg': 'Extra inputs are not permitted', 'input': '{SPOKEN}'}}]"
        ),
        format!(
            "Not valid: [{{\"type\": \"extra_forbidden\", \"msg\": \"Extra inputs are not permitted\", \"input\": \"{SPOKEN}\"}}]"
        ),
        format!(
            "1 validation error for ChatCompletionRequest\nseed\n  Extra inputs are not permitted [type=extra_forbidden, input_value='{SPOKEN}', input_type=str]"
        ),
        format!("Extra inputs are not permitted, field: 'messages[1].reasoning_content', value: '{SPOKEN}'"),
        // OpenAI, AWS and Google name it within a sentence of their own.
        format!("Invalid value: '{SPOKEN}'. Supported values are: 'low' and 'high'."),
        format!("1 validation error detected: Value '{SPOKEN}' at 'stop' failed to satisfy constraint: Member must not be null"),
        format!("Invalid value at 'generation_config.stop_sequences' (TYPE_STRING), \"{SPOKEN}\""),
        // The value first.
        format!("[{{'input': '{SPOKEN}', 'msg': 'Extra inputs are not permitted'}}]"),
        format!("Not valid: [{{\"input\": \"{SPOKEN}\", \"msg\": \"Extra inputs are not permitted\"}}]"),
    ];
    let mut refusals = vec![
        (422, of_a_field(json!(SPOKEN))),
        (422, of_a_field(json!({"role": "assistant", "message": SPOKEN, "type": SPOKEN}))),
        (400, generated.clone()),
        (400, unknown.clone()),
    ];
    refusals.extend([&of_a_field(json!(SPOKEN)), &generated, &unknown].map(|raw| (400, resold(raw))));
    refusals.extend(sentences.map(|words| (400, worded(words))));
    refusals
}

/// Whether words told to a program hold anything of `SPOKEN`: a sign there works on the program as it does here.
fn says_it_back(words: &str) -> bool {
    ["rate limit", "quota", "too long", "unknown model", "terms", "api key", "too large", "too many", "process image"]
        .iter()
        .any(|sign| words.contains(sign))
}

/// `body`, and the same broken off at every letter after its first `came` bytes, as Python's servers write it: whatever is no ASCII by its number.
fn broken_off(body: &str, came: usize) -> Vec<String> {
    let numbered = body.replace('ü', "\\u00fc").replace('🙂', "\\ud83d\\ude42");
    (came..=numbered.len()).filter_map(|end| numbered.get(..end)).chain([body]).map(str::to_string).collect()
}

/// A refusal is kept by its first bytes, and one that says a conversation back breaks off in it.
#[test]
fn what_a_conversation_says_is_no_reason_of_the_refusal_that_says_it_back() {
    let is_none = |status: u16, body: &str| {
        let (told_status, said) = told(status, body);
        assert_eq!((told_status, &said["error"]["code"]), (status, &Value::Null), "{body} → {said}");
        assert!(!says_it_back(said["error"]["message"].as_str().unwrap()), "{body} → {said}");
    };
    std::thread::scope(|scope| {
        for (status, refusal) in saying_it_back() {
            scope.spawn(move || broken_off(&refusal.to_string(), 0).iter().for_each(|body| is_none(status, body)));
        }
    });
}

#[test]
fn nor_is_it_of_a_failure_told_in_a_stream() {
    for (_, refusal) in saying_it_back().into_iter().filter(|(_, refusal)| refusal.get("error").is_some()) {
        let said = retold(&refusal).unwrap();
        assert!(!says_it_back(said["error"]["message"].as_str().unwrap()), "{refusal} → {said}");
        assert!(said["error"]["code"].is_null() || said["error"]["code"] == 400, "{refusal} → {said}");
    }
}

/// A long conversation about models says so itself, and is too long all the same: a program that is not told it does not shorten it.
#[test]
fn a_reason_counts_though_the_conversation_says_it_too() {
    let asked = json!({"messages": [{"role": "user", "content": "It said that the context is too long. Why?"}]});
    let refusal = body("", "invalid_request_error", "The context is too long.");
    let error = ProviderRefusal::of("x", 400, &refusal, &asked).error();
    assert_eq!((error.status, error.code.as_deref()), (400, Some("context_length_exceeded")));
}

/// Beside the reason stands what a conversation says, and the refusal breaks off anywhere after the reason.
#[test]
fn a_reason_is_read_wherever_its_provider_puts_it() {
    const LONG: &str = "prompt is too long: 215000 tokens > 200000 maximum";
    const HOW_LONG: &str = "maximum context length is 200000 tokens, and the request holds 215000.";
    let is_told = |body: &str| {
        let (status, said) = told(400, body);
        let words = said["error"]["message"].as_str().unwrap();
        assert!(Programs::codex_shortens(status, &said) && words.contains(HOW_LONG), "{body} → {said}");
    };
    let sentence = format!("{LONG} 🙂, sorry");
    let whole = json!({"type": "error", "error": {"type": "invalid_request_error", "message": sentence}});
    let resold = |raw: &str| json!({"error": {"message": "Provider returned error", "code": 400, "metadata": {"raw": raw}}});
    for mut refusal in [
        whole.clone(),
        json!({"error": sentence}),
        json!({"message": sentence}),
        json!({"detail": sentence}),
        json!({"detail": {"message": sentence}}),
        json!({"detail": [{"loc": ["body"], "msg": sentence}]}),
        json!({"message": {"detail": [{"msg": sentence}]}}),
        json!({"errors": [{"code": 5021, "message": sentence}]}),
        json!({"Message": sentence}),
        json!({"title": sentence, "status": 400}),
        json!({"base_resp": {"status_code": 1026, "status_msg": sentence}}),
        json!({"error_code": 17, "error_msg": sentence}),
        json!({"error": {"code": 3, "description": sentence}}),
        json!({"error": "invalid_request", "error_description": sentence}),
        resold(&whole.to_string()),
        resold(&sentence),
    ] {
        refusal["input"] = json!(SPOKEN);
        let body = refusal.to_string();
        let came = body.find(LONG).unwrap() + LONG.len();
        broken_off(&body, came).iter().for_each(|body| is_told(body));
    }
    // Google answers OpenAI's clients with a list of one. What is no JSON is its provider's words, whatever it begins with.
    is_told(&json!([{"error": {"code": 400, "message": sentence}}]).to_string());
    for begins in ["", "[400] ", "{", "HTTP 400: "] {
        is_told(&format!("{begins}{LONG}"));
    }
}

/// A reseller tells the answer of its provider within its own, and that one may be a reseller too. The words of a sixth are nobody's.
#[test]
fn an_answer_told_within_another_is_read_five_deep_at_most() {
    let ways: [fn(String) -> Value; 3] = [
        |answer| json!({"error": {"message": answer}}),
        |answer| json!({"error": {"message": "Provider returned error", "metadata": {"raw": answer}}}),
        |answer| json!({"errors": [{"message": answer}]}),
    ];
    for within in ways {
        let mut answer = json!({"error": {"message": "Rate limit reached"}});
        for deep in 1..=7 {
            let is_read = told(400, &answer.to_string()).1["error"]["code"] == "rate_limit_exceeded";
            assert_eq!(is_read, deep <= 5, "{deep}: {answer}");
            answer = within(answer.to_string());
        }
    }
}

/// Some say the reason in a word below a sentence that does not. Each string is read by itself: two of them make no sign between them.
#[test]
fn a_reason_named_in_a_word_is_read_wherever_its_provider_names_it() {
    let error = |more: Value| {
        let mut error = json!({"code": 400, "message": "Provider returned error"});
        error.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        json!({"error": error})
    };
    for (refusal, code) in [
        (error(json!({"details": [{"reason": "API_KEY_INVALID", "domain": "googleapis.com"}]})), json!("upstream_auth")),
        (error(json!({"innererror": {"code": "ResponsibleAIPolicyViolation"}})), json!("content_policy_violation")),
        (error(json!({"metadata": {"error_type": "context_length_exceeded"}})), json!("context_length_exceeded")),
        (
            error(json!({"metadata": {"error_type": "unmapped", "provider_code": "insufficient_quota"}})),
            json!("insufficient_quota"),
        ),
        (json!({"status": "Payload Too Large", "message": "It is more than we take."}), json!("request_too_large")),
        // A gateway puts the code of its provider in brackets, at the beginning of its own words and nowhere else.
        (error(json!({"message": "Upstream request failed: [content_filter] Rejected."})), json!("content_filter")),
        (error(json!({"message": "Upstream request failed: [unsupported_value] Rejected."})), json!("unsupported_value")),
        (error(json!({"message": "Request failed: field: [too_many_requests] is unknown."})), Value::Null),
        (json!({"message": "This model takes no such field.", "status": "Not Found"}), Value::Null),
    ] {
        assert_eq!(told(400, &refusal.to_string()).1["error"]["code"], code, "{refusal}");
    }
}

/// How many bytes of a refusal are read.
const KEPT: usize = 4_096;

/// The words of a refusal of 400 that says `words`, the same within an answer of 200 and in a stream: all three tell the same.
fn sentence(words: &str) -> String {
    let refusal = body("", "invalid_request_error", words);
    let message = |said: &Value| said["error"]["message"].as_str().unwrap().to_string();
    let (status, within) = ProviderRefusal::within(refusal.as_bytes(), KEPT).unwrap();
    let mut told = [message(&told(400, &refusal).1), message(&told(status, &within).1)].to_vec();
    let events = [refusal, json!({"error": {"message": words}}).to_string()];
    told.extend(events.iter().map(|event| message(&retold(&serde_json::from_str(event).unwrap()).unwrap())));
    told.dedup();
    assert_eq!(told.len(), 1, "{words}: {told:?}");
    told.remove(0)
}

/// Programs know some refusals by words that no table here holds, and the next version of each knows some more. Claude Code looks for the first of these at the
/// very beginning, and for the last but one as the whole.
#[test]
fn a_reason_that_is_not_known_is_told_with_the_provider_s_own_sentence() {
    for words in [
        "max_tokens: 32000 > 8192, which is the maximum allowed number of output tokens for claude-3-5-sonnet-20241022",
        "This model does not support the effort parameter.",
        "output_config.effort: Extra inputs are not permitted",
        "adaptive thinking is not supported on this model",
        "Unexpected value(s) `interleaved-thinking-2025-05-14` for the `anthropic-beta` header.",
        "Unexpected value(s) `claude-code-20250219`, `interleaved-thinking-2025-05-14`, `context-management-2025-06-27`, `mid-conversation-tool-changes-2026-07-01`, `thinking-token-count-2026-05-13`, `advanced-tool-use-2025-11-20`, `effort-2025-11-24`, `thinking-display-updates-2026-08-18` for the `anthropic-beta` header. Please consult our documentation at docs.anthropic.com or try again without the header.",
        "'y' does not support image input.",
        "The `wobble` of this request must come before its `wibble`, and 3 were sent.",
    ] {
        assert_eq!(sentence(words), words);
    }
    let refusal = body("unsupported_value", "invalid_request_error", "temperature: it does not go with `seed`");
    let (status, said) = told(422, &refusal);
    let expected = json!({"message": "temperature: it does not go with `seed`", "type": "invalid_request_error", "param": "temperature", "code": "unsupported_value"});
    assert_eq!((status, &said["error"]), (422, &expected), "its status, its code and its field are told beside it");
}

/// The names of models, of fields and of features have the parts that these have, and stay.
#[test]
fn what_is_of_the_account_alone_is_left_out_of_that_sentence() {
    let of = |word: &str| sentence(&format!("The `wobble` of {word} is not for this."));
    for word in [
        "sk-abc1",
        "org-ours",
        "(proj_7f)",
        "acct_1,",
        "req_7f3",
        "\"request_id\":\"req_7f3\"",
        "arn:aws:bedrock:us-east-1:731000000001:inference-profile/y",
        "a.person@mail.invalid",
        "<a.person@mail.invalid>.",
        "user=a.person+x_@mail.invalid;",
        "https://console.provider.invalid/keys",
        "[here](HTTPS://CONSOLE.provider.invalid/keys).",
        "123e4567-e89b-12d3-a456-426614174000",
        "request-123e4567-e89b-12d3-a456-426614174000.",
        "a1b2c3d4e5f6a7b8",
        "key=a1b2c3d4e5f6a7b8;",
    ] {
        assert_eq!(of(word), "The `wobble` of … is not for this.", "{word}");
    }
    for word in [
        "interleaved-thinking-2025-05-14",
        "claude-opus-4-5-20251101",
        "claude-opus-4@20250514.",
        "`@cf/meta/llama-3.1-8b-instruct`",
        "docs.provider.invalid",
        "accounts/fireworks/models/llama-v3p1-405b-instruct",
        "text_editor_20250728",
        "tools.0.custom.eager_input_streaming",
        "max_req_tokens",
        "task-based",
        "a1b2c3d4e5f6a7b",
        "1234567890123456",
        "internationalization",
    ] {
        assert_eq!(of(word), format!("The `wobble` of {word} is not for this."));
    }
}

#[test]
fn that_sentence_is_one_line_of_a_thousand_letters_at_the_most() {
    let long = "Поле не то:\n\t 🙂 ".repeat(80);
    let line = long.split_whitespace().collect::<Vec<_>>().join(" ");
    let told = sentence(&long);
    assert_eq!((told.chars().count(), line.strip_prefix(&told).map(|rest| rest.starts_with(' '))), (998, Some(true)), "{told}");
    let whole = format!("It is {}", "a".repeat(994));
    assert_eq!(sentence(&whole), whole, "of a thousand letters");
    assert_eq!(sentence(&format!("It is not {whole}")), "It is not It is", "a word that does not fit is not cut");
}

/// A word alone, a page, and what is left of a sentence that goes over to a value of the request tell a program nothing.
#[test]
fn where_the_provider_has_no_sentence_the_caravan_says_what_it_knows() {
    let ours = "The provider behind the model `x` refused the request as not valid (HTTP 400). The operator can read the provider's own words in the caravan's journal.";
    for words in [
        "",
        "Unprocessable",
        "<html> <body>It is not for 203.0.113.5</body> </html>",
        OWN,
        "Invalid value: 'a rate limit'. Supported values are: 'low' and 'high'.",
        "1 validation error detected: Value 'a rate limit' at 'stop' failed to satisfy constraint",
        "litellm.BadRequestError: OpenAIException - Invalid value: 'a rate limit'",
        "Not valid: [{'input': 'a rate limit', 'msg': 'Extra inputs are not permitted'}]",
    ] {
        assert_eq!(told(400, &body("", "invalid_request_error", words)).1["error"]["message"], ours, "{words}");
    }
}

/// The sentence is the one of whoever refused, and of the fields that hold words the one that says most.
#[test]
fn that_sentence_is_taken_from_where_the_reason_is() {
    let raw = json!({"error": {"message": "The `wobble` does not fit.", "type": "invalid_request_error"}}).to_string();
    for refusal in [
        json!({"error": {"message": "Provider returned error", "code": 400, "metadata": {"raw": raw, "provider_name": "Another"}}}),
        json!({"type": "about:blank", "title": "Bad Request", "status": "400 Bad Request", "detail": "The `wobble` does not fit."}),
        json!({"error": {"code": "a code of its own", "message": "The `wobble` does not fit."}}),
        json!({"detail": [{"type": "a type of its own", "loc": ["body"], "msg": "The `wobble` does not fit."}]}),
    ] {
        assert_eq!(told(400, &refusal.to_string()).1["error"]["message"], "The `wobble` does not fit.", "{refusal}");
    }
}

/// Of a conversation that would fit with a shorter answer Claude Code asks for a shorter one first, by the three numbers.
#[test]
fn the_three_numbers_of_an_answer_that_does_not_fit_beside_the_conversation_are_told() {
    let words = "input length and `max_tokens` exceed context limit: 188240 + 21333 > 200000, decrease input length or `max_tokens` and try again";
    let (status, said) = told(400, &body("", "invalid_request_error", words));
    let message = said["error"]["message"].as_str().unwrap();
    assert_eq!(Programs::claude_code_asks_for_less(message), Some([188_240, 21_333, 200_000]), "{message}");
    assert!(Programs::codex_shortens(status, &said) && Programs::opencode_shortens(status, &said), "{said}");
    assert!(message.starts_with("The request exceeds the context window of the model `x`: input length and "), "{message}");
}

const BUSY: &str = "The model `x` is busy. Try again later.";
const FAILED: &str = "The provider behind the model `x` failed while it answered. Try again later.";

/// A stream tells its failure in one line, which may be a megabyte long.
#[test]
fn of_long_words_the_first_4096_letters_are_read() {
    // The reason ends with the last letter that is read, or one after it.
    for (before, words) in [(4085, BUSY), (4086, FAILED)] {
        let said = format!("{} rate limit{}", "-".repeat(before), " number of images".repeat(50_000));
        let failed = json!({"error": {"message": said}});
        let read: Vec<usize> = OwnWords::of(&failed).in_small_letters().iter().map(|words| words.chars().count()).collect();
        assert_eq!(read, [4096]);
        assert_eq!(retold(&failed).unwrap()["error"]["message"], words, "{before}");
    }
}

/// Nor is a long list read to its end.
#[test]
fn of_a_long_list_of_failures_the_beginning_is_read() {
    for (wobble, at, words) in [
        ("The wobble is wrong", 0, BUSY),
        ("The wobble is wrong", 99, BUSY),
        // A reason that stands after a hundred strings changes nothing: the provider's sentence is told, or the caravan's where there is none.
        ("The wobble is wrong", 100, "The wobble is wrong"),
        ("wobble", 100, FAILED),
    ] {
        let mut said = vec![wobble; 5000];
        said[at] = "Rate limit reached";
        let failed = json!({"error": {"errors": said}});
        assert_eq!(OwnWords::of(&failed).in_small_letters().len(), 100);
        assert_eq!(retold(&failed).unwrap()["error"]["message"], words, "{wobble}, {at}");
    }
    // Each answer of an event may fail by itself. After 128 of them a failure is known by its code alone, and is told all the same.
    let mut choices = vec![json!({"index": 0, "error": {"message": "Rate limit reached"}}); 200];
    choices[199]["error"]["code"] = json!("rate_limit_exceeded");
    let told = retold(&json!({"choices": choices})).unwrap();
    let told: Vec<&str> =
        told["choices"].as_array().unwrap().iter().map(|choice| choice["error"]["message"].as_str().unwrap()).collect();
    let words: Vec<&str> = (0..200).map(|at| if at < 128 || at == 199 { BUSY } else { FAILED }).collect();
    assert_eq!(told, words);
}

/// What a client gets in the place of `event`, a line of a provider's stream.
fn retold(event: &Value) -> Option<Value> {
    let line = format!("data: {event}\n");
    let said = ProviderStream::new("x").retold(line.as_bytes(), str::to_string)?;
    let said = String::from_utf8(said).unwrap();
    assert!(said.starts_with("data: ") && said.ends_with("}\n") && said.matches('\n').count() == 1, "{said}");
    assert!(!OWN.split(' ').any(|word| said.contains(word)), "{said}");
    Some(serde_json::from_str(&said[6..]).unwrap())
}

#[test]
fn an_error_in_a_stream_keeps_its_shape_and_gets_the_caravan_s_words() {
    let failed = |code: &str, words: &str| {
        json!({"type": "response.failed", "sequence_number": 3, "response": {"id": "resp_1", "status": "failed",
        "error": {"code": code, "message": format!("{words} {OWN}")}, "usage": null}})
    };
    let of = |event: &Value| retold(event).unwrap();
    let said = of(&failed("context_length_exceeded", "Your input exceeds the context window of this model."));
    assert_eq!(
        (&said["type"], &said["sequence_number"], &said["response"]["id"]),
        (&json!("response.failed"), &json!(3), &json!("resp_1"))
    );
    let error = &said["response"]["error"];
    assert_eq!((error["code"].as_str(), error.as_object().unwrap().len()), (Some("context_length_exceeded"), 2));
    assert!(Programs::codex_shortens(400, &said["response"]) && Programs::opencode_shortens(400, &said["response"]), "{said}");
    let said = of(&failed("rate_limit_exceeded", "Rate limit reached: limit 30000, used 22999. Please try again in 11.054s."));
    assert_eq!(
        said["response"]["error"],
        json!({"code": "rate_limit_exceeded", "message": "The model `x` is busy. Try again in 11.054s."})
    );
    for code in [
        "insufficient_quota",
        "credit_balance_exhausted",
        "usage_not_included",
        "usage_limit_reached",
        "api_key_spend_limit_exceeded",
        "project_spend_limit_exceeded",
        "organization_spend_limit_exceeded",
        "invalid_prompt",
        "content_policy_violation",
        "misalignment_policy_violation",
        "bio_policy",
        "cyber_policy",
        "budget_reached",
        "invalid_audio",
        "model_not_found",
        "flex_unavailable",
        "server_is_overloaded",
        "slow_down",
    ] {
        assert_eq!(of(&failed(code, "Words."))["response"]["error"]["code"], code, "a code that Codex acts on");
    }
    assert_eq!(of(&failed("a_code_of_its_own", "Words."))["response"]["error"]["code"], Value::Null);

    // The error by itself, as an event of OpenAI's API and as a chunk of a provider that speaks its chats.
    let said = of(
        &json!({"type": "error", "sequence_number": 0, "error": {"type": "invalid_request_error", "code": "bio_policy", "message": OWN}}),
    );
    assert_eq!(
        (&said["type"], &said["error"]["type"], &said["error"]["code"]),
        (&json!("error"), &json!("invalid_request_error"), &json!("bio_policy"))
    );
    let said = of(&json!({"type": "error", "sequence_number": 7, "code": "rate_limit_exceeded", "message": OWN, "param": null}));
    assert_eq!(said["message"], "The model `x` is busy. Try again later.");
    assert_eq!(
        (&said["type"], &said["sequence_number"], &said["code"]),
        (&json!("error"), &json!(7), &json!("rate_limit_exceeded"))
    );
    let mut chunk = json!({"id": "c", "error": {"code": 402, "message": OWN, "metadata": {"raw": OWN}}, "choices": [{"index": 0, "delta": {"content": ""}, "finish_reason": "error"}]});
    let alone = of(&chunk);
    (chunk["request_id"], chunk["detail"]) = (json!(OWN), json!({"words": OWN}));
    let said = of(&chunk);
    assert_eq!(said, alone, "what stands beside it is not told either");
    assert_eq!((&said["error"]["code"], &said["choices"]), (&json!(402), &chunk["choices"]));
    assert!(said["error"]["message"].as_str().unwrap().contains("nothing left to pay"), "{said}");
    assert_eq!(said["error"].as_object().unwrap().len(), 2, "what else it holds is not told: {said}");
    let said = of(&json!({"choices": [{"index": 0, "error": {"code": 502, "message": OWN}, "finish_reason": "error"}]}));
    assert!(said["choices"][0]["error"]["message"].as_str().unwrap().contains("failed (HTTP 502)"), "{said}");
    let failed = json!({"code": 502, "message": OWN});
    let said = of(&json!({"error": failed, "choices": [{"index": 0, "delta": {}}, {"index": 1, "error": failed}]}));
    assert_eq!(said["choices"][1]["error"], said["error"], "told in two places, it is told so in both");
    let said = of(&json!({"error": OWN}));
    assert!(said["error"].as_str().unwrap().contains("`x`"), "words alone stay words: {said}");
}

#[test]
fn an_event_named_an_error_is_told_whatever_it_holds_and_any_other_goes_as_it_came() {
    let mut stream = ProviderStream::new("x");
    let mut after = |name: &str, data: &str| {
        assert_eq!(stream.retold(format!("event: {name}\n").as_bytes(), str::to_string), None, "a name goes as it came");
        let said = stream.retold(format!("data: {data}\r\n").as_bytes(), str::to_string);
        assert_eq!(stream.retold(b"\n", str::to_string), None);
        said.map(|said| String::from_utf8(said).unwrap())
    };
    for data in [OWN.to_string(), format!("\"{OWN}\""), format!("{{\"message\": \"{OWN}\"}}"), "{\"message\": ".to_string()] {
        let said = after("error", &data).unwrap();
        assert!(
            said.contains("`x`") && said.ends_with("}\r\n") && !OWN.split(' ').any(|word| said.contains(word)),
            "{data} → {said}"
        );
    }
    assert_eq!(after("message", OWN), None, "the name before it is over");
    for whole in [
        r#"{"type": "response.created", "response": {"id": "r", "error": null}}"#,
        r#"{"choices": [{"delta": {"content": "the word \"error\" is no failure"}}]}"#,
        r#"{"type": "response.output_text.delta", "delta": "\"error\": "}"#,
        r#"{"choices": [], "note": "error"}"#,
        r#"{"choices": [{"delta": {"content": "spo"}, "error": {}}], "error": {"message": "", "code": null}}"#,
        "[DONE]",
        r#"{"choices": [{"delta": {"content": ""#,
    ] {
        assert_eq!(after("message", whole), None, "{whole}");
    }
    assert_eq!(stream.retold(b": a comment\n", str::to_string), None);
}

/// The reason of a failure that is longer than what is kept of it is read in what is, and the status it names wherever it stands.
#[test]
fn of_a_long_failure_in_a_whole_answer_the_beginning_is_kept() {
    let within = |words: &str, code: Value| {
        let answer = json!({"id": "r", "error": {"message": format!("{words}{}", "🙂".repeat(KEPT)), "code": code}});
        ProviderRefusal::within(answer.to_string().as_bytes(), KEPT).unwrap()
    };
    for (words, code, expected) in [
        ("Rate limit reached. ", Value::Null, (429, Some("rate_limit_exceeded"))),
        ("It did not go. ", json!(404), (404, None)),
        ("It did not go. ", json!("rate_limit_exceeded"), (502, Some("upstream_error"))),
    ] {
        let (status, body) = within(words, code);
        assert!(
            body.starts_with(&format!("{{\"error\":{{\"message\":\"{words}")) && (KEPT..KEPT + 3).contains(&body.len()),
            "{body}"
        );
        let error = ProviderRefusal::of("x", status, &body, &Value::Null).error();
        assert_eq!((error.status, error.code.as_deref()), expected, "{words}");
    }
}

#[test]
fn a_whole_answer_that_tells_of_a_failure_is_a_refusal_wherever_it_tells_it() {
    for (answer, status, words) in [
        (r#"{"error": {"message": "It is spent.", "code": 402}}"#, 402, "It is spent."),
        ("\n\n{\"user\": \"u\", \"error\": \"It is spent.\"}", 502, "It is spent."),
        (r#"{"error": true, "message": "It is spent."}"#, 502, "It is spent."),
        (r#"{"error": {"code": 200, "message": "It is spent."}}"#, 502, "It is spent."),
        // One that names no status has that of its reason, by a code or by words, wherever they stand.
        (r#"{"error": {"code": "context_length_exceeded", "message": "It is spent."}}"#, 400, "It is spent."),
        (r#"{"error": {"type": "rate_limit_error", "message": "It is spent."}}"#, 429, "It is spent."),
        (r#"{"error": {"code": "model_not_found", "message": "It is spent."}}"#, 404, "It is spent."),
        (r#"{"error": {"code": "invalid_api_key", "message": "It is spent."}}"#, 401, "It is spent."),
        (r#"{"error": {"code": "content_filter", "message": "It is spent."}}"#, 400, "It is spent."),
        (r#"{"error": {"type": "invalid_request_error", "message": "It is spent."}}"#, 400, "It is spent."),
        (r#"{"error": "Insufficient credits"}"#, 402, "Insufficient credits"),
        (r#"{"error": true, "message": "Payload Too Large"}"#, 413, "Payload Too Large"),
        (r#"{"error": {"code": 0, "message": "It is spent."}}"#, 502, "It is spent."),
        // A response that failed, and a choice that did after its first words.
        (
            r#"{"id": "r", "status": "failed", "error": {"code": "server_error", "message": "It fell."}, "output": []}"#,
            502,
            "It fell.",
        ),
        (
            r#"{"id": "r", "choices": [{"message": {"content": "spo"}, "finish_reason": "error", "error": {"code": 429, "message": "It is busy."}}]}"#,
            429,
            "It is busy.",
        ),
        // Of several variants none came (issue #793), and one that did changes nothing where the answer itself tells of its failure.
        (
            r#"{"choices": [{"error": {"code": 429, "message": "It is busy."}}, {"error": {"code": 502, "message": "It fell."}}]}"#,
            429,
            "It is busy.",
        ),
        (
            r#"{"error": {"code": 402, "message": "It is spent."}, "choices": [{"message": {"content": "spo"}}, {"error": "It fell."}]}"#,
            402,
            "It is spent.",
        ),
    ] {
        let (told_status, body) = ProviderRefusal::within(answer.as_bytes(), KEPT).unwrap_or_else(|| panic!("{answer}"));
        let reason = UpstreamFailure::summary(told_status, &body).0;
        assert_eq!((told_status, reason.as_str()), (status, words), "{answer}");
        assert!(!body.contains("spo"), "no more of an answer is kept than its failure: {body}");
    }
    for answer in [
        r#"{"error": null, "choices": [{"error": null, "message": {"content": "{\"error\": \"what a model says\"}"}}]}"#,
        r#"{"error": {}, "choices": []}"#,
        r#"{"error": "", "choices": []}"#,
        r#"{"error": {"message": null, "code": ""}, "choices": []}"#,
        r#"{"error": {"message": " ", "code": 0}, "choices": []}"#,
        r#"{"error": {"retryable": false, "after": 0.0, "details": [], "more": {}}, "choices": []}"#,
        r#"{"error": false, "choices": []}"#,
        // Its provider did not give one variant of the two, and the other is the answer (issue #793), whichever of them comes first.
        r#"{"choices": [{"index": 0, "message": {"content": "spoken"}}, {"index": 1, "error": {"code": 502, "message": "It fell."}}]}"#,
        r#"{"choices": [{"index": 0, "error": {"code": 502, "message": "It fell."}}, {"index": 1, "message": {"content": "spoken"}}]}"#,
        r#"{"errors": ["words"]}"#,
        r#"["error"]"#,
        r#"{"error": {"message": "cut off"#,
        "error",
        "",
    ] {
        assert_eq!(ProviderRefusal::within(answer.as_bytes(), KEPT), None, "{answer}");
    }
}
