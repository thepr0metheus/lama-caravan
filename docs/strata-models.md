# Strata: which models, and what each one asks of the machine

Strata runs one model, Qwen3.8-Flash-Next (177 billion weights, 512 experts in each of 48 layers, 10 experts
a token), in the packs people have made of it. The engine keeps the experts in the machine's RAM and the card
holds the ones a token needs most; the pack decides how many bits an expert takes, and so how much RAM, how
much disk and how fast. The list below is Strata's own table (its `setup.py`, the same in
v0.1.42, v0.2.9 and v0.2.11, checked 2026-11-05, and in v0.2.18 and v0.2.19, checked 2026-11-22 — v0.2.17 pinned a new build of
the Coder's first part, of the same size and header, #3445): the cell's launcher
reads the family and the size of a pack from the file's NAME (`gguf_choice`), so a file with another name is
refused, and a new pack of Strata's is a Strata update, not a caravan change.

| Family | Pack (the folder of the repository) | Download | Experts in RAM | Notes |
|---|---|---|---|---|
| original (ISTA-DASLab) | `Q2_0` | 61.9 GiB | 34.0 GB | 2-bit, the fastest |
| original | `IQ2_XS` | 63.4 GiB | 35.5 GB | 2-bit i-quant, a little better, close in speed |
| original | `IQ3_XXS` | 70.6 GiB | 42.9 GB | 3-bit i-quant, better, slower (more CPU work a token) |
| original | `IQ3_S` | 77.9 GiB | 50.3 GB | 3.5-bit, the best quality (it matches the full model), the slowest |
| coder (ISTA-DASLab) | `IQ1_M` | 54.4 GiB | 23.4 GB | half the experts, the ones code, tools and images use; weaker outside coding |
| Swift 1.5 (UkisAI) | `IQ2_XS`, `IQ3_XXS`, `IQ3_S` (files in the repository's root) | 63.5 / 70.8 / 78.0 GiB | as the original's | a fine-tune that thinks much shorter (-63 % thinking tokens by its authors) |
| Unsloth | `UD-IQ4_XS` | 87.2 GiB | a budget (see below) | ~4-bit, between IQ3_S and UD-Q4_K_XL in quality |
| Unsloth | `UD-Q4_K_XL` | 103.7 GiB | a budget | 4-bit, EXPERIMENTAL in Strata |

(Swift 1.5's `Q2_0` is not on the list: its files split one layer's experts across the two parts, which Strata's
pack tool cannot prepare yet.)

## What fits

- **What the start promises** (`StrataRunner.ram_reservation`; the cell form draws it on its RAM scale): for a pack with
  all its experts in RAM, the larger of the first part's size and what Strata's own table says the pack's experts are
  (`arena_gb` in its `setup.py`, the table above: `Q2_0` 34.0, `IQ2_XS` 35.5, `IQ3_XXS` 42.9, `IQ3_S` 50.3, the Coder's `IQ1_M`
  23.4 GiB), plus a GiB for the engine's own tables. The first part is not enough where the file split does not put
  every expert in it: Swift 1.5's `IQ3_S` has 41.8 GiB in its first part and the rest of its 50.3 GiB in the second.
  The scout refuses the start when that is more than the memory available less 2 GiB for the system.
- **A Qwen4-35B-A3B build** (a `.strata` file of the table `engines/strata/qwen4_files.json`, #529, #546) starts with
  `--family qwen4`. The caravan hands the scout every file in the build's folder. It reserves 10 987 MiB of RAM for
  the PLE table and another GiB for the engine's tables. The total is 12 011 MiB for both Compact and Balanced.
  Their weights stay on the card. On that card the caravan
  reserves Strata's estimate of the window (`qwen4_fit.vram_need_gib`, Loop off; the least window of the table that holds
  the one asked), which weighs one request, and a state of 0.105 GiB for each request it holds at once over the first
  (#580). A draft layer, a VRAM reserve and a window over 524288 tokens are refused for a build, in words that say which
  field to clear.
- **A Qwen4-35B-A3B build on Strata v0.2.32 or newer** (#713) runs on Strata's main engine `strata`, as that Strata's own rule
  says (`uses_main_converter`); v0.2.26 to v0.2.31 run it on `strata-q4-lite`, as before #713. v0.2.30 and v0.2.31 have that
  rule already, an older one by the card's size, but no `tier_engine_ready`: the launcher does not ask it. The main engine
  reads the build's dense half from a GGUF that Strata converts once (`qwen4_main_prepare`), with the engine pack and the
  experts' profile, into the cell's scratch folder, `main/<build>/`: 3.7 GB for Compact and Balanced, 5.8 GB for Ultra.
  Strata's own disk rule asks for that and 5 GB more before it writes anything. The next start of the build on the same Strata
  finds the files made and writes nothing. A cell that caches its models keeps the folder; a cell that does not gets a new
  one, and converts at every start. The cell's log names the conversion: the folder, the most Strata writes, what it wrote and
  the seconds it took.
- **The Qwen4 window** (#673) depends on the selected engine ID. If the alias holding the `context` role has a command
  on that ID, the standard command passes `--context N`. For an empty window or zero the caravan explicitly passes the table's
  `window.default`. If no alias holds the role or the holder has no command on that ID, the line omits `--context`.
  The board reports `ctxMax` as `null` until the scout reports the window. The launcher uses the installed Strata's
  `DEFAULT_CONTEXT`.

  Without the flag, the caravan still uses `window.default` to estimate video memory and, with Loop off, to calculate
  the concurrent request count it sends in `CARAVAN_STRATA_PARALLEL` when the machine reports the memory of card 0.
  In Strata v0.2.28 both windows are 131072 tokens. If another version changes `DEFAULT_CONTEXT`, both the memory
  estimate and the request count sent to the launcher may be wrong.
- **The requests a build holds at once** (#580): where nobody chose them, Strata chooses them at the start of a build
  (`parallel_default`, `qwen4_family.py:325-332` at v0.2.28), by the window, the build's experts and the size of card 0,
  the first card `nvidia-smi` names, whatever card the build runs on. The caravan counts them by the same rule, its numbers
  in the table's `slots`, and the start tells them to the launcher (`CARAVAN_STRATA_PARALLEL`), which writes them as the
  config's `parallel`: Strata takes that count over its own choice, so the card's figure and the start hold one count. On
  a card of 24 GiB, a 3090, Compact holds 16 requests at 32768 tokens and reserves 14 847 MiB, 9 at 131072 and 16 135 MiB;
  Balanced holds 4 at 32768, 24 187 MiB, and 2 at 131072, 26 012 MiB. With Loop a build holds one request. With Loop off,
  if the report lacks the memory of card 0, the caravan sends no count and gives no estimate. Strata reads its card
  itself. Strata counts the K/V cache of one
  request as fp16, its default for a build, where the caravan's line asks int8; the K/V of the other requests comes out of
  the card, and the engine takes it from the coldest experts (`qwen4_fit.py:141-142`): no figure counts it. The figure
  is no upper bound: on 07.12 a Compact at 32768 tokens took 17 012 MiB of a 3090 without Loop and 14 462 MiB with it,
  where the figures say 14 847 and 13 374. The engine's log names packed copies of the experts, 1.44 GiB, which no
  figure of Strata's counts.
- **Loop of a build** (#530): the field `STRATA_LOOP` (the meaning `loop`, off by default as Strata's `DEFAULT_LOOP`) on,
  the line says `--loop on`, and the launcher hands Strata the Loop file beside the build (147 MB). Each token then passes
  the model's layers twice (`LOOP_STEPS`): answers a little closer to the original model, output slower, one request at a
  time and no draft layer (`qwen4_family.py:184-185` at v0.2.28). With Effort off Strata skips Loop
  (`LOOP_BYPASS_EFFORT_OFF`); the launcher writes Effort high, Strata's default. The card holds the Loop file as well: the
  start reserves Strata's estimate with it (`vram_need_gib(…, loop=True)`, the table's `loop_on`), Compact 13 374 MiB at
  32768 tokens and Balanced 24 005, 140 and 141 MiB over the figure of one request without Loop; with Loop a build holds
  one request (`parallel_for`), so no other request's state is in its figure. A table that says no such figure is refused by the
  package: no start with Loop guesses its card. Loop at a Flash-Next pack is refused before the start, in words that say
  to clear the field: Strata compiles Loop into its program of Qwen4-35B-A3B alone (`engine/cmake/strata_geometry.cmake:36-43`).
  The cell form shows the switch in the Strata panel for a build alone (#547): a pack, a file beside the build and another
  engine show none, and a box left ticked under a hidden switch keeps no Loop. Under the switch the form says that Strata
  skips Loop for a request with thinking off. The form's memory bar says that it does not know the card of a build: the
  controller weighs the card at the start and gives the form no figure.
- **A pack with all its experts in RAM** (every row but Unsloth's) runs in Strata's normal mode when the RAM is at
  least the experts' size plus 10 GB for the system. On a machine with 60.5 GiB of RAM that is `Q2_0`, `IQ2_XS`,
  `IQ3_XXS`, `IQ3_S` (60.3 of 60.5: with nothing else big in memory) and the Coder. Below it Strata has a
  low-RAM mode; **the caravan's launcher refuses it by name** (it is not set up here), and so does the start.
- **A budget pack** (Unsloth's) holds more experts than the RAM does: the engine keeps a budget of them in RAM and
  reads the rest from the file. The budget is Strata's own recommendation for the machine, written at every start:
  the RAM less 24 GiB for the system and the file cache the rest is read through, less the RAM a streamed KV cache
  takes (60.5 GiB: 34 at the 131072-token window). Strata says such a pack needs 48 GB of RAM, and the start promises
  that much. The more experts the card or cards can hold, the less the disk is read: a 4-bit pack on a card of 32 GB
  and an SSD ran at 7 to 8.5 tokens a second in Strata's own measurements.
- **The window.** An empty context field asks for the window the model was trained for, 262144 tokens (the owner,
  2026-10-26; it asked for 131072, Strata's figure for a 32 GB card, half of the model's); the field's placeholder says
  it. A longer window leaves less VRAM for the cached experts, and a budget pack's streamed KV cache takes its RAM from
  the budget (32 GiB at 262144 on a machine of 60.5 GiB). At 262144 with int8 KV and the draft layer, measured on such a
  machine on 2026-10-26: `UD-IQ4_XS` 101–108 tokens a second on an RTX 5090, `IQ2_XS` 128 on an RTX 3090, Swift's
  `IQ3_XXS` 152–163 on an RTX 5090 (Strata v0.1.42). On Strata v0.2.9, 2026-10-31: `IQ2_XS` 222–245 on an RTX 5090, four
  answers of 600 tokens, the first token in 0.03 to 0.2 s. The same cell on Strata v0.2.11 with engine 0.1.57, 2026-11-05:
  252–267 tokens a second on three answers of 467–600 tokens, and 147 ms to the first token of a fresh 46-token prompt.
  The engine's own line says `STRATA_ROUTE_TAIL_SKIP=7` is on by default and gives +10–20 % decode on cards that miss
  experts, with answers slightly different from 0.1.41, so the new number is not the same measurement as 2026-10-31's.
- **The memory of the start.** A pack whose experts take more than 70 % of the RAM (`IQ3_XXS` promises 43.9 GiB on a
  machine of 60.5 GiB) needs caravan-scout 2.38.2: before it, the cell's scope throttled it from 42.3 GiB, and on an
  idle machine those sleeps were the whole user session's memory pressure — systemd-oomd killed the cell, and on the
  first start after a download the scout and the desktop's shell before it (2.38.1 keeps a download out of the page
  cache). The load still runs the session's pressure up to about 47 % of oomd's 50 %: a machine of this size has little
  to spare for a pack of this size. `IQ2_XS` on v0.2.9 with 46 GiB available reached 51.7 % for about 8 s and stayed over
  40 % for 48 s, and nothing was killed: oomd asks for more than 20 s over its 50 %.
- **The card.** A cell runs on ONE card, the one `CUDA_VISIBLE_DEVICES` in its ENV names (the card chips of the
  form write it). Strata's engine is compiled for the architectures of the cards it was built for (`BUILD.json`,
  `archs`); a cell pinned to a card it has no code for is refused before the load, with the way out. Adding a card of
  another architecture to the machine means installing the version again: the package's install compiles the engine for
  every card the machine has.

## Getting a pack

Open the Hugging Face page of the caravan (`/hf`), search the repository (`ISTA-DASLab/Qwen3.8-Flash-Next-GSQ-RCO-GGUF`,
`ISTA-DASLab/Qwen3.8-Flash-Next-GSQ-RCO-Coder-GGUF`, `ukisai/Swift-1.5-Qwen3.8-Flash-Next-GSQ-RCO-GGUF`,
`unsloth/Qwen3.8-Flash-Next-GGUF`), choose the pack's files (both parts of two, all parts of three or four), and
download them into the library. The original's second part (the n-gram table, 26.8 GiB) is the same file in every
ISTA-DASLab pack, the Coder's too. In the cell's form, the **Strata** tab lists every pack of the library; choose
the first part (`…-00001-of-0000N.gguf`) and the form fills in the draft layer itself.

## The draft layer

`mtp-q2_0.gguf` is Strata's own pack of the original checkpoint's MTP tensors: about twice the output speed, and,
for an IQ pack, a condition of starting at all. Strata's setup makes it once, from the original checkpoint, for every
family; no Hugging Face repository of the packs ships it. The library holds the copy that came that way, in
`ISTA-DASLab/IQ2_XS/`.

- **How the form finds it.** The Strata draft picker offers GGUF files whose headers contain both packed MTP
  tensors listed below and name the model's architecture with `-mtp` appended. A file with an unread header or
  one the library has found cut short is left out. The first match is filled in on model selection. The pack's
  quant folder comes first, then `default/`, the repository's other quant folders, and matches elsewhere in the
  library. So the Coder's, Swift's and Unsloth's packs can use the layer from `ISTA-DASLab/IQ2_XS/`. Unsloth's
  llama.cpp MTP file in `unsloth/default/` lacks the packed tensors, so Strata leaves it out.
- **An IQ pack does not start without it.** The engine answers a native IQ pack that has no `--spec` (the draft
  layer's flag) with "native (IQ) pack: it needs --native SHARD1, --spec T (T >= 2) and --prefill CHUNK" — after the
  scout has copied 54 to 90 GiB and the engine has loaded them (the Coder's IQ1_M, 2026-10-17). So the start is
  refused before the scout is sent anything, naming the pack and the way out, when the pack is `…-IQ<n>…` (IQ1_M,
  IQ2_XS, IQ3_XXS, IQ3_S, UD-IQ4_XS) and the cell names no draft layer. Q2_0 runs without it, at about half the speed
  (it was started with the layer in every live check, so the figure is Strata's, not measured here), and
  UD-Q4_K_XL is not refused either: nothing says the engine asks it for one.
- **Only Strata's own layer fits.** Strata's `tools/mtp_rt.py` makes the layer's runtime from its packed experts, the
  tensors `mtp.layers.0.mlp.experts.gate_up_proj` and `…down_proj`, and reads no other form of the layer. A llama.cpp
  MTP file keeps the same layer under llama.cpp's names: Unsloth's `mtp-Qwen3.8-Flash-Next-Q4_K_M.gguf`, which lands
  in `unsloth/default/`, has none of them. A cell that named it died 8 s into its start on Strata's bare
  `KeyError: 'mtp.layers.0.mlp.experts.gate_up_proj'`, the one reason the board showed (issue #250, 2026-11-22). So
  `strata_launch.py` reads the draft file's tensor names with Strata's own header reader before anything is made, and
  refuses a file without them in one line of the cell's log: its name, that it is not Strata's packed MTP layer
  (`mtp-q2_0.gguf`), and that a llama.cpp MTP file does not fit Strata. A file the reader cannot read at all is refused
  with the reader's words.
- **The note in the form** shows the selected draft or explains the effect of an empty selection before starting.
  Open and apply the settings of an existing Strata cell to replace a previously saved incompatible catalog path.
  A manually configured path outside the catalog stays when the same model is opened. The Strata launcher checks
  that path on the scout. The controller and the launcher ship independently, and their tests check that both
  readers require the same two tensor names.

The model is copied once to the machine's disk at its first start (a cell that caches its models keeps it there),
so a machine needs the pack's size free on its disk for each pack it runs.

## Installing and updating Strata

Strata is installed from its package (issue #229, docs/engine-packages.md): `engines/strata/engine.toml` for the Qwen packs,
`engines/strata-ds/engine.toml` for DeepSeek's sets. The scout installs a version into its own folder, `~/engines/strata/v0.2.19`
or `~/engines/strata-ds/v0.2.13.1`, and a cell's start names the folder of the version its machine has (`CARAVAN_ENGINE_HOME`).
Neither install asks for sudo or a model; each version keeps its own copy, so going back is starting on the version before.

- **strata** — v0.2.19, the newest on the owner's word of 2026-11-22: the tag fetched and checked out at its pinned commit. Since
  0.2.16 a checkout keeps Strata's Terminal — its `setup.py`, tools, data, server and `.venv` — in `terminal/`, and the engine's own
  source in `engine/`; every step works in `terminal/`, and `run_strata.sh` finds the Terminal in either layout. Strata's Python and
  its pinned packages (`terminal/.venv`, `terminal/requirements.txt`); a look at the compiler: CUDA 13.0, 13.1 or 13.2.2 first on the
  scout's `PATH` (it puts `/usr/local/cuda/bin` first), and an `nvcc` of CUDA 13.2 before 13.2.2 refused for an RTX 50 card, since it
  compiles wrong answers there (Strata #892, #968); then the engine compiled from Strata's own source for every card of the machine
  with CUDA 13 (`setup.build_engine`; cmake and ninja come from pip). Strata 0.2.16 builds 10 to 20 minutes by its own words; v0.2.9's
  compile took about 5 minutes and 8 of the machine's 16 threads, and needed some 30 GB of free memory — install while the machine has
  room. Strata's own setup would rather take its ready-made engine; it reaches a Terminal only through Strata's updater, which also
  test-starts a model it finds among the user's earlier Strata installs, so the package compiles instead (the reason is in the package).
- **strata-ds** — frozen on v0.2.13.1, the last Strata that runs DeepSeek-V4.1-Flash (0.2.14 and later refuse a DeepSeek model before
  anything starts): the tag, its Python and packages (its Terminal is the checkout itself), and the DeepSeek engine package
  `strata-dsv41-0.1.59-linux-x86_64-cuda-cuda13.tar.gz` (445 MB), which every Strata feed since 0.2.13 keeps frozen on the release of
  0.2.13 — the scout fetches it at its pinned SHA-256 (`[[fetch]]`), Strata checks it — its manifest signed by a key Strata trusts,
  every file by its hash — and unpacks it into `engine-dsv41/` (`setup.get_dsv41_engine` with the file). Strata's Qwen engine is no part
  of it, as it is not in Strata's own DeepSeek install: nothing is compiled. The package says it is frozen (`[frozen]`), and the format
  gives it no version to move to.

The controller starts Strata only from a complete package version in use on the machine. Without one it refuses the start
(HTTP 409). An agent installs the version by the words of **Install an engine** on `/engines`; **Reassign…** in the table **Engine IDs**
there puts the engine ID on it.

A new version is a change of the package — its tag, its commit and, for DeepSeek, its engine package's pin — after it is checked
with the owner; what the authors published since is listed in the package's `[[newer]]`. Check the launcher against it by running it,
not by reading: the names
it needs were all still in v0.2.9's and v0.2.11's `setup.py` (the 0.2.11 check, 2026-11-05), and it would still have refused every start,
because that file had begun to import a package of its own. `StrataLaunch(args).config()` makes the pack and the config from the real files
without starting the engine, and `serve/server.py --lazy` answers `/health` without touching the card. What counts is a start from the board
and a measured answer.

The launcher follows Strata's rules by reading them, so what a new version changes for a pack it picks up by itself; what a new version
adds to its setup's step 7 needs a line in `engine_args` or `config` of `engines/strata/strata_launch.py`. Two things of 0.2.16 and
0.2.17 needed such lines (checked 2026-11-22): from 0.2.16 `STRATA_GGUF_PY` swaps Strata's own GGUF reader for llama.cpp's, so the
launcher no longer sets it; from 0.2.17 Strata's `ram_gb` reads the smallest memory limit of the process's cgroup as the machine's RAM,
and a caravan cell runs in a scope of its own whose ceiling its scout sizes from the start's need — read as the RAM it sent the IQ3
packs of a 64 GB machine to the low-RAM mode, which the cell refuses, and kept their KV cache in VRAM — so the launcher asks Strata's rules
with the machine's `MemTotal`.

A new version can also add a choice the server reads from the config rather than a flag, and that needs a line too. Strata v0.2.10 added
`drafting` (`strata_control/drafting.py`): `serve/server.py` puts the chosen drafter on the engine arguments at every start, and its default
is Auto, which is DFlash2 for the models DFlash2 was made for. So `engines/strata/strata_launch.py` writes the choice the cell was given — `mtp` for a
cell that names an MTP draft layer, `off` for a cell that names none — because a key left out is not "no drafter": it is the server's default,
and that default can be a drafter the cell never asked for, with its memory. For DeepSeek the key is not written: its drafter is the DSpark, and
`drafting.apply` leaves a model it was not made for with its own flags. The version the launcher was settled against is named once, as `KNOWS`,
and the refusal that says which version the launcher knows reads it, so the words and the pinned rules cannot name two versions.

Those words are only the words of the refusal: nothing in the launcher branches on a version number, because it reads the machine's own
`setup.py`. So a machine on an older Strata is refused by a name the launcher reads that its `setup.py` does not have, not by its age, and a
newer one is not refused for being newer. `KNOWS` names the version the pins were read from; the machine was moved to it on 2026-11-05, and the
cell that the pins describe was started from the board and answered on it.

A Strata update does not carry DeepSeek's engine: it is its own package, unpacked beside the engine
(`engine-dsv41/<version>-<platform>-<backend>`), so each version in use keeps its own copy. Checked on the machine 2026-11-05:
`~/Strata-v0.2.11` had none, `~/Strata-v0.2.9` still held the 0.1.56 package, and `setup.get_dsv41_engine` fetched 445 MB from
Strata's signed feed, checked the package signature and every file hash against its pins, and unpacked `0.1.57-linux-x86_64-cuda-cuda13`.
The launcher used to fetch it so at a DeepSeek cell's first start. It fetches nothing now: an engine fetched at a start would be the feed's
word of that day, not the one the package pins. The package `strata-ds` installs strata-dsv41 0.1.59 from the release of 0.2.13, by its
SHA-256 — the last DeepSeek engine Strata made, which its feeds keep frozen; a start without it is refused with the package named.

In a **Strata · DeepSeek** assembly, use **Compute target** to select the NVIDIA GPUs. **All** lets Strata use every
supported GPU it finds at start, which is also the behavior of saved assemblies without a selection. The form and the
machine's placement plan estimate GPU memory on the selected cards. The launcher checks those physical indices against
Strata's live inventory and passes the same set to its memory planner and server. If the selection names a card that
Strata cannot use, the start fails with the card's index. With only physical GPU 1 selected, the engine sees that card
as CUDA device 0 and uses tensor parallel degree 1.
