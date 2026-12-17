//! The Qwen4-35B-A3B builds of Strata's table (`engines/strata/qwen4_files.json`, #529) as a start reads them (#546): the build a
//! `.strata` file of the library is, the files Strata finds beside it, the bytes it keeps in RAM and Strata's estimate of its card by
//! window, Loop off and on (#530), and the requests it holds at once by Strata's rule (#580). Every figure is the table's, which
//! `scripts/test_strata_qwen4_files.py` holds to Strata's own lines at the commit it names.

use super::super::package::Why;
use super::super::{PackageRefusal, PackageShelf, TableAsset};
use super::requests::RequestRule;
use crate::domain::aliases::BuildRoles;
use rules::model_table::TableModel;
use rules::{AliasRole, AppError};
use serde_json::{Value, json};

/// The table of the builds, read whole with the runner: the file its package's folder holds, and what a start reads of each row.
pub(super) struct Qwen4Builds {
    /// The file and the table it says, which the library's walk, /hf and an agent's import read (#529).
    pub asset: TableAsset,
    builds: Vec<Qwen4Build>,
    /// Strata's rule of the requests a build holds at once, the table's `slots` (#580).
    requests: RequestRule,
}

/// One build of the table, as a start reads it.
pub(super) struct Qwen4Build {
    /// Its name, as its row says it: `Qwen4-35B-A3B Compact`.
    pub label: String,
    /// Its folder of the library, `<name>/<author>/<build>`.
    folder: String,
    /// Its `.strata` file's name in its folder.
    file: String,
    /// The other files of its folder, which Strata finds beside the build: the PLE table, the Loop file, the tokenizer's.
    beside: Vec<String>,
    /// The window of a start whose field names none: Strata's DEFAULT_CONTEXT, the table's `window.default`.
    pub own_window: i64,
    /// The bytes of the file it keeps in RAM, the table's `ram.file`: its PLE table.
    pub ram_bytes: u64,
    /// Strata's estimate of its card, by window, the windows rising (`vram_mib`).
    vram: Vec<CardEstimate>,
    /// The GiB of its experts by Strata's rule of its requests: `slots.experts_gib` of its row's `build` (#580).
    experts_gib: f64,
}

/// A start of a build as its card and its launcher take it (#580): its window, its Loop and the requests it holds at once. One count
/// for both: its card's figure counts the requests (`reservation`), and the start tells them to the launcher (`env`).
pub(super) struct BuildStart<'a> {
    build: &'a Qwen4Build,
    window: i64,
    looped: bool,
    requests: u32,
    rule: &'a RequestRule,
}

/// Strata's estimate of a build's card at one window of its table, MiB: Loop off, and on, with the Loop file on the card as well
/// (`vram_need_gib(build, window, loop=…)`, `qwen4_fit.py:118-126` at v0.2.28).
struct CardEstimate {
    window: i64,
    loop_off: i64,
    loop_on: i64,
}

/// Strata's Loop (#530): each token passes the model's layers twice (`LOOP_STEPS`, `qwen4_family.py:168` at v0.2.28), by the Loop
/// file beside the build. Strata compiles it into the program of Qwen4-35B-A3B alone, the shape `q4_lite` (`strata_geometry.cmake:36-43`):
/// Flash-Next's engine has none. A start asks it by the role `loop`, where the build's word for it says yes the caravan's one way
/// (`RoleWords::on`); it is off by default, as Strata's own (`DEFAULT_LOOP`, `qwen4_family.py:167`).
pub(super) struct Loop;

impl Loop {
    /// The launcher's words for it, the epic #527's agreement with #545; Loop off says none, the launcher's default.
    pub(super) const WORDS: [&'static str; 2] = ["--loop", "on"];

    /// The name of what asks Loop of a start of the build `roles` (`BuildRoles::said_as`): none where Loop is off, or where the build
    /// has no place for the role.
    pub(super) fn asked(roles: &BuildRoles) -> Option<String> {
        roles.words().on(AliasRole::Loop).then(|| roles.said_as(AliasRole::Loop))
    }

    /// The refusal of Loop at a start of the Flash-Next pack `pack`, which `field` asks it of, before the start: the launcher refuses
    /// Loop of another family only on the machine, after the pack came there.
    pub(super) fn refused_at(pack: &str, field: &str) -> AppError {
        AppError::new(format!("{pack} is a Flash-Next pack, and Strata runs Loop for a Qwen4-35B-A3B build alone: clear {field}"))
    }
}

impl Qwen4Builds {
    /// The launcher's word for the family of the builds: `--family qwen4`, the agreement of the epic #527 with the launcher (#545).
    pub(super) const FAMILY: &'static str = "qwen4";
    /// The place of the package's file a refusal names: the table is a file of its folder.
    const AT: &'static str = "assets.files";

