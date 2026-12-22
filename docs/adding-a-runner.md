# Adding a server (a runner)

A **runner** is a kind of server a cell can run — llama.cpp, vLLM, Strata, GR00T, whisper, moonshine,
transcribe.cpp, PersonaPlex, Qwen3-Omni… It is one tab on the Runner row of the cell editor's form
(`remote-cells.js` `CellForm`, the runner tabs of `llama-edit.js`): the operator picks it, picks a model,
presses Start, and the board does the rest (the scout brings the files, the card says what it takes of the
GPU, the cell lives on the board like any other). The new-cell wizard that used to drive this form is gone
(issue #11, the owner: "давай эту 'New cell' полностью уберем и окно это тоже уберем"); the form itself stays.

When a model needs a server the caravan does not have, **the server is added to that row first** and
started from it. It is not started by typing a command into the *Custom command* runner, not offered as a
preset or a button that pastes a command, and not run by hand over ssh. Those are the ways the owner
turned down on 2026-10-15 (the voice models of 1.3.551 were presets; 1.3.553 made them runners): a command
in a box has no VRAM account, no kind of model it takes, no words, no stale-server check, no place in the
registry — and the next person to look for the server in the list will not find it.

The custom command stays for what is truly one-off: a script somebody wants to try once.

## A row in a package (issues #221, #229)

A runner's row is a file, not Rust: `engines/<id>/engine.toml`, the format of [engine-packages.md](engine-packages.md) (epic #220, engines
as packages; since 2026-11-30 the whole catalog is that). The controller compiles the catalog in (`rust/crates/admin/build.rs`) and reads
each package into the same `RunnerRow`, field for field, each under its own name; a field or a capability the format does not know is refused
by name. What the row does not say — a line, a refusal, a rule of the engine itself — stays in the runner's class, and every such place is
named, with the open issue that will take it or the reason it stays, in that document's table «Что осталось названным в коде (#231)»; `scripts/check_engine_names.py`
fails on an engine named outside it. A package no class of the program takes gets the runner of its kind (#398, `PackageRunners::of`):
a package whose cells are llama.cpp's is a fork of llama.cpp, one that says its start line (`[start]`) is started by that line's one
reader (`PackageRunner`). A package nothing would start, or a runner whose package the shelf lacks, stops the registry with the file's
name (`untaken`, `missing`). `scripts/check_engine_packages.py` holds every package to the format — `contract/engine_package.json`
is its one table, read alike by the program and by the guard — and `rust/crates/admin/tests/tables/engine_rows.json` holds the catalog's
rows field for field.

How to write a package — the least it can say, what each section makes required, where flags, versions and sums come from, how a package is
accepted — is the instruction «Как написать пакет движка (#232)» in the same document. A server the caravan should not keep in its own
repository goes the other way: on /engines the operator presses «Поставить движок» in the block «Айдишники движков», names the machine and
the project on GitHub, and hands the window's words to an agent, who installs it (#714). The caravan installs nothing itself, and
«＋ Добавить по ссылке» is gone (#715). A package added by link before #715 still starts a cell as a fork of llama.cpp
(`cell.llama_config`, #322) or by its own start line (`[start]`, #398), which runs what its install laid in its version's folder; one that
says neither is shown and measured, and starts nothing.

## The shortest way: a launcher runner

A new engine of the catalog is its package, and — for what its package cannot say yet — a runner of the program that takes its row. A
package that says its start line needs none (#398): the line's one reader starts it. A package nothing would start stops the registry
(`untaken`). A server that is started by a launcher script over one model of the library needs one package and one script.
`PackageRunner` builds the line from `[start]` and names the files the scout brings. The package's `[memory]` gives the reservation
rule. Here is an abridged example from `engines/personaplex/engine.toml`:

```toml
[engine]
id = "personaplex"

[words]
label_key = "runnerPersonaplex"            # the tab's name        ┐
benefits_key = "runnerPersonaplexBenefits" # what it is good at    │ i18n keys, in all the languages
minus_key = "runnerPersonaplexMinus"       # what it costs         ┘
# no needs_key: why its tab is grey is said for every runner of st_archs by one sentence, its name and its classes (#363)

[models]
artifacts = ["personaplex-st"]             # the kind the package names for its models
st_archs = ["personaplex"]                 # config.json model_type (or its first architecture)
model_field = "MODEL_FILE"
model_files = ["MODEL_FILE"]

[start]
command = "bash $HOME/run_personaplex.sh {port} {model}"
folder_rule = "picked"
display_name = "PersonaPlex"

[memory]
rule = "fixed"
fixed_mib = 20480
who = "PersonaPlex"
why = "the model and its codec took 19.5 GB on an RTX 5090"
ram = "nothing"
```

In `[models]`, `gguf_archs` and `st_archs` declare which architectures the engine supports.
The picker gives declared support preference and orders matching engines by id.
Only the contents of the file can disqualify another engine by model type. A GGUF with a non-empty `sttVariant` is a speech model and requires an engine that accepts that carrier.

`memory.ram` is what the machine's page reads to tell a cell's own piece of the RAM from a model file
mapped through the page cache (`machine-plan.js` `CellRam`): `Nothing` — the RSS of a server on a card is no piece of
the RAM; `Resident` — it keeps a share of its weights there, sized by the server at its start (Basalt's resident
experts): the processes' RSS is the cell's block on the RAM lane, and before a start the page says the share is not
known; `FreeLess { reserve_mib }` — its launcher takes the machine's free RAM at its start less the reserve and
refuses when that leaves no more (InferSSD's expert cache): the row says that rule (`ramPlan`) and the page lays the
estimate and the RAM lane's dashes by it (issue #138, #144). A launcher's own reserve must be the row's: a test holds
the two equal (`scripts/test_inferssd_typed.py`). What a `Nothing` runner's cell holds of RAM its own processes hold is
still drawn on the lane — hatched, «not weights» (`CellRam.lane`, issue #175) — only it is never counted as room a plan
may take.

Add the launcher to the package's `[assets]`, its translations to `static/js/i18n/`, and its jobs to `engine.jobs`.
The registry appends packages with their own start line after the existing tabs.

A server with settings of its own (Strata's context, GR00T's robot) is a runner with fields: its fields go to
`ConfigFields::ALL` (`rust/crates/admin/src/config/fields.rs`) and to `field_help.json` beside it, `BLOCK_KEYS` of
`rust/crates/admin/src/fleet/launch.rs` (the config block of start.sh, which the form reads back), a panel of
`static/index.html` (`tr-<name>Fields`), the panel list of `applyConfigToForm` and `_STATIC_TIP_FIELDS` in
`static/js/llama-edit.js`, `readConfigForm` in `static/js/form.js`, `check_field_homes.py`, the field's help in
the files of `static/js/i18n/`, and a preview held to the server's line by a snapshot. GR00T's package
declares its start, field defaults and substitutions in `engines/gr00t/engine.toml`.

A cell that selects an engine from a closed set declares `models.choices` and `models.model_field`.
The voice-clone package selects XTTS-v2, CosyVoice2 or F5-TTS. The server reads that engine's weights
from the library. The form ignores the shared picker (`shared_picker = "ignored"`) and shows the engine on the card.

## The launcher

The launcher, `run_<name>.sh` in its package's folder (`engines/<id>/`, its `[assets]`), installs nothing: the
scout installs the version of the engine's package (`docs/engine-packages.md`, issue #229), the start names its
folder, and the launcher refuses in words, naming the package, when neither the version nor an install of before
is there. Nothing makes an install of before anew (#420): `scripts/check_engine_home.py` is red on a file a cell
runs that makes a venv, fills one, clones or builds. It takes the port first, the model's folder last, accepts
`--install-only` anywhere among the arguments (it checks the engine and exits), stops at the first failed step,
and refuses a model folder that lacks the files it needs, in words that say which file and where to get it.
`scripts/test_voice_launchers.py` runs the voice launchers against stand-in `uv`, `git`, `cmake` and `python`,
`scripts/test_whisper_launcher.py` and `scripts/test_moonshine_launcher.py` one launcher each: write the same
kind of test for a new one.

**One engines root (issue #7, the owner: "одна главная папка «движки», в ней подпапка с названием движка, в ней
его файлы").** Every engine lives in `~/engines/<name>` — its venv, its clone, its build, its releases, all
under that one folder, so an engine is found and removed by one path. The rule has one home,
`cells/engine_home.sh`, and every launcher sources it (beside itself, or in `$HOME` as the scout places it):

```bash
# The [ -f ] guards are for bash 3.2 (macOS): a failed "." exits the shell there even inside ||.
if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"
elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"
else echo "<name>: engine_home.sh not found beside the launcher or in \$HOME" >&2; exit 1; fi
VENV="$(engine_home <name> "$HOME/<old-home>" "${<NAME>_VENV:-}")"
```

`engine_home NAME LEGACY [OVERRIDE] [PACKAGE]` resolves, in this order: an explicit override wins; then the
version folder of the engine's package the start names (`PACKAGE`: the launcher passes `"${CARAVAN_ENGINE_HOME:-}"`,
issue #229, `docs/engine-packages.md`); an engine already installed in its old home **keeps working there**
(moving it is the owner's separate decision, and a new install must not break the old one); otherwise the home
is `$HOME/engines/NAME` — unless that folder holds a package's versions, where no home of before is made: the
rule prints nothing and fails, saying why. `NAME` may carry subfolders of one engine (`personaplex/venv`,
`omni/venvs/omni-<recipe>`): several folders, one rule each. A new runner picks its `<name>` once and passes its
old home as `LEGACY` (a runner that never had one passes a path that cannot exist). The install scripts
(`scripts/install-*.sh` and the scout's synced copies) resolve their defaults through the same helper. The
decision is `rules::EngineHome`, held to one table, `contract/engine_home.json`; the scout's Rust keeps its twins
(`scout/src/paths.rs engine_home` and `package_home`) for the places it reads itself, run against the same table;
`scripts/check_engine_home.py` runs the shell rule against it and pins every launcher, installer and asset group
to it. The helper rides to the machines in `fleet/cell_assets.rs` — add it to the new runner's group there, as
the launchers do.

## What a runner touches

The paths below stand under `rust/crates/admin/src/` unless they say otherwise.

| where | what |
|---|---|
| `domain/runner/` | the row or the class; its place in `RunnerRegistry::new` (`runner/mod.rs`) is the only list of runners. A line names a model of the library — or a cache it downloads into — under `MODELS_ROOT` (`runner/mod.rs`), never a folder of its own after `${LLAMA_MODELS_DIR:-`: `scripts/check_models_root.py` fails on one (issue #214), and the editor's preview says the same word as `NewCellDefaults.MODELS_ROOT` |
| `engines/<id>/engine.toml` | the row, for a runner whose row is its package's ([engine-packages.md](engine-packages.md)); the class takes it from the catalog |
| `start.fields` and `start.switches` | Declare substitutions and group conditions for a package with its own line. |
| `talk` of the row | when its server answers one of the voice window's modes (`TalkMode::ALL`, `fleet/cell_talk/mode.rs`): `TalkSpec` (`runner/specs.rs`) — the modes, the voices of each mode and the request field that names one, the system prompt its model wants, how many messages a request carries; where its server lists its own voices (`voices_path`) and whether it speaks in the voice of a sample (`clone`). The card then offers the window on a running cell |
| `live` of the row | when its server talks over a WebSocket of its own: `LiveSpec` — the path, and the protocol the board's live window speaks there (`static/js/voice-live.js` `LIVE_PROTOCOLS`; MiniCPM-o's); the card then offers 📞 on a running cell, and the controller passes the talk on (`GET /api/cell-live`) |
| `page` of the row | when its server serves a page of its own that the operator talks in at the root of its port (PersonaPlex's): `PageSpec` — the config field that holds the page's https address, a name of its own on the reverse proxy in front of the controller (`PAGE_URL`, the cell form's page panel); the card then offers 🌐, a link in the same tab to that address (`static/js/cell-page.js`), the save checks its form (`contract/cell_page.json`), and the controller passes every request by that name to the running cell through its scout (`fleet/cell_page.rs`) |
| `fleet/cell_assets.rs` | the launcher in `ASSETS`, the group in `RUNNERS` (named after the runner's id) |
| `engines/<id>/engine.toml` | what it does: `engine.jobs` of its package. A folder of an architecture it claims (`models.st_archs`) and a model of its own catalog do the same: the picker reads both off its registry row (`jobs`, `stArchs`; `static/js/model-jobs.js` `jobsForArtifact`, held to the table of cases `contract/model_jobs.json`), so no list of runners says it in code (#363) |
| `common/model_kinds.rs` | only for a new kind of work (a job): its modalities and the paths of the entry it answers |
| `static/js/i18n/*.js` | label, benefits, costs, why-grey, and the job's label — every language of `LANGS`, no copy of English (`check_messages_i18n.py`) |
| `contract/controller.json` | what the page is told of the runners. `CARAVAN_CONTRACT_WRITE=1 cargo test -p admin --test contract` writes the program's words in, and the file's diff in the merge request says what changed |
| `contract/runner_lines.json` | a row per line and per refusal: the config, and what the program says to it. The same command writes a new row's `line`; the browser's preview is held to the same rows |
| `tests/golden` | the launch line of every real cell, `rust/crates/admin/tests/golden.rs`: a new runner adds nothing here until a real cell runs it, and a line that changes is a commit of its own (`CARAVAN_GOLDEN_WRITE=1`) |
| the runner's own file | `#[cfg(test)]`: the line, the refusals, the files the scout brings, the VRAM, the claims, the words — each a value with a negative; and mutants |
| `scripts/test_js_llama_edit.py` | the preview against the server's line, the tabs against the kinds the registry names |
| `README.md`, `CHANGELOG.md` | the *Tested versions* table (a component added or updated), the runner's section |
| `docs/testability.md` | a new `data-t` name (`scripts/testability_names.py` fails otherwise) |

Everything the browser needs to know about a runner it reads from the registry (`registry_json()` →
`state.runners`): the words (`labelKey`, `benefitsKey`, `minusKey`, `needsKey`), the model kinds (`artifacts`,
`stArchs`, `ggufArchs`), the devices (`gpuOnly`, and `oneCard` for a server that runs on one card: on a machine with two cards the form then asks which one;
`autoDevice` for one that picks its device itself while nothing pins it: the form offers an "auto" tile; `cpuOnly` for one that
computes on the processor alone, `devices.cpu_only` of its package (#414): its trial runs there, and the page reads the word in #416),
the VRAM figure (`vramPlan`), the launcher and its arguments
(`launcher`, `launcherArgs`, `folderRule`), and the companion files the runner finds beside its model itself
(`ownCompanions`, the row's `own_companions`: what its `complete` fills at a save — the form keeps the cell's files
there and draws no suggestion of the model list over them). A new runner is a row, not an edit of seven files; if a place
still names runners by id, that place is the defect. `scripts/check_engine_names.py` (issue #231) fails on a new one: the places
still left are its list `STILL_NAMED`, each with why, and the list only shrinks.

Put a runner's memory facts in `[memory]`. For a fixed VRAM reservation, set `rule = "fixed"` and `fixed_mib`.
For an engine that sizes itself to what is free on its card (Strata, Basalt), set `rule = "free"`: `floor_mib` is the least a start
needs free there, the field of the meaning `vram-reserve` adds what the engine leaves to others, and `reserve_mib` is what the engine
leaves free by itself (#410). For an engine that takes a share of each card at its start whatever its model (vLLM), set
`rule = "share"` and `share`, the share a start takes where the field of the meaning `gpu-memory` says none (#411). Use `who` and
`why` for the words in a refusal. For RAM, use `nothing`, `resident`, `free-less` with `ram_reserve_mib`, or `offload`: the GiB the field
of the meaning `cpu-offload` says stay in memory, of each card the field of `tensor-parallel` counts (#411). The start, trial and
browser read the registry row. A package with
`cell.llama_config = true` gets the GGUF rule from that field. An engine whose cards a field of its own names (Strata · DeepSeek's
`STRATA_DEVICES`) says `devices.cards_by = "visible-gpus"` and `devices.cards_field`: the registry row then says where its start lands
(`RunCards`), and no on-demand group moves it. That field is the placement's, as llama.cpp's `DEVICE` is: no meaning carries it, and a
portable set never copies it (#251). An engine whose cards its tensor parallel counts (vLLM) says `devices.cards_by = "tensor-parallel"`
and carries that meaning in a field: one card — the one its ENV pins, else card 0 — or the first cards of the machine (#411).

## Its line from alias commands (#651)

A build starts from the commands of the aliases on its engine ID when `Runner::starts_from_commands` is true. The save requires explicit `values`. A package whose cells are llama.cpp's
(`cell.llama_config`) moves with llama.cpp at once (#651 step 1): its line is llama.cpp's service part (`LlamaServicePart`), the commands
of the aliases a build gives a value on its engine ID, and its own words last ([params.md](params.md), «llama.cpp and PrismML start from
alias commands»). Give the alias a command on each supported ID. An engine whose cell starts by a command line moves when its runner
says so (#651 step 2, vLLM): `starts_from_commands` is true, `command_service` says the service part of its line — the program, the
model, where it listens, its name at the entry, as the shell text the line begins with —, and `fields_as_read` says its fields as its
line of fields reads them (what that line leaves out taken away), which the move and the save write ([params.md](params.md), «vLLM
starts from alias commands»). `kept_on_fields` names a word of a build that its line of fields leaves out and a value would say: the
build stays on its fields, and the owner says whether the word goes (#651 step 3). `unsaid_on_values` names a field whose word is a
draft's that its line of fields leaves out, as a build of Strata's own format drafts nothing: the move does not take it as a value, the
field keeps it as written, and the build moves (the owner's word of 2026-12-13). `zero_window` says what a window of `0`, or none,
writes in the line: the model's window (llama.cpp's family; a build of Strata's own format its table's), the word as it is (a launcher
that reads `0` itself, Basalt's), or nothing (a launcher that takes its own window and refuses `0`, Strata's for a pack and a DeepSeek
set: #651 step 4). `launcher_defaults` names a flag its launcher takes at a word of its own where the line names it not (Basalt's
`--resident-budget-gib auto`, the review of #651 step 3): a field its line of fields writes that word for moves with no value, and the
comparison of a line of before with a line of values holds the flag at that word as not said. Another engine stays on its fields until
its step. Its saved builds then move at the start of that
release (`LaunchLines::move_saved`), each one only where the line of its values says its line of before: the snapshot test
(`rust/crates/admin/tests/golden.rs`) shows 0 differences for the engine, and `GET /api/aliases/lines` the same on the owner's data.

## Checking it

1. `cargo test -p admin` in `rust/`, and the guards `check_rust_contract.py`, `check_oop_contract.py` (a new
   cell server), `check_messages_i18n.py`, `check_ci_coverage.py`, `check_engine_names.py`, `check_engine_packages.py` (the package,
   its format and its six languages), `check_launch_migration.py`, `testability_names.py --check`.
2. The merge request's pipeline, every job of it.
3. Live, **from the board, not over ssh**: the cell editor's form → the runner's tab → the model → Start. The cell's
   card shows its runner and its VRAM, the answer of the server is checked with a client that is not the
   server's own (a speech recognizer transcribes a voice back; a request body is compared with the reply), the
   cell is stopped from the board. A server that was only ever started by hand is not verified.

The first live check of the five voice runners (1.3.554) found two things no fixture had, which is what the
step is for. A checkpoint's `config.json` can weigh 649 KB (an AWQ quantiser lists every module it leaves
alone): a read of its first 64 KiB is a JSON cut short, it does not parse, the folder's architecture was empty
and the folder was offered to no runner that claims by architecture. And the stopped cell's chip sized
llama.cpp-omni by its 4.7 GB file while the form said 12.5. Make a fixture as big as the real thing, and where
the form and the card state one figure, read it from one place (`runnerFixedVramGb` in `llama-edit.js`).
