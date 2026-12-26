//! The plan's night discounts: which models cost less at night, by how much each, and when the night stands. The
//! listing is public — it needs no session cookies — so the discounts outlive an expired sign-in. What was read is
//! kept in the catalogue for six hours; a failed refresh serves the last reading marked stale, and only a board that
//! never read anything is told there is nothing. The countdowns are the browser's to draw from the windows here.

use super::super::catalog::ModelCatalog;
use super::{CabinetRefusal, Gateway, GatewayError};
use crate::app::App;
use regex::Regex;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// The night discounts of this controller.
pub struct NightDiscounts<'app> {
    app: &'app App,
}

impl<'app> NightDiscounts<'app> {
    const MODELS_API: &'static str = "zeldaHttp.dashscopeModel./zelda/api/v1/modelCenter/listTokenPlanModels";
    const TTL_SEC: f64 = 6.0 * 3600.0;
    /// The night a badge names when it names no hours: 22:00–08:00, the provider's UTC+8.
    const FALLBACK_START: i64 = 22 * 60;
    const FALLBACK_END: i64 = 8 * 60;
    const TZ_OFFSET_HOURS: i64 = 8;

    /// The discounts of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The discounts as they stand: the cached reading while it is fresh, a new one when it is not, the last one
    /// marked stale when the provider cannot be reached.
    pub fn read(&self) -> Result<Value, AppError> {
        let catalog = ModelCatalog::of(self.app);
        let cached = catalog.qwen_night();
        let now = self.app.now();
        if let Some(row) = cached.as_ref()
            && now - Coerce::float_or_zero(row.get("fetchedAt")) < Self::TTL_SEC
        {
            return Ok(row.clone());
        }
        match self.fetch() {
            Ok(mut reading) => {
                Coerce::put(&mut reading, "fetchedAt", json!(now as i64));
                catalog.store_qwen_night(&reading);
                Ok(reading)
            }
            Err(error) => match cached {
                Some(mut row) => {
                    Coerce::put(&mut row, "stale", json!(true));
                    Coerce::put(&mut row, "error", json!(error.message));
                    Ok(row)
                }
                None => Err(error),
            },
        }
    }

    /// One read of the public listing: every model with a badge that names a percent.
    fn fetch(&self) -> Result<Value, AppError> {
        let gateway = Gateway { app: self.app };
        let data =
            json!({"input": {"pageNo": 1, "pageSize": 100, "edition": "PERSONAL"}, "cornerstoneParam": Gateway::cornerstone()});
        let payload = gateway.call("", "", Self::MODELS_API, data).map_err(Self::ask)?;
        let rows = payload.get("list").and_then(Value::as_array).cloned().unwrap_or_else(Vec::new);
        let models: Vec<Value> = rows.iter().filter_map(Self::model).collect();
        Ok(json!({
            "ok": true,
            "tzOffsetHours": Self::TZ_OFFSET_HOURS,
            "window": {"start": Self::FALLBACK_START, "end": Self::FALLBACK_END},
            "models": models,
        }))
    }

    /// One model's discount: a badge with no percent in it is no discount, and a row with no badge is not one either.
    /// A night badge with no hours in its description stands in the plan's own night; a badge that is no night and
    /// names no hours is all day.
    fn model(row: &Value) -> Option<Value> {
        let id = Coerce::text(row.get("modelId"));
        let badge = Coerce::text(row.get("badgeLabel"));
        if id.is_empty() || badge.is_empty() {
            return None;
        }
        let percent = Self::percent_of(&badge)?;
        let night = badge.to_lowercase().contains("night");
        let description = Coerce::text(row.get("badgeDescription"));
        let fallback = json!({"start": Self::FALLBACK_START, "end": Self::FALLBACK_END});
        let window = Self::window_of(&description).or_else(|| night.then_some(fallback));
        let mut said =
            json!({"id": id, "name": Self::display_name(row), "percent": percent, "badge": badge, "allDay": window.is_none()});
        if let Some(window) = window {
            Coerce::put(&mut said, "window", window);
        }
        Some(said)
    }

    /// The percent a badge names: "40% Off Nights" → 40, "Limited-Time 80% Off" → 80.
    fn percent_of(badge: &str) -> Option<i64> {
        // absent-ok: the pattern is this function's own constant; one that cannot compile names no percent.
        let regex = Regex::new(r"(\d{1,3})\s*%").ok()?;
        let digits = regex.captures(badge)?.get(1)?.as_str();
        digits.parse().ok()
    }

