//! The line of a build from the commands of its aliases (#650 step 1, plan #627 section 2): `service part + the commands of the aliases
//! the build gives a value, by groups and places + the build's own words`. The own words come after every command, so they beat one, as
//! they do today: last, or where a package's line says them (`{extra}`), before the words it says after them (`OwnPlace`). The own
//! words are the operator's alone: the words a package's line says around them in their group are its service part's (the reader's C
//! on !1149). Four values
//! the caravan computes itself (plan question 4, answer A): the model's window for a window of `0`, as the engine's runner says it
//! (`ZeroWindow`), the place's threads where the build says none, the card's number as the process sees it, and a model read over the
//! network loaded without its map. The flag of each comes from the alias's command; the caravan computes only the word.

use super::AliasRecord;
use super::values::{BuildValue, BuildValues};
use crate::config::args::LlamaArgs;
use crate::config::shell::ShellSplit;
use crate::config::threads::LaunchThreads;
use crate::domain::build_fields::BuildFields;
use rules::{AliasRole, AppError, AskedWindow, CudaCards, RoleAnswer, ShellWord};

/// Where the words of a line come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineSource {
    /// Words the caravan keeps for itself, the engine's service part: its launcher, where it listens, its model. Until B7–B10 lay
    /// each engine's part, the build fields that are no alias stand in it too, as the line of before says them.
    Service,
    /// A field of the build that no alias carries and the caravan does not keep for itself (question 4 of plan #627, answer A: the
    /// 27 fields of the form stay the build's fields): llama.cpp's own keys, its CORS words, its slots (#651 step 1).
    Build,
    /// The command of one alias, by the alias's ID.
    Command(String),
    /// The word the engine takes the build's own words after (Strata's `--`), which the builder lays in front of them where it lays them
    /// last (`OwnPlace::Last`): the engine's word, a service word to the line block, as a package's words in front of its `{extra}` are
    /// (the review's finding 5 on !1149).
    Mark,
    /// The build's own words (`EXTRA_ARGS`): the operator's alone.
    Own,
}

impl LineSource {
    /// The source in one word, as the build form's line block says it: `service`, `build`, `alias` or `own` (`BuildLineSources`).
    pub fn word(&self) -> &'static str {
        match self {
            Self::Service | Self::Mark => "service",
            Self::Build => "build",
            Self::Command(_) => "alias",
            Self::Own => "own",
        }
    }

    /// The ID of the alias whose command it is; none for any other source. The line block names each word's alias by it, so a page finds
    /// the words of an alias whose value it changes (the review's point 3 on !1149: a part's move writes the value of its role's holder).
    pub fn alias(&self) -> Option<&str> {
        match self {
            Self::Command(id) => Some(id),
            Self::Service | Self::Build | Self::Mark | Self::Own => None,
        }
    }

    /// Whether its words stand in the run of the build's own words: the operator's words, and the mark in front of them where the
    /// engine takes them after one. The start's text says the run last as one (`CommandLine::text`), and the check of lines holds it
    /// to the run the line of before laid, its mark with it (`LineComparison::of`, `OldLaunch::own`).
    pub fn of_own_run(&self) -> bool {
        matches!(self, Self::Own | Self::Mark)
    }
}

/// Words of one source: a service word or flag, one alias's command, the build's own words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineUnit {
    /// Where they come from.
    pub source: LineSource,
    /// The words, as the process gets them.
    pub words: Vec<String>,
}

impl LineUnit {
    /// Words of `source`.
    pub fn of(source: LineSource, words: Vec<String>) -> Self {
        Self { source, words }
    }
}

/// Where a line says the build's own words (`EXTRA_ARGS`): as the shell text its runner writes (`ServiceText`: a mark of `&'static str`,
/// texts), or as its words (`ServicePart`: a mark of `String`, units).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnPlace<Mark, Words> {
    /// Last, after the tail: the builder lays them (`AliasLine::words`), behind the word the engine takes them after where it takes them
    /// after one (Strata's `--`, `LineSource::Mark`).
    Last(Option<Mark>),
    /// Where the engine's line says them itself, at a package's `{extra}` (#651, item 10 of the fixes of !1149): the operator's words
    /// there, and what the line says after them — the words of their group after `{extra}`, then the groups after it. The words of their
    /// group before `{extra}` are the tail's (the reader's C on !1149). The builder lays none of its own: they would stand twice.
    Said {
        /// The operator's words, where `{extra}` stands; nothing where its group does not stand.
        own: Words,
        /// What the line says after them.
        after: Words,
    },
}