    /// The builds of the table of the package `id`; a table that does not say what a start reads is refused by its package's file, so
    /// that no start of a build guesses its window, its files or its memory.
    pub(super) fn read(asset: TableAsset, id: &str) -> Result<Self, PackageRefusal> {
        let refuse = |detail: String| {
            PackageRefusal::at(Self::AT, Why::Asset, format!("{}: {detail}", super::StrataRunner::BUILDS))
                .of(&PackageShelf::file(id))
        };
        let top = &asset.models.document;
        let own_window = top.pointer("/window/default").and_then(Value::as_i64).filter(|window| *window > 0);
        let own_window = own_window.ok_or_else(|| refuse("window.default must be a number of tokens".into()))?;
        let ram_file = top.pointer("/ram/file").and_then(Value::as_str);
        let ram_file = ram_file.ok_or_else(|| refuse("ram.file must name the file a build keeps in RAM".into()))?;
        let slots =
            top.get("slots").ok_or_else(|| refuse("slots must say Strata's rule of the requests a build holds".into()))?;
        let requests = RequestRule::read(slots).map_err(refuse)?;
        let builds = asset.models.rows.iter().map(|row| Qwen4Build::read(row, own_window, ram_file, &requests).map_err(refuse));
        Ok(Self { builds: builds.collect::<Result<_, _>>()?, asset, requests })
    }

    /// A start of `build` with a window of `window` tokens, Loop where `looped`, on a machine of the cards `gpus` (#580). It holds one
    /// request with Loop, which runs one at a time (`parallel_for`, `qwen4_family.py:335-340` at v0.2.28); else as many as Strata's rule
    /// gives the card Strata reads, card 0 (`RequestRule::card_gib`), so that a start holds as many as Strata chooses itself. An engine
    /// before 0.1.75 runs no requests at once (`ENGINE_FEATURE_MIN`, `qwen4_family.py:252`): Strata drops the count and holds one
    /// (`qwen4_kind._with_parallel`), and the figure is over what the card holds. None without Loop where the machine's report names no
    /// card 0 with its memory: no count is weighed by a card nobody read.
    pub(super) fn start<'a>(
        &'a self,
        build: &'a Qwen4Build,
        window: i64,
        looped: bool,
        gpus: &[Value],
    ) -> Option<BuildStart<'a>> {
        let requests = if looped { 1 } else { self.requests.held(build.experts_gib, RequestRule::card_gib(gpus)?, window) };
        Some(BuildStart { build, window, looped, requests, rule: &self.requests })
    }

    /// Whether a path names a `.strata` file, in any case: a build of the table, or a file the start refuses.
    pub(super) fn named(path: &str) -> bool {
        path.to_ascii_lowercase().ends_with(super::StrataRunner::BUILD_ENDING)
    }

    /// The build whose `.strata` file `path` names from the library's root.
    pub(super) fn of(&self, path: &str) -> Option<&Qwen4Build> {
        self.builds.iter().find(|build| build.path() == path)
    }

    /// The build whose folder of the library is `folder`, from the library's root: the row of the table that names it.
    pub(super) fn at(&self, folder: &str) -> Option<&Qwen4Build> {
        self.builds.iter().find(|build| build.folder == folder)
    }

    /// The models' name, as a refusal says it: `Qwen4-35B-A3B`.
    pub(super) fn name(&self) -> &str {
        &self.asset.models.name
    }

    /// The `.strata` files of the builds, as a refusal names them.
    pub(super) fn paths(&self) -> Vec<String> {
        self.builds.iter().map(Qwen4Build::path).collect()
    }
}

impl Qwen4Build {
    fn read(row: &TableModel, own_window: i64, ram_file: &str, requests: &RequestRule) -> Result<Self, String> {
        let word = &row.word;
        let named = row.document.get("build").and_then(Value::as_str);
        let named = named.ok_or_else(|| format!("{word}: build must name the build as Strata names it"))?;
        let experts_gib =
            requests.experts_gib(named).ok_or_else(|| format!("{word}: slots.experts_gib gives no GiB of {named}"))?;
        let (own, beside): (Vec<&str>, Vec<&str>) =
            row.place.files.iter().map(|file| file.name.as_str()).partition(|name| Qwen4Builds::named(name));
        let [own] = own[..] else {
            return Err(format!("{word}: one file a build ending in {}, not {}", super::StrataRunner::BUILD_ENDING, own.len()));
        };
        let ram = row.place.files.iter().find(|file| file.name == ram_file).and_then(|file| file.bytes);
        let ram_bytes = ram.ok_or_else(|| format!("{word}: no {ram_file} of a said size"))?;
        let vram = Self::vram_of(row);
        let vram = vram.ok_or_else(|| format!("{word}: vram_mib must list rising windows with their MiB, Loop off and on"))?;
        Ok(Self {
            label: row.label.clone(),
            folder: row.place.folder.clone(),
            file: own.to_string(),
            beside: beside.into_iter().map(str::to_string).collect(),
            own_window,
            ram_bytes,
            vram,
            experts_gib,
        })
    }

