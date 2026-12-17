//! The fields of one object of a trial's plan or verdict, read strictly and refused by their place: `trial.start.healthPath: required`.

use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// One object and its place.
pub(super) struct TrialFields<'a> {
    at: String,
    map: &'a Map<String, Value>,
}

impl<'a> TrialFields<'a> {
    pub(super) fn of(at: &str, said: &'a Value) -> Result<Self, String> {
        let map = said.as_object().ok_or_else(|| format!("{at}: an object"))?;
        Ok(Self { at: at.to_string(), map })
    }

    /// Where `name` stands, as a refusal names it: `trial.cpuOnly`.
    pub(super) fn place(&self, name: &str) -> String {
        format!("{}.{name}", self.at)
    }

    /// Refuses a field not among `known`.
    pub(super) fn only(&self, known: &[&str]) -> Result<(), String> {
        match self.map.keys().find(|name| !known.contains(&name.as_str())) {
            Some(stray) => Err(format!("{}: a field the trial does not know", self.place(stray))),
            None => Ok(()),
        }
    }

    /// The object under `name`, required.
    pub(super) fn table(&self, name: &str) -> Result<TrialFields<'a>, String> {
        let said = self.map.get(name).ok_or_else(|| format!("{}: required", self.place(name)))?;
        TrialFields::of(&self.place(name), said)
    }

    /// The object under `name`; none where it is not said or is null.
    pub(super) fn optional_table(&self, name: &str) -> Result<Option<TrialFields<'a>>, String> {
        match self.map.get(name).filter(|said| !said.is_null()) {
            Some(said) => Ok(Some(TrialFields::of(&self.place(name), said)?)),
            None => Ok(None),
        }
    }

    /// The object under `name` whole, as it was said: its fields are another rule's to read; none where it is not said or is null.
    pub(super) fn optional_object(&self, name: &str) -> Result<Option<Map<String, Value>>, String> {
        match self.map.get(name).filter(|said| !said.is_null()) {
            None => Ok(None),
            Some(Value::Object(map)) => Ok(Some(map.clone())),
            Some(_) => Err(format!("{}: an object", self.place(name))),
        }
    }

    /// One line of words, required and not empty.
    pub(super) fn text(&self, name: &str) -> Result<String, String> {
        self.optional_text(name)?.ok_or_else(|| format!("{}: required", self.place(name)))
    }

    /// One line of words; none where it is not said or is null. Said, it is not empty and holds no control letter but a tab.
    pub(super) fn optional_text(&self, name: &str) -> Result<Option<String>, String> {
        match self.map.get(name).filter(|said| !said.is_null()) {
            None => Ok(None),
            Some(Value::String(text))
                if !text.trim().is_empty() && !text.chars().any(|letter| letter.is_control() && letter != '\t') =>
            {
                Ok(Some(text.clone()))
            }
            Some(_) => Err(format!("{}: one line of words", self.place(name))),
        }
    }

    /// Words of any length, the empty one too: an answer that said nothing, a line of a log.
    pub(super) fn words_or_empty(&self, name: &str) -> Result<String, String> {
        match self.map.get(name) {
            Some(Value::String(text)) => Ok(text.clone()),
            None => Ok(String::new()),
            Some(_) => Err(format!("{}: words", self.place(name))),
        }
    }

    /// A whole number at or above 0; none where it is not said or is null.
    pub(super) fn optional_count(&self, name: &str) -> Result<Option<i64>, String> {
        match self.map.get(name).filter(|said| !said.is_null()) {
            None => Ok(None),
            Some(said) => {
                said.as_i64().filter(|count| *count >= 0).map(Some).ok_or_else(|| format!("{}: a count", self.place(name)))
            }
        }
    }

    /// A whole number at or above 0, required.
    pub(super) fn count(&self, name: &str) -> Result<i64, String> {
        self.optional_count(name)?.ok_or_else(|| format!("{}: required", self.place(name)))
    }

    /// A number of seconds at or above 0; none where it is not said or is null.
    pub(super) fn optional_duration(&self, name: &str) -> Result<Option<f64>, String> {
        match self.map.get(name).filter(|said| !said.is_null()) {
            None => Ok(None),
            Some(said) => said
                .as_f64()
                .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
                .map(Some)
                .ok_or_else(|| format!("{}: seconds", self.place(name))),
        }
    }

    /// A wait, in whole seconds: at least one and at most `most`.
    pub(super) fn seconds(&self, name: &str, most: u64) -> Result<u64, String> {
        let said = self.map.get(name).ok_or_else(|| format!("{}: required", self.place(name)))?;
        said.as_u64()
            .filter(|seconds| (1..=most).contains(seconds))
            .ok_or_else(|| format!("{}: 1 to {most} seconds", self.place(name)))
    }

    /// Yes or no, required.
    pub(super) fn flag(&self, name: &str) -> Result<bool, String> {
        self.optional_flag(name)?.ok_or_else(|| format!("{}: true or false", self.place(name)))
    }

    /// Yes or no; none where it is not said or is null.
    pub(super) fn optional_flag(&self, name: &str) -> Result<Option<bool>, String> {
        match self.map.get(name).filter(|said| !said.is_null()) {
            None => Ok(None),
            Some(said) => said.as_bool().map(Some).ok_or_else(|| format!("{}: true or false", self.place(name))),
        }
    }

    /// A list of words, each one line; none said is an empty list.
    pub(super) fn words(&self, name: &str) -> Result<Vec<String>, String> {
        let Some(said) = self.map.get(name) else {
            return Ok(Vec::new());
        };
        let list = said.as_array().ok_or_else(|| format!("{}: a list of words", self.place(name)))?;
        list.iter()
            .map(|item| item.as_str().map(str::to_string).ok_or_else(|| format!("{}: a list of words", self.place(name))))
            .collect()
    }

    /// A list of objects; none said is an empty list.
    pub(super) fn objects(&self, name: &str) -> Result<Vec<TrialFields<'a>>, String> {
        let Some(said) = self.map.get(name) else {
            return Ok(Vec::new());
        };
        let list = said.as_array().ok_or_else(|| format!("{}: a list", self.place(name)))?;
        list.iter().enumerate().map(|(at, item)| TrialFields::of(&format!("{}[{at}]", self.place(name)), item)).collect()
    }

    /// A list of objects; none where it is not said or is null — what was not weighed, which is no empty list.
    pub(super) fn optional_table_list(&self, name: &str) -> Result<Option<Vec<TrialFields<'a>>>, String> {
        match self.map.get(name).filter(|said| !said.is_null()) {
            None => Ok(None),
            Some(_) => self.objects(name).map(Some),
        }
    }

    /// Names to words: an environment.
    pub(super) fn words_by_name(&self, name: &str) -> Result<BTreeMap<String, String>, String> {
        let Some(said) = self.map.get(name) else {
            return Ok(BTreeMap::new());
        };
        let table = said.as_object().ok_or_else(|| format!("{}: names to words", self.place(name)))?;
        table
            .iter()
            .map(|(key, value)| {
                let word = value.as_str().ok_or_else(|| format!("{}.{key}: words", self.place(name)))?;
                Ok((key.clone(), word.to_string()))
            })
            .collect()
    }

    /// Names to objects, kept as they were said: the hints of the model files.
    pub(super) fn objects_by_name(&self, name: &str) -> Result<Map<String, Value>, String> {
        let Some(said) = self.map.get(name) else {
            return Ok(Map::new());
        };
        let table = said.as_object().ok_or_else(|| format!("{}: names to objects", self.place(name)))?;
        match table.iter().find(|(_, value)| !value.is_object()) {
            Some((key, _)) => Err(format!("{}.{key}: an object", self.place(name))),
            None => Ok(table.clone()),
        }
    }
}