impl<Mark, Words> Default for OwnPlace<Mark, Words> {
    /// Last, behind no word: the place of llama.cpp's, vLLM's.
    fn default() -> Self {
        Self::Last(None)
    }
}

/// An engine's service part: the words before the commands, the words after them (a launcher's pack, which it reads after its options),
/// and where the own words stand.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServicePart {
    /// Before the commands.
    pub head: Vec<LineUnit>,
    /// After the commands, before the own words.
    pub tail: Vec<LineUnit>,
    /// Where the own words stand: last, behind the word the engine takes them after, or where its line says them.
    pub own: OwnPlace<String, Vec<LineUnit>>,
}

/// The service part of the line of a build on values whose cell starts by a command line, as the shell text its runner writes it (#651
/// steps 2–4, `Runner::command_service`): before the commands, and after them — a launcher's pack, which it reads after its options —,
/// and where the own words stand: last, behind the word the launcher takes them after where it takes them after one (Strata's `--`), or
/// where a package's line says them (`{extra}`). Said as written, never quoted again: the venv, the port and the place of the model are
/// the shell's to read at the start.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServiceText {
    /// Before the commands: the program and what it is told first.
    pub head: String,
    /// After the commands, before the own words; empty where nothing stands there.
    pub tail: String,
    /// Where the own words stand; the operator's words quoted and the words after them, as the package's line writes them.
    pub own: OwnPlace<&'static str, String>,
}

impl ServiceText {
    /// A service part that says everything before the commands.
    pub fn before(head: String) -> Self {
        Self { head, ..Self::default() }
    }

    /// The part as a line holds it: each text as the shell splits it, a text of no words no unit. Where a package's line says the own
    /// words, they are the operator's (`LineSource::Own`) and what it says after them the line's (`LineSource::Service`); the mark in
    /// front of own words laid last stays a word for the builder to lay (`AliasLine::words`, `LineSource::Mark`).
    pub fn part(&self) -> Result<ServicePart, AppError> {
        let unit = |text: &str, source: LineSource| -> Result<Vec<LineUnit>, AppError> {
            let words = ShellSplit::split(text).map_err(AppError::new)?;
            Ok(if words.is_empty() { Vec::new() } else { vec![LineUnit::of(source, words)] })
        };
        let own = match &self.own {
            OwnPlace::Last(mark) => OwnPlace::Last(mark.map(str::to_string)),
            OwnPlace::Said { own, after } => {
                OwnPlace::Said { own: unit(own, LineSource::Own)?, after: unit(after, LineSource::Service)? }
            }
        };
        Ok(ServicePart { head: unit(&self.head, LineSource::Service)?, tail: unit(&self.tail, LineSource::Service)?, own })
    }
}

/// What a window of `0`, or none, says in a build's line (plan #627 section 2, «Окно модели»: `0` asks for the model's window), as its
/// runner says it (`Runner::zero_window`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZeroWindow {
    /// The model's window, where the caravan knows it, else the build's word: llama.cpp's server and PrismML's, which read the window
    /// in the model's header (`0` is the model's window to the server itself), and a Strata build of its own format, whose window is
    /// its table's (#651 step 4).
    Model(Option<i64>),
    /// The build's word as it is: a launcher that reads `0` itself (Basalt's).
    AsSaid,
    /// No word at all: a launcher that takes the model's window where its line names none and refuses `0` (Strata's pack, Strata
    /// DeepSeek's set, #651 step 4), as their line of fields said none.
    Unsaid,
}

/// A line as its sources lay it, unit by unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchWords {
    units: Vec<LineUnit>,
}

impl LaunchWords {
    /// A line of `units`, in this order.
    pub fn of(units: Vec<LineUnit>) -> Self {
        Self { units }
    }

    /// The units, in the line's order.
    pub fn units(&self) -> &[LineUnit] {
        &self.units
    }

    /// The line as a comparison with the line of before holds it, where a move put `appended` after the build's own words (`MovedFields`):
    /// those words are flags the line of before said after the own words by itself, and no alias says them — the same line, with them
    /// held as a unit of the build's after the own words they follow, where they stand (the reader's A on !1149: the words after the own
    /// words are held to the line of before's). Words the own words do not end with leave the line as it is.
    pub fn with_own_appended(&self, appended: &[String]) -> Self {
        let Some((last, rest)) = self.units.split_last().filter(|(last, _)| last.source == LineSource::Own) else {
            return self.clone();
        };
        let Some(own) = last.words.strip_suffix(appended).filter(|_| !appended.is_empty()) else {
            return self.clone();
        };
        let mut units = rest.to_vec();
        if !own.is_empty() {
            units.push(LineUnit::of(LineSource::Own, own.to_vec()));
        }
        units.push(LineUnit::of(LineSource::Build, appended.to_vec()));
        Self { units }
    }