    /// The hours a description names, in minutes of the provider's day: "22:00-08:00", "22:00 - 08:00",
    /// "between 22:00 and 08:00 the next day". Hours that are no hours name no window.
    fn window_of(description: &str) -> Option<Value> {
        // absent-ok: the pattern is this function's own constant; one that cannot compile names no window.
        let regex = Regex::new(r"(\d{1,2}):(\d{2})\s*(?:-|–|to|and)\s*(\d{1,2}):(\d{2})").ok()?;
        let caps = regex.captures(description)?;
        let minutes = |hour: usize, minute: usize| -> Option<i64> {
            let hours: i64 = caps.get(hour)?.as_str().parse().ok()?;
            let mins: i64 = caps.get(minute)?.as_str().parse().ok()?;
            (hours < 24 && mins < 60).then_some(hours * 60 + mins)
        };
        let start = minutes(1, 2)?;
        let end = minutes(3, 4)?;
        Some(json!({"start": start, "end": end}))
    }

    /// The name the listing gives: a JSON string of languages, or a plain name; the model's id when neither.
    fn display_name(row: &Value) -> String {
        let said = Coerce::text(row.get("name"));
        if said.is_empty() {
            return Coerce::text(row.get("modelId"));
        }
        if let Ok(languages) = serde_json::from_str::<Value>(&said) {
            let english = Coerce::text(languages.get("en-US"));
            if !english.is_empty() {
                return english;
            }
        }
        said
    }

    /// A gateway failure as the board's refusal: the listing is public, so a session asked for is the provider's
    /// own change, never this board's expired sign-in.
    fn ask(error: GatewayError) -> AppError {
        match error {
            GatewayError::Auth => AppError::with_status("the model listing asked for a session", 502),
            GatewayError::Refused(words) => AppError::with_status(format!("{}{words}", CabinetRefusal::LISTING), 502),
            GatewayError::Silent(words) => AppError::with_status(format!("QwenCloud did not answer: {words}"), 502),
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    fn row(badge: &str, description: &str) -> Value {
        json!({"modelId": "qwen3.8-max", "name": "{\"en-US\":\"Qwen3.8-Max\",\"zh-CN\":\"通义\"}", "badgeLabel": badge, "badgeDescription": description})
    }

    #[test]
    fn every_live_badge_label_names_its_own_percent() {
        let cases = [
            ("40% Off Nights", "40% off Credits during 22:00-08:00 daily.", 40, false),
            ("50% Off Nights", "22:00 - 08:00", 50, false),
            ("Limited-time Night 50% Off", "between 22:00 and 08:00 the next day", 50, false),
            ("Limited-Time 80% Off", "Limited-time 80% off Credits.", 80, true),
        ];
        for (badge, description, percent, all_day) in cases {
            let said = NightDiscounts::model(&row(badge, description)).unwrap();
            assert_eq!(said["percent"], json!(percent), "{badge}");
            assert_eq!(said["allDay"], json!(all_day), "{badge}");
            assert_eq!(said["name"], json!("Qwen3.8-Max"));
            if all_day {
                assert!(said.get("window").is_none(), "{badge}");
            } else {
                assert_eq!(said["window"], json!({"start": 1320, "end": 480}), "{badge}");
            }
        }
    }

    #[test]
    fn a_night_badge_with_no_hours_stands_in_the_plan_s_night() {
        let said = NightDiscounts::model(&row("40% Off Nights", "")).unwrap();
        assert_eq!(said["allDay"], json!(false));
        assert_eq!(said["window"], json!({"start": 1320, "end": 480}));
    }

    #[test]
    fn a_row_with_no_badge_or_no_percent_is_no_discount() {
        assert!(NightDiscounts::model(&json!({"modelId": "x"})).is_none());
        assert!(NightDiscounts::model(&json!({"modelId": "x", "badgeLabel": "New"})).is_none());
        assert!(NightDiscounts::model(&json!({"badgeLabel": "40% Off Nights"})).is_none());
    }

    #[test]
    fn hours_that_are_no_hours_name_no_window() {
        assert!(NightDiscounts::window_of("25:00-08:00").is_none());
        assert!(NightDiscounts::window_of("22:60-08:00").is_none());
        assert!(NightDiscounts::window_of("no hours here").is_none());
        assert_eq!(NightDiscounts::window_of("from 22:00 to 08:00").unwrap(), json!({"start": 1320, "end": 480}));
    }

    #[test]
    fn a_name_is_read_in_any_of_its_shapes() {
        assert_eq!(NightDiscounts::display_name(&row("x", "")), "Qwen3.8-Max");
        assert_eq!(NightDiscounts::display_name(&json!({"modelId": "m", "name": "Plain"})), "Plain");
        assert_eq!(NightDiscounts::display_name(&json!({"modelId": "m"})), "m");
        assert_eq!(
            NightDiscounts::display_name(&json!({"modelId": "m", "name": "{\"zh-CN\":\"只中文\"}"})),
            "{\"zh-CN\":\"只中文\"}"
        );
    }
}
