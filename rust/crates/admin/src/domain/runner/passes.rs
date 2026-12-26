//! Evidence of repeated layers in a launch. Package runners can use either common syntax.
use crate::config::shell::ShellSplit;

pub(crate) struct LayerPasses;

impl LayerPasses {
    pub(super) const VARIABLE: &'static [u32] = &[2, 3, 4, 5, 6];
    const COMMON: &'static [u32] = &[2, 3, 4];
    const FLAG: &'static str = "--loop-passes";
    const COUNT: &'static str = ".loop.count=";

    pub(crate) fn normalized(n: u32) -> u32 {
        if n == 1 { 0 } else { n }
    }

    pub(crate) fn explicit(line: &str) -> bool {
        !Self::choices(line).is_empty()
    }

    fn has_flag(words: &[String]) -> bool {
        words.iter().any(|arg| arg.split('=').next() == Some(Self::FLAG))
    }

    pub(super) fn choices(line: &str) -> &'static [u32] {
        let Ok(words) = ShellSplit::split(line) else { return &[] };
        if words.iter().any(|arg| arg.contains(Self::COUNT)) {
            Self::VARIABLE
        } else if Self::has_flag(&words) {
            Self::COMMON
        } else {
            &[]
        }
    }

    /// A runner with an on/off switch supplies its flag and the configured value. The last explicit count wins.
    pub(super) fn read(line: &str, switch: Option<(&str, &str)>) -> Option<u32> {
        let args = ShellSplit::split(line).ok()?;
        let mut words = args.iter().map(String::as_str);
        let mut count = None;
        while let Some(word) = words.next() {
            let value = if word == Self::FLAG {
                words.next()?
            } else if let Some(value) = word.strip_prefix(Self::FLAG).and_then(|v| v.strip_prefix('=')) {
                value
            } else if let Some((_, v)) = word.split_once(Self::COUNT) {
                v.strip_prefix("int:")?
            } else if switch.is_some_and(|(flag, _)| flag == word) {
                count = Some(Self::toggle(words.next()?)?);
                continue;
            } else {
                continue;
            };
            count = Some(value.trim_matches(['\'', '"']).parse().ok()?);
        }
        count.or_else(|| switch.map_or(Some(0), |(_, setting)| Self::toggle(setting))).map(Self::normalized)
    }

    fn toggle(setting: &str) -> Option<u32> {
        match setting.to_ascii_lowercase().as_str() {
            "1" | "on" | "true" => Some(2),
            "0" | "off" | "false" | "" => Some(0),
            _ => None,
        }
    }
}

/// A declared or observed command-line flag applies to this engine ID, not to every engine
/// of its kind. A metadata override, in contrast, only names a model.
pub(crate) struct PassEngines(std::collections::HashSet<String>);

impl PassEngines {
    pub(crate) fn from_aliases(aliases: &[crate::domain::aliases::AliasRecord]) -> Self {
        let ids = aliases
            .iter()
            .flat_map(|a| &a.commands)
            .filter(|(_, command)| command.declared_flags().iter().any(|flag| flag == LayerPasses::FLAG))
            .map(|(id, _)| id.clone())
            .collect();
        Self(ids)
    }

    pub(crate) fn observe(&mut self, engine: Option<&str>, line: &str) {
        if let Some(id) = engine
            && ShellSplit::split(line).is_ok_and(|words| LayerPasses::has_flag(&words))
        {
            self.0.insert(id.to_owned());
        }
    }

    pub(crate) fn choices(&self, engine: &str) -> Option<&'static [u32]> {
        self.0.contains(engine).then_some(LayerPasses::COMMON)
    }
}