    /// The words the process gets.
    pub fn argv(&self) -> Vec<String> {
        self.units.iter().flat_map(|unit| unit.words.iter().cloned()).collect()
    }

    /// The line as a shell reads it: each word quoted where it needs it.
    pub fn shell_line(&self) -> String {
        self.argv().iter().map(|word| ShellWord::quote(word)).collect::<Vec<_>>().join(" ")
    }
}

/// The values the caravan computes itself for the `{v}` of a role's command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaravanValues {
    /// What the engine's window of `0`, or of none, says: the model's window, the word, or nothing (`ZeroWindow`).
    zero_window: ZeroWindow,
    /// The place's threads, where the place says some.
    place_threads: Option<String>,
    /// The cards the process sees.
    cards: CudaCards,
    draft_card: Option<String>,
    draft_physical: Option<u32>,
    /// Whether the model is read over the network.
    over_network: bool,
}

impl CaravanValues {
    /// The fields it reads of a build (`of`): the place's threads, and the cards the process sees — the cards the build names, and
    /// whether its layers go on none (`CudaCards::of`). A build on values keeps them beside its values (`ServiceFields`).
    pub const FIELDS: [&'static str; 3] = [LaunchThreads::PLACE, "DEVICE", "N_GPU_LAYERS"];

    /// What the caravan computes for a build of fields `config`, whose window of `0` says what `zero_window` says, its model read over
    /// the network or not.
    pub fn of(config: &BuildFields, zero_window: ZeroWindow, over_network: bool) -> Self {
        let place = config.word_named(LaunchThreads::PLACE);
        Self {
            zero_window,
            place_threads: (!place.is_empty()).then_some(place),
            cards: CudaCards::of(config.as_map()),
            draft_physical: crate::domain::build_fields::CompanionCards::selected(config, "draft"),
            draft_card: crate::domain::build_fields::CompanionCards::device(config, "draft")
                .and_then(|d| d.strip_prefix("CUDA").map(str::to_string)),
            over_network,
        }
    }

    /// The window requested by the context command (#673). Only a holder with a command on this engine ID can
    /// write a value, including one computed for an unset role. A launcher default is not a request.
    pub fn command_window(&self, context: RoleAnswer) -> Option<i64> {
        let given = match context {
            RoleAnswer::NoHolder => return None,
            RoleAnswer::Unset => None,
            RoleAnswer::Present(word) => Some(BuildValue::Word(word)),
        };
        match self.value(Some(AliasRole::Context), given.as_ref())? {
            BuildValue::Word(word) => AskedWindow::of(&word, None),
            BuildValue::Switch(_) | BuildValue::Placed(_) => None,
        }
    }

    /// The value a role's command writes: the build's value, or the caravan's own where the role computes one.
    fn value(&self, role: Option<AliasRole>, given: Option<&BuildValue>) -> Option<BuildValue> {
        let word = |value: Option<&BuildValue>| match value {
            Some(BuildValue::Word(word)) => Some(word.clone()),
            Some(BuildValue::Switch(_) | BuildValue::Placed(_)) | None => None,
        };
        match (role, word(given), self.zero_window) {
            (Some(AliasRole::Context), said, ZeroWindow::Model(model_window))
                if said.as_deref().is_none_or(AskedWindow::empty) =>
            {
                match model_window.filter(|window| *window > 0) {
                    Some(window) => Some(BuildValue::Word(window.to_string())),
                    None => said.map(BuildValue::Word),
                }
            }
            (Some(AliasRole::Context), said, ZeroWindow::Unsaid) if said.as_deref().is_none_or(AskedWindow::empty) => None,
            (Some(AliasRole::Threads | AliasRole::BatchThreads), None, _) => self.place_threads.clone().map(BuildValue::Word),
            (Some(AliasRole::DraftDevice), Some(_), _) => self.draft_card.clone().map(BuildValue::Word),
            (Some(AliasRole::PrimaryGpu), Some(card), _) => Some(BuildValue::Word(self.cards.main_gpu(&card))),
            (Some(AliasRole::LoadMode), said, _) if self.over_network => {
                let said = said.unwrap_or_default(); // absent-ok: no mode said is the server's own, which the network turns into `none`
                Some(BuildValue::Word(LlamaArgs::over_network_mode(&said)))
            }
            _ => given.cloned(),
        }
    }
}

/// The own words of a build as its engine writes them: none for an engine that takes none, llama.cpp's without the caravan's own
/// `--host` and `--port`, every other engine's as written.
pub struct OwnWords;

impl OwnWords {
    /// The field the operator types them in, on every engine that takes them.
    pub const FIELD: &'static str = "EXTRA_ARGS";

