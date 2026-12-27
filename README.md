# LAMA CARAVAN

**L**ocal **A**nd **M**ulti-backend **A**daptive **C**omputation **A**nd **R**outing **A**cross **V**arious **A**I **N**odes.

Repository/service slug: `lama-caravan`.

Local control plane for LAMA CARAVAN: controller topology, proxy routing, and
per-host `llama.cpp` server assemblies.

On screen and in this README the model server you build and run on a machine is an *assembly*; the code and the API call it a cell (`cellId`, `/api/topology/server-cell/…`).

The app is intentionally dependency-light: three Rust programs on plain threads,
and static HTML/CSS/JS.

Active model requests show a compact reasoning-control badge, with requested and forwarded mode, effort or token budget in the details and request history. Parallel requests retain their own controls. Missing observations are shown as unavailable; an omitted field means the engine default, not disabled reasoning. The badge describes request parameters, not the model's current thinking phase.

The Disk tab of a machine's page lists every owned fast-disk cached quant, including incomplete split downloads. It shows measured bytes and part progress until completion. Deleting one quant requires confirmation of its exact file snapshot; live readers, active downloads and folder moves are refused. The library and foreign files remain intact.

## Why LAMA CARAVAN

The problem it solves: you have AI agents (OpenClaw, Hermes, anything speaking
the OpenAI API) burning tokens all day, a couple of machines with GPUs standing
mostly idle, and cloud subscriptions that are metered, rate-limited and see
your prompts. LAMA CARAVAN glues that into one system where **tokens are
processed wherever it makes sense right now** — locally when your hardware can
take it, in the cloud when it can't.

What that gives you in practice:

- **The OpenAI API, the way companies' gateways speak it.** A client gets one
  address and a key of its own, made with ＋ on the board, and sees every pool
  and every model that runs, but what is blocked for it in Routing: `model` in a
  request picks a pool or a model by its name, as OpenAI's API picks a model, and
  `GET /v1/models` lists them with what each does. Errors come in OpenAI's shape —
  401 for a key, 403 for a pool or a model blocked for the key, 404 for a model the
  caravan has not, 503 for one that does not run now, 429 with `Retry-After` at a
  limit, 400 for work a model does not do — and say nothing of the providers,
  accounts and machines behind a pool.
  Any OpenAI SDK works as is: set `base_url` and `api_key`.
- **Stable endpoints, whatever runs behind them.** A client keeps its address
  and its key — and never needs reconfiguring again. Swap the model, move it to
  another machine, reroute to the cloud: the client doesn't notice.
- **Cloud models for ANY app, not just agents.** The caravan holds the
  keys/OAuth, picks the pool's row, meters the spend and logs the requests: a
  transcription tool, a translator overlay or an IDE plugin calls the entry with
  a key of its own and speaks to `gpt-…`/OpenRouter/Anthropic without owning a
  single credential. Every app comes in the same way: one address, its own key.
  Chat Completions and the Responses API (`/v1/responses`, what Codex CLI
  speaks) both work, on API-key and subscription rows alike; a reasoning effort
  a model does not take goes as the nearest one its provider lists.
- **Local ⇄ cloud routing you can draw.** In Routing a client calls a pool or a
  model by the request's `model` — every one but what is blocked for it — and a
  pool is a list of rows — a subscription's
  model or a machine's model, mixed as you like. A machine's model is called by
  its name, not by a port: its scout serves every model of the machine at one
  address, its assemblies are the model's copies, and an assembly moved to another port
  touches no pool. The proxy tries the rows from the top and
  moves on at a limit, when a model is off, while it is busy and a later row
  is ready (at once, or after a patience you set), or on an error before the
  first byte; a started stream is never cut. A change holds from the next
  request, with no restart.
