//! A part belongs to its alias. Both file formats supply full names to the same literal matcher.
use super::AliasTemplate;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// A full name with zero or more '*' wildcards. No regular expressions or path semantics.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PartMask(String);

impl PartMask {
    pub(crate) fn of(mask: &str) -> Self {
        Self(mask.to_string())
    }

    pub(crate) fn matches(&self, name: &str) -> bool {
        let Some((first, rest)) = self.0.split_once('*') else { return self.0 == name };
        let mut pieces = rest.rsplitn(2, '*');
        let Some(tail) = pieces.next() else { return false };
        let Some(mut middle) = name.strip_prefix(first).and_then(|s| s.strip_suffix(tail)) else { return false };
        if let Some(inner) = pieces.next() {
            for piece in inner.split('*').filter(|s| !s.is_empty()) {
                let Some((_, remaining)) = middle.split_once(piece) else { return false };
                middle = remaining;
            }
        }
        true
    }
}

/// A selection of tensors or pack sections, independent of the engines and cards using it.
#[derive(Clone, Debug, PartialEq)]
pub struct AliasPart {
    masks: Vec<PartMask>,
    gib: bool,
}

impl AliasPart {
    /// An omitted part leaves every existing command rule unchanged.
    pub fn read(raw: Option<&Value>, template: &AliasTemplate) -> Result<Option<Self>, AppError> {
        let Some(raw) = raw else { return Ok(None) };
        if !matches!(template, AliasTemplate::Number { .. } | AliasTemplate::List) {
            return Err(AppError::new("part requires a number or list template")
                .said("paramsPartType", std::iter::empty::<(&str, &str)>()));
        }
        let obj = raw.as_object().filter(|o| o.keys().all(|k| matches!(k.as_str(), "masks" | "unit"))).ok_or_else(|| {
            AppError::new("part takes masks and optional unit").said("paramsPartShape", std::iter::empty::<(&str, &str)>())
        })?;
        let gib = match obj.get("unit") {
            None => false,
            Some(value) if value == "ГиБ" && matches!(template, AliasTemplate::Number { .. }) => true,
            _ => {
                return Err(AppError::new("part.unit requires ГиБ and a number template")
                    .said("paramsPartUnit", std::iter::empty::<(&str, &str)>()));
            }
        };
        if gib
            && let AliasTemplate::Number { unit: Some(unit), .. } = template
            && !matches!(unit.as_str(), "ГиБ" | "GiB")
        {
            return Err(AppError::new("template.unit must agree with part.unit (ГиБ or GiB)")
                .said("paramsPartMismatch", [("unit", unit.as_str())]));
        }
        let items = obj.get("masks").and_then(Value::as_array).filter(|a| (1..=32).contains(&a.len())).ok_or_else(|| {
            AppError::new("part.masks requires 1–32 names").said("paramsPartMasks", std::iter::empty::<(&str, &str)>())
        })?;
        let mut masks = Vec::new();
        for item in items {
            let mask = item
                .as_str()
                .filter(|s| !s.trim().is_empty() && s.chars().count() <= 256 && !s.chars().any(char::is_control))
                .ok_or_else(|| {
                    AppError::new("part.masks requires nonblank names of up to 256 characters")
                        .said("paramsPartMask", std::iter::empty::<(&str, &str)>())
                })?;
            masks.push(PartMask::of(mask));
        }
        Ok(Some(Self { masks, gib }))
    }

    /// A budget needs a number even for a constant alternative.
    pub(crate) fn has_unit(&self) -> bool {
        self.gib
    }

    /// Stored form, including the unit only if given.
    pub fn json(&self) -> Value {
        let mut out = json!({"masks": self.masks.iter().map(|m| &m.0).collect::<Vec<_>>()});
        if self.gib {
            Coerce::put(&mut out, "unit", json!("ГиБ"));
        }
        out
    }

    /// A piece belongs once even if several masks name it.
    pub fn includes(&self, name: &str) -> bool {
        self.masks.iter().any(|mask| mask.matches(name))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_mask_matches_the_whole_name_and_only_star_is_special() {
        for (mask, name, yes) in [
            ("experts", "mtp/experts", false),
            ("experts", "Experts", false),
            ("*experts", "mtp/experts", true),
            ("ab*bc", "abc", false),
            ("a**b*c*", "abcc", true),
            ("a*b*c", "acb", false),
            ("a.*[x]?", "a.λ[x]?", true),
            ("a.*[x]?", "abxc", false),
            ("*", "a", true),
        ] {
            assert_eq!(PartMask(mask.into()).matches(name), yes, "{mask} {name}");
        }
    }
}