    /// The own words of `config` on an engine that takes them or not, by llama.cpp's rule or not.
    pub fn of(config: &BuildFields, takes: bool, llama: bool) -> Vec<String> {
        match (takes, llama) {
            (false, _) => Vec::new(),
            (true, true) => LlamaArgs::own_words(config),
            (true, false) => ShellSplit::words(&config.word_named(Self::FIELD)),
        }
    }
}

/// The builder of a line from the commands of a build's aliases on one engine ID.
pub struct AliasLine<'line> {
    aliases: &'line [AliasRecord],
    engine_id: &'line str,
    values: &'line BuildValues,
    caravan: &'line CaravanValues,
}

impl<'line> AliasLine<'line> {
    /// The builder for a build on `engine_id` with `values`; `aliases` in their order of groups and places (`Aliases::rows`).
    pub fn new(
        aliases: &'line [AliasRecord],
        engine_id: &'line str,
        values: &'line BuildValues,
        caravan: &'line CaravanValues,
    ) -> Self {
        Self { aliases, engine_id, values, caravan }
    }

    /// The command of each alias with a command on the engine ID and a value, given or computed, in the aliases' order. A switch whose
    /// command writes nothing (an empty «выкл») and an alias with no value write nothing.
    pub fn commands(&self) -> Result<Vec<LineUnit>, AppError> {
        let mut out = Vec::new();
        if self.values.placed() {
            self.values.check(self.aliases, self.engine_id)?;
        }
        for alias in self.aliases {
            let Some(command) = alias.commands.get(self.engine_id) else {
                continue;
            };
            let given = self.values.get(&alias.id);
            if alias.role == Some(AliasRole::DraftDevice)
                && let Some(value) = given
                && (self.caravan.draft_card.is_none()
                    || !matches!(value,BuildValue::Word(word) if word.parse::<u32>().ok()==self.caravan.draft_physical))
            {
                return Err(AppError::with_status("draft-device needs the matching physical selector", 409));
            }
            let Some(value) = self.caravan.value(alias.role, given) else {
                continue;
            };
            let words = match &value {
                BuildValue::Placed(place) => place.render(alias, self.engine_id, &self.caravan.cards)?,
                _ => command
                    .render_words(&value.json())
                    .map_err(|error| AppError::new(format!("{} ({}): {error}", alias.name, alias.id)))?,
            };
            if !words.is_empty() {
                out.push(LineUnit::of(LineSource::Command(alias.id.clone()), words));
            }
        }
        Ok(out)
    }

    /// The whole line: `service` around the commands, and the own words `own` last, behind the mark of `service` — the mark the
    /// engine's (`LineSource::Mark`), the words after it the operator's (`LineSource::Own`), and neither where `own` says nothing;
    /// where the line of `service` says them itself (a package's `{extra}`), the words it says there and what it says after them, and
    /// none of `own`.
    pub fn words(&self, service: &ServicePart, own: &[String]) -> Result<LaunchWords, AppError> {
        let mut units = service.head.clone();
        units.extend(self.commands()?);
        units.extend(service.tail.iter().cloned());
        match &service.own {
            OwnPlace::Last(mark) => {
                if !own.is_empty() {
                    units.extend(mark.iter().map(|mark| LineUnit::of(LineSource::Mark, vec![mark.clone()])));
                    units.push(LineUnit::of(LineSource::Own, own.to_vec()));
                }
            }
            OwnPlace::Said { own, after } => units.extend(own.iter().chain(after).cloned()),
        }
        if self.caravan.draft_physical.is_some() {
            let mut selectors = units
                .iter()
                .flat_map(|unit| &unit.words)
                .filter(|word| matches!(word.split('=').next(), Some("--device-draft" | "--spec-draft-device" | "-devd")));
            if selectors.nth(1).is_some() {
                return Err(AppError::with_status("draft-device has more than one selector", 409));
            }
        }
        Ok(LaunchWords { units })
    }
}
