//! The board stopped drawing routing rules in October 2026. Old settings can still bring them back (#774).

use crate::app::App;
use crate::store::proxies::ProxyStore;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// The same removal on a settings import and on the first start over an old file.
pub struct RoutingRetired;

impl RoutingRetired {
    /// Remove only the obsolete fields. Older release files may still use the previous name for routers.
    pub fn retire(payload: &mut Value) -> usize {
        let mut count = 0;
        for list in ["routers", "switchboards"] {
            for router in payload.get_mut(list).and_then(Value::as_array_mut).into_iter().flatten() {
                let mut changed = false;
                for field in ["rules", "graph", "inputs"] {
                    changed |= Coerce::take(router, field).is_some();
                }
                count += usize::from(changed);
            }
        }
        count
    }

    /// One line for the startup journal when a previous release left rules behind.
    pub fn line(count: &Value) -> String {
        format!("proxies: removed obsolete routing rules from {count} router(s)")
    }

    /// Take the file's writing turn without normalizing outputs: earlier formats still need their own repairs.
    pub fn migrate(app: &App) -> Result<Option<Value>, AppError> {
        app.proxies.file().change(|held| {
            let Some(held) = held else { return Ok((None, None)) };
            let mut payload = held.document.clone();
            let count = Self::retire(&mut payload);
            if count == 0 {
                return Ok((None, None));
            }
            Ok((Some(ProxyStore::text_of(&payload)), Some(json!(count))))
        })
    }
}
