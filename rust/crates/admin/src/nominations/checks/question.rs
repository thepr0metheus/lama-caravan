//! The controller never sends a rubric and never displays or logs an engine error body.
use crate::app::App;
use crate::domain::build_fields::BuildFields;
use crate::fleet::cell_talk::CellTalk;
use plumbing::{HttpClient, http_client::Turns};
use serde_json::{Value, json};
use std::{cell::Cell, time::Duration};

pub(crate) struct Question;

impl Question {
    const REQUEST: &'static str = "\n\nThink it through. The last line of your reply must be exactly: ANSWER: <value>";

    pub fn body(text: &str, model: Option<String>, has_answer: bool) -> Value {
        let content = if has_answer { format!("{text}{}", Self::REQUEST) } else { text.to_owned() };
        let mut body = json!({"messages":[{"role":"user","content":content}]});
        if let Some(model) = model {
            body["model"] = json!(model);
        }
        body
    }

    pub(super) fn ask(
        app: &App,
        cell: &str,
        text: &str,
        has_answer: bool,
        go: &dyn Fn() -> bool,
    ) -> Result<(String, f64), &'static str> {
        let cells = CellTalk::of(app);
        let (way, config) = cells.cell(cell).map_err(|_| "machine")?;
        let model = cells.runner_of(&config).talk_model(&BuildFields::of_value(&config)).map_err(|_| "model")?;
        let mut fields = way.fields().to_vec();
        fields.push(("Content-Type", "application/json".into()));
        Self::send(
            app.clock.as_ref(),
            &app.http,
            &way.url("/v1/chat/completions"),
            &fields,
            &Self::body(text, model, has_answer),
            Self::LIMIT,
            go,
        )
    }

    pub(super) const LIMIT: f64 = 300.0;

    pub fn send(
        clock: &dyn os::clock::Clock,
        client: &HttpClient,
        url: &str,
        fields: &[(&str, String)],
        body: &Value,
        limit: f64,
        go: &dyn Fn() -> bool,
    ) -> Result<(String, f64), &'static str> {
        let start = Cell::<Option<f64>>::new(None);
        // absent-ok: time to connect and send is not part of answering.
        let elapsed = || start.get().map_or(0.0, |since| clock.monotonic() - since);
        let interrupted = Cell::new(false);
        let keep = || {
            if !go() {
                interrupted.set(true);
                return false;
            }
            elapsed() < limit
        };
        let turns = Turns { turn: Duration::from_millis(200), limit: Duration::from_secs_f64(limit + 1.0), go_on: &keep };
        let sent = client
            .post_in_turns(url, fields, body.to_string().as_bytes(), turns)
            .map_err(|_| if interrupted.get() { "yield" } else { "machine" })?;
        start.set(Some(clock.monotonic()));
        let reply = sent.answer().ok().filter(|a| (200..300).contains(&a.head.status)).and_then(|a| a.text(16_000_000).ok());
        let seconds = elapsed();
        if interrupted.get() || !go() {
            return Err("yield");
        }
        if seconds >= limit {
            return Err("timeout");
        }
        let parsed: Value = serde_json::from_slice(&reply.ok_or("model")?).map_err(|_| "model")?;
        let answer = parsed["choices"][0]["message"]["content"].as_str().ok_or("model")?;
        Ok((answer.to_owned(), seconds))
    }
}