    /// The row's `vram_mib`: none where it is empty, says no number of a window or of its MiB with Loop off or on, or its windows do
    /// not rise.
    fn vram_of(row: &TableModel) -> Option<Vec<CardEstimate>> {
        let said = row.document.get("vram_mib")?.as_array()?;
        let number = |entry: &Value, key: &str| entry.get(key)?.as_i64();
        let vram: Vec<CardEstimate> = said
            .iter()
            .map(|entry| {
                let (window, loop_off) = (number(entry, "window")?, number(entry, "loop_off")?);
                Some(CardEstimate { window, loop_off, loop_on: number(entry, "loop_on")? })
            })
            .collect::<Option<_>>()?;
        let rising = vram.iter().zip(vram.iter().skip(1)).all(|(before, after)| before.window < after.window);
        (rising && !vram.is_empty()).then_some(vram)
    }

    /// Its `.strata` file, from the library's root.
    pub(super) fn path(&self) -> String {
        format!("{}/{}", self.folder, self.file)
    }

    /// Its files, from the library's root, each under a name of its own: the `.strata` file under the model field, then each file
    /// Strata finds beside it under its name in the folder — the PLE table, the Loop file, the tokenizer's.
    pub(super) fn files(&self, model_field: &str) -> Vec<(String, String)> {
        let beside = self.beside.iter().map(|name| (name.clone(), format!("{}/{name}", self.folder)));
        std::iter::once((model_field.to_string(), self.path())).chain(beside).collect()
    }

    /// The widest window its table weighs: the last of `vram_mib`, CONTEXTS_STRATA's.
    pub(super) fn widest(&self) -> i64 {
        // absent-ok: `read` takes no build of an empty `vram_mib`.
        self.vram.last().map_or(0, |said| said.window)
    }

    /// Strata's estimate of its card with a window of `window` tokens, MiB, with its Loop file where `looped`: the figure of the least
    /// window of its table that holds it; none for a window wider than all of them.
    pub(super) fn vram_mib(&self, window: i64, looped: bool) -> Option<i64> {
        let said = self.vram.iter().find(|said| said.window >= window)?;
        Some(if looped { said.loop_on } else { said.loop_off })
    }
}

impl BuildStart<'_> {
    /// The variable the start tells the launcher the requests by (#580): `strata_launch.py` writes it as the config's `parallel`, which
    /// Strata's server takes over its own rule (`qwen4_kind._requested_parallel`, v0.2.28).
    pub(super) const PARALLEL_ENV: &'static str = "CARAVAN_STRATA_PARALLEL";

    /// What the start reserves on `device`, its card, with `lower` the field that lowers it: Strata's estimate of the build with one
    /// request at its window (`vram_mib`), the Loop file where Loop is on, and a state of its own for each request over the first
    /// (`RequestRule::over_one_mib`). The K/V of those requests comes out of the card, Strata says: its engine takes it from the coldest
    /// experts (`qwen4_fit.py:141-142`), and no figure counts it. None for a window wider than the table weighs.
    pub(super) fn reservation(&self, device: i64, lower: &str) -> Option<Value> {
        let mib = self.build.vram_mib(self.window, self.looped)? + self.rule.over_one_mib(self.requests);
        let with = if self.looped { " and its Loop file" } else { "" };
        let held = if self.requests > 1 { format!(" and {} requests at once", self.requests) } else { String::new() };
        let (label, window) = (&self.build.label, self.window);
        Some(json!({
            "device": device,
            "reserveMiB": mib,
            "who": "Strata",
            "why": format!("{label}{with} whole on its card with a window of {window} tokens{held}, by Strata's estimate"),
            "lower": lower,
        }))
    }

    /// What the start tells the launcher: the requests its card's figure counts.
    pub(super) fn env(&self) -> Vec<(String, String)> {
        vec![(Self::PARALLEL_ENV.to_string(), self.requests.to_string())]
    }
}
