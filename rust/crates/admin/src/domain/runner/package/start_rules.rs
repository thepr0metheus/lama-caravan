//! What only the program holds a package's start line to (`[start]`, docs/engine-packages.md, #397), past the format's shape. The head
//! is one command, its first word the command itself, and it takes the caravan's port. Every hole is one the caravan fills or a config
//! field the package names itself. A hole that may have no value (`{name}`, `{extra}`) stands in a group, which leaves the line with it,
//! and the operator's words stand once, as words of their own. A group's `unless` is said of its one field, its `when` of a switch. A rule
//! for `{model}` stands only beside one, and no word or variable names the address that is every address. The commands of a build's
//! aliases (`{commands}`, #651 step 3) stand in the head alone, a word of their own, once, and that line names no field the package's
//! meanings carry nor stands on a switch: the aliases say those. Beside such a head the line of a build still on its fields
//! (`[start.fields_line]`) is a line of its own by the same rules: it takes no commands, and takes the operator's words where the line
//! of values does. How a text reads — holes, quotes, operators — is start_text.rs's.

use super::start_text::{CaravanHole, Hole, StartText};
use super::{PackageRefusal, Why};
use std::net::IpAddr;
use toml::{Table, Value as Toml};

/// Where a text stands in the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stand {
    /// The head, which always stands.
    Head,
    /// A word of a group, which stands only where each of its holes has a value.
    Group,
    /// The value of a variable of the start's environment.
    Env,
}

/// One package's start line, with the config fields the package names at hand.
pub(super) struct StartRules<'a> {
    start: &'a Table,
    /// The config fields the package names itself: its model's field and files, its meanings' fields, its page's field.
    own: Vec<&'a str>,
    /// Conditions of optional groups.
    switches: Vec<&'a str>,
}

impl<'a> StartRules<'a> {
    /// The operator's words.
    const EXTRA: Hole<'static> = Hole::Caravan(CaravanHole::Extra);
    /// The commands of a build's aliases.
    const COMMANDS: Hole<'static> = Hole::Caravan(CaravanHole::Commands);

    /// Settings of the active line. The comparison line is checked separately.
    pub(super) fn of(doc: &'a Table) -> Option<Self> {
        let start = doc.get("start")?.as_table()?;
        let switches = Self::words(Some(start), "switches");
        let mut own = Self::reserved(doc);
        own.extend(Self::words(Some(start), "fields"));
        Some(Self { start, own, switches })
    }

