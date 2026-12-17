//! The board's pages and files.

use crate::app::App;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::json;
use wire::Percent;

/// The routes.
pub struct PageRoutes;

impl PageRoutes {
    const HTML: &'static str = "text/html; charset=utf-8";

    /// The table.
    pub const ROUTES: Routes = Routes {
        get: &[
            ("/board", Self::board),
            ("/machine", Self::machine),
            ("/", Self::root),
            ("/index.html", Self::root),
            ("/hf", Self::hf),
            ("/router", Self::router),
            ("/routing", Self::routing),
            ("/system", Self::system),
            ("/models", Self::models),
            ("/params", Self::params),
            ("/engines", Self::engines),
            ("/quants", Self::quants),
            ("/tokens", Self::tokens),
            ("/benchmarks", Self::benchmarks),
            ("/hardware", Self::hardware),
            ("/favicon.svg", Self::favicon),
            ("/favicon.ico", Self::favicon),
        ],
        post: &[],
        delete: &[],
    };

    /// Serves a file of the web UI: a JavaScript module or a stylesheet — a name made of letters, digits, `.`, `_` and `-` that ends in
    /// `.js` or `.css`, or a `/js/i18n/` one — or a picture of a page's guide, `/img/` and a name of the same letters that ends in `.webp`.
    pub fn static_subdir(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let path = h.parsed.path.clone();
        let Some((folder, rest)) = path
            .strip_prefix('/')
            .and_then(|tail| tail.split_once('/'))
            .filter(|(folder, _)| matches!(*folder, "js" | "css" | "img"))
        else {
            h.send_json(&json!({"error": "Not found"}), 404);
            return Ok(());
        };
        // A picture lies in img/ itself: only the modules have a folder below theirs, their languages'.
        let name = if folder == "img" { rest } else { rest.strip_prefix("i18n/").unwrap_or(rest) };
        let fits =
            !name.is_empty() && name.chars().all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '.' | '_' | '-'));
        match Self::kind(folder, rest).filter(|_| fits && !rest.contains("..")) {
            Some(kind) => h.send_file(&app.paths.static_dir.join(folder).join(rest), kind),
            None => h.send_json(&json!({"error": "Not found"}), 404),
        }
        Ok(())
    }

    /// What a file of the web UI is served as, by its folder and the end of its name: a module or a stylesheet from `js/` and `css/`, a
    /// picture of a page's guide from `img/` (issue #254). `img/` serves nothing but pictures, and the modules' folders serve none; any
    /// other name is not served.
    fn kind(folder: &str, rest: &str) -> Option<&'static str> {
        if folder == "img" {
            return rest.ends_with(".webp").then_some("image/webp");
        }
        if rest.ends_with(".js") {
            Some("application/javascript; charset=utf-8")
        } else if rest.ends_with(".css") {
            Some("text/css; charset=utf-8")
        } else {
            None
        }
    }

    fn file(app: &App, h: &mut Exchange<'_>, name: &str) -> Result<(), AppError> {
        h.send_file(&app.paths.static_dir.join(name), Self::HTML);
        Ok(())
    }

    fn board(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        app.board_opened();
        Self::file(app, h, "index.html")
    }

    fn machine(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        Self::file(app, h, "index.html")
    }

    fn root(_app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.redirect("/board");
        Ok(())
    }

    fn hf(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        Self::file(app, h, "hf.html")
    }

    fn router(_app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let query = h.parsed.query.clone();
        let place = if query.is_empty() { "/routing".to_string() } else { format!("/routing?{query}") };
        h.redirect(&place);
        Ok(())
    }

    fn routing(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        Self::file(app, h, "routing.html")
    }

    fn system(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        Self::file(app, h, "system.html")
    }

    fn models(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        Self::file(app, h, "models.html")
    }

    fn params(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        match Self::engines_moved(h.parsed.param("tab").as_deref(), h.parsed.param("engine").as_deref()) {
            Some(place) => {
                h.redirect(&place);
                Ok(())
            }
            None => Self::file(app, h, "params.html"),
        }
    }

    /// Where an old `/params?tab=engines` link goes now: the engine catalog left `/params` for a page of its own (issue #74), and the
    /// link keeps its engine. The engine comes decoded and goes into the `Location` field, so it is encoded again: a `%0D%0A` in a link
    /// must not end the field. Any other `/params` is the parameters page itself: `None`.
    fn engines_moved(tab: Option<&str>, engine: Option<&str>) -> Option<String> {
        if tab != Some("engines") {
            return None;
        }
        Some(match engine {
            Some(engine) => format!("/engines?engine={}", Percent::encode(engine)),
            None => "/engines".to_string(),
        })
    }

    fn engines(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        Self::file(app, h, "engines.html")
    }

    fn quants(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        Self::file(app, h, "quants.html")
    }

    fn benchmarks(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        Self::file(app, h, "benchmarks.html")
    }

    /// What the caravan generated (issue #184): the counters' sums over a period the page chooses.
    fn tokens(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        Self::file(app, h, "tokens.html")
    }

    /// What a machine is made of and how fast its parts are linked (issue #109): its page reads `GET /api/fleet/hardware?hostId=`.
    fn hardware(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        Self::file(app, h, "hardware.html")
    }

    fn favicon(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.send_file(&app.paths.static_dir.join("favicon.svg"), "image/svg+xml");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::PageRoutes;

    #[test]
    fn an_old_engines_tab_link_goes_to_the_engines_page_keeping_its_engine() {
        assert_eq!(PageRoutes::engines_moved(Some("engines"), None).as_deref(), Some("/engines"));
        assert_eq!(
            PageRoutes::engines_moved(Some("engines"), Some("llama-server")).as_deref(),
            Some("/engines?engine=llama-server")
        );
        assert_eq!(
            PageRoutes::engines_moved(Some("engines"), Some("my engine&co")).as_deref(),
            Some("/engines?engine=my%20engine%26co")
        );
    }

    #[test]
    fn a_decoded_line_break_cannot_end_the_location_field() {
        let place = PageRoutes::engines_moved(Some("engines"), Some("x\r\nSet-Cookie: a=b")).unwrap();
        assert_eq!(place, "/engines?engine=x%0D%0ASet-Cookie%3A%20a%3Db");
        assert!(!place.contains(['\r', '\n']));
    }

    #[test]
    fn a_picture_comes_from_img_alone_and_img_gives_nothing_but_pictures() {
        assert_eq!(PageRoutes::kind("img", "engine-add-link.webp"), Some("image/webp"));
        assert_eq!(PageRoutes::kind("js", "main.js"), Some("application/javascript; charset=utf-8"));
        assert_eq!(PageRoutes::kind("css", "engines.css"), Some("text/css; charset=utf-8"));
        assert_eq!(PageRoutes::kind("img", "main.js"), None, "img/ serves no module");
        assert_eq!(PageRoutes::kind("img", "engines.css"), None, "nor a stylesheet");
        assert_eq!(PageRoutes::kind("img", "shot.png"), None, "nor a picture of another kind");
        assert_eq!(PageRoutes::kind("js", "shot.webp"), None, "a module's folder serves no picture");
        assert_eq!(PageRoutes::kind("css", "shot.webp"), None);
    }

    #[test]
    fn any_other_params_link_is_the_parameters_page() {
        assert_eq!(PageRoutes::engines_moved(None, None), None);
        assert_eq!(PageRoutes::engines_moved(Some("parameters"), Some("llama-server")), None);
        assert_eq!(PageRoutes::engines_moved(Some("Engines"), None), None);
        assert_eq!(PageRoutes::engines_moved(None, Some("llama-server")), None);
    }
}
