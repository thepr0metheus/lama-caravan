//! The engine ID chooses the command. Only constraints that words cannot express use roles.
use super::*;
use crate::common::verdict::Verdict;
use crate::domain::aliases::{AliasCommand, AliasRecord, BuildValue, Destination, PlacedValue};
use crate::domain::runner::LazyTable;
use crate::models::part_index::PartIndex;
use rules::{AliasRole, CudaCards};

impl Train<'_> {
    pub(super) fn layers(&self) -> Result<u32, AppError> {
        self.header
            .get("blockCount")
            .and_then(Value::as_u64)
            .filter(|n| (1..=u64::from(u32::MAX)).contains(n))
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| {
                AppError::with_status("model layer count is unknown", 409)
                    .said("trainUnknownLayers", std::iter::empty::<(&str, &str)>())
            })
    }

    fn offered(&self, alias: &AliasRecord, at: Destination, input: Option<&Value>) -> Result<PlacedValue, AppError> {
        let pattern = PlacedValue::pattern(alias, &self.id, at)?;
        let known = match self.values.get(&alias.id) {
            Some(BuildValue::Placed(p))
                if alias.role == Some(AliasRole::ExpertLayersInRam)
                    && at == Destination::Ram
                    && matches!(p.at, Destination::Card(_) | Destination::Layers) =>
            {
                None
            }
            Some(BuildValue::Placed(p)) => p.word.clone(),
            Some(BuildValue::Word(s)) => Some(s.clone()),
            _ => None,
        };
        let layers = pattern.iter().any(|w| w.contains("{layers}")).then(|| self.layers()).transpose()?;
        let word = if input.is_none() && known.is_none() && PlacedValue::constant(alias, pattern) {
            None
        } else if let Some(count) = layers
            && !pattern.iter().any(|w| w.contains("{v}"))
        {
            Some(count.to_string())
        } else if alias.role == Some(AliasRole::LazyMode) {
            Some(if at == Destination::Ram { "off" } else { "on" }.to_string())
        } else if alias.role == Some(AliasRole::ExpertLayersInRam) && matches!(at, Destination::Card(_)) {
            Some("0".into())
        } else {
            Some(match input {
                Some(value) => match BuildValue::read(value)? {
                    Some(BuildValue::Word(s)) => s,
                    _ => {
                        return Err(AppError::new(format!("{} needs a number, path or choice", alias.id))
                            .said("trainInput", [("alias", alias.name.as_str())]));
                    }
                },
                None => known.ok_or_else(|| {
                    AppError::new(format!("{} needs a value", alias.id)).said("trainNeedValue", [("alias", alias.name.as_str())])
                })?,
            })
        };
        let part = PlacedValue { at, word, layers };
        self.check_part(alias, &part)?;
        Ok(part)
    }

    pub(super) fn move_alias(&mut self, change: &Value) -> Result<(), AppError> {
        let id = Coerce::text(change.get("aliasId"));
        let alias = self
            .aliases
            .records
            .iter()
            .find(|a| a.id == id)
            .ok_or_else(|| AppError::new(format!("no alias {id}")).said("trainNoAlias", [("id", id.as_str())]))?;
        if (change.get("kind") == Some(&json!("part")) && alias.part.is_none())
            || (change.get("kind") == Some(&json!("file")) && alias.part.is_some())
        {
            return Err(AppError::new(format!("{id}: wrong alias kind")).said("trainKind", [("alias", alias.name.as_str())]));
        }
        let at = Destination::read(change)?;
        let part = self.offered(alias, at, change.get("value"))?;
        if let Some(input) = change.get("value")
            && BuildValue::read(input)? != part.word.clone().map(BuildValue::Word)
        {
            return Err(AppError::new(format!("{id}: value conflicts with the place command"))
                .said("trainConflict", [("alias", alias.name.as_str())]));
        }
        if alias.role == Some(AliasRole::ExpertLayersInRam) {
            self.set_role(AliasRole::AllExpertsInRam, None)?;
            if at == Destination::Ram {
                self.fields.put(Field::FIT, json!("0"));
            }
        }
        let value = BuildValue::Placed(part);
        self.changes.push(json!({"aliasId":id,"to":value.json()}));
        self.values.put(&id, value);
        Ok(())
    }

    /// Keep the return to the layers placed even on CPU or a pair. Its dictionary
    /// priority and EXTRA_ARGS checks must survive a save and a repeated start.
    pub(super) fn follow_layers(&mut self, cards: &[u32]) -> Result<(), AppError> {
        if self.is_pack() || cards == self.model_cards() {
            return Ok(());
        }
        let Some(alias) = self.aliases.roles.holder(AliasRole::ExpertLayersInRam) else { return Ok(()) };
        let Some(BuildValue::Placed(part)) = self.values.get(&alias.id) else { return Ok(()) };
        if !matches!(part.at, Destination::Card(_) | Destination::Layers) || part.word.as_deref() != Some("0") {
            return Ok(());
        }
        let pattern = PlacedValue::pattern(alias, &self.id, part.at)?;
        if pattern.iter().any(|word| word.contains("{card}")) {
            return Ok(());
        }
        let at = if let [n] = cards {
            Destination::Card(*n)
        } else {
            let line = part.render(alias, &self.id, &CudaCards::of(self.fields.as_map()))?;
            let base = alias.commands.get(&self.id).and_then(|cmd| cmd.render_words(&json!("0")).ok());
            if base.as_ref() != Some(&line) {
                return Ok(());
            }
            Destination::Layers
        };
        self.values.put(&alias.id, BuildValue::Placed(PlacedValue { at, ..part.clone() }));
        Ok(())
    }

    fn check_part(&self, alias: &AliasRecord, part: &PlacedValue) -> Result<(), AppError> {
        let pattern = PlacedValue::pattern(alias, &self.id, part.at)?;
        if alias.part.is_none() {
            PartIndex::safe(
                &self.app.models_dir(),
                part.word
                    .as_deref()
                    .ok_or_else(|| AppError::new("file needs a path").said("trainPath", std::iter::empty::<(&str, &str)>()))?,
            )?;
        }
        if let Some(command) = alias.commands.get(&self.id) {
            let flags = command.declared_flags();
            self.unled(&flags.iter().map(String::as_str).collect::<Vec<_>>())?;
        }
        if let Destination::Card(card) = part.at {
            self.available(card)?;
        }
        if pattern.iter().any(|w| w.contains("{layers}")).then(|| self.layers()).transpose()? != part.layers {
            return Err(AppError::with_status(format!("{} no longer matches the model layer count", alias.id), 409)
                .said("trainChangedLayers", [("alias", alias.name.as_str())]));
        }
        if part.layers.is_some_and(|n| !pattern.iter().any(|w| w.contains("{v}")) && Some(n.to_string()) != part.word) {
            return Err(AppError::new(format!("{}: value differs from the model layer count", alias.id))
                .said("trainChangedLayers", [("alias", alias.name.as_str())]));
        }
        let rendered = part.render(alias, &self.id, &CudaCards::of(self.fields.as_map()))?;
        match alias.role {
            Some(AliasRole::LazyMode) => {
                self.unled(&["--load-mode", "--no-mmap", "--mmap"])?;
                let weighed = CellRamPlan::weighed_config(self.app, &self.fields, &self.found, self.host.as_ref());
                let row = self.app.runners.for_config(&weighed).row();
                LazyTable::check(row, &self.fields, &self.header, part.at == Destination::Ssd)?;
                LazyTable::check(row, &weighed, &self.header, part.at == Destination::Ssd)?;
            }
            Some(AliasRole::ExpertLayersInRam) => {
                self.unled(&["--cpu-moe", "-cmoe", "-ncmoe", "--n-cpu-moe", "--fit", "-fit"])?;
                Self::expert_count(alias, part, &rendered)?;
                if let Destination::Card(card) = part.at
                    && (!self.model_cards().contains(&card) || part.word.as_deref() != Some("0"))
                {
                    return Err(AppError::with_status(format!("{} needs its layers on GPU {card}", alias.id), 409)
                        .said("trainPartGpu", [("alias", alias.name.clone()), ("card", card.to_string())]));
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn expert_count(alias: &AliasRecord, part: &PlacedValue, rendered: &[String]) -> Result<(), AppError> {
        let count = part.word.as_deref().and_then(|s| s.parse::<u32>().ok());
        if part.at == Destination::Ram && !count.is_some_and(|n| n > 0) {
            return Err(AppError::new(format!("{} needs a positive number of expert layers in RAM", alias.id))
                .said("trainPositive", [("alias", alias.name.as_str())]));
        }
        for (i, word) in rendered.iter().enumerate() {
            let (flag, joined) = word.split_once('=').map_or((word.as_str(), None), |(f, v)| (f, Some(v)));
            if matches!(flag, "--n-cpu-moe" | "-ncmoe") {
                let actual = joined.or_else(|| rendered.get(i + 1).map(String::as_str)).and_then(|v| v.parse::<u32>().ok());
                if actual.is_none() || actual != count {
                    return Err(AppError::new(format!("{}: expert layer count conflicts with {flag}", alias.id))
                        .said("trainFlag", [("alias", alias.name.as_str()), ("flag", flag)]));
                }
            }
        }
        Ok(())
    }

    pub(super) fn check_parts(&self) -> Result<(), AppError> {
        for alias in &self.aliases.records {
            if let Some(BuildValue::Placed(part)) = self.values.get(&alias.id) {
                if alias.role == Some(AliasRole::ExpertLayersInRam)
                    && self.aliases.roles.words_of(&self.values, &self.id).word(AliasRole::AllExpertsInRam) == Some("true")
                {
                    return Err(AppError::with_status(format!("{} conflicts with all-experts-in-ram", alias.id), 409)
                        .said("trainAll", [("alias", alias.name.as_str())]));
                }
                if alias.role == Some(AliasRole::ExpertLayersInRam)
                    && part.at == Destination::Ram
                    && self.fields.word(Field::FIT) != "0"
                {
                    return Err(AppError::with_status(format!("{} in RAM requires --fit off", alias.id), 409)
                        .said("trainFit", [("alias", alias.name.as_str())]));
                }
                self.check_part(alias, part)?;
            }
        }
        Ok(())
    }

    fn lane(&self, alias: &AliasRecord, at: Destination) -> Value {
        let example = alias.template.sample_word(alias.commands.get(&self.id).and_then(AliasCommand::choices));
        let constant = PlacedValue::pattern(alias, &self.id, at).is_ok_and(|words| PlacedValue::constant(alias, words));
        let sample = (!constant && self.values.get(&alias.id).is_none()).then(|| json!(example));
        let result = self.offered(alias, at, sample.as_ref()).and_then(|p| {
            let mut proposed = self.values.clone();
            proposed.put(&alias.id, BuildValue::Placed(p));
            proposed.check(&self.aliases.records, &self.id)
        });
        let mut lane = Verdict::of(&result);
        if let Ok(words) = PlacedValue::pattern(alias, &self.id, at) {
            lane.insert("takesValue".into(), json!(words.iter().any(|w| w.contains("{v}"))));
        }
        if let Value::Object(place) = at.json() {
            lane.extend(place);
        }
        Value::Object(lane)
    }

    fn now(&self, alias: &AliasRecord, old: &[Value], index: Option<&PartIndex>) -> Value {
        if alias.role == Some(AliasRole::ExpertLayersInRam)
            && let Some(part) = &alias.part
        {
            let layers = crate::domain::runner::LlamaLayers::of(
                &self.fields,
                &self.aliases.roles.words_of(&self.values, &self.id),
                &self.header,
            );
            if layers.typed() {
                let Some(index) = index else { return Value::Null };
                let total = index.union(&[part]).get("bytes").and_then(Value::as_u64);
                let ram = index.selection(&[(part, Some(&layers))]).get("bytes").and_then(Value::as_u64);
                return match (total, ram, self.model_cards().as_slice()) {
                    (Some(_), _, []) => Destination::Ram.json(),
                    (Some(bytes), Some(held), _) if bytes > 0 && held == bytes => Destination::Ram.json(),
                    (Some(bytes), Some(0), [card]) if bytes > 0 => Destination::Card(*card).json(),
                    _ => Value::Null,
                };
            }
        }
        if let Some(BuildValue::Placed(p)) = self.values.get(&alias.id) {
            if p.at == Destination::Layers {
                return match self.model_cards().as_slice() {
                    [] => Destination::Ram.json(),
                    [n] => Destination::Card(*n).json(),
                    _ => Value::Null,
                };
            }
            return p.at.json();
        }
        if alias.role == Some(AliasRole::ExpertsInRamGib) && self.values.get(&alias.id).is_some() {
            return Destination::Ram.json();
        }
        let Some(role) = alias.role else { return Value::Null };
        let now = old.iter().find(|p| p.get("role").and_then(Value::as_str) == Some(role.id())).and_then(|p| p.get("now"));
        if now.and_then(|n| n.get("place")) == Some(&json!("disk")) {
            return Destination::Ssd.json();
        }
        now.cloned().unwrap_or(Value::Null)
    }

    pub(super) fn advice(now: &Value, lanes: &[Value], fit: &Value) -> Option<Value> {
        let number = |name: &str| fit.get(name)?.as_i64();
        let accepts =
            |place: &str| lanes.iter().any(|l| l.get("place") == Some(&json!(place)) && l.get("may") == Some(&json!(true)));
        if now.get("place")? != "ram" || fit.get("said")? != "above" || !accepts("ram") || !accepts("ssd") {
            return None;
        }
        let short = number("needMiB")? + number("roomMiB")? - number("boundMiB")?;
        Some(json!({"place":"ssd","card":null,"why":"ramShort","params":{"shortMiB":short}}))
    }

    pub(super) fn describes(&self, alias: &AliasRecord) -> bool {
        alias.commands.contains_key(&self.id)
            && (alias.part.is_some() || matches!(self.values.get(&alias.id), Some(BuildValue::Placed(_))))
    }

    pub(super) fn parts(&self, rows: &mut Vec<Value>, result: Option<&mut Value>) -> Result<memory::Load, AppError> {
        let aliases: Vec<_> = self.aliases.records.iter().filter(|a| self.describes(a)).collect();
        let rel = self.fields.word(Field::MODEL_FILE);
        let index = aliases.iter().any(|a| a.part.is_some()).then(|| PartIndex::for_plan(self.app, &rel)).flatten();
        let old = rows.clone();
        for alias in &aliases {
            let size = match (&alias.part, self.values.get(&alias.id)) {
                (Some(part), _) => index.as_ref().map_or(Value::Null, |i| i.union(&[part])),
                (None, Some(BuildValue::Placed(file))) => {
                    json!({"bytes":file.word.as_deref().and_then(|rel| self.file_bytes(rel))})
                }
                _ => continue,
            };
            let now = self.now(alias, &old, index.as_deref());
            if result.is_none() {
                rows.push(json!({"aliasId":alias.id,"bytes":size.get("bytes"),"now":now}));
                continue;
            }
            let lanes: Vec<_> = self
                .machine
                .iter()
                .copied()
                .map(Destination::Card)
                .chain([Destination::Ram, Destination::Ssd])
                .map(|at| self.lane(alias, at))
                .collect();
            if let Some(role) = alias.role {
                rows.retain(|row| row.get("role").and_then(Value::as_str) != Some(role.id()));
            }
            let kind = if alias.part.is_some() { "part" } else { "file" };
            rows.push(json!({"kind":kind,"aliasId":alias.id,"name":alias.name,"part":alias.part.as_ref().map(|p| p.json()),
                "pieces":size.get("pieces"),"bytes":size.get("bytes"),"now":now,"places":lanes}));
        }
        for (kind, field) in [("projector", Field::MMPROJ_FILE), ("draft", Field::SPEC_DRAFT_MODEL_FILE)] {
            if let Some(at) = self.companion(kind) {
                rows.retain(|r| r.get("fileField").and_then(Value::as_str) != Some(field.name()));
                rows.push(json!({"kind":kind,"fileField":field.name(),"bytes":self.bytes(field),"now":at.json()}));
            }
        }
        self.memory(result, rows, index.as_deref(), &aliases)
    }
}
