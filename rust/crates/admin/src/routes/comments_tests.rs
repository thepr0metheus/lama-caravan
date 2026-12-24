#[cfg(test)]
mod cases {
    //! The comments' routes through the whole server (issue #226): the guard of sessions, the route table and the handlers, with real
    //! sessions of an admin and of a viewer, and a controller that starts again over the same folder.

    use crate::app::App;
    use crate::domain::comments::CommentFeeds;
    use crate::domain::comments::comment::{Comment, CommentLabels};
    use crate::routes::AllRoutes;
    use crate::tests::{TestApp, TestFolder};
    use crate::web::RouteTable;
    use crate::web::server::ServedOnce;
    use serde_json::{Value, json};

    const PASSWORD: &str = "a-long-password";
    const FEED: &str = "/api/comments?kind=engine&subject=llama-server";

    /// The cookie of a new account `user` of `role`, signed in.
    fn signed_in(app: &App, user: &str, role: &str) -> String {
        app.auth.create_user(user, PASSWORD, role, 1).unwrap();
        let (id, _) = app.auth.verify_login(user, PASSWORD, "127.0.0.1", app.now()).unwrap();
        format!("caravan_session={}", app.auth.create_session(id, "127.0.0.1", "test", app.now_whole()).unwrap())
    }

    /// The status and the JSON of one request, as the server answers it; no cookie, no session.
    fn asked(app: &App, routes: &RouteTable, cookie: &str, method: &str, target: &str, body: &Value) -> (u16, Value) {
        let body = if body.is_null() { String::new() } else { body.to_string() };
        let cookie = if cookie.is_empty() { String::new() } else { format!("Cookie: {cookie}\r\n") };
        let raw = format!(
            "{method} {target} HTTP/1.1\r\nHost: board\r\n{cookie}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let answer = ServedOnce::answer(app, routes, &raw).unwrap();
        let status = answer.split_whitespace().nth(1).unwrap().parse().unwrap();
        (status, serde_json::from_str(answer.split_once("\r\n\r\n").unwrap().1).unwrap())
    }

    fn on_llama(more: Value) -> Value {
        let mut body = json!({"kind": "engine", "subject": "llama-server"});
        rules::Coerce::extend(&mut body, &more);
        body
    }

    /// The board's list of engines (#339) says with each engine how many comments it has: the row draws its mark of comments
    /// from the same request that draws the row, and the number it draws is the feed of that engine.
    #[test]
    fn the_list_of_engines_says_how_many_comments_each_one_has() {
        let folder = TestFolder::new("comments-engine-list");
        let app = TestApp::over(&folder.path, &[]);
        let routes = AllRoutes::table().unwrap();
        let owner = signed_in(&app, "owner", "admin");
        for text in ["Runs on the Mac mini.", "Needs Metal."] {
            let said = asked(&app, &routes, &owner, "POST", "/api/comments/add", &on_llama(json!({ "text": text })));
            assert_eq!(said.0, 200, "{said:?}");
        }
        let rows = || {
            let (status, answer) = asked(&app, &routes, &owner, "GET", "/api/engine-catalog", &Value::Null);
            assert_eq!(status, 200, "{answer}");
            answer["engines"].as_array().unwrap().clone()
        };
        let row = |id: &str| {
            rows().into_iter().find(|engine| engine["id"] == id).unwrap_or_else(|| panic!("the list has no row for {id:?}"))
        };

        assert_eq!(row("llama-server")["comments"], json!(2), "two comments are kept: the list says two");
        assert_eq!(row("vllm")["comments"], json!(0), "an engine nobody commented on says nought, and the key is there");
        let (status, feed) = asked(&app, &routes, &owner, "GET", FEED, &Value::Null);
        assert_eq!(status, 200, "{feed}");
        assert_eq!(
            feed["comments"].as_array().unwrap().len(),
            row("llama-server")["comments"].as_i64().unwrap() as usize,
            "the list's number is the feed of the same engine, not another reading of it"
        );
    }

    /// `/openapi.json` tells a client the limits the feed keeps in words of its own: held here to the constants, a limit changed in one
    /// place goes red in the other.
    #[test]
    fn the_document_says_the_limits_the_feed_keeps() {
        let document: Value = serde_json::from_str(include_str!("openapi.json")).unwrap();
        let described = |path: &str, method: &str| {
            document["paths"][path][method]["description"].as_str().unwrap().split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let list = described("/api/comments", "get");
        let add = described("/api/comments/add", "post");
        for (words, said) in [
            (&list, format!("(`text`, {} characters)", Comment::LIMIT)),
            (&list, format!("(`label`, {})", CommentLabels::LIMIT)),
            (&list, format!("(`comments`, {})", CommentFeeds::MOST)),
            (&add, format!("1 to {} characters", Comment::LIMIT)),
            (&add, format!("at most {} characters", CommentLabels::LIMIT)),
            (&add, format!("keeps {} comments", CommentFeeds::MOST)),
        ] {
            assert!(words.contains(&said), "{said:?} is not in: {words}");
        }
    }

    #[test]
    fn a_viewer_reads_a_feed_and_the_guard_refuses_its_writes() {
        let folder = TestFolder::new("comments-viewer");
        let app = TestApp::over(&folder.path, &[]);
        let routes = AllRoutes::table().unwrap();
        let owner = signed_in(&app, "owner", "admin");
        let reader = signed_in(&app, "reader", "viewer");
        let body = on_llama(json!({"text": "Fast on the 5090", "author": "mallory"}));
        let (status, added) = asked(&app, &routes, &owner, "POST", "/api/comments/add", &body);
        assert_eq!(status, 200, "{added}");
        assert_eq!(added["comments"][0]["author"], "owner", "the session's account, never the body's word");
        let id = added["comment"].as_str().unwrap().to_string();
        let (status, read) = asked(&app, &routes, &reader, "GET", FEED, &Value::Null);
        assert_eq!(status, 200, "{read}");
        assert_eq!((read["mayAdd"].clone(), read["comments"][0]["mayChange"].clone()), (json!(false), json!(false)));
        assert_eq!(read["comments"][0]["text"], "Fast on the 5090");
        for (path, more) in [
            ("/api/comments/add", json!({"text": "Mine"})),
            ("/api/comments/edit", json!({"comment": id, "text": "Changed"})),
            ("/api/comments/remove", json!({"comment": id})),
            ("/api/comments/pin", json!({"comment": id, "pinned": true})),
        ] {
            let said = asked(&app, &routes, &reader, "POST", path, &on_llama(more));
            assert_eq!(said, (403, json!({"error": "read-only account"})), "{path}");
        }
        let said = asked(&app, &routes, "", "GET", FEED, &Value::Null);
        assert_eq!(said, (401, json!({"error": "authentication required"})), "negative: no session reads nothing");
        let (_, read) = asked(&app, &routes, &owner, "GET", FEED, &Value::Null);
        assert_eq!(read["comments"].as_array().unwrap().len(), 1, "the viewer's refused writes left the feed as it was");
        assert_eq!((read["mayAdd"].clone(), read["comments"][0]["mayChange"].clone()), (json!(true), json!(true)));
    }

    #[test]
    fn another_admin_changes_what_the_owner_wrote_and_a_request_that_names_nothing_is_refused_in_words() {
        let folder = TestFolder::new("comments-admins");
        let app = TestApp::over(&folder.path, &[]);
        let routes = AllRoutes::table().unwrap();
        let owner = signed_in(&app, "owner", "admin");
        let deputy = signed_in(&app, "deputy", "admin");
        let (_, added) =
            asked(&app, &routes, &owner, "POST", "/api/comments/add", &on_llama(json!({"text": "Slow", "machine": "hotel"})));
        let id = added["comment"].clone();
        let (status, edited) =
            asked(&app, &routes, &deputy, "POST", "/api/comments/edit", &on_llama(json!({"comment": id, "text": "Fast"})));
        assert_eq!(status, 200, "{edited}");
        let (_, pinned) =
            asked(&app, &routes, &deputy, "POST", "/api/comments/pin", &on_llama(json!({"comment": id, "pinned": true})));
        let comment = &pinned["comments"][0];
        assert_eq!(
            (comment["author"].clone(), comment["text"].clone(), comment["pinned"].clone()),
            (json!("owner"), json!("Fast"), json!(true))
        );
        assert!(comment["editedAt"].is_i64(), "an edit says when it was made: {comment}");
        assert_eq!(comment["machine"], "hotel", "a label the edit did not say is kept");
        let (_, gone) = asked(&app, &routes, &deputy, "POST", "/api/comments/remove", &on_llama(json!({"comment": id})));
        assert_eq!(gone["comments"], json!([]));
        // What the conformance sweep asks of each route (tests/frozen/admin.jsonl): nothing named, a refusal in words.
        let kind = json!({"error": "kind is required: one of engine"});
        assert_eq!(asked(&app, &routes, &owner, "GET", "/api/comments", &Value::Null), (400, kind.clone()));
        for path in ["/api/comments/add", "/api/comments/edit", "/api/comments/remove", "/api/comments/pin"] {
            assert_eq!(asked(&app, &routes, &owner, "POST", path, &json!({})), (400, kind.clone()), "{path}");
        }
    }

    #[test]
    fn comments_outlive_their_engine_and_a_start_of_the_controller() {
        let folder = TestFolder::new("comments-restart");
        let routes = AllRoutes::table().unwrap();
        let feed = "/api/comments?kind=engine&subject=vortex";
        let on_vortex = json!({"kind": "engine", "subject": "vortex", "text": "Builds with CUDA 13"});
        {
            let app = TestApp::over(&folder.path, &[]);
            let owner = signed_in(&app, "owner", "admin");
            let group = json!({"id": "vortex", "name": "Vortex"});
            assert_eq!(asked(&app, &routes, &owner, "POST", "/api/engine-catalog/put", &group).0, 200);
            assert_eq!(asked(&app, &routes, &owner, "POST", "/api/comments/add", &on_vortex).0, 200);
            // A release before #760 took a group of the catalog away.
            app.admin.saving(|doc| doc["engineCatalog"]["groups"] = json!({}));
            let (_, read) = asked(&app, &routes, &owner, "GET", feed, &Value::Null);
            assert_eq!(
                (read["known"].clone(), read["comments"][0]["text"].clone()),
                (json!(false), json!("Builds with CUDA 13"))
            );
            let refused = asked(&app, &routes, &owner, "POST", "/api/comments/add", &on_vortex);
            assert_eq!(refused, (404, json!({"error": "no engine \"vortex\" in the caravan: a comment goes to one it knows"})));
            // What the writer's pass or the way out does on a live controller (`AdminStore::save`).
            app.admin.save().unwrap();
        }
        let kept: Value = serde_json::from_slice(&std::fs::read(folder.path.join("data/state/admin.json")).unwrap()).unwrap();
        assert_eq!(kept["comments"]["engine"]["vortex"][0]["author"], "owner", "the file holds the comment");
        let app = TestApp::over(&folder.path, &[]);
        let keeper = signed_in(&app, "keeper", "admin");
        let (status, read) = asked(&app, &routes, &keeper, "GET", feed, &Value::Null);
        assert_eq!(status, 200, "{read}");
        assert_eq!(read["comments"][0]["text"], "Builds with CUDA 13", "read again after the controller started over its file");
        assert_eq!(read["comments"][0]["mayChange"], true, "an admin may change what another account wrote");
    }
}
