//! The bindings /params holds for one engine, as the agent that installed it and the operator read them (#296, #390): each alias whose
//! carriers name the engine, told as the dictionary's search tells a binding, and for an argument binding
//! the evidence of the machine's help, by the same rule a save is held to (`ParamEngine::evidence`). A binding whose evidence is not `observed` needs a check; one the package's own fields carry
//! does not.

use super::ParamAgent;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

impl ParamAgent<'_> {
    /// The bindings of engine `engine_id` the reader may read — `readable` says so of an alias's group —, the evidence of each argument
    /// binding on the machine `host_id`, and how many bindings stand in groups it may not read: they are counted, not shown.
    pub fn bindings_of(
        &self,
        engine_id: &str,
        host_id: &str,
        readable: impl Fn(&str) -> bool,
    ) -> Result<(Vec<Value>, usize), AppError> {
        let engine = self.engine(engine_id, Some(host_id))?;
        let mut rows = Vec::new();
        let mut outside = 0;
        for alias in &self.aliases {
            let carrier = Self::carrier(alias, engine_id);
            if !carrier.is_object() {
                continue;
            }
            if !readable(&Coerce::text(alias.get("group"))) {
                outside += 1;
                continue;
            }
            let mut binding = Self::binding(carrier);
            let flag = carrier["args"].as_array().and_then(|args| args.first()).and_then(Value::as_str);
            let evidence = match flag {
                Some(_) if carrier["documentedOnly"] == true => Value::Null,
                Some(flag) => engine.evidence(flag),
                None => Value::Null,
            };
            Coerce::put(&mut binding, "aliasId", alias["id"].clone());
            Coerce::put(&mut binding, "group", alias["group"].clone());
            Coerce::put(&mut binding, "evidence", evidence);
            let needs_check = Self::needs_check(&binding);
            Coerce::put(&mut binding, "needsCheck", json!(needs_check));
            rows.push(binding);
        }
        Ok((rows, outside))
    }

    /// Whether a binding needs a check: an argument binding the machine's help has not shown — not known to be taken by the build that runs
    /// there. A binding the package's fields carry, or one kept as documentation only, needs none.
    fn needs_check(binding: &Value) -> bool {
        let evidence = binding.get("evidence").filter(|evidence| evidence.is_object());
        evidence.is_some_and(|evidence| evidence.get("status").and_then(Value::as_str) != Some("observed"))
    }
}
