//! Routing's pools, the providers on the board, the model's clock.

use super::asked::Asked;
use crate::app::App;
use crate::cloud::board_providers::ProviderDesk;
use crate::cloud::data::CloudData;
use crate::cloud::entry_move::EntryMove;
use crate::cloud::pools::PoolDesk;
use crate::cloud::refs::CloudModelRefs;
use crate::cloud::schedules::ModelScheduleDesk;
use crate::proxies::config::ProxiesConfig;
use crate::web::{Exchange, Routes};
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// The routes.
pub struct PoolRoutes;

impl PoolRoutes {
    /// The table.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/pools/refs", Self::refs)],
        post: &[
            ("/api/models/schedule", Self::model_schedule),
            ("/api/pools/level", Self::level),
            ("/api/pools/model-jobs", Self::model_jobs),
            ("/api/pools/create", Self::create),
            ("/api/pools/copy", Self::copy),
            ("/api/pools/save", Self::save),
            ("/api/pools/add-step", Self::add_step),
            ("/api/pools/add-row", Self::add_row),
            ("/api/pools/order", Self::order),
            ("/api/pools/arrange", Self::arrange),
            ("/api/pools/connect-row", Self::connect_row),
            ("/api/pools/add-model", Self::add_model),
            ("/api/pools/remove-model", Self::remove_model),
            ("/api/pools/remove-step", Self::remove_step),
            ("/api/pools/delete", Self::delete),
            ("/api/board/reader", Self::board_reader),
            ("/api/board-providers/add", Self::provider_add),
            ("/api/board-providers/remove", Self::provider_remove),
            ("/api/entry-move/seen", Self::move_seen),
        ],
        delete: &[],
    };

    fn refs(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let pool_id = Asked::word(h, "id");
        let config = ProxiesConfig::of(app).load()?;
        let mut refs = CloudModelRefs::new(&config);
        let cloud = CloudData::of(app);
        let routes: &[Value] = config.get("routes").and_then(Value::as_array).map_or(&[], Vec::as_slice);
        let clients = cloud.board_names(&cloud.load()).callers(routes, &pool_id);
        h.ok(&json!({"ok": true, "refs": refs.of(&pool_id), "held": refs.held(&pool_id), "clients": clients}));
        Ok(())
    }

    fn model_schedule(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let key = body.get("model").cloned().unwrap_or(Value::Null);
        let schedule = body.get("schedule").unwrap_or(&Value::Null);
        let saved = ModelScheduleDesk::of(app).set(&key, schedule, body.get("was"));
        let Some(said) = Asked::saved_or_stale(app, h, saved)? else {
            return Ok(());
        };
        Asked::send_with_board(app, h, json!({"ok": true, "model": key, "schedule": said}))
    }

    fn level(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let desk = PoolDesk::of(app);
        let (mut account, mut model) = (Coerce::text(body.get("accountId")), body.get("model").cloned());
        if account.is_empty() && Coerce::truthy(body.get("poolId")) {
            let (owner, name) = desk.row_target(&Coerce::text(body.get("poolId")), &Coerce::text(body.get("stepId")))?;
            account = owner;
            model = Some(json!(name));
        }
        let levels = desk.set_level(
            &account,
            model.as_ref(),
            body.get("windowSeconds"),
            body.get("pct"),
            &Coerce::text(body.get("level")),
        )?;
        Asked::send_with_board(app, h, Asked::ok_with(levels))
    }

    fn model_jobs(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let jobs = PoolDesk::of(app).set_jobs(&Coerce::text(body.get("accountId")), body.get("model"), body.get("jobs"))?;
        Asked::send_with_board(app, h, json!({"ok": true, "jobs": jobs}))
    }

    fn create(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let pool = PoolDesk::of(app).create(
            body.get("name"),
            body.get("accountId"),
            body.get("model"),
            body.get("target"),
            body.get("nameAfter"),
        )?;
        Asked::send_with_board(app, h, json!({"ok": true, "pool": pool}))
    }

    fn copy(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let pool = PoolDesk::of(app).copy(&Coerce::text(body.get("id")))?;
        Asked::send_with_board(app, h, json!({"ok": true, "pool": pool}))
    }

    /// Ends an edit of a pool made from what a page shows: the pool with the board after it, or the board the page should have read.
    fn send_pool(app: &App, h: &mut Exchange<'_>, edited: Result<Value, AppError>) -> Result<(), AppError> {
        match Asked::saved_or_stale(app, h, edited)? {
            Some(pool) => Asked::send_with_board(app, h, json!({"ok": true, "pool": pool})),
            None => Ok(()),
        }
    }

    fn save(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let supplied = body.get("pool").filter(|pool| Coerce::truthy(Some(*pool))).cloned().unwrap_or_else(|| json!({}));
        Self::send_pool(app, h, PoolDesk::of(app).save_pool(&supplied, body.get("revision")))
    }

    /// The board's reader: the name the operator gives for a part no pool's rows can take. The body keeps it under
    /// `EntryModels::READER_FIELD` — the same word the reading reads — so the page and the door cannot name it differently.
    fn board_reader(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let reader = PoolDesk::of(app).set_reader(&body)?;
        Asked::send_with_board(app, h, json!({"ok": true, "reader": reader}))
    }

    fn add_step(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let pool =
            PoolDesk::of(app).add_step(&Asked::said(&body, "poolId"), &Coerce::text(body.get("accountId")), body.get("model"))?;
        Asked::send_with_board(app, h, json!({"ok": true, "pool": pool}))
    }

    fn add_row(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let pool = PoolDesk::of(app).add_row(
            &Asked::said(&body, "poolId"),
            body.get("target"),
            body.get("nameAfter"),
            body.get("at"),
        )?;
        Asked::send_with_board(app, h, json!({"ok": true, "pool": pool}))
    }

    fn order(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let Some(order) = Asked::saved_or_stale(app, h, PoolDesk::of(app).order(body.get("ids"), body.get("was")))? else {
            return Ok(());
        };
        Asked::send_with_board(app, h, json!({"ok": true, "order": order}))
    }

    fn arrange(app: &App, h: &mut Exchange<'_>, _body: Value) -> Result<(), AppError> {
        let order = PoolDesk::of(app).arrange()?;
        Asked::send_with_board(app, h, json!({"ok": true, "order": order}))
    }

    fn connect_row(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let cabled = PoolDesk::of(app).connect_row(
            &Asked::said(&body, "poolId"),
            &Coerce::text(body.get("rowId")),
            body.get("target"),
            body.get("nameAfter"),
            body.get("revision"),
        );
        Self::send_pool(app, h, cabled)
    }

    fn add_model(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let models = PoolDesk::of(app).add_model(&Asked::said(&body, "accountId"), body.get("model"))?;
        Asked::send_with_board(app, h, json!({"ok": true, "models": models}))
    }

    fn remove_model(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let models = PoolDesk::of(app).remove_model(&Asked::said(&body, "accountId"), body.get("model"))?;
        Asked::send_with_board(app, h, json!({"ok": true, "models": models}))
    }

    fn remove_step(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let (pool, step) = (Asked::said(&body, "poolId"), Asked::said(&body, "stepId"));
        Self::send_pool(app, h, PoolDesk::of(app).remove_step(&pool, &step, body.get("revision")))
    }

    fn delete(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let done = PoolDesk::of(app).delete(&Coerce::text(body.get("id")), body.get("resolution"))?;
        Asked::send_with_board(app, h, Asked::ok_with(done))
    }

    fn provider_add(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let providers = ProviderDesk::of(app).add(&Coerce::text(body.get("kind")))?;
        Asked::send_with_board(app, h, json!({"ok": true, "providers": providers}))
    }

    fn provider_remove(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let providers = ProviderDesk::of(app).remove(&Coerce::text(body.get("kind")))?;
        Asked::send_with_board(app, h, json!({"ok": true, "providers": providers}))
    }

    fn move_seen(app: &App, h: &mut Exchange<'_>, _body: Value) -> Result<(), AppError> {
        let marked = EntryMove::of(app).seen();
        Asked::send_with_board(app, h, json!({"ok": true, "marked": marked}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{OneAnswer, TestApp, TestFolder};

    /// A door, and the request of it that a page makes from the board it was shown.
    type Door<'a> = (&'a str, &'a dyn Fn(&Value) -> Value);

    /// A pool of the board `topology`.
    fn std_of(topology: &Value) -> &Value {
        topology["pools"].as_array().unwrap().iter().find(|pool| pool["id"] == json!("std")).unwrap()
    }

    #[test]
    fn an_edit_made_from_an_older_board_is_answered_with_the_board_it_is_made_again_from() {
        let folder = TestFolder::new("pools-doors-stale");
        let app = TestApp::over(&folder.path, &[]);
        let row = |id: &str, model: &str| json!({"id": id, "accountId": "key", "model": model});
        let document = json!({
            "accounts": [{"id": "key", "type": "openai", "name": "Key", "baseUrl": "https://key.test/v1", "authMode": "apiKey"}],
            "pools": [{"id": "std", "name": "Std", "steps": [row("r1", "one"), row("r2", "two")]}, {"id": "eco", "name": "Eco", "steps": []}],
        });
        let path = &app.paths.cloud_providers_file;
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, document.to_string()).unwrap();
        let ask = |path: &str, body: Value| {
            let (_, door) = PoolRoutes::ROUTES.post.iter().find(|(name, _)| *name == path).unwrap();
            let (status, _, said) = OneAnswer::of(path, &[], |h| door(&app, h, body).unwrap());
            (status, serde_json::from_slice::<Value>(&said).unwrap())
        };
        let order = |topology: &Value| -> Vec<Value> {
            topology["pools"].as_array().unwrap().iter().map(|pool| pool["id"].clone()).collect()
        };
        let turned = |topology: &Value| order(topology).into_iter().rev().collect::<Vec<_>>();
        let hours = |from: &str| json!({"enabled": true, "windows": [{"days": [], "from": from, "to": "18:00"}]});
        let painted = |topology: &Value| topology["modelSchedules"]["models"]["acc:key/one"].clone();
        let edits: [Door<'_>; 5] = [
            ("/api/pools/save", &|seen| json!({"pool": {"id": "std", "name": "Std 2"}, "revision": std_of(seen)["revision"]})),
            (
                "/api/pools/connect-row",
                &|seen| json!({"poolId": "std", "rowId": "r1", "target": {"accountId": "key", "model": "four"}, "revision": std_of(seen)["revision"]}),
            ),
            ("/api/pools/remove-step", &|seen| json!({"poolId": "std", "stepId": "r2", "revision": std_of(seen)["revision"]})),
            ("/api/pools/order", &|seen| json!({"ids": turned(seen), "was": order(seen)})),
            ("/api/models/schedule", &|seen| json!({"model": "acc:key/one", "schedule": hours("09:00"), "was": painted(seen)})),
        ];
        for (at, (door, body)) in edits.into_iter().enumerate() {
            let old = Asked::board(&app).unwrap();
            // Another window meanwhile, with no version said, as a script says none.
            ask("/api/pools/save", json!({"pool": {"id": "std", "contextLength": 8192 + at}}));
            ask("/api/pools/order", json!({"ids": turned(&old)}));
            ask("/api/models/schedule", json!({"model": "acc:key/one", "schedule": hours(&format!("1{at}:00"))}));
            let (status, said) = ask(door, body(&old));
            assert_eq!((status, &said["stale"]), (409, &json!(true)), "{door}: {}", said["error"]);
            assert_eq!(
                std_of(&said["topology"])["contextLength"],
                json!(8192 + at),
                "{door}: the answer carries the board as it is"
            );
            let (status, said) = ask(door, body(&said["topology"]));
            assert_eq!((status, &said["ok"]), (200, &json!(true)), "{door}, made again from that board: {}", said["error"]);
        }
        let last = Asked::board(&app).unwrap();
        let rows: Vec<&Value> = std_of(&last)["steps"].as_array().unwrap().iter().map(|row| &row["model"]).collect();
        assert_eq!(
            (&std_of(&last)["name"], rows),
            (&json!("Std 2"), vec![&json!("four")]),
            "every edit made again is in the file"
        );
        assert_eq!(painted(&last)["windows"][0]["from"], json!("09:00"));
    }
}