    /// Fields declared independently of the command: both start-line holes and package help use these declarations.
    pub(super) fn reserved(doc: &'a Table) -> Vec<&'a str> {
        let section = |name: &str| doc.get(name).and_then(Toml::as_table);
        let models = section("models");
        let mut fields: Vec<&str> = Self::text(models, "model_field").into_iter().collect();
        fields.extend(Self::words(models, "model_files"));
        fields.extend(Self::text(section("page"), "field"));
        fields.extend(Self::text(section("devices"), "cards_field"));
        fields
    }

    pub(super) fn declared_fields(doc: &'a Table) -> Vec<&'a str> {
        let mut fields = Self::reserved(doc);
        for key in ["fields", "switches"] {
            fields.extend(Self::words(doc.get("start").and_then(Toml::as_table), key));
        }
        fields
    }

    fn text(table: Option<&'a Table>, name: &str) -> Option<&'a str> {
        table.and_then(|table| table.get(name)).and_then(Toml::as_str)
    }

    fn words(table: Option<&'a Table>, name: &str) -> Vec<&'a str> {
        table.and_then(|table| table.get(name)).and_then(Toml::as_array).into_iter().flatten().filter_map(Toml::as_str).collect()
    }

    /// Each rule in turn; the first one broken refuses the package, at its place.
    pub(super) fn run(&self) -> Result<(), PackageRefusal> {
        let mut line = self.head(self.start, "start", true)?;
        let values = line.contains(&Self::COMMANDS);
        line.extend(self.groups(self.start, "start", values)?);
        line.extend(self.env(values)?);
        line.extend(self.fields_line(values, line.contains(&Self::EXTRA))?);
        if self.start.contains_key("folder_rule") && !line.contains(&Hole::Caravan(CaravanHole::Model)) {
            return Err(PackageRefusal::at(
                "start.folder_rule",
                Why::Start,
                "the rule says what {model} is, and the line has no {model}",
            ));
        }
        Ok(())
    }

    /// The head of the line at `line` (`start`, `start.fields_line`): one command, which takes the caravan's port; where `takes_commands`,
    /// the commands of a build's aliases once, a word of their own, and nowhere else — and beside them no field its aliases say.
    fn head(&self, table: &'a Table, line: &str, takes_commands: bool) -> Result<Vec<Hole<'a>>, PackageRefusal> {
        let at = format!("{line}.command");
        let command = Self::text(Some(table), "command").ok_or_else(|| PackageRefusal::at(&at, Why::Required, ""))?;
        let refuse = |why: String| PackageRefusal::at(&at, Why::Start, why);
        let holes = self.held(command, Stand::Head, false).map_err(refuse)?;
        if !holes.contains(&Hole::Caravan(CaravanHole::Port)) {
            return Err(refuse("the line takes the caravan's port: {port}".to_string()));
        }
        Self::command_first(command).map_err(refuse)?;
        let commands = holes.iter().filter(|hole| **hole == Self::COMMANDS).count();
        if commands > 0 && !takes_commands {
            return Err(refuse(
                "the line of a build on its fields is the line of before: the commands of aliases, {commands}, are the head's of [start]"
                    .to_string(),
            ));
        }
        if commands > 1 || (commands == 1 && !command.split_whitespace().any(|word| word == "{commands}")) {
            return Err(refuse(
                "{commands} are the commands of a build's aliases, each word a word of the line: it stands once, as a word of its own"
                    .to_string(),
            ));
        }
        Ok(holes)
    }

    /// The groups of words after the head of the line at `line` (`start`, `start.fields_line`), in their order; of the line of a build on
    /// values where `values`.
    fn groups(&self, table: &'a Table, line: &str, values: bool) -> Result<Vec<Hole<'a>>, PackageRefusal> {
        let mut holes = Vec::new();
        for (number, group) in table.get("args").and_then(Toml::as_array).into_iter().flatten().enumerate() {
            let at = format!("{line}.args[{}]", number + 1);
            let group = group.as_table().ok_or_else(|| PackageRefusal::at(&at, Why::Type, "a table"))?;
            let said = self.group(group, &at, &holes, values)?;
            holes.extend(said);
        }
        Ok(holes)
    }

    /// The line of a build still on its fields (`[start.fields_line]`, #651 step 3): a head and its groups, held as a start line is, beside
    /// a head that takes the commands of aliases (`head_takes`) and nowhere else — alone, it would be a second line nothing reads. It takes
    /// the operator's words where the line of values does (`extra`): a build keeps its own words when it moves onto its values.
    fn fields_line(&self, head_takes: bool, extra: bool) -> Result<Vec<Hole<'a>>, PackageRefusal> {
        let at = "start.fields_line";
        let Some(on_fields) = self.start.get("fields_line") else { return Ok(Vec::new()) };
        let table = on_fields.as_table().ok_or_else(|| PackageRefusal::at(at, Why::Type, "a table"))?;
        if !head_takes {
            return Err(PackageRefusal::at(
                at,
                Why::Start,
                "the line of a build on its fields stands beside a head that takes the commands of aliases: {commands}",
            ));
        }
        let fields = crate::config::fields::ConfigFields::ALL.to_vec();
        let comparison = Self { start: table, switches: fields.clone(), own: fields };
        let mut holes = comparison.head(table, at, false)?;
        holes.extend(comparison.groups(table, at, false)?);
        if holes.contains(&Self::EXTRA) != extra {
            return Err(PackageRefusal::at(
                at,
                Why::Start,
                "the operator's words, {extra}, stand in both lines or in neither: a build keeps its own words when it moves onto its values",
            ));
        }
        Ok(holes)
    }

    /// One group: its words, its `unless` and its `when`. `before`: the holes of the groups before it; `values`: of the line of a build
    /// on values.
    fn group(&self, group: &'a Table, at: &str, before: &[Hole<'a>], values: bool) -> Result<Vec<Hole<'a>>, PackageRefusal> {
        let mut holes: Vec<Hole<'a>> = Vec::new();
        for (number, word) in Self::words(Some(group), "words").into_iter().enumerate() {
            let place = format!("{at}.words[{}]", number + 1);
            let refuse = |why: &str| PackageRefusal::at(&place, Why::Start, why);
            let said = self.held(word, Stand::Group, values).map_err(|why| refuse(&why))?;
            if said.contains(&Self::EXTRA) && word != "{extra}" {
                return Err(refuse("{extra} is the operator's words, each a word of the line: it stands as a word of its own"));
            }
            if said.contains(&Self::EXTRA) && (before.contains(&Self::EXTRA) || holes.contains(&Self::EXTRA)) {
                return Err(refuse("the operator's words stand once in the line, and {extra} is said before"));
            }
            holes.extend(said);
        }
        let fields = holes.iter().filter(|hole| matches!(hole, Hole::Field(..))).count();
        if group.contains_key("unless") && fields != 1 {
            return Err(PackageRefusal::at(
                format!("{at}.unless"),
                Why::Start,
                format!("unless is said of the value of the group's one config field, and the group holds {fields}"),
            ));
        }
        if let Some(when) = Self::text(Some(group), "when")
            && (values || !self.switches.contains(&when))
        {
            let why = if values {
                format!("{when} is a switch its aliases turn: the line of a build on values ({{commands}}) stands on no field")
            } else {
                format!("{when} is no switch of the package's own: declare it in start.switches")
            };
            return Err(PackageRefusal::at(format!("{at}.when"), Why::Start, why));
        }
        Ok(holes)
    }

    /// The variables of the start's environment, beside the line of a build on values where `values`.
    fn env(&self, values: bool) -> Result<Vec<Hole<'a>>, PackageRefusal> {
        let mut line = Vec::new();
        for (name, value) in self.start.get("env").and_then(Toml::as_table).into_iter().flatten() {
            let at = format!("start.env.{name}");
            let text = value.as_str().ok_or_else(|| PackageRefusal::at(&at, Why::Type, "text"))?;
            line.extend(self.held(text, Stand::Env, values).map_err(|why| PackageRefusal::at(&at, Why::Start, why))?);
        }
        Ok(line)
    }

    /// The holes of `text`, standing at `stand`, held to the line's rules — of the line of a build on values where `values`, which
    /// names no field the package's meanings carry: its aliases say those, and the line would say them twice —; or what is wrong with
    /// it, in words.
    fn held(&self, text: &'a str, stand: Stand, _values: bool) -> Result<Vec<Hole<'a>>, String> {
        let holes = if stand == Stand::Env { StartText::value(text)? } else { StartText::shell(text)? };
        for hole in &holes {
            match *hole {
                Hole::Field(name, _) if !self.own.contains(&name) => {
                    return Err(format!(
                        "{{{name}}} is a config field the package names nowhere: a hole takes its models.model_field, \
                         models.model_files, start.fields or page.field"
                    ));
                }
                Hole::Caravan(hole) if hole.may_be_none() && stand != Stand::Group => {
                    return Err(format!(
                        "{{{}}} may have no value: it stands in a group of [[start.args]], which leaves the line with it",
                        hole.word()
                    ));
                }
                Hole::Caravan(CaravanHole::Commands) if stand != Stand::Head => {
                    return Err("{commands} are the commands of a build's aliases: they stand in the head of [start]".to_string());
                }
                Hole::Field(..) | Hole::Caravan(_) => {}
            }
        }
        if Self::listens_everywhere(text) {
            return Err("a cell listens on the address it is given: {host}".to_string());
        }
        Ok(holes)
    }

    /// The head's first word is its command. A variable set before it (`NAME=value serve`) would be taken for the command by the `exec`
    /// a start runs the line with, and nothing would start: a start's variables are its environment, `[start.env]`.
    fn command_first(command: &str) -> Result<(), String> {
        let Some(first) = command.split_whitespace().next() else { return Ok(()) };
        match first.split_once('=') {
            Some((name, _)) if Self::is_variable(name) => Err(format!(
                "{first} sets a variable where the command stands, and the start runs the line with exec, which would take it for \
                 the command: a variable is said in [start.env]"
            )),
            _ => Ok(()),
        }
    }

    /// Whether `name` is the name of a variable of the shell.
    fn is_variable(name: &str) -> bool {
        name.chars().next().is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
            && name.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '_')
    }

    /// Whether the text names the address that is every address (`IpAddr::is_unspecified`), alone, with a port or in brackets: a cell
    /// that binds it is open to the whole network the day the firewall rule goes (scripts/check_cell_listen.py, the same rule for the
    /// program's own builders).
    fn listens_everywhere(text: &str) -> bool {
        text.split(|letter: char| letter.is_whitespace() || matches!(letter, '=' | ',' | '"' | '\'')).any(|word| {
            let host = word.rsplit_once(':').map_or(word, |(host, _)| host);
            [word, host].iter().any(|said| {
                said.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>().is_ok_and(|address| address.is_unspecified())
            })
        })
    }
}