- **Queues instead of timeouts — one GPU can serve many agents.** Requests
  line up in each model's queue, and the waiting ones are *held*
  rather than dropped. See [One GPU, many agents](#one-gpu-many-agents) below —
  it is the feature people are most surprised by.
- **Money and privacy.** Local tokens cost electricity; the cloud is used only
  where you routed it. Usage & spend statistics show tokens/requests/costs per
  agent and per backend, so the routing pays for itself visibly. A QwenCloud
  Token Plan account also shows the provider's own credits — remainder, total
  and reset date, read from its cabinet after a one-time browser sign-in — and
  its night discounts per model, with the window and a live countdown.
  Sensitive agents can be pinned to local-only routes — those prompts never
  leave the LAN.
- **Your whole zoo of hardware as one fleet — client GPUs included.** Put the
  caravan-scout sidecar on a box whose GPU or CPU you want in the pool: its hardware and assemblies appear on
  the board, and you launch assemblies there remotely — **any of the eleven runners,
  on that host's own GPU or CPU**, models cached and shipped from the
  controller. Before starting you see a "will it fit" estimate against BOTH
  pools (RAM and VRAM) of that exact host; a running assembly shows what it
  *actually* holds, measured per-process from `nvidia-smi` — on the
  controller and on scout hosts alike. A machine that only *runs* agents
  needs nothing installed — see [Deployment model](#deployment-model-a-scout-only-where-there-is-hardware-to-share).
- **Eleven runners, one lifecycle.** An assembly is not just llama.cpp — pick the
  engine per assembly, and they all share the same cards, health checks,
  start/stop machinery and memory math:
  - 🦙 **llama.cpp** — GGUF; a model split across several cards and RAM, each card's share set by a handle on a map
    that places the model as llama.cpp's own fitting will; MTP speculative decoding, KV-cache control
  - 🌱 **PrismML** — the PrismML llama.cpp fork for Bonsai GGUF (PQ2_0/PTQ1_0), run from an installed version of
    its package ([docs/prismml.md](docs/prismml.md))
  - ⚡ **vLLM** — safetensors (AWQ/GPTQ everywhere, NVFP4/FP8 on new GPUs), continuous batching; run from an
    installed version of its package, whose pins keep every dependency fixed
  - 🪨 **Strata** — Qwen3.8-Flash-Next (177B, GSQ-RCO 2- to 3.5-bit GGUF, and
    Unsloth's ~4-bit packs) on one card, its experts streamed to the card; the
    engine is installed from its package (`engines/strata`, and `engines/strata-ds`
    for DeepSeek-V4.1-Flash, frozen on v0.2.13.1, the last Strata that runs it),
    and the model and its MTP draft layer come from the
    library like any GGUF. The scout refreshes the available server flags after a package update.
    The Strata form offers packed MTP layers it can identify
    from their headers. It shows when no draft is selected. Which packs there are
    (the original, the Coder, Swift 1.5, Unsloth's) and what each asks of the
    machine: [docs/strata-models.md](docs/strata-models.md).
    From Strata v0.2.32, a Qwen4-35B-A3B `.strata` build runs on Strata's main engine `strata`. Strata converts it
    at the start into the cell's scratch folder, once for a cell that caches its models.
    For **Strata · DeepSeek**, choose the GPUs under Compute target in the assembly form.
    The default is to use all supported GPUs on the machine.
  - 🦾 **GR00T** — a robot policy (NVIDIA GR00T N1.7): camera frames, the
    robot's state and an instruction in, a chunk of actions out, at
    `POST /v1/robot/predict` — through the entry like any model
    ([docs/robot-policy-api.md](docs/robot-policy-api.md)). An agent
    installs NVIDIA's own Isaac-GR00T runtime once, by its package; the
    checkpoint and its Cosmos-Reason2 backbone come from the library
  - 🎙️ **whisper** — speech-to-text (faster-whisper). Download the CTranslate2
    model in `/hf` and pick its size in the assembly editor. Whisper opens the
    model offline. The request sets the language.
  - 🌙 **moonshine** — CPU-only speech (Moonshine v2), both directions: STT
    that beats Whisper large-v3 accuracy on English at 250M params (also
    es/zh/ja/ko/vi/uk/ar — no Russian), and stock-voice TTS for 20 locales
    including Russian and Ukrainian — GPUs stay free for LLMs
  - 📝 **transcribe.cpp** — GGUF speech-to-text on the ggml runtime; one build
    runs GigaAM, Parakeet, Canary, Whisper and more, chosen by the file in the
    ordinary model picker. The best free **Russian** recognizer of the set —
    GigaAM-v3 near 8% WER against 21-25% for whisper large-v3, cased and
    punctuated, from a 260 MB file
  - 🌐 **Seamless** — speech to translated text in one model (SeamlessM4T v2):
    a Russian sentence in, an English transcript out
  - The assemblies that hear — moonshine, transcribe.cpp, Seamless, LFM2.5-Audio — read a WAV themselves and webm, ogg,
    mp3 or m4a (what a browser and Open WebUI send) through the machine's `ffmpeg`, refusing with the reason where
    there is none; whisper reads them all through faster-whisper
  - 🔄 **NLLB** — text translation (NLLB-200), the same card and lifecycle as
    every other assembly. Download the checkpoint in `/hf`; NLLB opens it offline
  - 🛠️ **Custom command** — any process that listens on `127.0.0.1:$PORT` becomes a
    managed assembly: health-checked, logged, restarted (the scout reaches an assembly on its machine's loopback; the
    network sees one port of the machine, the scout's)
- **🦜 Voice clone is a runner.** XTTS-v2, CosyVoice2 or F5-TTS, the engine picked on its tab: a text read out in
  a voice taken from a few seconds of a sample, through OpenAI's `POST /v1/audio/speech` — the board's 🎙 window
  and Open WebUI talk to it as to Qwen3-TTS — with a voice kept on the machine under a name, and the voice app's
  own `/v1/audio/speech-clone`. Until 1.3.611 these were custom commands from three presets. CosyVoice2 is the
  engine whose weights allow commercial use (see [Model licences](#model-licences)); on Blackwell GPUs its venv
  needs the cu128 torch noted in [Tested versions](#tested-versions).
- **Try text chat with a saved assembly.** For an engine outside the catalog with its own launch line, the assembly window
  offers a chat trial when the library identifies its file as a text or vision-language model. The first message you send tests
  the engine’s OpenAI chat endpoint. The launch line alone does not establish compatibility.
- **Talk to a voice model from its card.** 🎙 on a running assembly of a model that speaks or hears — Qwen3-Omni,
  Step-Audio 2, LFM2.5-Audio, Qwen3-TTS, the speech recognizers, a llama.cpp model whose server says it hears —
  opens a window over the board: record a question in the browser, hear and read the answer, see how long it took.
  The controller asks the assembly (`POST /api/cell-talk`), so the https board talks to a plain-http assembly. A Qwen3-TTS
  assembly reads a text in the voice of a sample recorded there — on your word that the voice is yours or its owner
  agreed — and keeps that voice under a name, for Open WebUI or any client to ask for.
- **One compute-target switch.** Every assembly picks **CPU / GPU / auto** with one
  control (options a runner can't do are disabled); a multi-GPU host fans out
  into per-card chips or a checklist, and llama.cpp gets the right
  device/split/threads flags written for it.
- **Models from HuggingFace in two clicks.** The built-in HF browser searches
  GGUF repos, shows quants with sizes and benchmark badges, downloads
  multi-part files straight into the controller's model directory, and keeps
  your own comment on each model, written there or on `/models` — one text for both.
- **You see everything.** A live topology board (cables light up with real
  traffic), per-request history with timings and error kinds, incident badges,
  GPU/CPU/token-speed monitors.
- **Little to install.** The controller is two programs and a folder of static
  files, the scout one static program; no database server, no external services,
  Docker optional (see the quick start). State lives in plain JSON files
  (hot-reloadable, git-diffable, backed up by copying), and a machine with a scout
  has one systemd user unit.

A concrete day with it: your coding agents hammer a local Qwen on the desktop
GPU all night; in the morning the GPU serves a bigger model for a research
agent, and their pool goes on to its next row, a subscription provider; one
agent with confidential data stays pinned to the local route; a
transcribe.cpp assembly turns Russian speech into cased, punctuated text
(GigaAM-v3) while a CosyVoice assembly answers in a cloned voice — a
voice-translation app on the LAN finds both by the engine self-ID their
`/health` publishes; and the spend chart shows what all of that would have
cost in cloud tokens.

The long version of that day — with the Routing page that implements it — lives in
[docs/day-with-the-caravan.md](docs/day-with-the-caravan.md).

## Deployment model: a scout only where there is hardware to share

**caravan-scout (`rust/crates/scout`) runs only on machines that share
hardware.** It is the sidecar of a box with a GPU (or
spare CPU) you want in the pool: it reports the machine — GPUs and what runs
on them, CPU/RAM, assemblies, the llama.cpp build — runs the assemblies the controller
configures, and keeps llama.cpp current. On a Mac with Apple Silicon it reports
the machine and runs no assemblies.

Adding such a box takes two steps. **Machines → ＋ Add scout** on the board shows
one command; run it on the box (Linux on x86_64, or a Mac with Apple Silicon): `curl -fsSL
<controller>/scout/install.sh | bash`. It takes the scout of the box's kind from the controller,
installs python3 where Linux has none (no engine: an agent installs llama.cpp and the others on
the box, by the words of **Install an engine** on `/engines`; on a Mac nothing more), starts the scout — a systemd user
service on Linux, a launchd agent of the user on a Mac, which needs that user logged in at the
screen, automatic login on a Mac that runs unattended — and prints its address and
port. Back on the board: that address, Connect — the controller pairs the scout
itself and hands it the fleet token. From then on the box is a machine node, and
its assemblies are launched from there; its ✕ lets go again. A new version comes by
itself: once the controller runs a new release, it hands it to each machine whose
scout in it is another program, at that machine's next report, and to a busy one a
little later. The machine's ⋯ menu, **Update the scout**, does the same by hand.
Assemblies that run keep running while it restarts, and it restarts only once the requests
passing through it are answered, ten minutes at the most. A controller whose release carries
no scout has none to hand out and says so: [Install On the controller](#install-on-the-controller)
says how a release gets one.

The machine's page links to its **hardware map** (`/hardware?host=<machine>`): its parts where they
stand and the speed of every link between them — PCIe generation and width of each card and disk,
memory channels, SATA, network, a RAID's members — and the paths a model takes from a disk to a card.
The scout reads it without root: on Linux from `/sys`, `udevadm`, `nvidia-smi` and `ethtool`; on a Mac
from `system_profiler`, `sysctl`, `ioreg` and `ifconfig`, where the map is one chip whose processor,
graphics and neural engine read one memory. What a machine cannot tell an admin gives beside the part:
a disk's rated speed is written; a card's or a disk's slot is chosen on a schematic of the board's slots
when the board is in the caravan's reference (only the slots that fit the part glow, and when one alone
fits, the page names it), and written by hand on any other board. A figure nobody told is drawn as not
known, never zero.

A machine that merely *runs agents* installs nothing. Each agent is a client
of the entry, made **on the board**: ＋ in the Clients column asks a name,
then shows its key once. The agent calls the entry's
address with that key — that is the whole integration. A client is known by its
record's id and has no port number of its own; a route of the older kind, made with a
port of its own, is retired at the controller's start: make it a client. A machine that does both shows up
twice: as a machine with its hardware and as its agents' client cards.

Why: fewer moving parts on machines that gain nothing from a sidecar, a
clearer support boundary ("what do I need to install?" — nothing, unless you
are sharing a GPU), and expectations that match what the feature does: the
scout is a hardware donor's sidecar, not a registry of everything that runs on
your network.

Since scout 2.0 (controller 1.3.353+) this is the whole architecture: a scout
says nothing about agents; client and agent cards are the operator's records,
and no report creates, rewrites or deletes them; a client's liveness is its
agents' traffic — idle after 12 hours without a request, the same on the
board and in Routing; a machine whose scout went silent is marked on its
node, and its ✕ lets go of the scout and removes the machine without touching any client.

## One GPU, many agents

<a id="one-gpu-many-agents"></a>

Three agents ask for 30 minutes of GPU each, at the same moment, and you own
one card.

Without a queue you get one answer and two casualties: the other agents sit
watching a silent socket, hit their own read timeout at a minute or two, and
give up with *"nobody is processing my tokens"*. The work is not slow — it is
**lost**, along with whatever chain of steps the agent was in the middle of.

With the caravan the same three finish in about 90 minutes, one after another,
and nobody drops:

```
agent A ──┐                    ┌── 0–30 min ── answer
agent B ──┼── one proxy queue ─┼── 30–60 min ─ answer
agent C ──┘   (per upstream)   └── 60–90 min ─ answer
              waiting agents stay connected
```

**How the waiting one survives.** A queued request is not a paused request: the
proxy answers immediately and keeps the stream alive, sending a keepalive frame
about every 20 s until real tokens start flowing. The shape of
that frame is the whole trick, and it was found the hard way — clients reset
their read timeout
**only on chunks that carry actual token text**. SSE comments, role-only chunks
and `content: null` are ignored by them, so the obvious keepalives did nothing.
The caravan sends a `reasoning_content` delta instead: it counts as token
activity for the timer, but lands in the model's *thinking* channel, so it
never pollutes the visible answer. From the agent's side the request looks
exactly like a slow model that is already working.

**What bounds the wait.** By default, the client's *own* timeout: the request
waits until the client gives up. Routing says how long the clients wait — one
setting for all, 60 minutes unless you say otherwise; give your agents that
timeout — and shows by it how long a running request's client still waits.
Set a limit for the models' queue and a request with nowhere else to go waits
that long, then gets an honest 503.

**What the queue is not.** It is not one global line: each request competes
only for the slots of *its own* model, and the slot count is read from that
server's real `--parallel`. Inside a model's queue the order is plain arrival
order: at the entry no request has priority, and none takes a slot back from
another. An agent that hangs up leaves the queue
immediately instead of holding a place. The queue is the model's, however many
pools send it requests, and a request whose pool has a ready row further on
does not wait to the end — after the patience (0 by default: at once) it goes
on to that row. The patience and the limit are one pair for every model, set
in seconds and minutes from the head of Routing's Models column. Routing shows
each model's queue: "1 of 1 · 2 waiting" on its line, and in its strip who
holds the slots and each waiting request on a scale up to the moment it
leaves. When an update replaces the proxy, the original process finishes each
request it accepted. Routing and the controller still count its waiting requests
and active answers. Clients keep their original deadlines and need no retry (#740).

An on-demand group keeps its requested assemblies on one card while they fit.
The group compares the waiting assembly's last measured startup cost with the card's available memory.
A model takes more memory while it answers than at its start, so two stand side by side only where the card holds both at work (issue #761).
The group goes by the most each was seen to hold of a card.
A model that has not answered yet, or that nobody measured, counts as its last start and a margin: 5 %, at least 1 GiB.
Where the card does not hold both, they take turns, and Routing says that the model waits its turn.
To estimate how much video memory a stop would free, it uses the running copy's current process measurements on that card
when available. Otherwise it keeps the earlier estimate. The two figures are never added together.
When space runs out, an idle assembly can give up its place after its minimum stay and the group's wait for its agent:
the seconds an agent may take between an answer and its next request (issue #744).
If the proxy has no recent answer for that assembly, idle time counts from its arrival on the card.
The scout applies its normal checks when it receives the start request.
The machine page shows the first assembly and the count in the card caption, and the
state of each assembly in the list beside the lanes. Routing shows the controller's
reason below the queue when an assembly waits for space, starts, or cannot start.
When a start fails, the machine's list and Routing's pool rows show why until the
assembly starts, leaves the group, or the group switches on or off or changes its card.
Routing finds the reason by the model's output ID (issues #304, #468 and #471).

You can write to a stopped assembly of a switched-on group from the machine's page (issue #746). Select it in **Assemblies**. It opens on its
**Talk** tab: over the message field the page says who is on the card, whether it gives the card up and how long the last start took.
The group moves only an assembly whose last run it has figures of. One whose settings you saved while it runs stays on the card until you stop
it, and the page names it. One never measured is started beside whoever is there, and the page says that the room may be too little.

The message waits in the group's queue with the programs' requests, the group changes the assembly by the same rule, and the answer comes into the
same talk. While it waits you see for how long, what the card waits for, and Cancel. If there is no answer, the page says why and puts your text
and pictures back into the field. Leave the page, and the message leaves the queue. An assembly that answers you keeps its card until the answer
ends.

In **Assemblies**, select a row to inspect the assembly. Drag the six dots to a group to add it, to another group to move it, or to **Outside groups** to take it out. Hold it at the edge of the list and the list scrolls. If the controller refuses the move, the reason stays visible after you release the pointer. If it refuses to switch a group on or off, the switch stays where it was with an «!» beside it: point at either to read why. If two assemblies share a request name, change `MODEL_NAME` for one of the two IDs shown.

An assembly that joins an on-demand group starts copying its model files to the machine's SSD cache before its first start. The machine page shows the copy's parts as they arrive. Later starts read the same files from that disk, even when the model cache is off. Stopping the assembly keeps the copy. Removing it from the group lets the shelf evict the copy when it needs the space.

**The honest part.** Everything still takes 90 minutes: the queue buys you
*completion instead of collapse*, not speed. And the keepalive only exists for
**streaming** requests — a non-streaming client sitting in the queue is still
just a client waiting on a silent socket, and survives only if its own timeout
is long enough. Details in [docs/backend-proxy.md](docs/backend-proxy.md).

## Quick start

The fastest way to look around: the controller with its proxy, no models inside. Neither
program runs a model itself: assemblies run on machines with a scout — the controller's own
machine included, with a scout installed on it like on any other.

With Docker, which builds it all, the scout it hands out included:

```bash
git clone https://github.com/thepr0metheus/lama-caravan.git
cd lama-caravan
TZ=Europe/Berlin LLAMA_TOPOLOGY_SERVER_IP=<this-machine's-address> docker compose up -d --build
# open http://<this-machine>:7990
```

Without it, you build it with the compiler `rust/rust-toolchain.toml` names:

```bash
git clone https://github.com/thepr0metheus/lama-caravan.git
cd lama-caravan
(cd rust && cargo build --locked --release -p admin -p proxy)

# A release is one folder: the programs, the board's files, the cell servers.
mkdir -p ~/caravan/release/bin ~/caravan/data
cp rust/target/release/caravan-admin ~/caravan/release/
cp rust/target/release/caravan-proxy ~/caravan/release/bin/
git archive HEAD static cells VERSION | tar -xm -C ~/caravan/release

CARAVAN_ROOT=~/caravan/release CARAVAN_DATA_DIR=~/caravan/data ~/caravan/release/caravan-admin
# open http://<this-machine>:7990
```

`CARAVAN_ROOT` says where the release is. `CARAVAN_DATA_DIR` is where all state lives:
config, accounts, token history, logs and downloaded models; the proxy does not start
without it. The first page is `/setup`, which makes the first account, and the entry
opens by itself on port 23999.

Models are **not** served by the controller: on each GPU machine run the command
**Machines → ＋ Add scout** shows, then enter the address it prints there: the controller
pairs the scout, and its assemblies appear on the board. A release hands out a scout only when
it carries one: [Install On the controller](#install-on-the-controller).

In a container two more settings are required, `TZ` and `LLAMA_TOPOLOGY_SERVER_IP`:
[docs/operations.md](docs/operations.md#controller-in-a-container).

## Models directory layout

`/hf` downloads land as `<model-name>/<author>/<quant>/<file>.gguf`, e.g.
`gemma-4-12B-it-GGUF/bartowski/Q8_0/gemma-4-12B-it-Q8_0.gguf`. When adding
models by hand, any subfolder under the models dir is scanned — but following
the same layout keeps the model pickers, the disk-cleanup modal and
multi-part grouping tidy (parts `…-00001-of-00004.gguf` belong together).
A repository with many files is read to its last page, and a gated one (its terms are accepted on its
Hugging Face page) opens that page in a new window when the hub refuses its files.

**Models → Import models** brings files from your computer or direct HTTP/HTTPS links into that same
`model / author / quant / file` layout, including `.basalt` packs and split models. The dialog previews the
destination and lets you rename files from links. Existing files are refused. Browser uploads travel in
bounded chunks; after a pause or controller restart, select the same files to resume at their saved offsets.
Direct downloads use the normal resumable queue and never inherit a Hugging Face credential. Importing a
file does not install an engine or establish that the engine supports the model.

## How a model reaches a machine

### Basalt packs

Basalt is a registered engine for single-file `.basalt` packs of Qwen3.8-Flash-Next and DeepSeek-V4.1-Flash.
It needs Linux x86-64, Python 3.11+, CUDA 13 and a Blackwell `sm_120` main GPU (for example RTX 5090); a GGUF cannot be
selected directly. Its package ([`engines/basalt/engine.toml`](engines/basalt/engine.toml)) installs the checksum-pinned 0.5.5
Linux release and its isolated venv into `~/engines/basalt/0.5.5`, through the machine's scout and without sudo; an assembly
then runs on that folder, and a machine that installed the release before the package runs that install until it is removed
— the launcher installs nothing. Each assembly serves one pack and owns its log/conversation cache; its model
uses the chosen fast-disk folder. The context, parallel slots (1–8), and KV type are common launch settings.
For two cards, see [Basalt versions, GPU order and build confirmation](docs/basalt.md#две-карты). The package pin stays at 0.5.5.
A release installed in a folder of its own, `~/engines/basalt/<version>`, takes its rules by the number of the folder: 0.8.0 and
newer speak only the words of 0.8.0's flag table for the build's model ([own folder](docs/basalt.md#версия-в-своей-папке-713)).
Leave KV at `auto` to retain the pack's engine-specific default, since Qwen and DeepSeek differ; from 0.5.5 a Qwen3.8-Flash-Next pack
with more than one slot needs KV `int8`, and the engine refuses any other type at the start, naming it.
In Assembly Settings, **Image input** offers `dynamic` for packs with a built-in vision projector. The default is `off`.
Changing the mode takes effect at the next start.
The adapter keeps a model that is still loading at HTTP 503 and exposes a Prometheus view to Caravan's
scraper while retaining Basalt's JSON metrics for its own page; between requests that view carries the last finished request's
speeds, which Basalt keeps in its metrics, so the Speed tile says the last speed rather than that no request was measured.
The scout prefers Basalt's JSON metrics for live request counts and rates and also reads the adapter's Prometheus view when served.

Download a pack from [the publisher's collection](https://huggingface.co/jesdga/Qwen3.8-Flash-Next-Basalt)
in the Hugging Face browser, or use **Models → Import models** for a direct URL or a local file. The file
lands under `model / author / quant` and appears in the machine's picker. Choose Basalt, its quant, a
Blackwell GPU and Start. The model's disk size is not its VRAM requirement: the engine budgets the card's
expert cache, leaves 256 MiB free on the GPU and 2048 MiB in RAM, and can keep experts on SSD. Before the
start, the form weighs what the cell will hold of the machine's RAM — the pack's dense side, the experts
the engine keeps resident by its own placement rule over the machine's free memory, the window's KV tail,
the serve buffers and the MTP draft — and the memory scope's ceiling is sized over that sum; a part nobody
can weigh stays named as unknown, never zero (issue #203). The board shows measured process memory once it starts.

The integration pins Basalt **0.5.5**, Linux x64 archive SHA256
`89da792322248de80d9866dea87f2869fe595ed8311008572405fd3cea5b9c08`; its `.basalt` format is version 2, as 0.3.2's was,
so the packs of before are read as they are.
Its server/cache adapter is held to launcher tests; serving a real pack is a separate live check.
The upstream image dependency is updated to Pillow 13.0.0 before installation (0.5.5 still pins 12.3.0).
A security review of 0.3.2 on 2026-11-11 found no ClamAV detection in its archive, and no credential request, cloud
activation, autostart or telemetry in the install, start and network paths it read: a signature scan and a targeted
review, not a full audit.
[Download links and launch steps in Caravan](docs/basalt.md) include the first pack and a conservative starting configuration.

### Transfer and cache

The models live with the controller, in its models directory. A machine with a scout needs no share mounted: it gets
what it runs through the controller, over HTTPS, in one of two ways. The machine's page chooses.

- **With a cache** (the default). The scout copies the model to its own disk the first time an assembly asks for it, then
  starts from the copy. The scout reserves 20 GiB per file system and makes room only for new downloads.
  For each listed file the scout reports its size, current use and the last confirmed launch when known.
  Copies in different folders keep separate histories. A failed attempt does not advance the date.
  Assemblies waiting for the same file share its copy progress, including after an earlier assembly was
  stopped: the waiting assembly shows the current file, bytes, speed and time remaining instead of a silent start.
  Stopping an assembly also stops the check and the copy of its files, unless another assembly or an on-demand
  group needs them. Within five seconds the unfinished file is gone and its room is free. Whole parts of a split
  model and whole files of a model folder stay on the disk, and the next start goes on from them. An assembly started
  again in those seconds goes on with the same copy.
- **With no cache** (*Turn off*). Nothing lands on the disk, and what the cache held goes. The scout shows the
  controller's files as a read-only folder, a FUSE mount, and the assembly reads its model from there as it would from a
  disk: only the parts it asks for cross the network, into the system's page cache and then the card. A second start of
  the same model reads from the page cache and takes seconds. The machine needs `fuse3`; without it, or when you prefer
  it, name a folder where the models directory is mounted, and the assembly reads from there. The scout looks at that
  folder before the cache turns off — whether it is there, and how many models lie in it — and a machine with neither
  `fuse3` nor a known folder (a Mac, for one) is told so before any path is asked.

The mount sits in the scout's folder (`library-view`), so `du` counts what it shows: use `du -x`, or `df`, to see the disk.

The engines that need a fast disk (Strata, InferSSD, Basalt) keep their models in a folder of its own — the SSD cache —
on the disk chosen on the machine’s page (*Disk → Choose disk*), whatever the
cache does: while it answers an engine reads its model there at random — Strata's table of n-grams alone is 29 GB — and through the
controller or from an HDD it stalls, so the folder belongs on an SSD; the row says so, and warns in red when the system
says the disk spins. The two folders share one reserve when the scout confirms that both are on the same file system.
Old folder limits have no effect on downloads. Updating the scout, restarting it or reading its report never moves or
removes models. An explicit disk selection directs future downloads there and leaves the existing files in place.

Open **Disk** on the machine page to see the free space, the reserve and the room left for new files on each
confirmed disk. Volumes with the same capacity can be different disks. The list searches both folders and puts
active models first. Expand a row to see its files. **Models without a breakdown** accounts for model bytes outside
the listed groups, including files at the root. Support files and engine data are listed separately. **Folders and
maintenance** keeps the existing manual operations and confirmations. Older scouts keep their own controls.

To check a download, select a model, engine and file in the assembly. Then open **Disk** and select **Check space**
as an administrator. The scout estimates the remaining space and lists the copies it would remove, in order and with the reason.
If they would not suffice, the drawer shows the shortfall and nothing is removed. If file sizes, copies or the
destination are uncertain, wait for a complete report or check again. Opening the drawer and checking space
never start a download or reserve or remove files. The scout checks the actual start again.

The scout counts all missing files of a start or group request, including split weights, projectors and drafts.
When necessary it frees space automatically. First go copies that never came whole. Then go copies that no longer match the library: the library
has another whole file under that name, or no file at all, and then no assembly may need the copy. Then go the copies least recently run.
A copy with no file in the library first gets a hidden name in its folder, `.caravan-leaving-…`, and the scout asks about it one last time: an
assembly saved meanwhile keeps it. A start that needs it, and a scout that starts again, give the name back. The parts of a model that no library
has go together or stay together: one that an assembly or a program needs keeps them all.
**Check space** lists the copies that do not match the library: what it has in their place, what becomes of each, and the assemblies a copy
stays for. The scout checks that the local file is still the download it recorded. Another mark on the library's file does not make it another
file: the scout compares the local and remote files byte for byte. This can read the entire file over the network. It only does so for a download
or an explicit estimate that needs space. A folder qualifies only with a matching completion record and no links or extra entries. The scout
keeps active and promised files, files it cannot tell of, and engine data. If the library does not answer, or cannot be read to its end, no copy
goes for want of a pair there. If the safe copies cannot cover the deficit, it reports the missing bytes before deleting
anything. With 183 GiB free, a 200 GiB request
needs 37 GiB more including the reserve. A cached model can still start without free space.

An InferSSD assembly, the other server of DeepSeek-V4.1-Flash beside Strata · DeepSeek, keeps its model in the same folder:
it reads the model's experts from the disk while it answers, so it needs the same fast disk, and a DeepSeek-V4.1 GGUF opens
both tabs. Its package ([`engines/inferssd/engine.toml`](engines/inferssd/engine.toml)) builds wici-ai's engine on the machine
through its scout, without sudo, into `~/engines/inferssd/v0.1.1`: the source of one pinned commit (tag v0.1.1), its venv, and the
CUDA build of its server, in 2–12 minutes; the build needs the CUDA toolkit and liburing's headers, which the machine's owner
installs once (`liburing-dev` on Debian and Ubuntu). An assembly then runs on that folder, and a machine whose launcher built the
engine before the package runs that build until it is removed — the launcher installs nothing. It runs on the one card the form
pins and takes it whole.
The runtime uses InferSSD's typed launch: each assembly has its own RAM envelope, lease, prompt cache and launch receipts
beside its staged model. It listens on loopback and owns its systemd scope; retired launch environment aliases are removed.
Its server starts with `--metrics`, so its Power step says the speed of the last request as a llama.cpp assembly's does, and its
window — 32768, a number of its launcher's line — beside the window its model was trained for.

## Screenshots

These were taken on [the stand](docs/stand.md), the main board and Routing on 2026-12-27, the machine page and
`/hf` on 2026-12-07: the machine (`sierra-pc`), its two cards, the entry's address and the clients are made up,
the models are GGUF headers with no weights behind them, and the running assemblies are a stand-in that
computes nothing — a stand's, not a real fleet's. The disk figures are those of the computer the stand ran on,
and the `/hf` picture shows what Hugging Face answered that day.

The main board, in three columns — the entry's address and its clients on the left (Open WebUI is
built in, any other client gets a key of its own), each with its recent requests as marks;
the Routing card in the middle, with how many clients and how many pools there are; on the right the
machines, each card with what runs on it and its history, and the cloud providers:

![Main board](docs/screenshots/board.png)

The machine page shows a lane for each GPU, RAM and each reported model disk. The metric switch applies to GPUs and RAM.
The GPU with the most memory takes the full width, and the lane of any other GPU is shorter in proportion to its memory.
RAM and disk lanes always take the full width.
A disk shows free space on its bar or in the key below it. Its right column always shows the lowest drive health
(100% minus wear, limited to zero). If any member has no wear reading, the column shows a dash.
Hover over the lane or open it by click, tap or Enter for the readings of each drive. On Linux the scout reads
UDisks2 through the system bus in the background, without prompting for privileges. The state and heartbeat
carry optional `drives` under `modelCache.disk` and `modelCache.work.disk` (temperatures in kelvin, data totals in bytes). An assembly that is loading its model already holds memory: it lies there as its own
blocks, striped, and its row among the assemblies on their way says how much it holds so far. An assembly being stopped keeps its memory
its own until its machine frees it: its blocks fade under dashes, its row stays with the running ones, saying what it still holds, where it
lay and that it is stopping, and «stopped» and «ready to start» come only once the card says the memory is free. Its head says how many assemblies run, and how many are in error: a press on that count
opens the window of the next one. From a Start until the assembly runs the head says which one is starting (a long name cut short, whole in
its hover), or how many. While an assembly answers a request the board's drops run along its blocks,
and the line under its name says how many requests it answers, how many wait and how fast. The list beside the rack shows the model name
and, right after it, its total memory in GB — its cards and, for a runner that keeps a share of its weights in RAM (Basalt, Strata,
InferSSD), its own piece of the RAM, which the RAM lane draws as its block; a piece nobody measured is said as «RAM not measured», never as
the system's; placement is shown on the lanes. A stopped Basalt or Strata assembly shows the most memory its runs used, GPU and RAM
together, and no figure before its first run. Its tooltip gives the figure for each place, the date of the measurement and the RAM limit.
Hover over an assembly on a lane or in the list, focus it with the keyboard or tap it to see its limits on the RAM lane. A dashed line shows
its Linux memory threshold (`MemoryHigh`), and a solid line shows a distinct hard limit (`MemoryMax`), each with its figure under the lane.
The lines show the distance from the RAM charged to the assembly to each limit. The block and row tooltips give the figures or report
missing readings. The limits reserve no RAM.
A part of the model — llama.cpp's table of n-grams, its experts, the projector of a vision model — is dragged from «Parts of the assembly»
onto a card, the RAM or the disk: each lane says before the drop whether it takes the part and why not, and the caravan advises a place
(issues #504, #514, #517).
Each group of the list has its caption alone and rows that name their model (issue #157);
each row wears the icon of its engine at its left, ◌ for one with none (issue #156); and a stopped assembly says when it last stopped, as the
controller heard it in its machine's reports — «16.11, 11:42» in the page's language, whole in its hover — or «not started yet», or «time
not known», never a made-up date (issue #158). Under the rack a launch is built for the model picked in one
block of one height, a path on the side: at the left a state line (a lamp, what is happening and what to do next), then the path itself —
Model → 1 Engine → 2 Quant → 3 Settings → the Lock assembly switch → 4 Place → the Power switch — and at the right the stage with the
node pressed. A node says what stands there — in two lines at most, the whole of it in its hover — wears a dot of its colour (engines blue,
quants yellow, settings green), a tick once done, and a frame when it is the next step to take. The block is low, and reaches the window's bottom: the
nodes scroll in a room of their own under the state line, read from the top — another assembly or a new draft starts there, and a node
out of sight is brought in with as many nodes before it as fit. On a phone the block is one column: the path a horizontal strip of steps on
top, the stage the whole width under it (issue #268). The stage of a step holds its cards in a grid, with «✕ Clear the pick» over them; the
Quant step shows the model's files as bars (issue #749): one file is one bar, the worst quality at the left (issue #263), as high as the file is
large, with the quant's name and the size in GiB under it. Bars of one grade share a coloured line with its words, and dashed lines over them are the
memory of the machine's cards. A file on the machine is filled and has a «✓»; one that is not stands in a dashed frame, and a press only shows it: the
line over the bars says what it is, and its «Download» opens /hf with that file ticked, no download starts. A quant nobody weighed
(UD-…) stands among its own by nominal bits, grey and «not graded» (issue #73, #210); the bar of a whole file is pressed,
or carried onto the path with the mouse, and the stage moves on. Every registered engine stays there: the ones that run the model first,
the others folded under «Other engines · N ▸», which opens them — dim, each saying why under its name — and stays as it was left while
the page is open; the last tile opens the shared engine catalog. An engine's ellipsis
opens a compact card beside it, with its availability, reason and a button to choose it when compatible; an administrator can block the
engine for this model there — a blocked engine is bright red and cannot be picked or carried, and Remove block makes it selectable again.
This choice is shared across machines and leaves existing assemblies running. The Model node shows the model's facts with the links to /models and
Hugging Face, and its Description, Parameters and Comment from /models as a list of rows — an empty one a single line with its «＋ Add», a written
one the width of the stage — each saying when it is empty or not read yet, and all three written here, in the same box (issue #276). The
Engine node shows the owner's note on the engine picked under the cards — until he writes one, the engine's own description where its
runner has one (InferSSD: what it takes and what to expect, from its trial run) — and the engine's hovers say the same, but on /hf,
whose own small dictionary does not carry it; the engine editor shows that description as the empty note field's placeholder. The Settings
node is one table, a setting a row, the same for a new assembly and for a saved one (issue #752): its star, its name, its field, what it does and
its words in the launch command. The main settings stand first — the context window, the parallel requests, the KV-cache type, the temperature, top-p,
top-k and min-p —, then those with a star, then the others by their groups. Over a new assembly's table stand the sets, tiles of one height: the
maker's, the caravan's defaults, yours, those of the assemblies, each named by its quant and number, and the draft, which holds what you change over
a set: the set itself stays as it was. The launch command stands under the table, wherever the table is scrolled to. Lock assembly fixes the values; locked, the Place node holds the assembly as a card carried onto a card or RAM of the rack, with
the plan's line and its Cancel, and what it takes on the card and in RAM — a share of RAM nobody weighs before it runs is said as such.
Releasing keeps the selections. Locked, a one-card launch is drawn where it fits best: the card an assembly of the same file is pinned to on this
machine, else the card with the most room. InferSSD's launcher takes the machine's free RAM at its start less 0.5 GB: its place says that
share, the RAM lane draws it dashed with what stays free, and «won't fit now» comes when that would leave its launcher no more than 0.5 GB.
Another runner that keeps a share of its weights in RAM (Basalt, Strata) says on the RAM lane and in the
plan that this share is not known before it runs, and a Basalt card's memory is its cache's budget, not the pack's size. The Power switch
becomes available after a valid placement is chosen. Both switches are tiles with one plate in them, Lock assembly framed in blue and Power in red:
the plate stands at the top in its switch's colour while it is on, at the bottom and grey while it is off, amber and blinking while the model
starts or stops, hollow when the start failed; a faded tile may not be pressed, and the line beside it says why. The word Power beside its tile, with its ▸, is a press of its own and opens
the Power node, which lists what a start still waits for, each line with its reason; the tile alone turns the power. Starting and stopping ask for confirmation. Every question there — a start, a stop, a delete, a launch not
made yet — names the assembly as the page shows it: vendor/model · quant. A quant whose last start on this machine did not load with its
engine — llama.cpp's own words, «wrong number of tensors» — is dim on its card and on every saved assembly of it, with the cause, the
engine's build and the day; it may still be started on purpose, and the start asks once, naming the error. The controller keeps that in
its store and lets it go by itself when the file or the engine's build changes, or once the file loads; only llama.cpp's own server is
read so, and a file never tried says nothing — not checked, never «loads» (issue #155). With no model picked the stage says how a launch is made, in three
steps. When inspecting a running assembly, its Lock assembly switch may not be pressed; reduced
motion is respected. No separate settings window or automatic recommendation banner opens. The «Models» tab at the right edge holds a compact table with a head over each column —
Model (with its repository), Work, Engines (the engines it is marked for, each named in its hover), Context, Size and Rating; a head pressed
sorts by its column, again turns the order round, a third time brings back the usual order (by name). Every row looks the same; the model
picked is the one row ringed in the accent. The «Disk» tab under it
holds the two model folders and the disk space they share. In the
picture a running assembly is selected, at its Place step:

![Machine page](docs/screenshots/machine.png)

The memory map rotates one column across all devices every five seconds. Use the arrows, pause or
choose 3, 5, 10 or 15 seconds. Select a device name to see details and press Escape to return.
Free space shows the current reading. A GPU estimate marked ≈ uses total minus used when the
reading is missing. Remaining space uses the placement plan when available. Folders on
the same reported device share one bar. Disk details estimate how much can be added while leaving
20 GiB free, without assuming any cleanup. If free space is already below 20 GiB, the
shortfall includes the missing reserve. Selecting a running assembly keeps the measured usage
on the bars. Device details show its estimated parts. A placement change marks the affected
bars with a forecast. A replacement credits only the selected copy's measured usage on each
card. A separate launch gets no credit. The RAM forecast shows the weights and the margin
below the launch limit after the reserve.

After you lock a new assembly, the train below the bars shows the model and the parts its engine
can place separately. If the engine needs a GPU, choose one in the model wagon. A suggested GPU
does not start the assembly. Drag a wagon to a lane or select the wagon and then the lane.
The − and + beside a number of GiB change it by one, and the forecast follows each press.
Scroll within the train for more parts. Cancel discards pending edits. For a new assembly,
Apply updates the local plan. Confirm Start to save and run it. Unlocking discards the plan.
For an open saved assembly, Apply saves the changes directly. If the forecast changes during
confirmation, check it and apply again.

When you choose a model for a new assembly, engines that declare support for its architecture appear first. Other
compatible engines remain available. The GGUF header identifies speech recognizers, which require a speech engine.

Selecting an assembly on the machine rack or its list shows it in the same launch block, on a path of its own: its state line says
whether it runs, starts, stops, stands or failed, read off its power switch; its nodes say its model, engine, quant and settings, and where
it lies; the foot says one number, the assembly's own («assembly …»), which no edit changes, with its ⋯ —
autostart, the launch command, a note, and its guarded deletion. No window stands under the block: the path is
the one navigation, and the node pressed is kept for that assembly while the board updates. It opens on Power (issue #676): one row of facts
— its state, its speed, how fast it reads a prompt, its context, the video memory and the RAM it holds, its slots — over one card with two
tabs, Talk and Log. Between them stands what is to be known whichever tab is open: why a start failed, its note, its alerts, the programs in
its slots. A stopped one says its state alone. The context is a request's as its running server says it, of the one its model was trained
for («32.8k of 262.1k»), else the one its settings ask for: llama.cpp shares its window among its parallel
requests, so 5000 for 3 reads 1.8k per request. Engine says how it is changed (a stopped one is released into a
draft with Lock assembly, a working one is stopped first) and the note on its engine; Quant shows a chip with its average bits and
quality, and a press opens what each part of the name means and the next quants up the table, as `/quants` explains them; Settings is
the table of its settings over its launch command, with Discard and Apply once something is changed; Place is the assembly as a card carried onto another card or RAM —
the plan's Start or Restart moves it there — with what it takes. The Talk tab is its chat, open for a stopped assembly of a switched-on on-demand
group too: a message starts it (issue #746). The Log tab is its server's own log, read from its machine while that tab is open. A machine keeps one copy of an assembly — the same
engine ID, model and settings: starting a launch the machine keeps already starts the kept one where the plan lays it, the question naming it
by its number and saying why, and a second copy is refused. Which assembly that is the controller decides, by one rule for the page and the
save. A set taken from an assembly is that assembly's settings whole — a switch it left to the engine stays unset, and no default of the
caravan stands under it — so its card says what starts; a set of values alone says that the rest are the caravan's defaults. Placement stays on the machine's map; there is no second Memory editor or overlay; a longer log or
conversation scrolls inside the stage. While an assembly starts, its facts say that it starts and no figure of it: how far the start has got stands
in the path, under Power, and what it does now — its model copied, the assembly starting, its model loading — on its row of the list.

The ＋ on the engine step opens the table of engine IDs, `/engines`; a search of the settings that finds nothing offers «Add alias», which
opens `/params`, the dictionary of the settings. Each alias has an editable name, one group and an optional operator comment. Drag groups to reorder them.
Move an alias by dragging it onto a group or using its ⋯ menu. A star puts the alias in Favorites at the top of
the dictionary. Assembly Settings uses the same star. See [the alias dictionary](docs/params.md) for package
mappings, overrides and multi-GPU limits. The alias API stores and previews separate commands for a card, RAM and SSD per engine ID for files
and parts of a model. Administrators can preview the count and size of matching tensors or sections in a GGUF, split GGUF or Basalt pack.
The base command stays in effect until you choose a place for that alias.

On a desktop, open a saved assembly on its machine. As an administrator, drag a block under the memory map
to a GPU, RAM or the SSD cache. The extra strip in each lane previews the new allocation. The projector and draft
follow the model when they are on a card. Files already in RAM stay there. Select the second card to split the
model. The engine ID, build and model determine the available modes and whether you can adjust the ratio.
**Apply** saves the whole preview for the next start. **Cancel** discards it. A shortage in GiB is advice.
A new machine report updates the forecast and the available pairs while you edit. Changing the budget asks
the controller to check it again. Switching assemblies cancels the drag. A rejected move shows the reason
in your language and leaves the saved build intact. See [the placement guide](docs/params.md#placement-on-the-machine-page).
Agents can find aliases by name, role or flag and read engine IDs through the API or the
[local MCP adapter](docs/params.md#local-mcp-connection). An agent with write grants can preview and save
up to 50 alias drafts in one request. The controller assigns new alias IDs and saves a batch only if all drafts pass.
An agent can also save a parameter set for one engine.

[Scoped parameter API](docs/params.md#scoped-agent-token) · [Catalog and drafts](docs/agent-access.md#catalog-and-drafts) · [Starts and operations](docs/agent-access.md#start-and-operations) · [Agent MCP adapter](docs/agent-access.md#mcp-adapter) · [Agent token management](docs/security.md#agent-access-tokens)

For a linked engine with its own `[start]` line, Assembly Settings shows the fields that line uses.
The operator can set `ENV` and can enter `EXTRA_ARGS` when the line includes `{extra}`.

The page of the engines, `/engines`, holds three blocks (#760): the caravan's incidents — the count of slow or failed requests through
its ports in the last day and the way into their list —, the table «Engine IDs», and «Weight endings», the endings the caravan takes for
files of weights. An engine ID, such as `E33`, names an engine and its version, and an assembly stands on one. A row of the table says how
many assemblies took the ID, how many commands the parameter dictionary has for it, and which machines lack its version. One search over
the table takes the number, the name, the version, the job and the words of the engine's note. Drag the rows to set the order: it is the order of
the tabs on `/params`.

A press on a row opens it, and all there is to know of the engine stands there: the note on it, whole; the server of Ollama or LM Studio on
the machine, with its switch, its models and the memory they hold; the launch line of an ID that has one of its own; the versions on the
machines, each with its engine IDs, its assemblies and its size; the job, the licence, the project the version came from, and the way to the
engine's commands on `/params`. The note also shows under the mouse on the engine's name, and on `/models`, `/hf` and a machine's page.
«Edit…» in an opened row changes an engine's name, its note and its icon: one emoji, a PNG, WebP or SVG picture of up to 64 KiB, or the
address of a picture. A picture must be static and at most 2048 pixels per side; the controller keeps its middle square. The icon
survives installs and updates, and «Use package icon» clears it. The table, the build path, the model lists and `/params` show the resulting
icon, or ◌ if the engine has none.

An agent installs an engine, not the caravan (#714, #715): «Install an engine» over the table asks for the machine and the
project on GitHub and writes the words a person copies to an agent. An admin adds an engine of the catalog to the caravan in its opened row,
«Add to the caravan…», or by the window «＋ Engine ID», which offers the engines not added yet too: the question shows the licence, and the
caravan records who agreed to it and when. An engine added by a link before #715 stays added and is read as it
was; «＋ Add by link», «Install on a machine…», «Update…» of an engine and the copy of its version on the NAS went with #715.
Once a newer version of an engine stands on the machines, a line over the engine IDs offers an admin to move its assemblies there all at
once: the window names every setting the new version has no command for, nothing that runs is stopped, and the move can be taken back.
The same line deletes the old versions no assembly needs, their folders together with their engine IDs. «Delete version…» in an opened row
deletes any one version nothing needs, the engine's only one too, and a folder whose install failed. An engine whose last engine ID is
deleted leaves the table; its note stays, and «＋ Engine ID» brings it back.
An assembled launch and its separate draft survive the trip to `/engines` and back.

A new assembly starts from «＋ Add model» on a machine: a wizard asks what the model is for, lists the
models of that job with the context each was trained with and what it would weigh with its cache,
proposes the largest window the cards hold whole, picks the runner made for the model, and puts the
settings that move the memory beside the machine's map — every other flag of llama.cpp folded under
them, a star bringing any of them up. It drives the same assembly editor: «Full form…» opens it with
everything set.

Routing — three columns: the clients, the pools ("ID (Pools)": a pool's name is the model id a client puts in
`model`) with «Direct» on their top — the models clients call by their own name right now — and the models. A
client's card says how many models it sees and what is blocked for it, and "＋ Block" chooses that. The cables
show for a card pinned by a click and while requests run, never at rest. A click on a card pins its path — the
clients that called it, its pools, its models lit, the rest stepped back — and its details in the strip under
the columns: for a pool its rows as the proxy says them, when it goes on to the next row, "＋ row", the pool's
settings and its switch history (in the picture, `coder-auto` is pinned).
A subscription's limits are drawn once on its card, one small bar for a window, with a red tick where its models stop;
a model's own two levels stand in its strip, and a model that is on its switch level wears "↓ yielding". With
nothing pointed at or pinned the strip says what to do and what the marks of the page mean:

![Routing](docs/screenshots/routing.png)

The built-in Hugging Face browser: a search by words, by author or by exact name, with size buckets
and tags, and the files of a repository by quantization, with their sizes. Beside the files-on-disk
count, the repository row names any machines that reported shelf copies of those files. The tooltip
shows their paths and any reported sizes.

![HF browser](docs/screenshots/hf.png)

## Requirements

| Component | Requirement |
|---|---|
| Controller OS | Linux, tested in a container on `debian:bookworm-slim`; controller-only, assemblies live on scout hosts. It also builds and runs on macOS: that is [the stand](docs/stand.md) |
| Rust | to build the programs: the version `rust/rust-toolchain.toml` names |
| Python | none on the controller. `python3` on a machine with a scout, for the cell servers and the install scripts: the scout's installer brings it |
| llama.cpp | a `llama-server` build **b400+** (needs `--chat-template-file`; see [Tested versions](#tested-versions)) |
| GPU serving | NVIDIA driver + `nvidia-smi` for telemetry; CUDA build of llama.cpp (CPU-only also works) |
| Scout hosts (share a GPU/CPU) | Linux on x86_64 with `systemd --user`: the static `caravan-scout`, by the command of ＋ Add scout. A Mac with Apple Silicon by the same command, as a launchd agent that reports the machine and runs no assemblies, when the release carries its scout (it is built on a Mac: [Install On the controller](#install-on-the-controller), step 2). On another system build `rust/crates/scout` yourself. A scout on the controller's own machine (2.24+, 2.25+ to say why it lists no card): the controller powers it, reads and updates its GPU driver and reads its cards and processes through that scout |
| Reading a model with no copy on the machine | `fuse3` on the scout host; see [How a model reaches a machine](#how-a-model-reaches-a-machine) |
| Agent-only machines | nothing to install — the agent calls the entry with its key |
| Browser | any modern browser — native ES modules, no build step |
| Storage | plain JSON files; no database server required |

## Tested versions

The versions the caravan has been checked with. An engine's version is the one its package pins
(`engines/<id>/engine.toml`): the version an engine ID «by package» stands on.
*Last checked* gives the day of the last record of each version on the development fleet or in CI, and
what it showed; "not checked since" names the day of the last one.

| Component | Version | Last checked |
|---|---|---|
| llama.cpp | `v1.1.0` (commit `171527522`), the pin of `engines/llama-server`: a CUDA build made at the install for the machine's cards (`120a;86` for an RTX 5090 and an RTX 3090). `scripts/check_llama_flags.py` holds every flag the controller writes to this version's help (`contract/llama-server-help.txt`) | 2026-11-30: assemblies started from the package's folder; Qwen3-Coder-30B-A3B Q4_K_M on the RTX 3090, the experts of blocks 24–47 in RAM, read 890 tokens/s and generated 66 tokens/s |
| CUDA toolkit | 13.2 (CUDA 13.2.2, nvcc 13.2.86) | 2026-11-22: Strata's engine compiled with it at the install; the `[[tested]]` records of the Strata, Basalt and Strata · DeepSeek packages name CUDA 13.2 |
| NVIDIA driver | 615.71.09 on the GPU machine, 580.159 on a Linux client. Under Secure Boot the driver metapackage is not enough: the Canonical-signed `linux-modules-nvidia-610-open-generic-hwe-24.04` must come with it, and no DKMS build may shadow it — `updates/dkms/` outranks `kernel/` in the module search path. A kernel from the security pocket arrives before its signed modules, whose driver lives in the updates pocket: that kernel boots without the GPU. The DKMS from NVIDIA's CUDA repository (3.4.x) also fails a kernel's setup when a signed module of the same version is already there; `BUILD_EXCLUSIVE_KERNEL="^$"` in `/etc/dkms/nvidia.conf` stops it building nvidia at all, which costs nothing where Secure Boot rejects its builds anyway | 615.71.09: 2026-12-01, with the RTX 5090 and the RTX 3090. 580.159: not checked since 2026-07-10 |
| GPUs | RTX 5090 (Blackwell `sm_120`), RTX 3090 (`sm_86`) | 2026-12-06: both in the GPU machine, Basalt serving on the RTX 5090, assemblies started on the RTX 3090 |
| OS | Ubuntu 24.04.4 LTS, kernel 7.0.0-38 (the GPU machine); macOS 27.2.1 on an Apple M1 (a scout that reports the machine); Ubuntu 24.04.4 LTS (a Linux client) and macOS 26.5 (a Mac client) | The GPU machine: 2026-11-03. The Apple M1: 2026-11-15, its scout installed by the board's command, reported the machine and took a new release. The clients: not checked since 2026-07-10 |
| Rust | 1.99.1, the version `rust/rust-toolchain.toml` names: the controller and its proxy (built in `rust:1.99.1-slim-bookworm`, run in a container on `debian:bookworm-slim`) and the scout (static, `x86_64-unknown-linux-musl`) | 2026-12-07: the CI pipeline built and tested the programs with it. The fleet's releases are built with it since 2026-11-02 |
| Python | 3.12.3 in the venvs of the engine packages on the GPU machine; stock macOS's 3.9.6 is the floor the cell servers are held to (`scripts/check_cell_python_floor.py`). The controller, its proxy and the scout run no Python | 3.12.3: 2026-11-30, the venvs of the vLLM-Omni packages installed with it. The floor: held by CI on every merge request |
| systemd | 255 (Ubuntu 24.04's) | Not checked since 2026-07-10 |
| fuse3 | 3.14.0 (Ubuntu 24.04's package) on the GPU machine: the scout's read-only folder for a model with no copy on the disk | 2026-11-03: a GGUF of 5.9 GB started in 69 s, a model folder of 9.26 GB loaded in 153 s while the scout kept answering in 0.1–0.2 s, a vLLM checkpoint of 4.9 GB answered after 141 s |
| Docker (container mode) | 29.1 | Not checked since 2026-07-10 |
| faster-whisper | 1.2.1 with CTranslate2 4.8.0, cuDNN 9.24.0.43 and cuBLAS 12.9.2.10 (NVIDIA's `nvidia-cudnn-cu12` and `nvidia-cublas-cu12` wheels): every package of its venv pinned by `engines/whisper` | 2026-12-06: an assembly of faster-whisper-large-v3-turbo answered a transcription in 1.2 s on the RTX 3090 |
| vLLM | 0.30.0 and the 199 other packages of its venv at their exact versions (torch 2.13.0, PyPI's build for CUDA 13.0), the pin of `engines/vllm` | 2026-11-30: the engine started from the package's folder, but its assembly asked for a 262144-token window whose KV cache (28 GiB) the card could not hold. No answer on 0.30.0 recorded; the last answer, on 0.24.0: 2026-09-25 |
| Ollama | 0.34.4, installed in the user's home from the official release, listening on 127.0.0.1 beside the assemblies. Its own `llama-server` (`lib/ollama/llama-server`) is never taken for an assembly | Not checked since 2026-09-25: its server started and stopped from the board, models downloaded, loaded, unloaded and deleted from it, two loaded at once, the VRAM its runner holds named |
| LM Studio | headless `llmster` 0.0.25 (LM Studio without its window; runtime `llama.cpp-linux-x86_64-nvidia-cuda12-avx2` 2.45.0), installed in the user's home, listening on 127.0.0.1:1234 | Not checked since 2026-09-25: the board listed its models, their windows and the memory it holds, and loaded and unloaded them; a load with an idle limit went through `lms load --ttl` |
| caravan-scout | 2.93.0 (`rust/crates/scout/src/report.rs`). On a Mac with Apple Silicon it reports the machine and runs no assemblies | 2.75.0: no run on a machine recorded. The GPU machine ran 2.73.0 on 2026-12-06: it installed an engine package and ran its trial on the processor alone |
| moonshine-voice | 0.1.6, the pin of `engines/moonshine`; it runs on the processor alone | 2026-12-06: installed from the package in 6 s, its trial on the processor passed, and an assembly recognized English speech |
| Isaac-GR00T | commit `d2b7e75`, the pin of `engines/gr00t`, with torch 2.9.0+cu128, transformers 4.57.3 and flash-attn 2.8.3 from its own `uv.lock` (uv 0.13.0) | 2026-11-30: an assembly started from the package's folder, 6.7 GB on the card. The last prediction: 2026-10-13, GR00T N1.7 3B (revision `2fc962b`) with Cosmos-Reason2-2B (revision `9ce19a1`) on the RTX 5090 — 40 actions in about 61 ms, 7.0 GB of VRAM, the DROID sample answered through the assembly's HTTP API |
| Strata | v0.2.19 (commit `c6f6427d`, engine 0.1.65), the pin of `engines/strata`. Its engine is compiled at the install from Strata's source: nvcc 13.2.78 compiles it wrong for `sm_120` (Strata issues #892, #968) and 13.2.86 does not, so the install refuses CUDA 13.2 before 13.2.2 for an RTX 50 card. DeepSeek-V4.1-Flash runs on `engines/strata-ds`, which stays on v0.2.13.1 (commit `628f7495`) with its engine strata-dsv41 0.1.59: Strata 0.2.14 and later refuse a DeepSeek model | v0.2.19: 2026-11-22 on the RTX 5090 — the engine compiled at the install in about 5 minutes; Qwen3.8-Flash-Next UD-Q4_K_XL with its MTP draft layer answered a chat request, 30–40 tokens/s on the first short requests. v0.2.13.1: 2026-11-23 on the RTX 3090 and the RTX 5090 together (`--tp 2`) — DeepSeek-V4.1-Flash at IST-DAS 2.25 bpw answered a chat request at 11.6 tokens/s |
| Basalt | 0.5.5, the pin of `engines/basalt`: its Linux x64 release archive by SHA-256, with Pillow 13.0.0 for the 12.3.0 the release pins. Its `.basalt` format is version 2, as 0.3.2's, so the packs of before are read as they are. 0.6.0 of 2026-11-28 is offered beside the pin | 0.5.5: 2026-11-22 — Qwen3.8-Flash-Next UD-IQ3_XXS q8ple (`.basalt`) started in 30 s on the RTX 5090 alone and answered a chat request, 194.5 tokens/s generated and 533.6 tokens/s read. 0.6.0: 2026-11-30, an assembly started from its package's folder in 24–26 s |
| InferSSD | v0.1.1 (commit `d326616c`), the pin of `engines/inferssd`, built from its source with cmake 4.4.4 and ninja 1.13.2 in its venv. Newer upstream: 261122.341 of 2026-11-22, not taken — since v0.1.2 it has no `inferssd launch`, which the assembly's wrapper runs | 2026-11-30: installed from the package; no start from it recorded. The last run, before the package: 2026-11-16 — DeepSeek-V4.1-Flash Q8_0 on the RTX 5090 from the SSD cache, 4–6 tokens/s in Talk, the whole card and about 50 GB of RAM |
| transcribe.cpp | 0.2.0 (commit `b6a6aca`, 2026-07-22), the pin of `engines/transcribe`: GitHub's archive of that commit by SHA-256 (no tag names it), a CUDA build. Newer upstream: v0.5.2 of 2026-11-29, offered beside the pin | 2026-12-06: an assembly of `gigaam-v3-e2e-rnnt-Q8_0.gguf` answered a transcription in 241 ms on the RTX 3090. The record names no version, and the machine also had v0.5.2 |
| transformers (the Seamless and NLLB runners) | 5.15.0 with torch 2.13.0 (its CUDA 13.0 build), sentencepiece 0.2.2 and every package under them, the pins of `engines/seamless` and `engines/translate`, each into a venv of its own | 2026-11-30: a Seamless assembly started from its package's folder; two NLLB assemblies started on the RTX 3090 in 29 s and translated "The weather is nice today." into Russian |
| vLLM-Omni (the Step-Audio 2, Qwen3-Omni and Qwen3-TTS runners) | 0.30.0 with vLLM 0.30.0, one venv per model: the pins of `engines/step-audio2`, `engines/qwen3-omni` and `engines/qwen3-tts`, 273, 263 and 263 packages | 2026-11-30: each started from its package's folder and answered its health check. Spoken answers, transcribed back by a speech recognizer: last checked 2026-10-15 for Step-Audio 2 mini and Qwen3-Omni-30B-A3B AWQ 4-bit (English and Russian), 2026-10-22 for Qwen3-TTS-12Hz-1.7B (Base and CustomVoice, the Russian read back word for word) |
| PersonaPlex (runner) | NVIDIA/personaplex commit `3428dfd`, the pin of `engines/personaplex`, with torch 2.13.0 (its CUDA 13.0 build) in a venv of its own (the repository's own pins stop at torch 2.5, which has no `sm_120` kernels) | 2026-11-30: assemblies started from the package's folder on the RTX 3090 and the RTX 5090. A spoken answer to a spoken question: last checked 2026-10-15 (`nvidia/personaplex-7b-v1`, bf16, about 20 GB) |
| llama.cpp-omni (runner; MiniCPM-o) | tc-mb/llama.cpp-omni tag b280 (commit `88bd37e`, 2026-10-12), the pin of `engines/minicpm-omni`, built at the install for the machine's cards | 2026-11-30: an assembly started from the package's folder. A spoken answer: last checked 2026-10-15 — MiniCPM-o 4.5 Q4_K_M with its F16 audio, vision and speech parts, 12 GB, an English question answered in 4.8 s with a 9 s spoken answer |
| PrismML (runner; the llama.cpp fork for Bonsai GGUF) | `prism-b10743-adfffbe`, the pin of `engines/prism`: its release archive for CUDA 13.3, by SHA-256. `prism-b12232-f702476` of 2026-11-26 is offered beside the pin | 2026-11-30: an assembly started from the package's folder |
| liquid-audio (the LFM2.5-Audio runner) | v1.3.0, the pin of `engines/lfm-audio`, from its own lock (torch 2.8.0 of CUDA 12.8, transformers 4.56.1) | 2026-11-30: installed from the package, an assembly started from it in 55.7 s. Text to speech and a spoken answer in English (LFM2.5-Audio-1.5B, 6 GB): last checked 2026-10-15 |
| CosyVoice (TTS assemblies) | commit `074ca6d`, the pin of `engines/voice-clone`, with torch **2.7.1+cu128**: its wheels carry `sm_75…sm_120`, so one venv serves the RTX 3090 and the RTX 5090, while CosyVoice's own pin (2.3.1+cu121) stops at `sm_90` and dies on Blackwell with "no kernel image". Matcha-TTS beside it; coqui-tts 0.27.5 and F5-TTS 1.1.21 in the venvs of the voice clone's other two engines | 2026-12-06: installed from the package; an XTTS assembly on the RTX 3090 cloned a voice from a sample, 9.18 s of speech in 2.0 s. CosyVoice2-0.5B and F5-TTS: last checked 2026-10-22 on the RTX 3090, before the package — each spoke while the memory it holds was measured |

> The build number `llama-server --version` prints counts commits in the *local
> clone* — a shallow clone undercounts vs upstream `bNNNN` tags, so the commit
> hash is what identifies the build (the topology UI compares commits for the
> same reason). vLLM comes from its package (`engines/vllm`): an agent installs its
> versions on a machine, and they are chosen and deleted on /engines; a start no
> longer provisions a venv. A start on a machine with no version of the package installed is
> refused in words that name the version to install and /engines.
>
> Field note (2026-07-10): during the `b9947` rollout, `llama_decode` crashed
> with `CUDA error: invalid argument` on the MoE + MTP model — root cause was
> NOT the release but a **stale build dir**: it had been *configured* under
> CUDA 12.6 and incrementally rebuilt with nvcc 13.2, mixing objects with
> different `cudaDeviceProp` layouts (the same franken-build that caused the
> June smpbo incident). The scout's `update-llama.sh` now wipes `build/` automatically
> when the cached compiler version doesn't match the live `nvcc`. Two lessons:
> pin a `bNNNN` tag and verify one assembly before restarting the rest, and never
> trust an incremental CUDA build across toolkit upgrades.

## Documentation

| Doc | Covers |
|---|---|
| [docs/architecture.md](docs/architecture.md) | Components, data flow, the file contract between the controller and its proxy, deployment topology |
| [docs/backend-admin.md](docs/backend-admin.md) | `rust/crates/admin` reference (the controller) |
| [docs/rust-code.md](docs/rust-code.md) | How the Rust is written: layers, what is forbidden and what catches it, the packages, the kept answers |
| [docs/backend-proxy.md](docs/backend-proxy.md) | `rust/crates/proxy` reference + the request lifecycle |
| [docs/frontend.md](docs/frontend.md) | `static/js/` ES-module reference, state model, render/polling pipeline |
| [docs/ui-parts.html](docs/ui-parts.html) | The parts every screen is built from (`ui-parts.js`, `ui.css`), every state in both themes; open it through a static server at the repository's root |
| [docs/http-api.md](docs/http-api.md) | Every HTTP endpoint of the admin and the proxy surface |
| [docs/operations.md](docs/operations.md) | Runbook: services, deploy, rollback, backups, the entry with keys and its clients, local dev, quirks |
| [docs/pools.md](docs/pools.md) | Pools of rows: Routing, the levels on a model, the next row, what a client sees at a limit |
| [docs/robot-policy-api.md](docs/robot-policy-api.md) | A robot policy (GR00T) through the entry: `POST /v1/robot/predict`, the request, the answer, the errors, measured latency |
| [docs/adding-a-runner.md](docs/adding-a-runner.md) | How a server joins the runner row of the new-assembly form — and why it is never a typed command: the class, the launcher, the places a runner touches, the checks |
| [docs/engine-packages.md](docs/engine-packages.md) | An engine described by a file, `engines/<id>/engine.toml`: the format, what each field is and which step of the engines-as-packages epic reads it, how the catalog gets into a release, how a scout installs a package into `~/engines/<id>/<version>` (in Russian) |
| [docs/strata-models.md](docs/strata-models.md) | The packs Strata runs (the original at 2 to 3.5 bits, the Coder, Swift 1.5, Unsloth's ~4-bit): sizes, the RAM and the card each asks, how to get one |
| [docs/day-with-the-caravan.md](docs/day-with-the-caravan.md) | A worked example: one day of hybrid local/cloud routing and the Routing page behind it |
| [docs/security.md](docs/security.md) | Accounts/sessions, the fleet token for scouts, what stays open |
| [docs/stand.md](docs/stand.md) | A whole caravan on one laptop for checking the board with no machine at hand: the real controller and scout, stand-ins for the cards, the engines and the weights |
| [docs/testability.md](docs/testability.md) | The E2E contract: `data-t` hooks as public API, page identity/readiness flags, landmark names — what an external test suite may rely on |
| [docs/licenses.md](docs/licenses.md) | Licences, in Russian: what of other people's code is in the programs ([THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)) and how it reaches the user, how code from other projects is taken in, and the rule for engines — GPL/AGPL only as a separate process |

The controller's own settings — the models directory and the defaults a new
assembly starts from — live in the marked config block of this script under the data
folder (see [Safety Model](#safety-model)):

```text
config/start-server.sh
```

Server assemblies run on machines with a scout — the controller's own machine
included — from the assembly's structured config, which the controller keeps and
hands to the machine's scout on every start.

## Runtime Layout

The controller is `caravan-admin`. The proxy, `caravan-proxy`, is its child: the
controller starts it, watches it and replaces it, and it has no unit of its own. The
controller holds the entry's socket and hands it to each proxy it starts, and a new release
of the controller starts in the running one's place, handed the entry's and the board's
sockets open: a delivery refuses no connection ([operations.md](docs/operations.md#deploy)). Each
machine's scout starts that machine's assemblies. An older install may still have the legacy
single server `llamacpp-current.service` (see
[Legacy single server](#legacy-single-server)).

```text
<release>/                       CARAVAN_ROOT: one folder, or a link to one of releases/<commit>/
  caravan-admin                  the controller
  bin/caravan-proxy              the entry, its child
  bin/rust-packages.txt          what GET /api/packages lists
  static/  cells/  VERSION       the board's files, the cell servers, the commit
  LICENSE                        the caravan's licence
  THIRD-PARTY-NOTICES.md         the third-party code built into its programs, with the licence texts
  scout-bundle.tar.gz, .json     the scout it hands out for Linux on x86_64, and what that file is
  scout-bundle-darwin-arm64.*    the same for a Mac with Apple Silicon, when the delivery built it

<data>/                          CARAVAN_DATA_DIR: docs/architecture.md, "File contract"

~/caravan-scout/                 on a machine with a scout
  releases/<commit>/             the program and its scripts/; current is a link to one
  config.json  state.json  var/server-cells/
~/.config/systemd/user/caravan-scout.service

~/.config/systemd/user/llamacpp-current.service   (legacy, if present)
  -> ~/llama.cpp/start-server.sh
     -> ~/llama.cpp/build/bin/llama-server
```

The scout's installer enables linger for its user, so its unit starts at boot without
waiting for an interactive SSH or desktop session. The controller's port is `7990` unless
`LLAMACPP_ADMIN_PORT` says otherwise.

What the controller writes to `<data>/state`, and what a crash can lose. It writes a file only when what must
outlive a restart changed, so an idle caravan writes almost nothing; a delivery and a stop (SIGTERM: `docker stop`,
the NAS's shutdown) write everything that waits first, and lose nothing.

| File | Written | A crash loses at most |
|---|---|---|
| `admin.json` | the changes of each 5 s in one write, when they change something kept: a setting, an assembly, a route, a comment, a machine's assemblies and phases. The machines' figures (load, memory in use, heat, speed, report times) are never written: scouts say them again within seconds | the last 5 s of changes |
| `monitor-history.json` | a point per 10 s, as the controller stops and once in 30 min | the last 30 min of the charts' history; the board says so on the charts |
| `auth.json` | when an account or a session changes; the sessions' last sight as the controller stops | when each session was last seen |

After a restart a machine says it waits for its first report, and the board draws none of its figures until it comes;
the controller asks every scout at once when it starts.

`<data>/config/agent-proxies.json` (clients, routers, policy) is written as each change is made, one change at a time:
an edit of a router is never written over by a report or by the board's tick saving the routers' outputs beside it.
A change that leaves the file as it is writes nothing, and keeps no copy of it.

Default URL:

```text
http://<controller-ip>:7990
```

## Code Layout

```text
rust/crates/
├── admin/     the controller, caravan-admin: routes/ and web/ (the HTTP tables and the
│              server), fleet/ (machines, scouts, cells), models/, cloud/, proxies/ (the
│              proxy's settings and its child), topology/, monitoring/, store/, config/
├── proxy/     the entry, caravan-proxy: front (key and model), exchange/ (one request
│              down its pool), pool_steps/, queue, upstream, provider_call, relay, board
├── scout/     one machine's scout, caravan-scout: cells/, starts/, models/, entry/,
│              engines/, runtimes/, install.sh and scripts/
└── rules, files, net, plumbing, wire, os   the library crates under the three
contract/      tables of cases the Rust rules and the browser share
engines/       the engines' catalog, one engine.toml each, compiled into the controller
static/        the board: HTML, CSS, native ES modules, no build step
cells/         the cell servers, in Python, handed to the machines
scripts/       guards, tests, install scripts and the stand
```

Dependencies go only downwards between the crates, and the compiler holds it so. How
the Rust is written is held by `scripts/check_rust_contract.py`; the reasons are in
[docs/rust-code.md](docs/rust-code.md).

## Deployment Rule

Source changes are deployed through git only:

```text
local commit -> push to your remote -> merge -> a release built from that commit
```

Do not deploy project code by direct `scp` or hand-copying files, except for an
explicit emergency recovery. Generated runtime files under the data folder are local
host state and are not the source deployment path.

A new version is a folder of its own, `releases/<commit>/`, beside the running one, and
the link `current`, which `CARAVAN_ROOT` names, says which one runs. Moving the link is
the delivery. The controller sees it and starts the new release in its own place: `exec` of
the program it was started as, in the same process, so a container does not restart and
needs no new image. The entry's socket and the board's are handed to the new program open
(`CARAVAN_HAND_OVER`): what comes while it starts waits in their queues. The proxy that
answers goes on answering until the new program's proxy runs on the same socket.
`/healthz` then names the commit. A controller of 2.1.0 cannot hand anything over, so the
first update from 2.1.0 goes the old way: the controller ends once its proxy's state file
shows no request running (ten minutes at the most), and whatever keeps it running starts
the new one, in a container its restart policy. The board and the entry refuse connections
for those seconds. The same holds for a move back to a release that does not carry
`CARAVAN_HAND_OVER`. Details: [docs/operations.md](docs/operations.md). A machine's scout takes that
release by itself when the scout in it changed: the controller hands it at the machine's next report, and says so in
its log (`[scout-release]`). Its ⋯ menu on the board, **Update the scout**, hands it by hand. The scout, too, ends only
once no request passes through it, ten minutes at the most.

## Features

**Assemblies & runners**

- Eleven runners per assembly — 🦙 llama.cpp, 🌱 PrismML, ⚡ vLLM, 🪨 Strata, 🦾 GR00T,
  🎙️ whisper, 🌙 moonshine, 📝 transcribe.cpp, 🌐 Seamless, 🔄 NLLB, 🛠️ custom command — same
  lifecycle, health checks and cards for all of them.
- One CPU/GPU/auto compute-target control for every runner; unavailable options
  are disabled per engine. A multi-GPU host picks cards with chips (or a
  checklist beyond four), and llama.cpp gets the matching
  device/split/threads flags written for it.
- Memory estimate against BOTH pools (RAM and VRAM) of the target host, each
  engine by its own rule: llama.cpp sums its files (the model, its projector and
  a speculative draft, whose own KV cache it says it does not count), KV cache and batch buffers. If neither batch size is set
  or the model header lacks the dimensions for those buffers, the form explains why it cannot
  estimate the total or predict placement. vLLM
  reserves its share of the card, Strata takes the card's free VRAM and needs
  6 GB of it, GR00T holds the 7.5 GB its policy was measured at, and any other engine weighs
  its model's folder or file in the library — where the library knows no size of it, the estimate
  says it is not known rather than draw a 0. A running assembly shows its **measured** usage (per-process
  `nvidia-smi`) carved out of the used bar instead of a double-counted estimate.
- Assemblies run on any scout host — the GPUs and CPUs of
  scout hosts are first-class; models are cached and shipped from the
  controller.
- Reserve globally numbered assemblies from port `22001` (CARAVAN_CELL_BASE_PORT; the entry's
  port stands in its own block at `23001+` via CARAVAN_PROXY_BASE_PORT — its clients have no
  numbers) — the controller refuses to start with its own web port (`LLAMACPP_ADMIN_PORT`, default
  `7990`) inside either block; assemblies are scout-managed processes on
  the machines with a scout, the controller's own machine included (they
  survive scout restarts).
- Per-assembly autostart.
  If the controller has lost a build, the scout reports its saved settings and asks once for a fresh start after recovery.
  A deletion marker blocks recovery. Older deletions and markers lost in a rollback cannot be distinguished from missing data,
  so the scout's copy can bring those builds back.
  An assembly is known by its own name and holds a port only while it runs: its scout
  leases a free one from the assemblies' range when it starts and frees it at the stop.
- llama.cpp lifecycle: fleet-wide update button, build archive with informed
  one-click restore, a sticky crash watchdog with a server-dismissed banner,
  and a franken-build guard (stale CUDA build dirs are wiped automatically).
- vLLM weights in RAM: `CPU_OFFLOAD_GB` keeps that many GiB of the weights of each card in RAM and brings them to the
  card for every pass (`--cpu-offload-gb`): the card computes all of it, and each pass takes longer for the trips. On the
  machine's page, a model larger than a card's share gets what it must in RAM when dropped on the card, and a handle on
  the RAM sets it; the plan says the price before anything starts.
- vLLM lifecycle: its package (`engines/vllm`, #229) pins vLLM 0.30.0 and every package of the GPU machine's venv;
  a start runs only on a version of this package the machine holds whole — the one chosen for it, else this package's
  pin — and it makes no venv; with none the start is refused in words that point to `/engines` (#424).
  The venv of before (`~/vllm-venv`) is never such a start's place: it keeps only the update/rollback driven by pip's
  own version history (refused on a machine that holds a version of the package). Its two fixes of before (ninja,
  `flashinfer-cubin`) were steps of a start with no version folder — a start the controller no longer sends — so they
  never run, and a version's venv is left whole. The assembly's panel has
  `TRUST_REMOTE_CODE` (`--trust-remote-code`), the three flags a model's recipe asks for
  (`MAX_NUM_SEQS`, `KV_CACHE_DTYPE`, `REASONING_PARSER`) and `ENV`.
- **A model that loads with its own Python code is said before its start.** Its config.json names
  that code under `auto_map` (MiniCPM-o, among others), and vLLM runs it only with
  `--trust-remote-code` — the model authors' code, on the machine. The machine page's Settings step
  says so and offers "Trust model code" beside the warning, and so does the warning beside an assembly
  already laid on its card: one press, and the assembly stays locked where it lies. Nothing turns the
  trust on by itself. Until the assembly trusts the code, its start is refused before anything is saved
  or asked of the scout; a model whose config.json was not read is said as not known.
- A running assembly is ringed by an animated border comet — on its board card AND
  around its config window, colored by compute target (CPU assemblies blue).
- **A sick assembly cannot look healthy.** An assembly whose own health endpoint
  answers with an error shows as broken — 💔 plus the engine's own diagnosis
  on the card — instead of a green RUNNING: a live process around a dead
  engine never masquerades as fine. An assembly running an older copy of its
  server than the controller ships wears an ⇪ old-server chip (every speech
  assembly reports a source hash on `/health`).
- An assembly's line opens it on its machine's page: its path at the left — model, engine, quant, settings,
  place, power — and the step that is open beside it, Power first, with what the assembly does now over two
  tabs, Talk and Log. A switch that cannot act now stays, shut, with the reason on hover. A llama.cpp
  assembly's settings are edited right there — its fields searched in the Settings step, its place carried
  on the machine's map, what is not applied at the foot with Discard and Apply. Apply writes only what you
  changed. A setting saved elsewhere meanwhile appears in the open step by itself; if you were changing the
  same one, your value stays and the saved one is named in its row. The Log tab reads the server's own log
  from its machine, and a chat assembly's Talk tab has a text chat — a model's assembly in Ollama or
  LM Studio too.
- Hosts can be rebooted, powered off or let go (their scout disconnected)
  right from the board — each behind a type-the-hostname confirmation: the
  button stays off until the machine's name is typed, a click is not enough.
  Poweroff warns you first: the board can turn a machine off, not back on.
- Routing (`/routing`) is three columns — the clients, the pools with «Direct»
  on their top, and the models — and a strip under them that says the details
  of the card the pointer is on or a click pinned; with nothing pointed at it says
  what to do and what the marks of the page mean.
  Every client sees every pool and every model that runs, but what is blocked
  for it; a pool is a list of rows — subscriptions' models and assemblies — tried
  from the top. The main board shows, in three columns of one width, the
  clients, the Routing card (how many clients, how many pools there are; with no
  pool and no model on a machine it says in words that it has no outputs), and
  the machines with the cloud providers; the head of Machines
  opens with two wide buttons, to the Models and Hugging Face pages.
- Each machine shows its load at a glance under Machines — CPU and RAM, each
  GPU and their history; a click on its card shows the machine in a window of
  its own (`/machine?host=<id>`) with its servers, engines, models and assemblies.
- Cloud providers stand under the machines, each a block of its accounts:
  **＋ Add cloud provider** puts an empty one there, and its **＋** adds a
  ChatGPT subscription (straight to the sign-in code) or an API key. A
  subscription's row shows its limit windows and a small **↺ N** for its
  saved resets; ⚙ opens everything else about the account.
  QwenCloud Token Plan uses its dedicated plan API key and subscription gateway, separate from pay-as-you-go.
  Its account window links to the plan's usage console; saved legacy endpoints stay editable and are not silently replaced.

**Routing & proxies**

- One entry with keys: the OpenAI API on one address, a key per client (shown
  once, a new one replaces it), every pool and every model that runs but what is
  blocked for it (`model` picks one), `/v1/models`, errors in OpenAI's shape; a robot policy
  answers `POST /v1/robot/predict`
  ([docs/robot-policy-api.md](docs/robot-policy-api.md)).
- Open WebUI built in (1.3.667): the caravan makes the client itself at its
  first start — and opens the entry for it — first in the clients column, under
  a line from the other clients. It sees what every client sees (each machine
  model with a running copy, each model added to an account that can be called,
  and the pools); one model in two places is two models, the place in brackets.
  It is not deleted, and its card says how to connect Open WebUI until it first
  calls.
- OpenCode (2.6.0 or newer) reads the models by itself (#786): the window that
  shows a client's key once copies a short config for it too — the entry's
  address, the word to read the list there and the names of the client's pools,
  which keep OpenCode on the pool you chose while the caravan is silent, but no
  key — and the key is typed into OpenCode (`/connect` → Caravan)
  ([docs/operations.md](docs/operations.md)).
- Pools of rows: a pool is a list of rows, each a subscription's model or a
  machine's assembly (two ChatGPT subscriptions, then a local assembly). The proxy
  takes the first row that fits and moves on at a limit — the model's own two
  levels on the 5H and weekly windows (below the switch it gives way to the
  next rows, at the stop it does not serve), 429, 402, 401 — when an assembly is
  off, while an assembly is busy and a later row is free, or on an error before the
  first byte. A pool has no port of its own: every client comes in through the
  entry with its key.
- Route truth-telling: a route is *confirmed* by real traffic in the proxy log
  and *unverified* when nothing can vouch for it — two visually distinct
  states, so silence never masquerades as health.
- A client's activity is on the board: its card lights while its request runs
  and shows its recent requests, its cable lights to the Routing card, and the
  Routing cables to the machines and the cloud providers its pools lead to
  light where a request runs.
- Cables on the board and in Routing fan into parallel lanes instead of piling
  into one trunk; a cable that cannot be drawn says so in the console instead
  of vanishing.

**Observability**

- Live topology board: cables light with real traffic, per-output activity,
  each host's CPU load and its GPU and RAM bars, token-speed and power charts, incident badges.
- Request History with per-request timings, stream stats, error kinds, rescue
  badges; request-log diagnostics API
  (`/api/agent-proxy-logs?routeId=&errors=1&slim=1`, a client by its record's id) for
  debugging routes without ssh.
- Usage & spend statistics per agent and per backend; `/metrics` for
  Prometheus (clients, assemblies, GPU, routes).
- `/tokens` counts what the caravan generated and keeps **its own sums by day**, so 1, 7, 30 days and all time are
  answered from the counters and not from a journal that has already forgotten: every request the proxy reports and every
  answer the board's chat gets is counted, all quants of one model add into one row, and a request whose engine never
  stated its tokens says so in words instead of standing there as a nought.
- System page: seven rows, each with a dot — the controller and the agents' proxy, the scouts, the models' disk with a
  window that frees its room, the card driver of every machine, people and sign-ins, agents, the settings file; a models page for the library on disk, which says
  what each model is for and the context its weights were trained with. If an assembly is reading
  a model folder at the final check of a move between stores, the source folder and its files stay in place.
  A folder or a file inside a model's folder — a quant's, an author's — can be renamed in its place with
  the ✎ beside its name (or through the API, `POST /api/model-stores/move` with `as`): the
  window says before anything changes which assemblies and which machines' copies follow
  the new path, and the row says afterwards what each machine did with its copies.
- Orphaned assemblies — running units the config no longer knows about — surface
  as a red ☠ strip with a Stop button, and their ports stay guarded; a
  machine whose scout went silent says so on its node, and its ✕ removes the
  machine without touching any client.

**Platform**

- Web UI in **6 languages** (English, Chinese, Spanish, German, Russian, Arabic) with a CI guard that keeps every key translated.
- The header uses local SVG icons. HF opens the Hugging Face browser. Hover over a page icon for its name and purpose.
  In the header's language list, each language has its own picture.
  To change the language with the keyboard, focus the language code, press an arrow key to open the list, move with the arrows and press Enter.
- Every page fits a phone: the header folds where it does not fit on one line, and the main board stands in one column there;
  a desktop window narrower than the board still scrolls the whole board sideways.
- Sign-in: accounts + sessions in one file, a fleet token for the scouts. A fresh
  install asks for its first account at `/setup` before anything else
  (see [docs/security.md](docs/security.md)).
- Built-in onboarding tours (the floating `?` button) on the board, Routing
  and the HF browser; with the editor open the same button explains every
  llama.cpp config field.
- Light, dark, and black LLM-focused themes.
- A living brook behind every page, if you want one: water seen from above, trout, frogs of Adjara
  and their tadpoles, leaves and a calm sound made in the browser. One header switch turns it on and off everywhere; it is off until
  you turn it on, and the browser remembers the choice.
- **Legible without sight, testable by contract.** Landmark regions, machine
  cards as named groups, one `<h1>` per page, unique accessible names on
  every repeated control — announced in the interface language. The same
  structure is published as a testability contract
  ([docs/testability.md](docs/testability.md)): `data-t` hooks, a page
  identity + readiness flag on `<body>`, and an open `/health` — an external
  test suite can drive the UI through exactly what a screen reader sees.
- Comfortable to watch from several browsers at once: HTTP/1.1 keep-alive,
  gzip (~10× on the big payloads), deep accept queues, incremental monitor
  deltas, per-language dictionaries loaded on demand.
- A controller in a locked-down container: read-only root, no capabilities, no
  Python in the image. A new version comes as files, with no new image.

## Speculative decoding

Speculative decoding is set per assembly, in the assembly editor, with upstream
llama.cpp's own flags. Picking the model fills it in: a draft or MTP-head GGUF
stored next to the model becomes `SPEC_DRAFT_MODEL_FILE` (`--model-draft`), and
the draft depth follows the block size in that file's header when it has one.
The type (`SPEC_TYPE`, `--spec-type`) comes from the first word of the file's
name: `mtp-…` is `draft-mtp`, `dflash-…` is `draft-dflash`, `dspark-…` is
`draft-dspark`, `eagle3-…` is `draft-eagle3`. A file in a folder named `mtp`
(the older layout, `<model>/mtp/<file>`) is `draft-mtp` too, and any other file
is `draft-simple`. An assembly whose type is left empty is launched by the same rule.
Set the type by hand for a file named otherwise. A model with an MTP head inside
it gets `draft-mtp` and no file. The **Speculation** tab holds the rest: the
type, the draft's GPU layers, its depth and its KV-cache types. The five
`ngram-*` types draft from the prompt itself: no file, no extra VRAM.

A Strata · DeepSeek assembly takes its drafter otherwise: its set reads Unsloth's
DSpark file by the name Strata gives it, and the controller finds that file in
the library when the assembly is saved, with the set's other companions. Picking the
model does not change it, and the editor shows the file the assembly names.

A Gemma 4 assembly with its MTP head, as in `scripts/start-server.sh`:

```text
SPEC_TYPE="draft-mtp"
SPEC_DRAFT_MODEL_FILE="gemma-4-31b-it/mtp/gemma-4-31B-it-MTP-Q8_0.gguf"
```

starts `llama-server` with `--spec-type draft-mtp --model-draft <that file>
--gpu-layers-draft 999`. An embeddings assembly never gets these flags.

Until 2026-06-04 Gemma 4's MTP head needed a fork of llama.cpp (`--mtp-head`,
the `atomic-llama-cpp-turboquant` runtime); upstream llama.cpp does it with the
flags above.

## Legacy single server

An older install may still run one llama.cpp server as the systemd user unit
`llamacpp-current.service`. The page no longer edits it. What is left:

- System → Caravan shows the unit's state and PID and whether its HTTP port
  answers, while the unit is on. While it is off, the row says nothing of it:
  off is the normal state when assemblies do the serving.
- **Repair user service** reloads systemd's user units and restarts the unit.

Its editor left the page in 1.3.365 (2026-09-25): the `start-server.sh` form
with its backups and revert, the Gemma 4 text and vision mode buttons, and the
runtime panels. An assembly is edited in its machine's assembly editor; the controller's
own settings are saved as [Safety Model](#safety-model) describes.

## Model licences

The caravan is MIT, but **the models and engines it runs are not** — and their
terms follow the weights, not this repository. Nothing here re-licenses them,
so check what an assembly actually runs before putting it in front of paying users.
The third-party code built into the caravan's own programs, and the few pieces of
other projects in its files, are named with their licences in
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md), which the image and every release
carry beside the programs; the rules are in [docs/licenses.md](docs/licenses.md).

| what an assembly runs | licence |
|---|---|
| llama.cpp, llama.cpp-omni, faster-whisper, CTranslate2, F5-TTS *(code)* | MIT |
| vLLM, CosyVoice2 | Apache-2.0 |
| Strata | MIT |
| Basalt *(code)* | MIT — its packs carry their models' licences (Qwen, DeepSeek), as each model's card says |
| InferSSD *(code)* | Apache-2.0 — bundled llama.cpp/ggml keep MIT |
| transcribe.cpp *(code)* | MIT |
| MiniCPM-o weights | Apache-2.0 — the weights and MiniCPM's own code, as its card says |
| PersonaPlex weights | NVIDIA Open Model License |
| LFM2.5-Audio *(the liquid-audio runner)* | LFM Open License v1.0 — commercial use under $10M/yr revenue |
| Isaac-GR00T *(the GR00T runtime's code)* | Apache-2.0 |
| GR00T N1.7 and Cosmos-Reason2 weights | NVIDIA Open Model License |
| **Qwen3.8-Flash-Next weights, its GSQ-RCO GGUFs included** | **Qwen Community License 1.0 — a Model-as-a-Service or AI-work-assistant business needs a separate licence from Qwen for commercial use; a service past 100 M monthly users or US$20 M a month must show the model's name. The GGUFs' repository is tagged Apache-2.0, but the weights are Qwen's** |
| coqui-tts *(the XTTS engine's code)* | MPL-2.0 |
| Moonshine models *(every streaming one and every English one)* | MIT |
| Moonshine's older non-streaming models of other languages *(by default today the ko and uk ones)* | Moonshine Community Licence — free under $1M/yr revenue, registration + attribution |
| Moonshine's voices *(its text to speech)* | each voice's own, as Moonshine lists them (`core/moonshine-tts/data/README.md`) |
| **SeamlessM4T v2 weights** | **CC-BY-NC-4.0 — non-commercial** |
| **NLLB-200 weights** | **CC-BY-NC-4.0 — non-commercial** |
| **XTTS-v2 model** | **Coqui Public Model Licence — non-commercial** |
| **F5-TTS base model** | **trained on CC-BY-NC data — non-commercial in practice** |
| GGUF models you download | whatever their publisher says (Llama, Qwen and Gemma each differ) |

The rows in bold are the ones that surprise people: the *engine* is open
source while the *weights* it loads are not free for commercial use. The engine
picker in the assembly editor repeats this next to each choice, because a dropdown
is where the decision actually gets made. CosyVoice2 is the voice-clone engine
without that restriction.

## Safety Model

The controller's own config — the models directory and the defaults every new
assembly starts from — is kept between:

```bash
# BEGIN LLAMA CONFIG
# END LLAMA CONFIG
```

in `config/start-server.sh` on the data folder. Saving it rewrites that script whole, from the command
builder that starts the assemblies, and keeps no backup copy: export the settings
file first (System page) when a change is worth being able to take back — it
carries the script as `controller-config`, and an import keeps a copy of what it
replaces.

Saving it deletes no model.

## API

The full endpoint reference (the admin surface and the proxy surface) lives in
[docs/http-api.md](docs/http-api.md). A few that matter most:

- `GET /api/state` — the controller's own state: its config, models, services, hardware, llama.cpp.
- `GET /api/topology` — the whole board: hosts, GPUs, assemblies, proxy routes,
  routers, clients, assignments.
- `GET /api/agent-proxy-logs?routeId=&errors=1&slim=1` — per-request diagnostics
  for a client of the entry, by its record's id (timings, error kinds) without touching ssh.
- `POST /api/agent-proxy-entry` — open, move or close the entry for keys.
- `POST /api/consumers/create` — a client of the entry: a name; answers its
  key, this once. `POST /api/consumers/deny` sets what is blocked for it: pools,
  models, or an account or a machine whole.
- `POST /api/topology/client-heartbeat` — heartbeat receiver for
  `caravan-scout` on the hosts that share hardware.
- `GET /api/on-demand/groups` — the on-demand groups: assemblies of one machine put together to share its cards, the slice and
  the wait of each group, and what each assembly's last start took — the seconds to its first healthy answer, the memory of each
  card and of the machine, as its scout measured it. Each assembly also names the `output` it serves: the id Routing's board keys
  the model's card, queue and cable by, so the queue can say why its requests wait. When loading takes longer than the last start,
  the strip shows how long the model has been loading above the last start's duration. A group is switched on or off (issue #333),
  and is made off (issue #460): on, it takes its cards with no request waiting and no assembly outside it starts on them; it is
  switched on only while no assembly outside it holds its cards, and `heldBy` names the one that does — the caravan never stops it,
  the operator does: `POST /api/on-demand/group/switch` with `stopCellId` stops that one and switches the group on in one request
  (issue #459), and a stop the scout confirmed brings its machine's state to the controller at once; off, it gives its cards up
  and its assemblies stop. One that comes onto the cards of a group switched on past the rule (a scout that did not hear the
  controller, or is older than the rule) takes no requests, and where its machine finds it on the group's cards alone the
controller stops it itself (issue #355, `heldBy[].stopping`). An assembly taken out of a group leaves the list at once.
  It finishes its answers before it stops. A
  group holds one card, and a machine has a group on each card it gives one (issue #454): the card holds as
  many of the group's assemblies as its memory takes (issue #470), and an assembly the group moves goes on
  it by its last run's memory — the machine's memory, one for every card and every group of the machine,
  keeps its 2 GiB reserve, and the groups of one machine start one assembly at a time.
  After a stop, the driver can take time to release the card's memory. If the controller sees too little
  free VRAM, it keeps the request queued until a fresh measurement shows enough. The controller and scout
  share a limit of 20 attempts, three seconds apart, before the request hears the refusal (issue #741).
  An assembly that gave
  its place to a requested one waits for its machine's report or its own request before the card takes it
  again (issue #470). Whether a request waits or not, each assembly says whether its group's card takes it
  and why not (`cardFit`, issue #356), why it is not moved between cards, as a code — one never measured
  says «not measured», never «fits» — and where a request that came now would take it (`goes`, issue #375).
  Each group says of every assembly of its machine outside it whether the add would take it, and why not
  (`admits`, issue #454), before any transfer. A running assembly taken in from another card goes on with
  its work on the group's card: it stops on its own once its answers end and starts on the group's. `POST
  /api/on-demand/group/add` with `switchOn` takes an assembly in and switches the group on in one change —
  the one that held the group's card keeps running there. Where the machine has to compare old copies with
  the library before it finds room for the files, the assembly waits in the group's list and joins by
  itself, whether the page is open or not (issue #763). A machine's page shows its groups in the list
  beside its lanes, a section each with its assemblies in it, makes a group on a card no group holds from
  there, and edits them (issue #455); an assembly of the list is dragged into a group or out of it, running
  or stopped, by mouse or finger, the group saying the controller's verdict (`admits`) before the drop
  (issue #456). The group's row shows its switch, state and any refusal. If one outside assembly holds the
  card, the operator can take it into the group and switch on, or stop it and switch on. An enabled group's
  card caption takes the group's colour (issue #457). The card keeps its «On demand» chip in both switch
  states. The group list contains the switch and settings (#458). `POST /api/on-
  demand/group/create|change|switch|delete|add|remove` writes these changes.
- `POST /api/cell-talk/message` — a message to an assembly of a switched-on on-demand group, stopped or not (issue #746). It waits for its
  card in one queue with the programs' requests; the answer comes at once, with its number: the one its sender gave in `id`, or one drawn for it.
  `GET /api/cell-talk/message?id=<number>` says what became of it: it waits, the assembly answers, the answer, or why there is none.
  `POST /api/cell-talk/message/cancel` takes back one that waits, or has not come yet. A
  group's answer counts them apart from the programs' requests, in `queue.page` of the assembly.
- To move an assembly between groups on one machine, read
  `GET /api/on-demand/groups?hostId=hotel&transfers=1` (replace `hotel` with the machine ID).
  With `transferVersion: 1`, find its `cellId` and `fromGroupId` in the destination's `transfers`.
  If `may` is false, show `error` or translate `key` with `params`. If the version is missing, transfer is unavailable.
  After one confirmation an administrator sends `POST /api/on-demand/group/transfer` with those IDs,
  `toGroupId` and the unchanged `expected` object. Both groups are saved together. A disabled group stays off.
  `committed: true` confirms the new membership. Check `cells[].run` for the actual process, card and
  any stop or start error. A refusal before saving sends no stop or start. If the reply is lost or unclear,
  read the extended list again without automatically resending the request. If the list is unavailable,
  the outcome is unknown. See [the HTTP reference](docs/http-api.md) for the transition values.
- `GET /metrics` — Prometheus metrics: clients, assemblies, GPU, routes.

## Topology GUI

The web UI is twelve pages, each at one canonical address (the old synonyms
redirect: `/` → `/board`, `/router` → `/routing`; `/kanban`, the page's name until 1.3.581, answers 404 and is not redirected):

| page | what it is |
|---|---|
| `/board` | the main board in three columns: the entry's address and its clients with their recent requests, agents of the older kind; the Routing card with its counts; the machines (two wide buttons to Models and Hugging Face over the scouts' buttons) and the cloud providers at a glance — cables lit by traffic between them |
| `/machine?host=<id>` | one machine's memory map and launch builder. Open Models, Disk or Assemblies on the right. Assemblies shows individual assemblies and on-demand groups. A green dot marks a machine with running assemblies. Select an assembly to inspect it or drag it onto a GPU or RAM lane to plan a move. Disk shows storage and activity. Engines and incidents are on `/engines`. |
| `/routing` | Routing: clients, ID (pools) with «Direct» on their top, and models in three columns — a pool's name is the model id a client puts in `model`; the cables show for a pinned card and while requests run — and under them a panel with the details of the card under the pointer |
| `/models` | the model library on disk and in the libraries: what each model is for and the context it was trained with, sizes, which assemblies use what, moves and renames, cleanup |
| `/system` | how the caravan itself is: the controller, scouts, disk, card drivers, people, agents, the settings file |
| `/hf` | the HuggingFace GGUF browser |
| `/engines` | the caravan's incidents, the engine IDs — each an engine, its version and its launch line, with the machines that hold it — and the endings of model weight files |
| `/params` | the launch parameters under names of your own (aliases), in groups, with the command of each on every engine ID |
| `/quants` | what a quant is, what each letter of its name means, the quants the caravan knows and the formats of model files |
| `/benchmarks` | the models ranked by the tasks they solved, with their external scores, each with its source and date |
| `/tokens` | how many tokens each model gave, in a day, a week, a month or since the counting began |
| `/hardware?host=<id>` | what one machine is made of, how fast its parts are linked, and the paths a model takes through them |

`/login` and `/setup` are separate pages — a fresh controller bounces to the
first-run wizard, an enabled one to sign-in.

Topology state is stored in the admin state file on the data folder:

```text
state/admin.json
```

Hosts that share hardware run `caravan-scout` and heartbeat into:

```text
POST http://<controller-ip>:7990/api/topology/client-heartbeat
```

The graph model is:

```text
client (its key) -> the entry -> the pool `model` names -> a row: a subscription's model | a machine's cell -> GPU(s)
client (its key) -> the entry -> the model `model` names (a pool of one row) -> a machine's model | an account's model
```

A client of the entry is served by the pool or the model its request's `model`
names — any but what is blocked for it in Routing (403); a name the caravan has
not is 404, a model that does not run now 503. Clients are owned by the controller and
made on the board. Scouts report machines — never clients or agents — and run
the assemblies the controller configures.

## Install llama.cpp

A machine with a scout gets llama.cpp as the package `engines/llama-server`, installed by an
agent like every other engine (**Install an engine** on `/engines`, #714); the scout's installer
builds nothing (#420), and the controller keeps no llama.cpp of its own (#428: its build, its five
`/api/llamacpp*` routes and `scripts/install-llama.sh` are gone). An assembly of llama.cpp starts only on a version of
this package the machine has installed whole — the one chosen for it, else the one this package
pins; with none the start is refused in words that point to `/engines` (#424).
The build of before (`~/llama.cpp`) is never a start's place. While the machine holds no version
of the package, that build still has its own rebuild: ⇪ beside it on the machine's strip of the board
runs the scout's `update-llama.sh` (`rust/crates/scout/scripts/`) in the background, and every build it
makes stays in the machine's archive: when assemblies crash on a fresh one, the board offers to put the
last good one back. Once the machine holds a
version of the package, both of those refuse it, and the owner chose to keep the code anyway
(#425–#427 closed as not needed).

### Blackwell (RTX 5090 / `sm_120`) notes

**smpbo workaround — now probe-gated (historical for most stacks).** In June
2026, on a Blackwell host, `llama-server` crashed on inference with `SOFT_MAX
failed: CUDA error: invalid argument`: `cudaDeviceProp.sharedMemPerBlockOptin`
read a garbage ~4 GiB value that the driver rejected in
`cudaFuncSetAttribute`. The corruption turned out to be specific to
early/mismatched Blackwell driver+toolkit combinations, not a general llama.cpp
bug — upstream closed the equivalent fix PRs
([#22338](https://github.com/ggml-org/llama.cpp/pull/22338),
[#23766](https://github.com/ggml-org/llama.cpp/pull/23766),
[#24991](https://github.com/ggml-org/llama.cpp/pull/24991)) as unreproducible
on current stacks, and our own re-verification on 2026-07-10 (RTX 5090, driver
595.71, CUDA 13.2) confirmed a clean **unpatched** build reads the value
correctly and serves inference without the crash.

The scout's `update-llama.sh` therefore no longer patches unconditionally: on `sm_120`
hosts it compiles a 20-line probe comparing the struct field against the
`cudaDeviceGetAttribute` API. Only if the probe reads garbage (the incident
condition) does it apply the single-file workaround; on healthy stacks the
clone stays pristine, which keeps git-based updates fast-forward clean. No
change is ever needed in `caravan-scout` — it runs no CUDA code.

**Quant caveat (June 2026, one model):** an `IQ4_NL` model gave garbage on the
Blackwell GPU backend and right answers on the CPU, whatever the build flags.
This is independent of the smpbo story. It is not true of the quant as such: on
2026-12-23 an `IQ4_NL` model on llama.cpp v1.1.1 answered right on an RTX 5090.
If a model garbles on the GPU alone, **take a K-quant** of it (`Q4_K_M`,
`Q5_K_XL`, `Q6_K`).

Full incident write-up and the retirement verification:
[`docs/postmortem-blackwell-soft-max-crash.md`](docs/postmortem-blackwell-soft-max-crash.md).

## Install the speech engines (STT & TTS)

Whisper, Moonshine, transcribe.cpp, Seamless, NLLB and the voice clone are packages
(`engines/<id>/engine.toml`, #229): an agent installs them on a machine, by the words of
**Install an engine** on `/engines` (#714), and an assembly's launcher installs nothing (#420). A scout puts the cell server and
the launcher into `$HOME` (`~/<runner>_server.py`, `~/run_<runner>.sh`) before a start.

| runner | install | assembly `COMMAND` | model comes from |
|---|---|---|---|
| 🎙️ whisper (STT) | its package, by an agent: pip, faster-whisper 1.2.1 and every package under it at an exact version, into `~/engines/whisper/1.2.1` | `bash ~/run_whisper.sh "$PORT" large-v3` | `/hf` stages the selected CTranslate2 model under `<model>/<repository owner>/default/`. The scout can also open a complete legacy Hub snapshot offline. |
| 🌙 moonshine (STT+TTS) | its package, by an agent | `bash ~/run_moonshine.sh $PORT en` | Language models live in `<model>/moonshine-ai/<build>`, stock voices in `moonshine-tts/moonshine-ai/default`. An agent with `models.download` [imports a recognizer or a voice](docs/agent-access.md#moonshine-weights) by the package's table (`engine_weights_download`, `engine: moonshine`), each file checked against its source's size and checksum. An assembly reads a complete folder of the library, or an existing local cache. |
| 📝 transcribe.cpp (STT) | its package, by an agent: the archive of commit `b6a6aca` by its SHA-256, built in `~/engines/transcribe/b6a6aca` (CUDA where nvcc is found) with its Python binding | `bash ~/run_transcribe.sh $PORT <model>.gguf` | the ordinary **MODEL_FILE picker** — ASR GGUFs download through the same `/hf` browser as LLMs |
| 🌐 seamless (speech→translated text) | its package, by an agent: pip, transformers 5.15.0 with torch 2.13.0 and every package under them at an exact version, into `~/engines/seamless/5.15.0` | `bash ~/run_seamless.sh $PORT <model dir> rus` | the **MODEL_FILE picker** — download `facebook/seamless-m4t-v2-large` (FP32 safetensors artifact) from `/hf`. Weights are **CC-BY-NC-4.0**: non-commercial. Outputs the target language only, with no source transcript |
| 🔄 NLLB (text translation) | its package, by an agent: the same pins as Seamless's, in a venv of its own, `~/engines/translate/5.15.0` (before the packages it shared the seamless venv) | `bash ~/run_translate.sh "$PORT" <repo id> eng_Latn rus_Cyrl <its library folder>` | `/hf` stages the selected NLLB-200 checkpoint under `<model>/<repository owner>/default/` (2.5 GB for the distilled 600M); the cell opens it offline and never downloads. Until that folder is there, an assembly reads the HF cache it downloaded into before (`translate/` of its machine's library), offline. Weights are **CC-BY-NC-4.0**. Serves `POST /v1/translate`. |
| 🦜 voice clone (TTS) | its package, by an agent: CosyVoice's commit `074ca6d` and a venv an engine (XTTS-v2, CosyVoice2, F5-TTS) by exact pins, into `~/engines/voice-clone/074ca6d` (about 27 GB; system ffmpeg) | `bash ~/run_tts.sh $PORT xtts\|cosyvoice\|f5`, built from the tab's engine | each engine's weights from the library, `<name>/<author>/default` of its Hugging Face repository (F5-TTS with its vocoder's folder), held to the package's table `tts_weights.json`; nothing is fetched at a start. An agent with `models.download` [imports a set](docs/agent-access.md#voice-clone-weights) by that table (`engine_weights_download`, `engine: voice-clone`, `model: xtts\|cosyvoice\|f5`), each file checked against the size and checksum Hugging Face gives at the commit the table pins. CosyVoice2 also reads the folder an install of before filled, `~/CosyVoice/pretrained_models/CosyVoice2-0.5B` |

Every assembly sets `HEALTH_PATH: /health`. What each `/health` answers is a small
contract: `engine`, `model` and a `source` hash while ready, or a
`downloading/loading` progress body while starting — it is how the board draws
honest progress bars, how the ⇪ stale-server chip works, and how other LAN
apps discover a speech assembly without configuration.

Worth knowing before the first start:

- **Platforms.** whisper and TTS are Linux/NVIDIA-only (the scripts exit
  cleanly elsewhere); moonshine runs anywhere on CPU;
  transcribe.cpp's package builds it on the machine it is installed on, with
  CUDA where nvcc is found and for the CPU otherwise — it needs `cmake` and a C
  and a C++ compiler, and wants OpenBLAS (without it the decoder is 10–15×
  slower).
- **Installed before the first start.** The Moonshine package sets up its Python environment
  at install time; the launcher sets up none and, with neither the package's version
  nor a legacy environment on the machine, refuses in words that name the package.
  The voice clone's engines are its
  package's: an agent installs them, tens of gigabytes, before any start.
- **ffmpeg for TTS.** XTTS synthesis needs the system ffmpeg libraries
  (torchcodec dlopens them): the machine's owner installs them (on Debian and
  Ubuntu, `sudo apt-get install ffmpeg`), as the voice clone's package says.
- **Blackwell GPUs.** CosyVoice's own requirements pin a torch whose kernels
  stop at `sm_90`; the voice clone's package installs **torch 2.7.1+cu128**
  (`sm_75…sm_120` — one venv serves an RTX 3090 and an RTX 5090 alike). See
  [Tested versions](#tested-versions).
- **Long recordings.** transcribe.cpp reads the model's audio window from the
  GGUF (25 s for GigaAM-v3) and auto-chunks longer input at the quietest
  moment; responses carry a `chunks` count so you can tell it happened.
- **Concurrency.** A speech assembly runs one inference at a time (one resident
  session behind a lock — the engines crash on parallel inference, verified,
  not assumed); requests queue at the socket (depth 64). To parallelize, run
  a second assembly of the same engine on another port and split traffic in
  Routing.

## Voice models: answers in a voice

The llama.cpp and vLLM assemblies of the caravan answer in text. The models below have a speech decoder behind the
language model and answer a question — written or spoken — in a **voice**. Each is a **runner** on the Runner row of
the new-assembly form, as llama.cpp and vLLM are: pick its tab, pick the model's folder, Start. Each engine is its package
(issue #229): an agent installs it on a machine, by the words of **Install an engine** on `/engines`, into
`~/engines/<runner>/<version>` — a venv or a build of its own in the user's home, nothing system-wide, no `sudo`, several
minutes — and its launcher installs nothing. The weights are the models library's files, so download the model on `/hf` first.
`nvidia/personaplex-7b-v1` is gated: accept its terms once on its page (a download the hub refuses opens that page
by itself). Picking a model's folder lands on its tab, and the tab of a server that cannot read the folder is grey and
says why; the `voice-chat` chip on a card and on the model's row says it talks.

| runner (tab) | model it takes | launcher | speaks | how you talk to it | GPU memory | licence |
|---|---|---|---|---|---|---|
| PersonaPlex | `nvidia/personaplex-7b-v1` | `run_personaplex.sh` | English | a live conversation (it listens while it speaks) in a page of its own, which the card's 🌐 opens at the https address the assembly names (`PAGE_URL`), or its websocket | 20 GB | NVIDIA Open Model License |
| LFM2.5-Audio | `LiquidAI/LFM2.5-Audio-1.5B` | `run_lfm_audio.sh` | English | `POST /v1/audio/speech` (text to speech) and `/v1/chat/completions` (a spoken or written question, answered in text and a wav) | 7 GB | LFM Open License v1.0 |
| Step-Audio 2 | `stepfun-ai/Step-Audio-2-mini` | `run_vllm_omni.sh` | English, Chinese | `/v1/chat/completions` with the recording in and `message.audio` out | 25 GB | Apache-2.0 |
| Qwen3-Omni | `cyankiwi/Qwen3-Omni-30B-A3B-Instruct-AWQ-4bit` | `run_vllm_omni.sh` | 10 languages, Russian among them | the same; text, images and video go in too | 31 GB — the whole card | Apache-2.0 |
| Qwen3-TTS | `Qwen/Qwen3-TTS-12Hz-1.7B-Base` or `-1.7B-CustomVoice` (the 0.6B ones and VoiceDesign too) | `run_vllm_omni.sh` | 10 languages, Russian among them | `POST /v1/audio/speech` (text to speech): CustomVoice in its nine voices; Base in the voice of a sample, sent with a request or kept on the assembly (`POST /v1/audio/voices`) | about 8.5 GB | Apache-2.0 |
| Voice clone | from the library, by its package's table (XTTS-v2, CosyVoice2-0.5B, F5-TTS with its vocoder); an agent imports them (`engine_weights_download`) | `run_tts.sh` | XTTS-v2: 17 languages, Russian among them; CosyVoice2: Chinese, English, Japanese, Korean; F5-TTS: English, Chinese | `POST /v1/audio/speech` in the voice of a sample sent with a request or kept on the machine (`POST /v1/audio/voices`); the voice app's `/v1/audio/speech-clone` | XTTS-v2 2.4 GB, CosyVoice2 4.2 GB, F5-TTS 2.2 GB at most (an RTX 3090); left to choose, it takes the card only with a fifth more free, else the CPU | XTTS-v2 and F5-TTS weights non-commercial; CosyVoice2 Apache-2.0 |
| llama.cpp-omni | `openbmb/MiniCPM-o-4_5-gguf` (any file of it) | `run_minicpm_omni.sh` | English, Chinese | a websocket, `ws://<host>:<port>/backend` (turn by turn, or full duplex), which the board's 📞 live window speaks through the controller; no OpenAI API, no page | 12 GB | Apache-2.0 |

Step-Audio 2, Qwen3-Omni and Qwen3-TTS are one engine (vLLM-Omni) with a runner each: the family has its own recipe,
its own stages' budgets of the card and its own footprint. A server that is not on the row is added to it, not started
by a typed command: [docs/adding-a-runner.md](docs/adding-a-runner.md).

**Talk to them from the board.** A running assembly of LFM2.5-Audio, Step-Audio 2, Qwen3-Omni, Qwen3-TTS or Voice clone has 🎙 on
its card: a window records your question in the browser, sends it through the controller and plays the voice
that comes back, with its words and its time. The window keeps the talk (LFM2.5-Audio answers one message at
a time, and the window says so), offers the model's voices and its system prompt. A Qwen3-TTS assembly is asked its
own voices; on a Base assembly, which has none of its own, record a sample of a voice with its words, tick that the
voice is yours or its owner agreed, and the text is read in it — or keep it on the assembly under a name, and it is one
of the assembly's voices from then on. A voice-clone assembly has no voices of its own either, and is talked to the same way.
PersonaPlex and llama.cpp-omni talk in both directions at once over a WebSocket of their own. llama.cpp-omni (MiniCPM-o)
has 📞 Live on its card: a window that streams the microphone a second at a time and plays the voice as it comes — both
at once, or turn by turn — through the controller (`wss://<board>/api/cell-live`, admins only). The reverse proxy in
front of the board must pass WebSocket (Upgrade and Connection headers): when it does not, the window says so. Wear
headphones in full duplex: through speakers the model hears itself. PersonaPlex talks in a page of its own, which
finds its WebSocket at the root of the name it is opened at — so not under a path of the board's: its card has 🌐 Page,
which opens that page in the same tab at the https address the assembly's settings name (`PAGE_URL`), a name of its own on
the reverse proxy in front of the controller. The controller knows the page's requests by that name and passes them, the
WebSocket too, to the assembly through its machine's scout, as it reaches every assembly: assemblies listen on their machine's loopback
alone since 2026-11-08. The address is checked for its form at the save: https, a name, a port and a path or none — and
not the board's own name.

What to know before the first start:

- **Asking the vLLM-Omni assemblies.** `POST /v1/chat/completions` with `"modalities": ["text", "audio"]`; the answer's
  text is `choices[0].message.content` and its voice is `choices[0].message.audio.data`, a base64 wav (24 kHz, mono).
  Qwen3-Omni takes `"speaker": "ethan"` (or `chelsie`, `aiden`) and wants its system prompt ("You are Qwen, a virtual
  human …"); a bare digit is spoken badly, so ask it to answer in full sentences with numbers in words.
  Step-Audio 2 speaks only when the answer begins with its cue: the last message is the assistant's
  `"<tts_start>"`, with `"continue_final_message": true` and `"add_generation_prompt": false` (vLLM-Omni's own
  client does so); without it the words come and the voice does not. Its words carry its speech codes
  (`<audio_1463>`): a reader takes them out. The board's 🎙 window does both.
- **The first spoken answer is slow.** Step-Audio 2's second stage (Token2Wav) loads at the first request: about a
  minute, then 1.5 s for a 2 s answer. Qwen3-Omni answers a 15 s story in 1.5 s once started.
- **The first start reads the checkpoint from the library**, 26 GB for Qwen3-Omni: at 20–50 MB/s from a NAS that
  is 8–20 minutes. The launcher gives the engine 40 minutes; the next start finds the files in the page cache.
- **Qwen3-Omni holds the whole card.** Its three stages take 92 % of the GPU memory by their budgets: stop every other
  GPU assembly first, or it starts with whatever is left and fails.
- **Qwen3-TTS: one checkpoint an assembly.** Base speaks in the voice of a sample, CustomVoice in its own nine (`aiden`,
  `dylan`, `eric`, `ono_anna`, `ryan`, `serena`, `sohee`, `uncle_fu`, `vivian`), VoiceDesign in a voice described in
  words; the server cannot switch, so an assembly of each. Its two stages are given 6 and 2.5 GiB of whatever card it runs
  on (vLLM-Omni's own file takes 0.3 of the card each), and an assembly held 7.9 to 8.3 GB with four requests at once: three
  fit one 32 GB card. A voice kept on a
  Base assembly is named by its name: Open WebUI's text to speech (the OpenAI engine, through a pool of the assembly) reads its
  answers in it. Kept voices live in the machine's `~/.cache/vllm-omni/speakers`, past a restart.
- **Voice clone: one engine an assembly.** A voice kept through any voice-clone assembly lives in the machine's
  `~/.cache/caravan-tts/voices`, past a restart, and every voice-clone assembly of the machine speaks it. A request that
  names no `language` is read in the language of its letters (Cyrillic — Russian, kana — Japanese, Latin — English:
  name a Spanish text's language). XTTS-v2 refuses a language it does not read, CosyVoice2 a sample longer than 30 s;
  the answer is a WAV (or `pcm`, 24 kHz), not mp3. The voice app's `/v1/audio/speech-clone` is answered as before.
  Left to choose (its Device tile on auto), an assembly goes on its card only when the card has its engine's measured peak
  and a fifth more free — 2.9 GB for XTTS-v2, 5.1 for CosyVoice2, 2.6 for F5-TTS — and otherwise on the CPU, many
  times slower, with the cards hidden from its engine; its `/health` says where and why (`device`, `deviceReason`).
  F5-TTS given a sample without its words loads a Whisper of its own beside it, which that figure does not count.
- **Any model name goes.** A vLLM-Omni assembly calls its model by the recipe's name (`qwen3-omni`, `qwen3-tts`, …) and
  takes whatever name a request gives it — a pool's, for instance: one assembly serves one model, and the caravan routes
  by the port.
- **A microphone needs a secure page.** PersonaPlex serves its page over plain http, and a browser lets a page use the
  microphone only on `localhost` or https. Give the page an https name of its own on the reverse proxy in front of the
  controller — a rule like the board's, to the controller's port, that passes the browser's `Host` as it came,
  `X-Forwarded-Proto: https` and WebSocket (Upgrade and Connection headers); DSM's rule passes the first two by itself,
  and WebSocket is its Custom Header → WebSocket — and write it in the assembly's `PAGE_URL`: the card's 🌐 opens it, whichever machine runs the assembly and whatever port it holds. The page is open
  to whoever reaches that name: the board's sign-in does not cover it. With no reverse proxy, from the machine you are
  sitting at: `ssh -N -L <port>:localhost:<port> <the GPU machine>` with the port the card shows, then open
  `http://localhost:<port>`.
- **MiniCPM-o builds its server.** `llama-omni-server` (llama.cpp-omni, one pinned commit) is compiled at the first
  start, 2 to 8 minutes by how busy the machine is, with `cmake`, `git` and the CUDA toolkit installed, for the
  architecture of every card of the machine (`sm_86` and `sm_120` for an RTX 3090 beside an RTX 5090; `CUDA_ARCH`
  overrules), and again when a card of another architecture is added; the ten GGUF files
  of the library are linked into the folder layout it expects. One line of its source is patched before the build: in full duplex
  the step that ends a turn is voiced to its end (upstream stops it at about a second). Its models load at the first session
  (30 to 90 s from a NAS), and its Russian is text only: the voice for a Russian sentence is not speech.
- **One conversation at a time** for PersonaPlex and MiniCPM-o (one model stream each); the vLLM-Omni assemblies queue 1–2 requests.
- **The assembly's card says `unknown`, not ⇪, for the stale-server check** of these assemblies: PersonaPlex, vLLM-Omni
  and llama.cpp-omni are not our servers and report no stamp.
- **The jobs.** PersonaPlex and llama.cpp-omni are `voice-chat` and nothing else (a page and a websocket): a pool of
  them is refused any request the entry has a path for. Step-Audio 2 and Qwen3-Omni are `llm` and `voice-chat`: the
  entry serves them as chat models. LFM2.5-Audio says `tts` itself; Qwen3-TTS is `tts`, and so is a voice-clone assembly.

### Voice in Open WebUI, through the caravan

Open WebUI listens and reads aloud through any server of OpenAI's audio API, and the caravan's entry is one. The chat's
model stays as it is; the two audio settings name pools of the entry.

1. Start an assembly that hears (transcribe.cpp with GigaAM for Russian, whisper, moonshine) and one that speaks (Qwen3-TTS,
   Voice clone, LFM2.5-Audio). Open WebUI is the caravan's built-in client (1.3.667): it sees every model that runs, by
   the model's own name — no pool to make, as every client does.
2. In Open WebUI, **Admin Panel → Settings → Audio**:
   - **Speech-to-Text** — engine *OpenAI*; API Base URL the entry's (`https://<entry>/v1`); API Key the built-in client's
     key; STT Model the hearing model's name as Open WebUI's model list shows it.
   - **Text-to-Speech** — engine *OpenAI*; the same URL and key; TTS Model the speaking model's name; TTS Voice a voice
     of that assembly: one of a CustomVoice checkpoint's nine (`vivian`, `ryan`, …), or one kept on a Base assembly — or on the
     machine of a Voice clone assembly — from its 🎙 window.
3. In a chat, 🎤 dictates a message and 🔊 under an answer reads it aloud; the call button does both, turn by turn.

Before Open WebUI, the path can be tried from the client's card in Routing, under **Test as the client**: its
`audio/transcriptions` sends half a second of silence, and its `audio/speech` asks a word as WAV in the first voice of
the pool's assembly (1.3.615).

What it rests on: the recognisers read what the browser records (webm) through ffmpeg (1.3.610), a vLLM-Omni assembly
answers to whatever name a pool gives its model (1.3.608), and a Voice clone assembly answers OpenAI's speech request and
reads no model name at all (1.3.611).

## Install On the controller

A controller is a release, a data folder and something that keeps it running. It runs no
assemblies itself: to put the controller's own GPUs to work, install a scout on its machine
and pair it from the board, as on any other machine.

1. Build a release as in the [quick start](#quick-start). `git archive` writes the commit
   into `VERSION`, and `/healthz` names it from there.

2. Put the scout in it, for the command of ＋ Add scout and the ⋯ menu's **Update the
   scout**. It is the program, built static so that it runs on any Linux machine, and its
   scripts, in one file, and a second file that says what the first one is. From the
   clone, with the musl target and `musl-tools` installed:

   ```sh
   (cd rust && cargo build --locked --release --target x86_64-unknown-linux-musl -p scout)
   cd ~/caravan/release
   tar -czf scout-bundle.tar.gz -C <clone>/rust/crates/scout scripts \
       -C <clone>/rust/target/x86_64-unknown-linux-musl/release caravan-scout
   printf '{"commit": "%s", "sha256": "%s", "bytes": %s}' "$(git -C <clone> rev-parse --short HEAD)" \
       "$(sha256sum scout-bundle.tar.gz | cut -d' ' -f1)" "$(wc -c < scout-bundle.tar.gz)" > scout-bundle.json
   ```

   The scout for a Mac with Apple Silicon is built on such a Mac, the same way, with the target
   `aarch64-apple-darwin`, into `scout-bundle-darwin-arm64.tar.gz` and
   `scout-bundle-darwin-arm64.json` (`shasum -a 256` for the sum). The names of each kind's files
   are in `contract/scout_platforms.json`. A release without it hands out no scout to a Mac and
   says so.

3. Start it, under whatever restarts it on your system. A new release does not wait for
   that restart: when `CARAVAN_ROOT`, a link, comes to name another folder, the controller
   starts that release in its own place, as [Deployment Rule](#deployment-rule) tells. The
   restart is for a controller that ended: after a crash, at the first update from 2.1.0, or
   at a move back to a release that cannot be handed the sockets.
   The settings:

   | Variable | What it says |
   |---|---|
   | `CARAVAN_ROOT` | the release |
   | `CARAVAN_DATA_DIR` | the data folder |
   | `LLAMACPP_ADMIN_HOST`, `LLAMACPP_ADMIN_PORT` | where the board listens; `0.0.0.0:7990` by default |
   | `AGENT_PROXY_HOST` | where the entry listens; `0.0.0.0` by default. Its port is set on the board |
   | `LLAMA_TOPOLOGY_SERVER_IP` | the address the fleet reaches this controller at |
   | `LLAMA_TOPOLOGY_SERVER_URL` | its name, when the fleet reaches it through a reverse proxy |

4. Check:

   ```sh
   curl -fsS http://127.0.0.1:7990/healthz
   ```

In a container the image is the system alone, and a release comes into it as files:
[docs/operations.md](docs/operations.md#controller-in-a-container).

## Notes

This service is intended for the trusted local network. Sign-in (accounts +
sessions) and a fleet token for the scouts are built in, and a fresh
install opens on its first-run page `/setup`: nothing else answers until the
first account exists ([docs/security.md](docs/security.md)). If the UI is ever
exposed outside the LAN, put it behind a reverse proxy with TLS.

Bonsai GGUF models use the [PrismML runner](docs/prismml.md).

[Local nominations and agent permissions](docs/agent-access.md#номинации-моделей-777)
