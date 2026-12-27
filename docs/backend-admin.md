# Controller reference (`rust/crates/admin`)

> The behaviour described here stands unless a sentence says otherwise. Names of Python
> functions below (`snake_case`, and some classes) are from before 2026-11-02 and can be
> read in git at `4c53bc92`, as in `git show 4c53bc92:caravan/admin/hf.py`. A section's
> heading names the Rust file. Paths are relative to `rust/crates/admin/src/` unless they
> name a crate.

The controller is the control plane of lama-caravan: one Rust program, `caravan-admin`, serving
the dashboard UI and the whole `/api/*` surface — launch-config editing for its server cells,
GGUF catalog and HuggingFace downloads, the fleet (a scout on each machine with hardware), the
proxy/router configuration the proxy consumes, cloud provider accounts, and the 1-second system
monitor. Entry chain: `main.rs` (`Program::run`) → `startup.rs` (`Startup::run`: the proxy as a
child, migrations, background threads) → `web/server.rs` (`AdminServer::serve`, one thread to a
connection) on `LLAMACPP_ADMIN_HOST:PORT` (default `0.0.0.0:7990`).

A subsystem is a view over one object, `App` (`app.rs`): `PoolDesk::of(&app)`. What a subsystem
remembers between calls stands in `App` under its own name, behind its own lock, and nothing lives
in a global (`scripts/check_rust_contract.py`). The world comes in as parameters too: `Outside`
holds the clock, the machine's tools and the environment, and a test says each.

## Where things are

| Where | What it holds |
|---|---|
| `main.rs`, `startup.rs` | The program's start: what it refuses to start without, then what it does before it listens. `startup/background.rs` holds what it leaves running. |
| `app.rs` | `App`: the controller's parts, made once and handed to every route. `app/version.rs` says which release runs. |
| `paths.rs` | Every path and port, read from the environment once. |
| `routes/` | What the controller answers, by topic: `auth`, `cells`, `cloud`, `fleet`, `health`, `hf`, `models`, `pages`, `pools`, `proxies`, `system`, `topology`. `openapi.json` describes it. |
| `web/` | The board's server: `server.rs` (listener, sign-in guard), `table.rs` (route tables), `exchange.rs` (one request and its answer), `access.rs` (who may call what), `parsed.rs`, `gzip.rs`, the two pages of the sign-in. |
| `store/` | The documents on disk: `admin.rs`, `topology.rs`, `cell_ids.rs` (the slots keyed by their cells' ids, moved once by content), `auth.rs` and `auth/`, `proxies.rs`, `cloud.rs` (the pools' file), `turn.rs` (the writers' turn of a file: the clients', the pools'), `reading.rs` (the settings read at a start), `base.rs`, `sqlite.rs`. |
| `domain/` | What the records are: `runner/` (a runner as an object, one file per family), `client.rs`, `client_proxy.rs`, `host.rs`, `engine.rs`, `driver_outlook.rs`. |
| `config/` | A cell's launch config: `fields.rs`, `text.rs`, `builder.rs`, `args.rs` and `args/`, `extra.rs`, `shell.rs`, `draft_file.rs`. |
| `fleet/` | The machines with a scout and their cells: `scout.rs`, `scout_pairing.rs`, `scout_poll.rs`, `scout_scan.rs`, `scout_bundle.rs`, `reports.rs` and `reports/`, `clients.rs`, `server_cells.rs` and `server_cells/`, `start.rs`, `launch.rs`, `launch_files.rs`, `cell_ops.rs` and `cell_ops/`, `deleted_runs.rs`, `cell_outputs.rs`, `cell_answer.rs`, `cell_assets.rs`, `cell_talk.rs` and `cell_talk/`, `cell_doorway.rs`, `cell_live.rs`, `cell_page.rs`, `both_ways.rs`, `cell_words.rs`, `remote_cells.rs`, `llama_metrics.rs`, `llama_node.rs`, `machine_cells.rs`, `machine_models.rs`, `machine_rows.rs`, `machine_runs.rs`, `machine_scout.rs`, `controller_machine.rs`, `model_cache.rs` and `model_cache/`, `model_card.rs`, `on_demand.rs` and `on_demand/`, `engine_actions.rs`, `engine_cells.rs`, `engine_outputs.rs`, `gpu_driver.rs`, `host_power.rs`, `host_telemetry.rs`, `default_cells_retired.rs`, `listen_address_retired.rs`, `listening.rs`, `terminal.rs`. |
| `models/` | What is on the disk and in the libraries, what the headers say, where models come from: `listing.rs`, `model_list.rs`, `headers.rs`, `gguf_header.rs`, `memory.rs`, `library_headers.rs`, `locator.rs`, `stores.rs` and `stores/`, `store_probe.rs` and `store_probe/`, `moves/`, `gc.rs`, `model_code.rs`, `folder.rs`, `checkpoints.rs`, `model_tables.rs` and `model_tables/`, `walk.rs`, `hf.rs` and `hf/`, `hub.rs`, `downloads.rs` and `downloads/`, `verify.rs` and `verify/`, `staging.rs`, `watch.rs`, `notes.rs`. |
| `cloud/` | The cloud accounts, their pools and clients: `data.rs`, `presets.rs`, `oauth.rs` and `oauth/`, `api.rs`, `call.rs`, `catalog.rs`, `subscription.rs`, `reports.rs`, `pricing.rs`, `spend.rs`, `usage_stats.rs`, `upstream_errors.rs`, `resets.rs`, `pools.rs`, `pool_edits.rs` and `pool_edits/`, `pool_state.rs`, `pool_ports.rs`, `refs.rs`, `consumers.rs`, `entry_move.rs`, `misses.rs`, `board_providers.rs`. |
| `proxies/` | The proxy's document and the proxy itself: `config.rs` and `config/`, `dsl.rs`, `routing_retired.rs`, `queue_thresholds.rs`, `entry_settings.rs`, `as_consumer.rs`, `ops.rs`, `stats.rs` and `stats/`, `latency.rs`, `token_history.rs`, `service.rs` and `service/`. |
| `topology/` | The board's picture of the fleet: `mod.rs`, `nodes.rs`, `server.rs` and `server/`, `assignments.rs`, `board_proxy.rs`, `unread.rs` (the lists whose file does not read), `windows.rs`. |
| `monitoring/` | The system monitor: `sampler.rs`, `machine.rs`, `activity.rs`, `incidents.rs`. |
| `benchmarks/` | Model quality metadata (`mod.rs`, `quality.rs`, `tables.rs`) and public readings for nominations in `nominations.rs`, `naming.rs`, `refresh.rs`. |
| `common/` | The rules the controller reads and the proxy does not need: `account_credit.rs`, `artifacts.rs`, `checkout.rs`, `cloud_file.rs` and `cloud_file/`, `cloud_pools.rs`, `cloud_sources.rs`, `daytime.rs`, `draft.rs`, `entry.rs`, `freshness.rs`, `judges_mean.rs`, `misc.rs`, `model_jobs.rs`, `model_kinds.rs`, `model_prices.rs`, `window.rs`, `zone.rs`. |
| `board_layout.rs`, `data_tree.rs`, `metrics.rs`, `packages.rs`, `settings.rs` and `settings/`, `status.rs` | The order of the board's cards; the data folder's subfolders; `/metrics`; `/api/packages`; the settings file, out and in; `/api/state` and the Controller card. |

Below it stand the library crates, `rules`, `files`, `net`, `plumbing`, `wire` and `os`: [architecture.md](architecture.md#components).

## Shared helpers

| Rust home | Purpose | Key names |
|---|---|---|
| `rust/crates/rules/src/app_error.rs` | The one kind of refusal; carries an HTTP status (default 400). The server maps it to a JSON error response. | `AppError` |
| `rust/crates/plumbing/src/commands.rs` | A question to the machine's tools, as a parameter. A tool that did not run is an answer (`NoAnswer`), never a crash; `ToolAnswer` (`proxies/service.rs`) says it as `{ok, code, stdout, stderr}`, with `code: -1`. A scout that ends for its new release cuts the questions under way (`end`, #787), so that an engine that hung on one does not stay behind; what a tool has to do whole goes by `run_through`. | `Commands`, `SystemCommands`, `Ran`, `NoAnswer` |
| `rust/crates/files/src/atomic.rs` | A file replaced whole: a temporary file beside the target (`name.<pid>.<thread>.tmp`), then a rename, so readers never see a partial file. Optional 0600 from the first byte. | `AtomicFile` (`write`, `write_private`, `narrow`, `of_temporary`) |
| `rust/crates/plumbing/src/http_client.rs` | A program asking over HTTP: the controller, a scout, a cell, an engine, the hub. One request on one connection. | `HttpClient`, `HttpError` |
| `rust/crates/rules/src/python_json.rs` | A JSON value as Python's `json.dumps` writes it, to the byte: the files stay as they were, and the arguments of a tool call go inside a string a model reads. | `PythonJson` |
| `common/artifacts.rs` | Which folders are models in their own right — a hub cache (`hf-cache`), a safetensors checkpoint, a folder a package's table of models names (#437, of the kind `table` since #438: the row says its runner). Outermost only: a snapshot directory inside a cache matches the rule too, but naming it as well would let one move carry half a model off. What a COPY weighs counts real files once, links never (a cache holds every blob under a link as well). A store's look (`models/store_probe.rs`) is this same program as a child process, so the models disk and a library are walked by the same lines. `/api/state`'s checkpoint rows (`models/checkpoints.rs` `st_artifacts`) are this same walk since issue #168: before that they were a walk of their own, grouping by every folder naming a `.safetensors`, and each snapshot of a cache — and the folder of the empty marker files `.no_exist` — came to the board as a file of its own to launch. | `ModelArtifacts` (`dirs`, `folder_weight`, `hidden`, `kind`) |
| `common/checkout.rs` | Which commit a checkout's code is: `git rev-parse` of the checkout, else the commit an image build baked into `CARAVAN_GIT_HEAD`, else the commit `git archive` wrote into `VERSION` (a release's one witness), else `""` — never a guessed number. The admin's `/health` and version chip read it. | `CheckoutCommit` (`commit`, `from_git`, `baked`, `error`) |
| `common/zone.rs` | What a container must be told before it starts. In a container (`CARAVAN_CONTAINER=1`) the controller refuses to start, with exit code 2 and the reason, unless `TZ` names a time zone (by name AND by effect: the C library's offset must equal the zone's, or the image has no zone data) and `LLAMA_TOPOLOGY_SERVER_IP` is an address the fleet reaches (not loopback, not `0.0.0.0`). Natively nothing is asked: the machine knows both. | `ContainerPreflight` (`problems`, `in_container`) |
| `common/misc.rs` | When the admin stops trusting the proxy's state file (30 s). The proxy rewrites it every 5 s whatever happened, and at once when something did (`rust/crates/proxy/src/proxy.rs`). It used to be written on requests only: a cloud-only controller probed no cells, and its pool card fell back to "Not measured yet" 30 s after each (2026-10-08). | `ProxyHeartbeat` (`STALE_SECONDS`, `fresh`) |
| `common/judges_mean.rs` | A mean of the judges of /benchmarks as a person reads it, to one figure after the point; a half goes up (#779). The page rounds by the same rule (`NominationJudges.shown`), and `contract/judges_mean.json` holds the two together. | `JudgesMean` (`shown`) |
| `common/draft.rs`, `config/draft_file.rs` | Which speculative type a draft file is for, from its path: the first word of its name (`mtp`, `dflash`, `dspark`, `eagle3`, followed by `-`, `_` or `.`, any case), else `draft-mtp` for a file under a folder named `mtp` (the layout before upstream's `mtp-` names), else no sidecar (`""`) — launched as `draft-simple`. The model scanner files exactly the sidecars as drafts, and the builder launches a cell with an empty type by it. Twin of `static/js/draft-file.js`, both run against one table (`contract/draft_file.json`): until 2026-10-11 the rule was read five ways, and a head in a model's `mtp/` folder was offered with the model and launched as `draft-simple`. | `DraftFile` (`sidecar_type`, `launch_type`) |
| `rust/crates/rules/src/cell_config.rs` (`KvCache`) | Which pair of flash attention and V cache type llama.cpp starts with: a quantized V cache (q8_0, q4_0 …) needs flash attention ON, and with it stated OFF the server exits at once with `quantized V cache requires flash_attn to be enabled` (a new cell's form offered that pair, 2026-10-14: four crashes in ten minutes). The draft model's V cache is held to the same rule (issue #202): the engine's check stands in the context constructor, and the draft context takes the draft's cache types beside the same flash-attn switch. `KvCache.refused_type(config)` is the quantized type the pair is refused for, `""` when it starts, and `KvCache.refused_field(config)` names the field refused (`CACHE_TYPE_V` first, then `SPEC_DRAFT_CACHE_TYPE_V`) — flash attention left unstated is not refused (llama.cpp decides), nor is a K cache of either model (the engine checks the V type only) or a V cache of plain numbers (`f32`, `f16`, `bf16`). `KvCache.check` raises the refusal, with the cause and both ways out named for the field it read, from `preflight_start` of the llama.cpp and PrismML runners. Twin of `static/js/kv-cache.js`, both run against one table (`contract/kv_cache.json`); `scripts/check_kv_cache_rule.py` holds the rule to one home per language. | `KvCache` (`refused_type`, `refused_field`, `check`) |
| `rust/crates/rules/src/cell_config.rs` (`AskedWindow`) | The window a cell is started with: the number its context field says (`CTX_SIZE`, vLLM's `MAX_MODEL_LEN`, Strata's `STRATA_CONTEXT`), and for a field left empty — or `"0"`, llama.cpp's own "from the model" — the window its model was trained for (the owner, 2026-10-26: "if the context size was not entered by hand, put in exactly the largest the model was trained on"). `AskedWindow.of(field, trained)` is that number, `None` when neither is known or the field is not a number; `AskedWindow.empty(field)` says whether the field asks for the trained one. The llama.cpp builder passes it as `--ctx-size` (left unset, llama.cpp's `--fit` shrinks the window to fit the cards), the Strata runner as `--context`, the board shows it as a stored cell's window; the trained window of a file is read in one place, `config_builder.model_trained_window`. Twin of `static/js/asked-window.js`, both run against one table (`contract/asked_window.json`). | `AskedWindow` (`of`, `empty`) |
| `common/misc.rs` (`TtlCache`) | `(timestamp, value)` TTL cache with an internal lock. A falsy value is cacheable. No single-flight by design: concurrent misses may both fetch. | `TtlCache` |

## `paths.rs`

Environment-driven constants and every path, read once by `AdminPaths::from_env` and handed to
every other module as a parameter (`app.paths`). `project_root` is the release (`CARAVAN_ROOT`,
`main.rs`); no other module derives a path from where it stands. `data_dir` is the data folder
(`CARAVAN_DATA_DIR`): every mutable default goes under it, and a variable of its own still wins for
one file. Covers the llama.cpp install (`LLAMA_HOME`, `start_script` — the controller's config
script, `config/start-server.sh` under the data folder — `default_models_dir`), the AA scores cache
(`aa_scores_cache`), the rest of what /benchmarks read outside (`outside_marks_cache`), the two service names, the
settings-backup dir (`settings-backups` — the copy taken before each settings import), the shared
JSON files (`config/agent-proxies.json`, `state/agent-proxy-state.json`,
`config/cloud-providers.json`, `state/token-history.json`), the state (`state/admin.json`, monitor
history, incident log, `gguf_headers_file` — what the models' headers said,
`state/gguf-headers.json`, `models/memory.rs`), secrets (`secrets/provider-secrets.json`, 0600), and
tunables (monitor interval/retention, token-history caps, `cell_ports`, from 22001 via
`CARAVAN_CELL_BASE_PORT`). `proxy_ports` (`PortRange`, 23001–23999 from `CARAVAN_PROXY_BASE_PORT` and
`CARAVAN_PROXY_PORT_SPAN`) is the block of proxy ports the machine's firewall lets in with ONE rule
the operator makes once; the caravan never runs ufw, so every port it hands out lies inside the
block. `check_port_ranges` refuses, at startup, a proxy range that overlaps the cells or the
controller's port or reaches 30000, and a controller's port inside either range: the allocator would
hand it out, and this exact bug forced the 8090→7990 move.
Without `CARAVAN_DATA_DIR` the older places stand here (the project root,
`~/.local/state/llamacpp-easy-admin/`, `~/.config/llamacpp-easy-admin/`), but the proxy does not start
without it.
(`var/server-cells`, the controller's own cells' launch files, went with those cells in step 6.9;
so did `client-labels.json`, the monitor's labels for the clients of the controller's own server.)
Owns: — (constants; the single source of path truth).
Key names: `AdminPaths`, `Environment`, `PortRange`, `HostIds`, `CONTROLLER_HOST_ID`.

## `store/admin.rs`, `store/base.rs`, `store/reading.rs`, `store/topology.rs`

Persistent admin-panel state (`state/admin.json`), the single shared mutable store. `AdminStore` is
opened once, in `App::new` (loaded from disk, defaults seeded: monitor retention, topology
sub-maps, `localPricing`/`apiPricing`, `hfToken`, `hfFavorites`, `favFields`). A document held in memory
stands behind a lock, and a change is a closure (`app.admin.change(|doc| …)`): nothing can hold it
across a call to the network.
`Topology::of(doc)` is a view of its `topology` section, with its sub-keys ensured (`clients`,
`assignments`, `clientAliases`, `layout` — the order of the server cards (pools and machines), see
`board_layout.rs` — and `serverSlots`, the cells the board keeps, each under its own id (`rules::CellId`): `c<port>` for a cell
made before 2026-11-07, `c` and eight hex digits for a new one. A slot holds no port: its scout leases one when the cell starts and
gives it back at the stop (Papyrus `caravan-scout-port-lease`, step 2). A cell that is stopped and started again may get another: the
scout passes over the ports the system still keeps closed connections on (issue #757). Who needs a cell's port reads the machine's report. `store/cell_ids.rs` moves a document of before once, when
it is opened: a slot under `<host>:<port>` goes under `c<port>` without its port and its config's `PORT`, and so do the machines'
`autostart` and `autostartRequests`; the scout comes to the same names on its own (`cells/migration.rs`). On load it drops, once, what scout reports and
adoption left in the document (`AdminStore.SCOUT_WORDS`, the `deletedAgents` tombstones).
The file keeps what must outlive a restart and is written only when that changed (issue #105). Every change is live in
memory at once (`change`, `saving` — the second name marks an operator's action or a migration where it is made); the
writer (`admin-save`, every `AdminStore::WRITE_EVERY`, 5 s) writes the document when its text differs from what the file
holds, so the changes of those seconds go in one write and a pass that finds nothing new writes nothing (`Store::keep`
compares the text). A machine's record goes to the file without its figures (`HostFigures`, `domain/host_figures.rs`):
what a report measures — a card's load and heat, the processor's load, a cell's speed and its requests, a download's
bytes, the most a run held of memory and cards (`peak`, #712: it rises with every report while a build loads, and the build's slot keeps it),
the report's moment — lives in memory alone, and the scout says it again within seconds; what the machine is and
what runs on it — its cards, its cells and their phases, its entry's models, its engines, its cache's settings, its scout —
is written when it changes, because the controller decides from it before the machine's first report after a restart.
A process writes what waits on its way out (`leaving.rs`: a delivery, and a SIGTERM — Docker's stop, the NAS's shutdown);
a crash loses at most the last `WRITE_EVERY`. A settings export writes the document first, an import replaces the file and
the document in one turn of the writers (`AdminStore::import`). In that turn the import also looks at the document as it stands, for the work that goes
on now is no setting: the assemblies that wait for a group (`onDemandJoins`, #763), the starts sent that no machine has named yet (`sentSettings`, #787),
the restarts of a move and the removal of versions (`engineMoves`, #772) stay as they are now, and those of the file's day are left out. No write comes
between the look and the end, so no step of that work is forgotten. Nor is what was heard of the runs a setting (`RunEngine::stay`, #787): a running assembly
keeps the engine ID, the version, the settings and the line its process began on, with its measurement and its peak, and the page asks for a restart where the
file has others; a stopped one keeps the time of its last stop. Of a machine this caravan does not know the file's word stands until that machine reports. The
machines' figures are in no file: after an import that brings this document a machine's record waits for its next report, and one without it leaves the
document and the figures as they were. Until 2026-11-14 the whole file, 737 KB, was rewritten every
5 minutes on the NAS's disks for the figures alone (11 times a minute until 2026-11-03).

**A settings file that is there and did not read is left alone** (`store/reading.rs`). A start tells three things apart (`files::Reading`): there is no
file — a first start; the file read; the file is there and did not read — broken JSON, 0 bytes, no object, or a disk or a right that does not give
it. A file that is not given is asked for again every 500 ms for 10 s in all; a broken text says the same every time and is not. In the third case
the caravan runs with an empty document in memory and `app.admin.store().unread()` answers `Unread {file, why}` — the one place that says so. Until
that is over:

- nothing goes to the disk: `commit` and `keep` change the memory alone, and the moves of a start (`migrate`) neither write nor make a `bak-…` copy;
- a person's or an agent's edit is refused with 409 (`settingsUnread`: the file, the cause, the two ways out) at the one gate of the requests, right
  after the role is checked (`Guard::settings_read` in `web/server.rs`). What an edit is says `RouteAccess::edits` (`web/access.rs`): every request
  but a GET, a machine's, a sign-in and the POSTs named in `NO_EDIT_POST`, so a new route is an edit until somebody names it there;
- signing in and out, the pages, the machines' reports and the running models go on;
- a machine hears no list of its builds instead of an empty one (`FleetRoutes::heartbeat`), and a 503 when it asks to start a build the memory lacks
  (`Unread::no_word`): an empty list, or "no such build", would make its scout forget the build. A scout reads a 503 as a controller that does not
  answer, and goes by the last word it heard. No build is taken from the starts a scout keeps (`KeptCells::adopt_after`): its record is in the file;
- of a machine's copy the word is `unknown` (`models/unpaired.rs`), and the lists of files say null for who needs a file (`ModelGc::unsay`), with
  `ownersUnknown`, why. A page counts for unused only what is said to be, `referenced: false`. `ownersUnknown` is said with no models folder too: the
  System page hears there that the settings are unread (#768);
- a move or a rename of files that was under way waits, whole (`Mover::settings_read`): who reads its source, and what names the path, is in the file.
  Its stop is no edit of the settings and is let through;
- nothing goes by a schedule: those of the assemblies and of the machines' power are in the file.

It is over when a start reads the file, or when a settings file is loaded on the System page (`Store::replace`). That load is the one write over the
file, and it keeps the file beside first (`Unreadable::keep`, `<stem>.json.unreadable-<stamp>`; a file that is not given to read gets that name as a
second one, `keep_name`), in the writers' turn: of two loads at once the second finds nothing left to keep. What refuses a load refuses it before
anything is written: a file that cannot be kept, a section its file cannot take (`SettingsBundle::validate`), a last move of an engine's builds that does
not read (`EngineMoves::reads`, #772), a passphrase or accounts that do not open (`Credentials`). A settings file without `admin-state` brings the rest
and ends nothing: the answer names it in `stillUnread`. The secrets a file made without them leaves empty are named in `emptied`; the token of the settings
nobody read is one, for the caravan has no value of it to put back. Until
2026-12-25 a file that did not read was an empty document, and the first write, within seconds of the start, put that document over every assembly,
alias and group. A release of before that day still does so: [operations.md](operations.md), "Rollback".
Owns: `admin_state` (in-memory), `admin.json` on disk.
Key names: `AdminStore` (`open`, `read`, `change`, `saving`, `save`, `save_if_touched`, `waiting`, `import`), `Store`
(`keep`, `touched`, `replace`, `unread`), `HostFigures`, `FirstReading`, `Topology`; of `rust/crates/files`, `Reading`, `Unread`, `Unreadable` (a file that
cannot be used is copied aside before anything overwrites it; a load that cannot make the copy is refused).

## `store/turn.rs`, `store/cloud.rs`, `topology/unread.rs`, `topology/written.rs`, `rust/crates/files/src/followed.rs`

**The clients' file, the pools' and the keys' say nothing while they do not read** (#769): `agent-proxies.json`, `cloud-providers.json`,
`provider-secrets.json`. These are read again and again, not once at a start, so each has a last good document. `FollowedFile` keeps it: one `stat` a look, a
reading when the stamp moved (the inode, the time of the last change of its text or of its rights, the size), and of a file that does not read the last document it
said and the cause (`Look {document, unread, number}`). The entry follows the same files by the same class ([backend-proxy.md](backend-proxy.md)). The log has one
line when a file stops reading and one when it reads again.

- **Nobody writes over it.** The clients and the pools are changed through `TurnedFile::change`: it reads the disk in the writers' turn and refuses before the
  edit is asked. The keys are changed through `CredentialVault`, which does the same under the document's lock. The refusal is that of an unread
  `admin.json` with this file's name: 409 `settingsUnread`. An account goes whole or stays whole (`PoolDesk::remove_account`, #772): first its key, then its row
  and the steps that name it. The key is put back when the list does not take the change, and the refusal names the cause. A provider is asked neither for a
  sign-in nor about a new key there is nowhere to keep (`CredentialVault::takes_changes`).
- **A file that was there and is gone does not read either** (`FollowedFile::look`, `Unread::gone`): renamed, or on a disk that went away. "There is no file" is a
  first start only until the program has seen the file, one it wrote itself among them. Taken for a first start, a pools' file renamed for a minute was written
  anew with the one pool of the next edit, and the clients' file with nobody by a look at the board. Everything below holds for it too, and nothing is
  made in its place, not even the folder of a lock (`CredentialVault::lock_to_change`). Its words are its own, 409 `settingsGone` with `file` alone: a broken file is
  repaired, one that is gone is put back, and a caravan started again without it is a first start, whose list is empty. The caravan itself takes none of the three away: the last
  key taken out leaves the document `{}`. A file that has not read once and is gone stays unknown until it is back or a settings file brings another.
- **What it said last is in force.** The board draws it and requests go with its keys. A token is not renewed meanwhile: the provider spends the old refresh
  token when it gives a new one. The access token goes on until its end. The same with a disk that has no room for a new one; the rest of what a renewal does
  then is in `docs/backend-proxy.md`, «A renewal and a full disk» (#772).
- **Of a file that has not read once since the start nothing is known** (`Look::unknown`). What would be worked out of it is refused, for "no such client", "no
  such account" and "the key is revoked" would be guesses: `ProxiesConfig::load`, `CloudData::known`, `CloudData::opening` (a provider is not asked without
  the key nobody read). The board is drawn and says what it lacks, `unreadLists` of `/api/topology`: by the list's name — `clients`, `pools`, `keys` — the refusal and
  `known`, whether what is drawn is what the file said last. An account's row says `credentialUnread` then, not that it has no key. What is worked out of the
  three together is null while one of them is unknown (`UnreadLists::all_known`): what each client sees (`models`, `entryModels`), what there is to block
  (`denyChoices`), the models called straight (`liveCatalog`), the answer of the reader of pictures (`reader`).
- **The routers keep the pools they hold while nobody has read the pools' file** (`RouterOutputs::pools`). Their outputs follow the pools and are saved in the
  clients' file: rewritten out of an empty list they lose the pools, and a router whose default is a pool gets a machine's model for it. The board shows them
  as they are stored. With the clients' file unknown too nothing is stored, and it shows what the machines run, which their scouts say (`RouterOutputs::shown`).
- **The entry opens all the same** (`Services::proxy_port`), and tells every client that the settings do not read: a client refused a connection hears nothing. Which
  port it had is in the file nobody read, so it opens where it was — on the port of the proxy that runs, of the socket handed over, of the state written last
  (`PortDoor::last_port`) — and on `EntryDoor::DEFAULT_PORT` when none of them says. An entry the operator had closed opens too, for as long as the file does not read.
  It serves nobody even then: once the file says that the entry is closed, its proxy refuses every request, though the port is open until the next look of the
  controller, half a second at the most (`Settings::closed`, #772). Which port an entry stands at, and that it is closed, the two read by one rule (`EntrySocket::port_said`).
- **A machine's report writes nothing.** A model renamed on a machine is said in the log, with the pools its former name stays in
  (`MachineRows::left_behind`), and is not kept for later: those rows are the operator's to change.
- **The outputs of the routers are written as soon as the file reads**, with no board open and no new report (`RouterOutputs::watch`, `WrittenOutputs`). A write that did
  not come about is owed: a model started meanwhile was marked as one that stands in the repaired file, and its requests were refused until somebody opened the
  board. Once a second a tick looks at both files. A clients' file that did not read is brought in line as soon as it does, for a hand may have repaired it with
  the text of an hour ago; a write that failed for another cause is tried again every 5 s (`AGAIN`), with one line in the log at the first failure and one
  when it is made. While the pools' file alone does not read, the machines' models, the engines and the marks are written at once, each router keeps
  the rows of the pools it holds, and those of the repaired file are written once it reads (`Owed::Pools`).
- **Nobody is stopped or started by a mark the file does not hold** (`RouterOutputs::stand`): the groups and the engines' moves wait, see "On demand".
- **A build deleted while the pools' file does not read leaves its row in the pools** (`CellOutputs::answered`). The preview reports unknown pools.
  An explicit replacement is refused before deletion. Deleting without a replacement leaves the unread file alone.
- **The rewrites of a start** (`startup.rs`) are refused with the rest, one line each, and run at the next start.
- **It is over as soon as the file reads**, with no start, or when a settings file is loaded that has this part: `TurnedFile::replace` and
  `CredentialVault::replace` are the one write over it and keep it beside first (`Unreadable::kept`). `stillUnread` names every part of the four that a load leaves unread.
- **An export is refused** while one of the files it carries does not read: a bundle without the clients would say that there are none. The copy made before a load is made
  all the same and says in the part's place why it is missing (`SettingsBundle::omitted`).

Owns: the last good document of each file, and why it does not read; what the outputs were last written with, and the write that is owed (`App.outputs`).
Key names: `FollowedFile`, `Look`, `TurnedFile` (`change`, `change_then`, `replace`, `look`, `unread_kept`), `WritersTurn`, `CloudStore`, `UnreadLists`,
`WrittenOutputs` (`wrote`, `owe`, `stand`, `heard`).

## `board_layout.rs`

The order of the server cards — the machines and the pools in one list (2026-10-04; until then the
machines always stood above the cloud). Since 2026-10-11 the board shows the machines apart, under
Machines, and since 2026-10-12 the pools stand in Routing in their own order; no page reads the
pools' places here any more, and the machines' places stay. Since 1.3.683 Routing's Models column stands in
this list, its accounts and machines carried by their grips. `ServerOrder` keeps it
in the admin document's `topology.layout`: `serverOrder`, a list of card keys (`node:<machine id>`,
`cloud:<account id>`), and `serverOrderRev`, which grows by one with every save. `save(order)` checks
the list whole and stores it whole — a list with one bad key, a key twice or more than 500 keys is
refused with 400, never trimmed into a shorter one — and answers `{ok, order, rev}`. `keys()` reads a
hand-edited document as the keys that are keys, once each; anything else there is no order at all.
Reading writes nothing. GET /api/topology carries `layout` (`ServerOrder(section=…).layout()`, read
from the same document as the rest of the answer); the board places its cards by it
(static/js/server-order.js), and Routing's Models column follows.
Owns: `topology.layout` in `admin.json`. Key functions: `ServerOrder.save`, `keys`, `revision`,
`layout`; `SERVER_ORDER` is the route's instance (`POST /api/topology/server-order`).

`ClientOrder` (1.3.503; the owner, 2026-10-12: "the order of the blocks in Clients, Sets and Pools
changed by dragging") keeps the clients' order beside it, in the same section: `clientOrder`, the
clients' ports, and `clientOrderRev`. A client is a route of `agent-proxies.json`, which the proxy reads
and a page's save writes whole, so its place is kept here, not there; the pools' order is
their own order in `cloud-providers.json` (`PoolDesk.order`; the sets went in 1.3.675). `save(order)` refuses a
list with anything but distinct ports, whole (400), and an empty list returns the clients to their order
by name; `ports()` reads a hand-edited document as the ports there are, once each. GET /api/topology
carries both orders under `layout`; the board places the clients by it (static/js/consumers.js
`ConsumerCards.of`), the ones it does not name after them by name. `CLIENT_ORDER` is the route's
instance (`POST /api/consumers/order`).

## `store/auth.rs`, `store/auth/`, `store/sqlite.rs`, `routes/auth.rs`

Accounts, sessions and the fleet token — one JSON document, `state/auth.json` (0600), next to
`state/admin.json`. An `auth.db` the Python controller left beside it is read once, at the first start
(`store/sqlite.rs`, a reader of its pages and no library), and stays as it was. A document that does
not read is no empty file: it would read as "no accounts yet" and anyone could make the first one, so
every request is answered 503 instead. A fresh controller is not open: until the first user
exists the guard answers only the public routes — every page leads to `/setup`, every other API
call is a 401 naming it (since 2026-10-07; before, it was open to anyone until somebody made an
account). The first account comes from `/setup`.
Then every route needs a session except the login and setup pages, the auth bootstrap endpoints and
the machine endpoints (heartbeats, `/metrics`), which take the **fleet token** — a shared machine
secret scouts carry in their config. Passwords are PBKDF2 (per-user salt, constant-time compare with
a timing pad on unknown users, per-IP lockout after 5 failures); sessions are random tokens stored
as SHA-256 hashes with a TTL; the last sight the panel lists is kept in memory and written with the accounts' next write, on the
controller's way out (`save_seen`; once in 10 minutes until 2026-11-14, once a minute until 2026-11-03, the whole file for every open
board), or once one of them is a day ahead of what the file holds of that session (`SIGHT_LAG`, #768: a controller that lost its
power forgot them all, and a sign-in in use would have read as one nobody came by). So a plain request writes the file too, and a
settings import holds the document's lock over both the file and the memory (`replace_document`): a request in between would put
the accounts of before over the imported ones. A sign-in is written under that lock too. Its password was looked at before it
(`verify_login`), so `open_session` looks the account up once more: one that an import replaced meanwhile, or that has another
password by then, is refused in the words of a wrong password, and no session is written (#768).
There is no command line any more: `POST /api/auth/users`
(«People and sign-ins» of the System page) makes an account, changes its role or its password, and deletes it,
and `POST /api/auth/fleet-token` gives or regenerates the token. The panel lists a session
under the first 12 characters of its hash and ends one by exactly that id: an empty
or partial id ends nothing (400 / 404). Each row says whether the request came from it, the device it was made on (`SignInDevice`,
`store/auth/device.rs`: the browser's own word, read from the whole line the file keeps; `null` where the line names none) and
whether it is old, 7 days without a visit; `revoke_old_sessions` ends the old ones a page named, but for those somebody came by
since (#768). A request whose session cannot be read because the store
does not answer is NOT a request from nobody: the answer is 503 — never 401,
which every page takes for a sign-out (2026-10-17: a poll answered 401 with a good cookie while the
NAS was busy, and the board threw the owner to `/login`). A cookie that is missing or does not
parse, a token the store does not know or has expired stay no session.
Owns: `state/auth.json`, the login failures.
Key names: `AuthStore` (`enabled`, `create_user`, `set_role`, `set_password`, `delete_user`, `list_users`,
`verify_login`, `open_session`, `validate_session`, `delete_session`, `list_sessions`,
`revoke_session`, `revoke_old_sessions`, `revoke_other_sessions`, `fleet_token`, `fleet_token_ensure`, `fleet_token_regenerate`,
`fleet_token_verify`, `cookie_header`), `ProvedAccount`.

## `config/builder.rs`, `config/args.rs`, `config/extra.rs`, `config/fields.rs`, `config/text.rs`

The launch-config contract. `CONFIG_FIELDS` (~135 keys, including the command-cell keys
`CELL_KIND`/`COMMAND`/`HEALTH_PATH`/`ENV`/`WORKDIR`) and the `# BEGIN/END LLAMA CONFIG` marker lines
are a contract with `scripts/start-server.sh` — never rename them here alone. `build_llama_args` is
the **single config→CLI source of truth**: the local start-server.sh, server cells (same generator),
remote clients (args shipped with `{{MODEL_PATH}}`/`{{MMPROJ_PATH}}`/`{{SPEC_PATH}}` placeholders
the route-agent substitutes after download — it has no builder of its own and refuses a start
without them), and the GUI preview (`POST /api/llama-command-preview`, which also shows the environment
the start sets, before the binary)
all funnel through it — adding a flag means editing it and nothing else. Safety nets live here too:
embeddings mode drops speculative decoding and `--jinja`; `ENABLE_THINKING` merges into
`--chat-template-kwargs`. `parse_extra_args` is the inverse — it hoists recognized raw flags out of
`EXTRA_ARGS` into their form fields.
A cell with a draft file and no type is launched with the type its file is for (`DraftFile`,
common/draft.rs), read off `SPEC_DRAFT_MODEL_FILE` as the config names it, never off
the path emitted: for a scout's cell that is the `{{SPEC_PATH}}` placeholder, and until 2026-10-11
every such cell ran its draft as `draft-simple`.
The placeholders also tell the scout which files the command reads: it copies, counts and reports a
projector or a draft only when its placeholder is in the args (`SentArgs`,
rust/crates/scout/src/starts/llama/sent_args.rs), not because the config names one. A draft switched
off stays named beside `SPEC_TYPE` `none`, and until 2026-11-07 a scout still copied it (gigabytes
for a big draft) and counted it in the start's weight, for a command that never read it.
`model_paths` answers where this host reads the cell's three model files: without a `locations`
snapshot every one is on the models disk (the answer from before libraries existed, and the right
one for a command that is only being shown), with one a file that lives in a library is read from
there. A file read over the network is never mapped — llama.cpp keeps the input layer on the CPU
and reads it from the file per token, so a share that blinks takes a running cell down. The
`--load-mode` it starts with loses its mapping (`no_mmap_mode`: mmap+mlock → mlock, mmap → none, dio
and mlock untouched), and says `none` when nothing was asked. One file over the wire is enough: it is
a property of the process, not of a file. The old switches MMAP and ENABLE_MLOCK are read into the
same flag: llama.cpp took `--mmap`, `--no-mmap` and `--mlock` away.
Owns: `CONFIG_FIELDS`/`FIELD_HELP` and the config-block markers.
Key functions: `parse_config` (read start-server.sh), `parse_config_from_text`/`split_config`,
`build_config_block` (validates MODEL_FILE/PORT/numerics), `build_llama_args`,
`build_remote_llama_args` (placeholders, no host-local flags; for a build still on its fields — transitional until B11 — the
auto-YaRN recipe from the header of the copy this controller has, `header_path`; a build on its values says YaRN only by its
aliases, #651), `build_local_llama_command` (absolute
paths + binary), `model_paths` (the three files and a runner's own model folder — vLLM's `VLLM_MODEL` under the models root, or named by its place among the models), `placed_model` (that place when it is found there: the scout brings it, and an HF repo id of the same shape stays vLLM's to fetch), `run_config` (a start's config with that folder where it is now), `no_mmap_mode`, `parse_extra_args`, `is_command_cell`,
`models_dir_from_config`.

## `config/shown.rs`, `config/shown/`

What the controller says of a line, of settings and of a log that may hold a key (#650, #670, #772; who reads what is in
[security.md](security.md#who-reads-a-key)). One vocabulary, two readers.

- `secrets.rs`, `SecretSigns` — the signs of a key: the words of a name (`names`), and the places inside a text (`covered`).
- `key_mask.rs`, `KeyMask` — the same in a command line, word by word, the words a shell would make of it (`ShellSplit::scan`): the spelling and
  the quotes of the other words stay. An API-key flag takes a list, `bash -c "…"` holds a line in a word.
- `ShownLine` — dots in the place of each key: the words of a preview (`masked`), a line nobody built here (`text`), the words of an alias's command (`words`),
  its commands with the values to choose from (`commands`). A line no shell would split is dots whole.
- `viewer.rs`, `ViewerSight` — an answer as an account that may only read gets it, with `‹hidden›` (`MARK`) in the place of what may hold a key.
  `ANSWERS` names the addresses, and `PROGRESS` how those of an installation's progress end. `field` is the table: the name of a field, and of the one it stands under, say how it is told. A field of a build's
  settings that `ConfigFields` does not hold is hidden, but for two: the values by their roles (`roleWords`, which the pages draw a build by) and the cards
  of its parts (`trainLayout`: numbers, and the mode of a pair). The value of an alias is told where the alias has a command and no word of any names a
  key: under its id, under its role, and where the row of a build says the word of a role beside its settings (`specType`, `cellMeta.targetLang`).
- What a person wrote freely (the notes of a build, of a model, of an engine and of the values of an alias, its comment) is told to the same account, but for a key
  the vocabulary knows (`ShownLine::word`). The path of an engine's health is the mark whole: it may have a parameter that is a key.
- Of an address (`cloudAccounts[].baseUrl`, the token address of a sign-in, the repository or the archive of an engine) the same account is told where its server is
  (`BaseUrl::origin`: `https://host:port`), and nothing where that cannot be told for sure. An installation ends in the words of the programs it ran, so its `error` is
  the mark whole.
- `viewer/requests.rs`, `OthersWords` — what a request came to, for the same account. A server's words stand in the fields of the caravan's own (`error`,
  `upstreamErrorBody`, `summary`, an output's `message`), and `rules::OwnRefusal` tells whose a row's are: by its kind, by its event, or by `ownWords`, which the monitor
  puts beside the words of a request, for it keeps no kind there. The caravan's are told, but for a key in them, and another server's are the mark. A kind another server
  gave is the mark too, and `UpstreamFailure::summary` gives a server that names its refusal by a word of the caravan's the kind of its status (`http_401`). The web
  pages of a provider that the board reads the rest of a plan from refuse in the board's words, with the provider's after them: those are left out (`CabinetRefusal`).
- What a machine names as the model of a run is a file's path, but of a command that only starts it is the first 80 letters of its line, cut wherever they
  end. One rule tells a path from a piece of a line, `ShownLine::may_be_line`: whitespace, a letter of the shell, `NAME=`, `://`, the beginning of a key, or just as many
  letters as a machine cuts at, unless the name is of a file of weights. What is not a path for sure is a line. The record of the machine and the journal of
  the runs keep it with dots (`ShownLine::model`), and a value the cut fell in is dots to its end, whatever its name. The row of a cell the caravan keeps names
  the model of the cell's own record until the cell runs, and wherever the machine's words may be a line (`TopologyServer::live_facts`). Where no record names a model,
  neither the row nor a run cuts a name out of such words as out of a path, and a viewer is told the mark. The name of a run no record names is the mark for a viewer whatever it is: a
  journal an older release wrote may hold a piece of a line there, which nobody can tell from a name.
- `sent_back.rs`, `SentBack` — the way back. A save with a mark in any of its words is refused before its route is asked, by the path of the field
  (`values.u-key`), so what is kept under the mark stays: `Server` asks it of each request `RouteAccess::saves` names, every edit but those of the accounts, whose
  passwords may be any words. The marks are the viewer's, the dots, and the sign a page writes behind its own word for them (`SIGN`). A machine's report is no edit, and
  the file of the settings goes out and comes back with whatever a release of before let into it.
- An agent reads whole what its grants let it change, and dots in the place of the keys in the rest: a command offered for an alias by
  `AgentAliases::may_change`, the commands and the comment of an alias by the same (`AgentAliases::find`). The launch of an engine ID is whole by
  `engine_ids.write` (`EngineIds::read_by`). Without it a reviewer of adapters reads the line with dots (`ShownLine::text`), and any other agent its program
  (`ShownLine::program`), as a viewer does. The text of an adapter's file is told whole or not at all (`AgentEngineIdRoutes::OPENS`): a program writes a key
  down in more ways than a rule could tell.

The door hides, not a route: `Exchange` asks the guard once who reads (`reads_by`) and passes the answer through `ViewerSight::seen` before it is
written, so a route answers everybody alike, and the picture the readers share is never changed. The picture of `/api/topology` has a version of its own for a
viewer (`topology/version.rs`, a letter at its end), so neither `304` nor what changed `since` ever mixes the two. `routes/viewer/tests.rs` puts a made-up
key into every place that may hold one and asks each `GET` of the route table for it: a new address is asked too. The same tests hold the list of the fields
a viewer reads otherwise than an administrator: a page draws by the rest, so nothing beside them may be hidden.
`ViewerSight` tells a field it has no row for as it is, so a new one is a decision: open, hidden or told without its keys. `rust/crates/admin/tests/tables/viewer_fields.txt` is the list of
the fields a viewer reads words in, «what it stands under.its name», one a line and by letters, so two branches that add a field each do not meet in it. A
key of a table (a build, an alias, a client) is `*` there. The test reads them out of the answers of its own controller and of the kept answers of a whole caravan (`tests/frozen/admin.jsonl`), and does not
pass on a field that is not in the list, or on a row of the list no answer has any more. After the decision the list is written by one command:
`CARAVAN_VIEWER_FIELDS_WRITE=1 cargo test -p admin --lib viewer::tests::fields`.
Owns: the words of a key's name, the first letters of keys, the viewer's table of answers and fields, the list of what it is told.
Key names: `ShownLine` (`MASK`), `SecretSigns`, `ViewerSight` (`MARK`, `ANSWERS`), `SentBack` (`SIGN`).

## `domain/runner/`

Runner registry: which inference engines a cell can launch and which model formats each accepts.
The cell config carries the flavour in `RUNNER` (`llama-server` 🦙 / `vllm` ⚡ / `whisper` 🎙 /
`custom` 🛠); legacy configs predate the field and map from `CELL_KIND` (`command` → custom, else
llama-server) so every saved config keeps working. Non-llama runners resolve to the
command path: `build_vllm_command` (the venv of the version in use, else `~/vllm-venv` — a start provisions none since #229; format gates like
nvfp4 ≥ CC 10.0 / fp8 ≥ 8.9 against the host GPU) and `build_whisper_command` render the managed
command a cell runs; `effective_command`/`effective_health_path` are what launch/probing consume.
The runners themselves are objects in `domain/runner/` (`RunnerRegistry`, `mod.rs`). Two of them,
`ollama` 🟠 and `lmstudio` 🟣 (2026-09-25), are cells whose model runs inside an engine next to
them: they share `EngineCellMixin` (a mixin, since every `*Runner` class is a registry row), keep
the model as the engine names it in `ENGINE_MODEL` and the engine's loopback port in `ENGINE_PORT`
(its own 11434 / 1234 when empty; a non-port is refused, 0 included), and launch
`bash $HOME/run_engine.sh "$PORT" <engine> <port> <model>` with the model quoted for the shell. They have no tab in the cell editor (`editor_tab = False`, sent as `editorTab`): an engine
cell is made on the reserve step, choosing the engine and its model.
A line finds the library of models by one shell word, `MODELS_ROOT` (`mod.rs`): `"${LLAMA_MODELS_DIR:-$HOME/llama-model-cache}"/`.
The scout sets `LLAMA_MODELS_DIR` to the folder a cell's model file came to on its machine; a cell with no file — whisper and translate
when the controller holds no folder of theirs to bring — is given the library of its machine (issue #228: the scout's own word on where
the library lies, `modelCache.library` of its report), so they read the model's folder in that library. One rule for every start that
names no file, in the scout (`starts/models_root.rs`, `ModelsRoot`). A machine that knows no library, or whose library carries
no mark at its top at the start (a share not mounted), exports nothing, the scout's log says which, and the line keeps the folder after
`:-`, where the scout's installer keeps its downloads. Whisper's and NLLB's lines are offline (issue #228): a start hands the scout the
model's library folder when the controller holds it whole, and without it the cell reads the model's folder under the library this rule
gives it; a model not there is a cell that refuses in words, never a download. Until #436 the cell read its cache of before
(`whisper/`, `translate/`) while that folder was not there.
The page has one copy of the word (`NewCellDefaults.MODELS_ROOT`, `static/js/cell-defaults.js`) for its command previews, and
`scripts/check_models_root.py` holds the two equal and holds that no other line of the controller or of the page says the root itself
(issue #214: lines with a file said `~/llama.cpp/models` there, whisper and translate `~/llama-model-cache`).
Owns: the runner table and format requirements.
Key functions: `runner_id`, `uses_command_path`, `build_vllm_command`, `build_whisper_command`,
`effective_command`, `effective_health_path`.

## `fleet/launch.rs`

Renders launch scripts from configs. `render_launch_script` produces the controller's
start-server.sh — whose config block is what every new cell inherits — and the same script for any
config the goldens pin: env header, the config block (so the GUI can reload values via
`parse_config`), file-existence guards,
and a generated `# BEGIN/END LLAMA COMMAND` `exec llama-server …` block — regenerated from the
config so block and command never drift. The engine's environment is the runner's
(`Runner.launch_env`): every engine exports `CUDA_DEVICE_ORDER=PCI_BUS_ID` (`rules::CudaCards::order`), so
that card N is the card the board and `nvidia-smi` call GPU N — CUDA's own order is fastest first, and on
a machine with an RTX 3090 and an RTX 5090 `CUDA_VISIBLE_DEVICES=1` once named the other card than the
board did. The own line of an engine ID (#719) exports that order and the selected cards unless the command names its own cards with
`--device`, `-dev`, `--cards`, a main GPU (`--main-gpu` or `-mg`), a draft device (`--device-draft`, `--spec-draft-device` or `-devd`)
or a projector device (`-mmdev`, `--mmproj-device`). A CUDA device in a mixed list also keeps its number.
This includes CUDA buffers in `-ot`, `--override-tensor`, `-otd`, `--override-tensor-draft` and `--spec-draft-override-tensor` (#772).
A draft or projector set to `none` and a tensor assigned to `CPU` keep the build's card selection
(`AdapterAssets::engine_env`, `fleet/adapter_assets.rs`, issue #762): the line block shows it with the build's `ENV` after it. CPU-only llama configs (`N_GPU_LAYERS=0`) add `CUDA_VISIBLE_DEVICES=""`
because a CUDA build still initializes the backend at `-ngl 0` and can abort on a full GPU; a
llama config that picks cards (`DEVICE`, such as `CUDA1`) hides the others the same way, for the same
reason: llama-server asks EVERY card it sees for its memory when it starts, whatever `--device` names, and
the cell of 2026-10-19 that picked an RTX 3090 with 20 GB free died on the full RTX 5090 beside it. The
pick stays in the board's numbers in the config; the start writes it for the process — `CUDA_VISIBLE_DEVICES=1`
and `--device CUDA0 --main-gpu 0` for a cell on the second card — and `CudaCards`
(rust/crates/rules/src/cell_config.rs) is the one place that reads it, for the environment and for the flags, so the
two cannot disagree. A field it does not read as a clean list of CUDA cards (`none`, `Vulkan0`, a card
twice, a space after the comma — llama.cpp trims nothing) hides nothing and passes the flags as typed. A
scout's start carries the same environment (`env`, since scout 2.8.1) and the same flags. The order is exported BEFORE the
cell's own `ENV`, so a row of the operator's can still say otherwise. `render_command_cell_script` does the same for command cells (arbitrary managed
process, `exec`'d so whoever starts it tracks the real PID; `ENV` rendered as exports, optional `cd
WORKDIR`), and `render_command_cell_shell_line` renders that same cell as one `bash -lc` sentence
— how a scout runs it, as a child process — shipped as `payload["shellLine"]`. The two share
`command_cell_env_exports`: the agent used to parse `ENV`
itself and had already lost `set -euo pipefail`, so one config behaved differently per host. They
share the runner's bootstrap too (`runner.bootstrap_lines`, vLLM's choice of venv): the script
has it as lines, the sentence as the same lines joined by `one_line_statements`. vLLM once had a
one-line copy of its own — it installed an unpinned vLLM, and the `exec` meant for the command stood
in front of the whole chain, so bash was replaced by `[` and a vLLM cell on a scout never served
(`contract/runner_lines.json` now holds the sentence). That bootstrap also settles the
venv's FlashInfer pair: a `flashinfer-cubin` whose version differs from `flashinfer-python` (an older
install left it behind when vLLM moved to 0.30.0; FlashInfer then refuses to start with "flashinfer-cubin
version … does not match flashinfer version …", on every model that reaches it) is uninstalled before the
start, and FlashInfer fetches the kernels it needs. A vLLM cell also takes `TRUST_REMOTE_CODE` (`"1"`:
`--trust-remote-code`, for models that ship their own Python code, MiniCPM-o and Nemotron Omni among
them; a model whose files name its code under `auto_map` — `models/model_code.rs`, and the rows' `customCode`
(`CheckpointConfig::custom_code`) — is refused at its start while the field is off, before the scout is asked, by `domain::own_code`
`OwnCode`, with the reason and where to turn it on, issue #154; the refusal names itself by the key `startCodeRefused` with its params, so a page
says it in the reader's language rather than toasting the English (issue #167, `AppError::said`, `web/server.rs` `fail`); nothing turns it on but the operator), the three flags a model's recipe asks for — `MAX_NUM_SEQS` (`--max-num-seqs`), `KV_CACHE_DTYPE`
(`--kv-cache-dtype`; empty or `auto`: no flag) and `REASONING_PARSER` (`--reasoning-parser`) — and exports its
`ENV` like any command cell: the form shows the ENV block for vLLM as for a custom command. Only the SHAPE of
the three values is checked (`VllmRunner.flag_value`: a number from 1 to 999999, a type name, a parser name; anything else is refused
with a 400 that names the field): vLLM's own sets move with its versions (`--kv-cache-dtype` has eighteen
values in 0.30.0, the reasoning parsers are registered by name and by plugin), so a value it does not know is
refused by vLLM, in the cell's log. Both are pinned by the goldens:
`tests/golden/commands/*.sh` and, for command cells, `tests/golden/shell-lines/*.txt`.
A file in a library brings one guard more, before the file tests and once per library: its mark
in the library's root. Without the mark the share did not mount, and what sits under the mount point
is the local disk — the file test alone would report the model missing and send whoever reads the
log looking for a deleted file. (The per-cell `var/server-cells/<port>/start.sh` + `cell.json`
went with the controller's own cells in step 6.9: a cell runs through the scout of its machine,
which gets its line from the controller at every start.) `save_config` rewrites the whole
start-server.sh — the controller's own config: its models directory and the defaults a new cell
starts from. (Its named `.bak` snapshots, their list and the revert went with the controller's own
cells in step 6.9, and the copies of a cell's settings with #772.)
Owns: the `# BEGIN/END LLAMA COMMAND` markers.
Key functions: `render_launch_script`, `render_command_cell_script`,
`render_command_cell_shell_line`, `command_cell_env_exports`, `save_config`.

## `models/listing.rs`, `models/headers.rs`, `models/model_list.rs`

GGUF model catalog. `read_gguf_metadata` gives the facts a GGUF (v2+) header states for a wanted
key set (architecture, block/context/embedding sizes, attention heads, `pooling_type`) — it is
`GgufHeader.read` (`models/gguf_header.rs`); `read_gguf_metadata_cached` asks `HeaderMemory` first
(`models/memory.rs`: path, second written and size) and reads the file only when the memory has nothing
for it; `extract_runtime_meta` normalizes it (pooling read presence-aware since 0 is valid; a key that has
one item for each layer — Gemma 4's KV heads, 8 or 1 — stands as its widest layer in `headCountKv` and whole in
`headCountKvLayers`, beside the window and the flags of the windowed layers, which the form's estimate of the cache
reads). `list_models`
scans the models dir, classifies files by one rule, `gguf_kind` — `model`, or the piece of a model the file is:
`mmproj`, a `draft` by `DraftFile` (the rule its type is read by), the model's `vocab`, a `tokenizer`'s or a `vocoder`'s
file (the words `ModelListing::BESIDE`); a row is made of the first three (`ROWS`), and the rest is skipped — no engine
starts a model's vocabulary or a tokenizer's file (issue #146: LFM2.5-Audio's tokenizer names lfm2 and a window in its header, and the machine page offered it
as a second Q8_0 to launch; #169: the same rule now answers for /hf, which shows the kinds it hides, by what each is);
a projector by the header's architecture first, `_gguf_kind`: `clip` is one
whatever the name, a file named `…projector…` whose header says another architecture is none — MiniCPM-o's
speech `…-projector-F16.gguf` was offered as the mmproj and its cell died on "Failed to load CLIP model",
while its real `…-vision-F16.gguf` (`clip`) was a "model", 2026-10-17 — and the name alone judges a file
with no header, one only a library holds; and no model at all a file `LoadsAlone` refuses: its header read through
(`headerKeys`, the reader's count of a header's keys) and naming neither a window (`<arch>.context_length`, which
llama.cpp's loader requires) nor speech (`stt.*`) — an importance matrix, LFM2.5-Audio's vocoder, the audio encoder,
flow, hifigan and prompt cache of MiniCPM-o, all eight offered as LLMs with a window "not known" until 2026-10-26; a
later part of a split model, an architecture a runner claims and a header nobody read stay), suggests
companions (the model's own quant folder, then the sibling `default/` folder HF downloads land in, then the
repository's other quant folders — and, for a draft, then every draft made for the model's architecture wherever the
library keeps it: `DraftPairing` reads the draft's header, whose architecture is the model's with `-mtp` after it
(Strata's one draft layer, `qwen4exp-mtp`, serves every `qwen4exp` pack, and no repository of the Coder's, Swift's or
Unsloth's ships it); `compatibleMmprojs` and `compatibleDrafts` hold up to five each, the first is
`suggestedMmproj` / `suggestedDraft`, and the cell form offers exactly those lists), detects the
family (`gemma-4-…` → `gemma4`) and adds its advice to the model's (`FamilyAdvice`, `models/family_advice.rs`, #651: in
llama.cpp's flags, as `advice` of the row — no `familyDefaults` any more); embedding models (name hints or a GGUF pooling type)
are advised `--embeddings`, the right `--pooling` and `--ctx-size` of the trained context instead. What the family cleared (the
draft, the cache's types, the template engine beside embeddings) is no advice in flags: a new build says nothing for them. `serve_model_file` streams a GGUF
over HTTP (traversal-guarded) — this is what client route-agents download models from. It and
`list_gguf_models` read the CONFIGURED models directory (`models_dir_from_config`, the one the picker
lists), so that every row offered can be downloaded; they once read `LLAMA_HOME/models`, which a
container does not fill. `scripts/check_models_dir_source.py` keeps the directory derived in one place.
Owns: the family's advice (`FamilyAdvice`).
Key functions: `read_gguf_metadata`, `extract_runtime_meta`, `detect_family`,
`FamilyAdvice::embedding`, `list_models`, `serve_model_file` (GET
`/api/models/download`), `list_gguf_models` (grouped listing for remote start).
`list_models` also lists the files only a usable library holds (`models/locator.rs`), in their places
and marked `libraryOnly` with their `store`; their header facts come from `LibraryMeta` (`models/memory.rs`), never
from reading the NAS. A library's own listing (`/api/model-stores/files`, `StoreRegistry.library_files`) says of each of its
GGUF files whether anybody has read its header at all: `unchecked` is `unread` (nobody has read it; the pass of
`models/library_headers.rs` is reading it behind this answer) or `noheader` (it was read and says nothing about the tensors —
no GGUF the reader knows, or a tensor of a kind `tensor_bytes` does not size); a file whose header said whether its tensors fit
carries no such word, and neither does a `.basalt` (not a GGUF) nor a model folder (not a file). The /models page puts a ✱ with
the reason beside such a file's name; the cards of the build step are deliberately unchanged — #155 pinned that a file nobody
checked is not drawn like one cut short (issue #173).
Each of its files and model folders also says who names it, `referencedBy`: host:cell of the saved cells, by the one reading
`/api/models/unused` names a file of this disk by (`ModelGc::name_libraries`, `models/gc/owners.rs`) — a part of a split model by
the cells that name its model, a file in a cell's own words by that cell (issue #758), an empty list when no saved cell names it.
The models page's question before a rename names the assemblies that follow the new path by it (issue #238).
The FIRST part of a split model (`…-00001-of-00003.gguf`, `Locations.split_part`) is the row the picker
offers for the whole model, so its `size` / `sizeGb` is the size of all the parts the list finds (here or in a
library), plus `parts` (the count the build is whole at: the runner's rule where one answers — `runner_parts`
asks `parts_brought`, the same question a start asks; ISTA-DASLab's set names six parts and brings five, the
sixth is the Engram named apart, issue #213 — else how many the name says) and `partsFound` (how many of the
parts the rule brings were found); the later parts keep
their own sizes and no such fields, and a whole file has neither. Until 1.3.565 the row said the first part's
own size — `0.01 GB` for a 93 GB model whose first part holds the header only, so the form's estimate said it
fits anywhere — against the rule the models page and the ≈VRAM badge follow. The header lookup of a library
file still keys on the file's own size.
A pack of a format a package declares (a Basalt `.basalt`) read from this machine's own disk says `sections`: its
table's sections, name to bytes, as `models/basalt_header.rs` reads them (issue #504: the machine page lists an
assembly's parts by them). A library's pack, read elsewhere, a GGUF and a file whose table does not read say no
`sections` at all, never an empty table. The runner rows say `modelFiles` beside them — the fields whose files the
engine reads (its package's `models.model_files`) — so a file a config keeps in a field its engine never reads is no part.
`ModelList` (one instance, `MODEL_LIST`) is the list the board follows: `/api/state`'s `models`,
`/api/models/rows` and the topology's `modelsStamp` all read it. It keeps `list_models()` for 5 s
(a beat per open board asks for the stamp; the walk is 4 ms warm on the controller) and
`current()` gives the rows and the stamp of the same walk. `stamp_of(rows)` is 16 hex characters of
the sorted path, kind, size, mtime and `libraryOnly` of each row.
One walk at a time (1.3.544): everyone who asks before the first list exists waits for the one walk, and
a list gone stale is made anew by one caller while the others are given the old rows. The controller
makes that first walk itself, in a background thread, when it starts (`startup/background.rs`), and `list_models`
writes the header memory out at its end. Before 1.3.544 the first `/api/state` after each start read
every header and waited 51 s for the 56 models of the NAS — the board's red "did not finish loading".

## `models/locator.rs`, `models/stores.rs`, `models/stores/`

Where a model file lives right now: on this disk (a local `stat`), in a library, or nowhere. A
library's files come from the registry's last look (`models/stores.rs`) — this process never touches
the NAS, since a dead NFS server makes `stat()` wait. A library counts only while it is really there
(`ok`, `low-space`, `read-only`). The board and the picker read the snapshot without waiting
(`current_locations()`); a start asks for a fresh one (`wait=True`).
`Locations.library_file(path)` answers the same for a path as this host reads it — the size a
library's last look gave it, all parts of a multi-part GGUF; a path under a library that is not
usable now is unknown, and nothing may look there.

A look that lists the files of a library tells its links too (`links`, `store_probe/links.rs`, #787): where each stands and its own words, all of them however few
files were asked for. The target is not touched. A link in a model's folder that leads to another place of that folder is not told: a hub's cache keeps every file
under one. The clean-up reads them (`## models/gc.rs`).
Key functions: `Locations.locate`, `Locations.library_entries`, `Locations.library_size`,
`Locations.library_file`, `current_locations`.

`MountFacts` (`models/stores/mount.rs`) answers what the card shows when a store is NOT ok: what this host has mounted at
that path (`/proc/self/mountinfo`, the last mount wins — that is the one a reader gets), whether the
machine the source names answers a knock on its port (2049 for NFS, 445 for SMB; a device names
nobody and the answer is "not known", never "silent"), and whether `/etc/fstab` carries a line for
the mount point. All of it is this host's own files plus one connect with its own deadline — none of
it can wait on a dead share the way a `stat()` on the mount point does. `StoreRegistry.repath`
points a library at another path when the share or its mount point moved: a library is its mark, not
its path, so the new folder must carry the same mark (`other-library` otherwise), and the rest of
the refusals are Add's.

## `models/memory.rs`: `LibraryMeta`

What the headers of a library's files said, in `state/library-meta.json` (`library_meta_file`), by
library, path and size: `lookup(store, rel, size)` answers `None` for a file nobody has read and
`Some({})` for one whose header was read and said nothing — the second is an answer, and it is what
keeps the same junk file from being read again. A different size under the same name is another
file and gets nothing. Two write it: the mover, of the local copy just before it carries it away
(`models/moves/mover/copy.rs` → `remember`), and the pass of `models/library_headers.rs`, of the
files that had lain in the library longer (`remember_many`, one writing for a whole chunk). It is
kept under `GgufHeader::FACTS_FORMAT` (6), the same number the models folder's `HeaderMemory` keeps
its readings under — both hold a reading of the same files and must go stale together. The file
before it said anything about tensors was flat and has no format, so it reads as no memory: on the
day the header learned to tell a whole file from one cut short, a library's files are read again
(issue #155, and #173 for the ones no move would bring back).
Key functions: `LibraryMeta.lookup`, `LibraryMeta.remember`, `LibraryMeta.remember_many`,
`LibraryMeta.forget`, `library_meta`.

## `models/library_headers.rs`

The reading a library's file cannot do for itself. A file of the models folder is read by whoever
lists it (`models/headers.rs`), and its reading goes stale together with the rest
(`GgufHeader::FACTS_FORMAT`). A file of a library is not: this process never opens a file of a
share — a dead NFS server makes `stat()` wait for minutes and a page must not wait with it; that is
why a store's look is a child with a deadline (`models/store_probe.rs`). So until #173 a library's
file had its header read at one moment only: the mover's, of the local copy on its way out. Every
file that had lain in the library longer said nothing about its tensors, and stayed «не проверено»
until somebody moved it again — which is how a file already in the library, cut short by an
interrupted download, escaped the check of #155 altogether.

`LibraryHeaders.read_behind(rows)` is called at the end of `StoreRegistry.library_files`, behind the
answer that showed the files: it takes the stores whose look came back, and for each asks its
child — `StoreProbe.headers(root, [[rel, size]])`, its own `HEADERS_TIMEOUT` of 25 s, not the 8 s a
page's look has; the child's side is `store_probe/headers.rs` — for the files whose row says `unread`. The child reads headers only, never the
tensors, `CHUNK` (25) files at a time and `PER_PASS` (100) files a pass, one pass at a time
(`LibraryPass.running`), on a thread of its own; what a chunk answered is written at once, so a
share that stops mid-pass leaves what it gave. A file whose header said nothing is kept as having
said nothing. A file the disk shows at another size than the look listed is `other` and is not read
at all: the listing notices, and asks again by its own size. A path that climbs out of the store is
`refused` — a listing never writes `..`. A share that refused the whole chunk is left alone for
`COOLDOWN` (300 s), said once in the log: a file that cannot be read is not read at from head to
tail every few seconds. The facts are kept under the size the listing knows the file by, which is
what its row shows and what `StoreRegistry.unchecked` asks `LibraryMeta` by — the one place that
word is worked out; the pass takes its work from the row, so the page and the pass cannot disagree
about which files are left.
Key functions: `LibraryHeaders.read_behind`, `LibraryHeaders.read`, `LibraryHeaders.work`,
`LibraryPass` (`running`, `cooled`).

## `models/gguf_header.rs`

What a GGUF header says, out of its key-value block: `GgufHeader.read(path, limit_keys=256)`. A header is mostly
the tokenizer — tokens and merges, a hundred thousand strings and more, and as many scores and token types — and
the controller wants a dozen facts of it (the keys of `WANTED` and the ends of `SUFFIXES`). Those are read, the arrays that
have one item for each layer (`PER_LAYER`: the KV and query heads, the flags of the windowed layers) up to `LAYERS` (1024)
items, any other up to `KEPT` (32); every
other value is passed over: a number array by its length, a string array by the lengths in front of its strings, in
one loop that unpacks nothing else. The old reader unpacked every item, one by one (51 s for the 56 models of
the NAS; 7–9 s now, 0 files that say anything different, 16 MB the longest header). The file is read from its start
in blocks of `BLOCK` and never mapped: a mapped file that is cut short while it is read kills the process (SIGBUS),
and a download or a move may do exactly that. A header cut short, a version below 2, a file that is no GGUF, a
length no header has (past `LIMIT`) all say `{}`; a half-read header says nothing rather than half of it.
After the keys, the list of tensors (up to `TENSORS`) gives the bytes of the expert tensors (`caravan.expert_bytes`) and whether the
tensors lie within the file (`caravan.fits`, issue #155), with no byte of the data read: a tensor that starts or ends past the file's
end — a download that stopped — is false; every tensor of a kind `tensor_bytes` sizes (ggml's block of values and its bytes) within it
is true; a kind it does not size, with none past the end, says nothing: the file is not checked, never taken for whole. The row's
`ggufMeta.fits` carries it; the page's one verdict on a file (`MachineModels.build` `lack`, worded by library-lack.js) refuses a file
cut short as it does a build of parts missing (#136) and a file the library lacks (#149). Both memories of a header (`HeaderMemory`, `LibraryMeta`)
keep their readings under `GgufHeader::FACTS_FORMAT` — 6 since — so after the update both are read again: the models folder
by its next walk, the libraries by the pass of `models/library_headers.rs` (issue #173).
`contract/gguf_meta.json` holds what it reads.
Key functions: `GgufHeader.read`, `GgufHeader.facts`, `GgufHeader.tensors`, `GgufHeader.fits`, `GgufHeader.skip_strings`.

## `models/memory.rs`: `HeaderMemory`

What the headers of GGUF files said, kept in the process and across starts: `HeaderMemory.recall(path, mtime,
size)` and `remember(...)`, written by `flush()` to `state/gguf-headers.json` (`gguf_headers_file`, `{"format": 6,
"files": {path: {mtime, size, meta}}}`). A file counts as the same only when its second and size are the same.
A header that said nothing is kept in the process but never written: the next start reads it again, and by then
it may say something. A file the code did not write (another format, wrong shapes) is read as no file — the format moves when
the facts grow (first at 1.3.601), so the first start after it reads every header again, once (7–9 s for the NAS's library); past
`CAP` (4000) files the ones remembered longest ago leave the disk; a disk that cannot be written to is said once
and does not stop the walk. `list_models` flushes at its end; `read_gguf_metadata_cached` is the one reader.
Key functions: `HeaderMemory.recall`, `HeaderMemory.remember`, `HeaderMemory.flush`, `header_memory`.

## `models/gc.rs`

Models-disk garbage collection (the `/models` page backend). "Referenced" = mentioned by any
server slot's saved config, in a field (`MODEL_FILE`/`MMPROJ_FILE`/`SPEC_DRAFT_MODEL_FILE`) or in a text
(below), or by the legacy start-server.sh; multi-part GGUFs (`…-00001-of-00004.gguf`) are grouped — if any part is
referenced, every part is. `ModelGc::list_unused` (`GET /api/models/unused`) says every file with its size and with who names it. Named by a cell and READ by one are two
different facts: `holders` answers the second (only the cells that name the very files asked about
are questioned, and a client's cell counts as reading — it cannot be asked from here), and a move
goes by it, because a stopped cell's model may travel and its start brings it back. Deletion keeps
going by the first. Each listed file carries both: `referencedBy` and `readBy`.
The row of a model that is a folder says how many files its deletion erases, `files` (`Walker::count`, issue #787), here and in `GET /api/hf/local-check`: every file
in it and in its folders, hidden ones and the rest of a broken download too, links aside. A folder that does not read to the end has no such field: what was
counted by then is not the number, and the page asks its question without one.
A cell is named `host:cell` — its machine and the id its slot is kept under — and `running_owners` finds it in its
machine's report by that id (`ServerCells::node_cell`), never by a port: a slot keeps none since 2026-11-07, and the
port a running cell holds is the one its scout leased for this run. Until issue #237 the GC named a cell by its slot's
port, every cell was `host:?`, and a running cell on a machine that reports was never found reading — a move and a
rename went ahead under it.
That mark is for the request (`withCells`): a person knows no assembly by it. The answers say the marks in words, `assemblies` (`Called`,
`models/gc/called.rs`, issue #772): the name a client asks for the assembly by at its machine's entry (`rules::ModelName`) and the machine as the
board calls it, «day (Studio)»; two that come out alike say their cells too. `GET /api/models/unused` has the words of every saved assembly, for the
libraries' rows and a rename are told by them as well, `GET /api/hf/local-check` of those its rows name. The words of a file that stayed after a
deletion (`params` of `kept`) name the assemblies so; its `error` keeps the marks. The controller's own launch config is no assembly and has no words.
How a saved slot names its files is read in one place, `named_paths`: the slot's own `model`, the files its runner
declares and the path its runner's model field names (any package's field since #437; vLLM's alone before). The path is read plain
(`rules::StorePath::plain`, #763): `./M/x`, `M//x` and `M/a/../x` name the file `M/x`, for a start reads it by each of them and a machine keeps
its copy under the plain one. A path that leads out of the library, `../x`, names nothing in it. The folders
of the library its runner's table names for the word its field holds count as named too (`add_slot` by `ModelTables::of`, #437):
a runner of a closed set of words read no table before, and the folders of its weights looked unused. The GC counts references by it, and a rename inside a store rewrites by it
(`rename_references`, issue #216): every stopped cell that names something at the old path names it at the new one,
each field written back as the cell wrote it, the path itself plain. `holders_in(place)` asks who reads anything at a place — what lies in it,
or a folder a cell reads whole that holds it.
A cell names a file in a text too (`models/gc/texts.rs`, issue #758): in its own words (`EXTRA_ARGS`), in its command with
its variables and its folder (`COMMAND`, `ENV`, `WORKDIR`), in the value of an alias (the kind «File» among them) and the
words of that alias's commands, in its engine ID's own line, and in a field that says a file from the root of its machine
or from a home folder there, as the scout takes one. Until then the clean-up read the fields alone and offered to delete the projector of a build that
named it in its own words. No path is read out of a text: a file is looked for in it by its path inside the library,
whatever folder is said before it, because every machine reads the library under a folder of its own and may read its copy
on its fast disk. Quotes, backslashes, doubled slashes and the number of a part make no difference, nor does a step up (`..`):
a folder said by one is the folder it leads to (#763). A text of more than 256 steps up is not read, and its cell names every file;
so does one whose steps behind a folder nobody says, or over links, or whose variables filled in come to more than 8 MiB of text (`Unsaid::ROOM`). Where a text leaves the
place open — a name without a folder, a folder a variable or a pattern stands for — it names every file it may be: a mark
too many keeps a file, one too few deletes a live one. A folder said by the end of its path after such a place, `../Q4`,
`$SHELF/maker/Q4` or `${SHELF}Q4`, is every folder of that end (`BuildTexts::hold`, #768). The place alone, `..` or `$SHELF`, says no name and holds nothing: one build
would keep the whole library from the clean-up. A step up in the path behind such a place is taken: `$SHELF/maker/x/../Q4` says `$SHELF/maker/Q4` (`Unsaid`).
A comma, a `=`, a dash or a second space may end that path, or be of a folder's name, `$SHELF/maker/a,b/../Q4`: the step is taken by both readings. One step is
not: in `$SHELF/maker/Q4 --log x/..` a space parts it from the path, and no name is said behind it; with it the build would need all that lies in `maker`. What is
longer than a file system's name, 255 letters, is none (`Unsaid::NAME`): a page of words before a path is no folder of it.
A build may work in such a place too, by a `cd $SHELF` or by `WORKDIR` (`Unsaid::goes_anywhere`): any word there but a flag may be a path from that place,
`maker/Q4` and `Talk-2B` alike, and no repository's name. The folder a build goes to work in may have a name, `cd /mnt/models`, and be the library's own by the
name its machine reads it under, or lie above it: then any word may be a folder at the library's top, `Talk-2B` or `models/Talk-2B` (`BuildTexts::goes`). The price
is a word that means something else, `--name Talk-2B`: it keeps that folder. In a build that goes nowhere `Talk-2B` is a name and `maker/Talk-2B` a repository,
and neither holds a folder. A shell goes to a folder by `cd`, `chdir` or `pushd` with any space behind it, and `M/.` is `M` (#793).
What a shell fills in is read as far as somebody here says it (`BuildTexts::filled`, #793). A variable the build sets itself, in `ENV`, in its command or as
`${MODEL:-Talk-2B}`, is its value: `/mnt/models/$MODEL` says `/mnt/models/Talk-2B`. A list, `{Talk,Other}-2B`, is each of its words. A part of a name, `Talk*`,
`Talk-?B`, `[TX]alk-2B`, or `Talk-$SIZE` where nobody sets `SIZE`, is every name of the library that fits. All that stands beside the text, and the rules above
read it in its place. A variable nobody sets, `/mnt/models/$MODEL`, and a lone `*` say no letter of a name and hold nothing. `*.gguf` says how a file ends: it
holds the files at the library's own top.
A step up out of a folder said by its name is no such place: `x/../Q4` is the `Q4` beside `x`. A file said behind one is looked for in any folder all the
same, for `x` may be a link. Where the walk knows it is one, by its path from the library's root or by one through another link (`Shelf::paths_of_links`), the
step is taken from the place it leads to as well (`Shelf::above`): a system opens a path so, and a shell's `cd` goes by the words. The link may be said by an
end of its path alone (`Shelf::above_by_an_end`, #787): behind a folder nobody says, `$DIR/far/../maker`, or from the one the build goes to work in,
`cd /mnt/models/oak && serve far/../maker`, where that folder may be the one the link stands in (`Unsaid::may_be`). A model that is
a folder goes whole, so a build needs it for one file in it, however the folder is said: `../voice/model.safetensors`, `$SHELF/maker/voice/model.safetensors`,
`maker/voice/model.safetensors` with no folder before it. Of the folders of that end
it needs those the file may lie in (`Shelf::may_have`): where the walk knows what a folder holds, the file is there or it is not; what a library elsewhere
holds in a folder is not known, nor what lies in a folder the controller may not read (`Met::Closed`), and it may.
A path that differs in one folder is another file. It holds a file of the library in one case only:
the name at its end is borne by that one file (`Shelf::is_told_by_name`, #768). A line may name the copy of a library's file in a home folder, and
the name is all that says which file was copied. Of two files of one name nobody can say, and neither is held. A link is no second file, nor is
what lies in a hidden folder, a bin of the deleted for one. A model that is a folder is told so by any file in it (`Shelf::names_told_in`):
`/home/user/only-here.pack` holds the one folder with such a file. `model.safetensors` lies in nearly every checkpoint and then tells none, and a file every
folder keeps beside its weights, `config.json` for one (`WeightEndings::is_kept_aside`), tells none where it is alone too.
What a script reads inside itself is not seen, nor a path that says neither its model's folder nor its file. `Owners` (`models/gc/owners.rs`) puts the fields and the texts together, and
the listing, the deletion with its cells, the libraries' rows, the moves and the renames ask nobody else.
A library may hold links, and a build may name its model through one. Each file and folder is asked for by every path it goes by (`Shelf::ways`,
#768): its own, those through the links that lead to it or to a folder around it, and the links that lead to something in it. The links are found by
one walk of the models folder, by their own words: their targets are not touched, for a disk that does not answer would hold up the page. A link may say the
path of another machine, `/mnt/models/M/x.gguf`, where this controller has the library under a folder of its own: it leads to the longest end of that path
that lies here (`Shelf::know_by_ends`).
The links of a library elsewhere are told by the last look at it (`StoreRegistry::links`, #787); until then a model of this disk or of another library that a build
read through one was offered as nobody's. They stay known while the library does not answer (`StoreStatus::keeping_links`): a machine may read it all the while. A
deletion looks again first at each library whose look is out of date (`StoreRegistry::look_again`), but for one that did not answer the last time. One path may be
a link in one library and a folder in another, or a link in both: a build that says it needs what each leads to. A link of a library is not of this disk: it goes
with no file here, and `linkedFrom` does not say it (`Shelf::ways_here`).
A build whose settings the controller could not take waits on the board (`KeptCells`), and its slot says no word of its files. They are read in the
request its machine keeps (`KeptCells::as_saved`, #768): its fields, its model, its values and its engine ID. A rename writes into no such request,
and is refused with the build's name (`left_behind`).
What a machine runs may be another model than the one saved for the next start. The files its last report names in a run are named too, until the stop
(`models/gc/reported.rs`, #772). A deletion stops such a build and leaves its record. The run of a deleted build on a machine that is silent names
nothing (`fleet/deleted_runs.rs`).
While a machine puts a command up it says the first letters of that command in the place of the model, for some seconds. The settings say what the start reads
as long as they are those it was started by (`RunEngine::restart_pending`). Once others are saved nobody says it, and any model may be the one (#793): each is
named by that build (`References::untold`) until its machine says that the command runs. The machine names the first model file of the start then. What only the
words of the old command say, nobody names. A start that names a model of the library holds no other one.
A cell also names what its start reads and no word of its own says: the start line of an engine's package may hold a file or a
folder for a field left empty (`{GR00T_BACKBONE=Cosmos-Reason2-2B/nvidia/BF16}` of `gr00t`). The clean-up asks the runner what the
start asks it (`Runner::model_file_values`, by `ModelGc::read_by_start`); until #762 it read the filled fields alone, and offered to
delete the backbone of a GR00T build that leaves it to the line. A folder a cell names or reads whole holds every file in it: a
MiniCPM-o build picks one GGUF of ten and its start takes their folder (`folder_rule = "entry"`), and the other nine were nobody's.
Which files a program of the operator's reads nobody here knows (`EngineIds::reads_are_known`): a build on an engine ID with a start line of its
own, one whose engine ID is gone, one of an engine the registry has no row of, a command typed by hand. The program is handed the model and takes
what it likes from beside it, so such a build needs the whole folder its model's file lies in, with every folder in it (`models/gc/own_start.rs`,
#768), and the same around each file its texts name by its path or by the end of it (`BuildTexts::name_beside`). A name right behind a folder nobody says,
`$DIR/x.gguf`, may be any file of that name, and the build needs what lies beside each (`Meant`). A name every model's folder has tells none here too:
one line with `$HOME/config.json` would keep every model that is a folder. The clean-up had offered to delete two files a live
build read there. One such build does not close the library: a model that is a folder is that folder alone, and one at the library's top has the
files beside it and no folder there. A model may be read through a link to one file. The program looks beside the path it is handed, or follows the link first and
looks beside the file, so the build needs both folders (`Shelf::followed`; in its texts `Shelf::links_beside`). A folder of links is a model of its own, and what
lies beside the files of its links is not the build's. Whether its model is a file or a folder is told by the walk of the models folder, each link on the way followed by its
words, and by the last look at each library elsewhere, which says its folders of models (`StoreRegistry::listed`); a place neither knows, or one behind a link
that leads out, by its name or the one the link says (`Shelf::is_a_file`). One path may be a file here, or in one library, and a folder in another: it is a file
then, for the build may read that one and what lies beside it.
The disk is not asked of it: the model may lie behind a link on one that does not answer, and every door of the clean-up asks who needs a file.
A machine asks of its copy of a file whose library may be gone (`models/unpaired.rs`). No walk tells a model that is a folder then, so the copy is needed too
by whoever names weights of safetensors in a folder around it (`Owners::of_model_around`).

A rename writes into no text and into no line, and leaves the words of a link as they are. `left_behind(from, to, files)` says the cells that would not find
after it what they find now, once the paths in their fields followed, and why (`Left`). The rename is refused, and names them:

| Refusal | What the cell would lose |
|---|---|
| `own-words` | It says the old path in a text, or waits with a request its machine keeps. The name alone, `x.gguf` with no folder before it, holds that name and no folder |
| `by-link` | It finds the model through a link of the library, and the link would lead nowhere (`Shelf::torn`). The clean-up would then offer the model itself |
| `whole-folder` | It takes a folder whole and looks for its files by their names, or its program takes what lies beside the model: the model would leave them, or they would leave it |

A folder a cell takes whole is renamed itself, for its path is in the field, and what lies in it is not. The mover asks once more before the path changes, of what
lies in the folder by then: a file that is no model is in no list.

A move into another store is refused with `by-link` too (#793, `ModelGc::cut_off`). The model keeps its path under the models folder, so a build
that says that path finds it in the other store. A command that says the machine's own way to it, `/mnt/models/…`, is not asked about: it looks in the store the
model left. The link stays there too, and leads nowhere. A link that leads into another store changes nothing and refuses nothing: one that lies in a library and is
read there, one that brings a cell from this disk to a library.

### How a model's file goes

`POST /api/models/gc` is the one door that deletes a model's file (`Deletion`, `models/gc/deletion.rs`): /models, the window of /system and
/hf come through it, by one module of theirs (`static/js/model-deletion.js`). /hf had a door of its own until #762, `DELETE /api/hf/local-file`.
It asked nobody who names the file, so an assembly was left with a path to nothing, and it took every file of that name in every quant of the
repository, where the page had named one.

The request: `files`, the paths as the lists say them, and `withCells`, what may be lost with them.

| `withCells` | A file an assembly names |
|---|---|
| missing or `false` | refuses the list: 409, with the names of the assemblies |
| `true` | goes with every assembly that names it |
| a list of `host:cell` — also an empty one | goes with those, which a page's question named. Another one among those that name it refuses the list: 409 with `stale: true`. The page reads its list again and asks again |

The list is checked whole before anything goes. A path outside the models folder, a path that is no weight file and no folder listed as one item,
a file the controller's own launch config names: each refuses all of it. Then every file goes by itself:

1. Who names it is read again: an assembly may have been saved while the ones before were being stopped. What lies in the models folder is not: one walk of
   it serves the whole list, and the names of what went are taken out of it (`Shelf::forget`, #768). A walk for each file made 50 of them take seconds.
2. Those assemblies are stopped on their machines. A stop takes up to 40 s, so who names the file is read once more after it: one saved
   meanwhile with this very file is asked about like the rest. A machine that did not answer once is not asked again in the same deletion, whatever other
   assemblies it has (#768): each took its 40 s, and the page gave up before the reason came.
3. The file goes, with the folders it leaves empty. That its disk is there is looked at before the stops, before the file goes, and once more where nothing lies at its
   path (`Way`, #793): a disk that went away leaves an empty folder at its place, or none, and a file on it looks like one that is gone. The assemblies lost
   their records with a file that was whole. `Way` keeps which folders lay between the models folder and the file when the list came. The nearest that
   is still there must be the same one, and hold something where no file was seen. A disk may take the folder it was mounted at along: none of those that are gone
   may be of another file system. Where it is not so, the file and its assemblies stay, with `gcKeptNoDisk`.
4. The assemblies' records go. An assembly whose words may as well mean another file that stays keeps its record (`Owners::for_good`, #768): `mmproj.gguf` with
   no folder is a name many models have. It was stopped, for nobody knows which of them it reads, and the answer says so in `stopped`.

A stop that failed, a machine that does not answer, an assembly that named the file meanwhile, a disk that refused: the file stays with its
assemblies, and the others go. The last file of a name an assembly finds it by stays too, where the others of the name went before it in the list. No
assembly is lost while its file is still there. A machine that is off the board has nobody to ask, and its
assembly goes. A link goes as a link: the file it comes to is another path, which nobody was asked about.

The answer: `{ok, deleted, freedGb, kept, cells, stopped, strata}`. `ok` is true only when everything went. `kept` says each path that stayed and why
(`{path, error, key, params}`; `gcKeptRunning`, `gcKeptSilent` where a machine gave no answer, by its name on the board (#787), `gcKeptNamed`, `gcKeptLast`,
`gcKeptNoDisk`, `diskNeededByConfig` for the controller's own launch config, or the disk's own words without a key), `error` says the first of them in one line,
`cells` the assemblies that went, `stopped` those that ran, were stopped and stay, `strata` the work copies of Strata on the machines.
Until #762 the answer of a stop was not read, so a file went from under a server that still ran; and the first refusal ended the request with no
word of the files that were gone already.

A folder goes file by file, and the disk may refuse one in the middle. What is left is no whole model then, and `kept` says so (`Removed::InPart`, #768):
`gcKeptInPart`, or `gcKeptInPartOf` with the assemblies that stay with it and may not start. What did go is in `freedGb`. Where nothing of the folder went,
the disk's own words stand alone, as for a file. A folder that cannot be read any more says nothing of what went: it is not called gone in part (`Held::closed`, #793).
No list of the pages may show what is left, for it is no whole model, so the row of a folder that went in part
names it: `left`, the paths in the folder of the files that are still there (#772).

Owns: —.
Key functions: `ModelGc::list_unused`, `ModelGc::delete`, `ModelGc::references`, `ModelGc::own_starts`, `ModelGc::losing`, `ModelGc::name_copies`, `holders`, `holders_in`,
`running_owners`, `rename_references`, `left_behind`, `Shelf::ways`, `Shelf::torn`, `Shelf::is_told_by_name`, `Shelf::names_told_in`, `Shelf::may_have`,
`Shelf::is_a_file`, `Shelf::forget`, `Shelf::above`, `Shelf::above_by_an_end`, `Shelf::ways_here`, `StoreRegistry::links`, `StoreRegistry::look_again`.

## `models/moves/`

Moves between stores and renames inside one, as jobs with a manifest each (`state/store-moves/<id>.json`, rewritten
after every step, so a restart continues a move instead of forgetting it), one at a time in the order they were asked
for (`runner.rs`). A move between two stores copies a file, proves the copy by reading it back past this host's page
cache, waits for a library's disk to settle and only then deletes the source (`mover.rs`, `mover/`); every path stays
what it was. A move inside one store is a rename (issue #216): `as` names the new path of the one path asked for, a
folder whole or one file, and the planner (`planner/rename.rs`) checks from the listing alone that the path is a model,
stays inside its model's folder (the owner's notes, ratings and marks are kept by its name), is no hub cache and no
single part of a split model, that nothing takes the new path, and that no other move, download, running cell or other
store has a hand in either path — a machine keeps a copy by its path alone, whichever store the controller served it
from, so two stores at one path would make following its copies a guess. It refuses too where a saved cell would keep the
old path in a text (`MoveFollow::held`, issue #758), and the mover asks that once more before it renames. A move into another store is refused where a
running cell reads the model, or a saved one finds it through a link of the store it leaves (`MoveFollow::held_here`, #793). The mover asks that again before it
deletes the source: a cell that came meanwhile keeps both copies, and the row of the job says which of the two it is in `note`. The mover renames
in one `rename(2)` on the store's own disk and then follows (`follow.rs`): the saved cells (`ModelGc::rename_references`), a library's header
memory (`LibraryMeta::follow`) and every machine's copies (`ModelCache::rename_copies`). What followed is kept with the
job (`followed`); a restart that finds the path already changed follows again. What a copy is keyed by is one rule,
`rules::StorePath`: the controller's deletion of the copies a library deletion takes, its rename and the scout's
renaming of its copies all read it.
Key functions: `MovePlanner.plan`, `MovePlanner.plan_rename`, `Mover.run`, `Mover.rename`, `MoveFollow.all`,
`MoveRunner.start`.

## `models/checkpoints.rs`

What else the models disk holds besides the single-file weights, as rows the board is told. `st_artifacts` is `/api/state`'s `artifacts`:
the launch builder's shelf and the cell form read it. It walks by the one rule of the models disk (`ModelArtifacts::dirs`, the mover's, the
collector's and a store's look): a folder that is a model in its own right is a row — a safetensors checkpoint, a folder of the library a package's
table of models names (#437) — and it is a row ONCE, the outermost folder, because a checkpoint's subfolders can match the rule too and
naming those as well put a part of a model beside the model. A hub cache (`<top>/models--<author>--<name>`, kind `hf-cache`) is one model of
that rule and no row here since issue #436: no start hands one to a cell; the collector lists it whole. Until issue #168 this list was a walk of its own, grouping by every folder that named a
`.safetensors`: each snapshot became a row, and so did the folder of the empty marker files `.no_exist` (a 404 named `model.safetensors` leaves
one), so the shelf drew «snapshots» and «.no_exist» as two quants of the model, the carrier made a launch of them, and the start died reading a
magic number out of a marker or handed a housekeeping path on as a repository id. `kind` is the folder's, from that same rule (`safetensors`,
or `table` for a folder a runner's table names — such a row says whose by `runner` and `word`; until #438 the kind was the runner's id;
a folder of a table of listed files is no row: a page knows a table's folder only by the `table` of its runner's row, #440,
and the table of Strata's Qwen4 builds, the one its runner carries beside its package's, is in no row — listed, such a build would be
offered to vLLM as a checkpoint); the row weighs what a copy of the folder weighs (`folder_weight`: every
blob once — a cache holds it under a link as well — with the files lying beside it), and the config it is read from is the main snapshot's, found
through `refs/main` (`checkpoint`) — the same read the cell's own facts come from, so the shelf and the cell cannot state two windows. A folder
whose `config.json` was not read says nothing: `arch`, `contextLength`, `customCode` are left out, which is not «none of it» (`CheckpointConfig`).
`customCode` alone is not this file's answer: it is what the folder's files say together, and `models/model_code.rs` is where they are asked
(issue #172).
What of a package's table of models is on the disk comes from `models/model_tables.rs` (`ModelTables`, issue #437): a word
whose every folder is whole in the library by its table's rule (`rules::model_table`, `rules::whole_folder`); a cache of before counts
for nothing since #436. The same module checks the folders before a start hands them to a scout, and `/hf`'s plan checks a
repository's files by the same rule (`models/hf/bundles.rs`). Until #437 whisper and NLLB had a module each
(`models/whisper.rs`, `models/translate.rs`) with a copy of that rule.
Owns: —.
Key functions: `st_artifacts`, `checkpoint`, `facts`, `gguf_models`.

## `models/model_code.rs`

Whether a checkpoint loads with Python code of its own, asked of every file `transformers` reads `auto_map`
from. Issue #154 asked it of `config.json` alone and so missed the models whose author wrote the classes
elsewhere: openbmb/MiniCPM-o-4_5 names `AutoProcessor` in `preprocessor_config.json`, the caravan said «no
code of its own», the start went ahead, and vLLM refused the model the way #154 had described it — the
reason visible only in the cell's log (issue #172). `FILES` is the list: `config.json`,
`tokenizer_config.json`, `preprocessor_config.json`, `processor_config.json`. The answer is threefold and
the third of the three is said out loud: `Some(true)` — a file names classes; `Some(false)` — every file that
could name them was read and none of them did; `None` — a file that could name them is there and gave no
answer (no bytes to be had, no JSON), or is missing where every checkpoint has one: a folder without its
`config.json` is a model nobody has looked at. The last is never the second — `domain::own_code`
`OwnCode::refused` refuses no start on it, and a row that carries no `customCode` is the page's word for «not
known». `need` reads a folder and keeps what its files answered by what they looked like together (name,
time and size of each that is there), so a folder is read once, and a model rewritten under the same name or a
download that has not brought the tokenizer's file yet is seen. `table` answers the same rule from the table of
cases, `contract/model_code.json`, which the start's rule runs by too — which is why the reading, the start and
the page cannot state three different things about one model.
Owns: —.
Key functions: `ModelCode::need`, `ModelCode::table`, `ModelCode::FILES` (`Looked`), `ModelCodeMemory`.

## `models/defaults.rs`

What a model's maker stated once, kept as a table a guard can read: 17 folders, each value as llama.cpp's flag (#651). `modelParams` is prose
for a person, and 28 of the 59 cards name a value twice — once for the mode with reasoning, once without, or as the
model's trained context and once as an example in a command — so a number read out of prose is a choice, not a fact.
Only what a card states once, in a sentence that names no mode or use, is here; `contract/model_defaults.json` keeps
the sentence each value came from, and `scripts/check_model_defaults.py` reads every number back out of its own
sentence, holds the flag to the ones the table may hold (`ModelDefaults::FLAGS`, `scripts/check_llama_flags.py`), and
refuses a sentence that names a mode or a use ("для текста", "картинка") without saying the value holds for all of
them — the word is read at the start of a word, so that "Контекст" is not a sentence about a use. A penalty is not a
row: the cards name presence_penalty and repetition_penalty, but the caravan writes no flag for a penalty, so a cell
cannot say it; and the port, a key, a path and a runner are the cell's facts, not the model's. `advice(model)` is a
folder's flags as advice groups: the model's advice (`models/advice.rs`, with its family's) and the maker's sets of the
launch sets (`MakerSets`, `domain/launch_sets/makers.rs`) place them on the aliases of an engine ID by the one rule of
advice (`AdvicePlaces`). The page's `defaults` of the model texts and the launch builder's `makers` are gone with #651:
nothing read them. The retirement of the default cells holds a slot to the numbers the cells were made of, kept there as
history (`MadeOf`, `fleet/default_cells_retired.rs`).
Owns: the maker's numbers. The sentences are the other half of the same fact, in the contract file.
Key functions: `ModelDefaults::TABLE`, `ModelDefaults::FLAGS`, `ModelDefaults::advice`, `ModelDefaults::folders`.

## `proxies/service.rs`, `proxies/service/units.rs`

`systemctl --user`, for what is left of systemd around the controller, and never in a container.
What is left: the legacy single service (`llamacpp-current.service`: status and repair), the chip of the
controller's own unit outside a container (`unit_brief`), and who listens on a port (`ListeningPorts`,
`proxies/service/ports.rs`). The proxy is no unit: it is the controller's child (below), and a routes save
does not bounce it: it reads the file by its stamp, and a restart cut every request in flight on every
port. `diagnostics` produces the bus/service/HTTP checklist shown in the UI; it asks the service's port
(the probe `status.rs` hands it, `/props`) only while the unit is active — asked always, any other server
on that port read as the legacy server "ready" — and an active unit nobody probed reads "not asked". The
service's journal tail (`logs`) went in 1.3.485: no page showed it. The per-port cell units
(`lama-cell@<port>.service`) and their template went with the controller's own cells in step 6.9: its
machine's cells run through that machine's scout.
Owns: —.
Key names: `Services` (`systemctl`, `service_status`, `unit_brief`, `diagnostics`, `repair_user_service`).

## `proxies/entry_settings.rs`, `proxies/as_consumer.rs`, `common/entry.rs`

`EntrySettings` — where the entry for keys listens and the address consumers are given
(`rust/crates/proxy/src/front.rs`, Papyrus `caravan-single-entry`). `write` takes `{port, publicUrl}`:
the port must be nobody's — not a route's, a cell's or an excluded one (`_all_taken_ports`),
and nothing else may listen there (409); null or 0 closes the entry, refused while any
route's port is closed, since its agent would have no way in. A client of the entry
(`kind: "consumer"`) is refused by name ("client X calls the caravan only through the entry:
delete it…"): its number is a record's, never a port to open. The controller's watchdog
(`proxies/service.rs`) reads the config and starts the proxy on that port, moves it or ends it. `publicUrl`
(`https://caravan-api.example.org/v1`) is words for the board; the proxy never reads it.
`proxies_config.KeyAudit` refuses on every save a key two routes share and a closed port
without a key; the entry's port is in `_all_taken_ports`, so no route is minted onto it,
and `load_agent_proxy_config` carries `entry` through every writer that starts from it.
`ConsumerAddress(config, host)` is the one rule for where a consumer calls the caravan: its
route's own port while it is open, the entry once it is closed (the public name, else the entry's
port on the controller's machine); a closed port whose entry is off keeps its port's address.
The board's proxy rows (`endpoint`, plus `keyTail` — a key's last four characters), the agents'
cards (`_assignments_at_current_address`) and the topology's `entry` (`{url, port, publicUrl}`) read
it. `PortDoor` reads the proxy's own word on where its ports listen (`listenHost` and `listenPort` in its state file,
fresh by `ProxyHeartbeat`): on a loopback address — the NAS, whose ports have no door — only this
machine reaches them, so `ConsumerAddress(config, host, door=False)` gives an open port no address
(`""`) and the entry only its public name; the topology hands the door to the board
(`portsReachable`: true, false, or null while the proxy has said nothing fresh). The board handed out
`http://<NAS>:23001/v1` for a new port there (2026-10-08).
A route's own port does not listen since 2026-11-02, and the entry answers the key of a route that is no consumer 403
(`entry:not-a-consumer`). Reopening a closed port answers 410 (`ProxiesConfig::own_ports_gone`); the ways to make a port and to give
one a key (`POST /api/agent-port`, `/api/agent-proxies/route-key`) left the program.
`AsConsumer` asks the entry as a client, with its key, for the client's card in Routing: its two
questions by GET (`ask`) and one test per kind of work by POST (`probe`, the table `PROBES` of
`ClientProbe`s — the shortest standard request of each kind). Speech is the one test that names a
voice (`voiced`): `ProbeVoice` (1.3.615) takes it from the pool the client calls — the first row
switched on, a cell no machine runs passed by, then the cell's first voice (its runner's own,
LFM2.5-Audio's; else the first its server lists, the model's own before the kept ones, as the voice
window lists them) — and the test asks WAV. An account's row, an engine's, a cell that speaks no text
and a model the client does not call get OpenAI's `alloy`; a cell with no voice refuses the test
(409) before anything is sent. Until 1.3.615 the test asked `alloy` as mp3 everywhere, and every
speaking cell of the caravan refused it.

## `cloud/consumers.rs`, `cloud/entry_move.rs`

`ConsumerDesk` — a consumer of the entry as the board makes it (the owner, 2026-10-11: the caravan
speaks the OpenAI API as a company's gateway does). A consumer is a name and its own key; since 1.3.675 (the owner,
2026-10-27: "every client we make has every model and every pool … sets seem not to be needed") it sees every pool and
every model that runs, but what is blocked for it (`deny`, a list of keys — `pool:<id>`, `model:<place>`, `account:<id>`,
`host:<hostId>`: `ClientDeny`, rust/crates/rules/src/entry_models.rs) — kept as a route of kind `"consumer"`: the journal, the
queue and the board know a route, and the route's number is its name in all of them. The number comes from the proxy range
(`next_free_proxy_port`) and never listens: the route is `portClosed`, and the entry is the consumer's
only way in, so `create(name)` is refused while the entry is off (409). A new consumer blocks nothing (`deny: []`; the
owner: "everything, at once"). A name another consumer has is
refused (409, compared without case: `clean_name`, which the route's door asks too when a consumer is
renamed — until 2026-10-11 a rename took any name); an empty name is 400. `set_deny(port, deny)` (`POST /api/consumers/deny`)
replaces what is blocked for it: a key of a kind `ClientDeny` does not know, or one naming a pool, a model or a source the
board does not have, is 400 — refused, not dropped; a key the client already had stays even when what it names is gone, so a
save does not fail on it, and the board shows it as gone. `new_key(port)` replaces its key in the same write, so the
old one stops working at once. A key is answered once, by `create` and `new_key`; the board gets only
its last four characters (`topology._board_proxy` drops a consumer's `apiKey`), what is blocked for it and the models
its key calls (`annotate_consumers` → `deny`, `models`, read by `rust/crates/rules/src/entry_models.rs`, the rule the proxy routes
by; `models` is null when the models a client calls without a pool could not be read), and what it called over three days
(`annotate_consumer_calls` → `calls`, cloud/misses.rs `ClientCalls`), which Routing draws its cables by. What
every client is read against is read once for all of them (`topology.entry_reading`: `entryModels`, the names a client
blocked for nothing calls; `denyChoices`, what can be blocked; `liveCatalog`, every model the board knows with its pool of
one row and whether it runs — all null when the reading failed, never `[]`). A save from the page keeps a consumer's key and
refusals it does not carry (`proxies_config.PolicyOwnedFields`). Rename and delete go through the
route's own doors (`route-policy` with `label`, `route-delete`). A consumer feeds no router:
`router_dsl.normalize_agent_proxy_route` keeps its `routerId` empty, `normalize_routers` does so for a
raw route too, and `route-policy` with `routerId` is 400 for it. `migrate()` runs once at the
controller's start (`entry-sets-gone-2026-10` in the cloud file's `migrations`): every consumer drops what said what it saw —
its set (1.3.497–1.3.674), its one pool (1.3.486–1.3.496) or the pools it might call (before 1.3.486) — and starts with nothing
blocked (the owner: "start with empty denies"); the sets leave the cloud file. It answers what each client had and the sets
that went, which `EntryMove` keeps for Routing's window of the move. The ↑☁ rule leaves a consumer alone.

The built-in client, Open WebUI (the owner, 2026-10-27: made at install, first on both boards; it sees what any client sees —
`rust/crates/rules/src/entry_models.rs`, `BuiltinClient`, `LiveModels`). A consumer
whose route says `builtin: "open-webui"` — never its name, which the operator may change. `ensure_builtin`
runs at every start (`entry: the built-in client … made` in the log) and makes it when the caravan has none:
an entry that is off is opened first on `KeyEntry.DEFAULT_PORT` (23999; the owner: "the install opens the
entry itself"), and one that cannot be opened leaves the client made, the reason said. Its key was shown to
nobody: its card gives one (`new_key`). It is not deleted and has no off switch: the one writer of the routes
refuses a write that loses it or makes a second one (`write_agent_proxy_payload` → `BuiltinClient.audit`,
409 — a ✕, a page's whole list, any door), and `EntrySettings.write` keeps the entry on while it is there
(409).

OpenCode's clients were a second kind from 1.3.673 to #786: OpenCode read no list of models then, and the board gave it a file with
one, worked out here. It reads `/v1/models` by itself now, and its clients are clients as any other: the start makes none, and the last
one can be deleted. **The mark `builtin: "opencode"` stays in the records that have it** (`BuiltinClient::fields`) and means nothing
(`BuiltinClient::kind`): a controller of before, put back on the same data, knows its clients by the mark, and would make one more
without it. A new client does not get it. `POST /api/consumers/create` with `kind: "opencode"` — a tab opened before the update, a
script — makes a client as any other, and its name may be left out as before ("opencode", "opencode 2").

Owns: nothing in memory; the consumers live in `agent-proxies.json`.
Key names: `ConsumerDesk` (`create`, `set_deny`, `new_key`, `migrate`, `ensure_builtin`).

`EntryMove` (`cloud/entry_move.rs`, 1.3.675) — the move to clients without sets, as Routing shows it once. What each
client had is in no file after the move, so `ConsumerDesk.migrate`'s answer is kept in the board's state (`entryMove`:
`record(moved)`), and `state(entry_models)` says what the window shows until the operator answers it (`seen()`, `POST
/api/entry-move/seen`): each client with what it had, the sets that went, how many models a client blocked for nothing sees now,
and the twins as they stand now — the pools of one enabled row named as that row's model (`twins`, compared as names are) that a
client now calls straight by the same name; a pool whose row is off, names a model the board cannot read, or names one that is
in two places (each called with its place in brackets) is no twin: deleting it would change what the name reaches. The window
deletes the ticked ones through `POST /api/pools/delete` (the owner: "delete them"; a pool goes only through a window).
Key names: `EntryMove` (`record`, `seen`, `state`, `twins`).
Owns: `entryMove` in the board's state (`admin.json`).

The entry's own settings — owns: nothing (the entry lives in `agent-proxies.json`).
Key names: `EntrySettings` (`read`, `write`), `entry_settings`, `ConsumerAddress`, `PortDoor`; `KeyAudit`,
`RouteKeys`, `PolicyOwnedFields` in `proxies/config.rs` and `proxies/config/`.

## `fleet/machine_scout.rs`

`MachineScout` — the scout on the controller's own machine, which does there what the controller
once did itself: powering the machine (`fleet/host_power.rs`, the reserved id `controller`), its GPU
driver when a request names no machine (`fleet/gpu_driver.rs`, below), the
monitor's GPU reading (the scout's second-by-second telemetry), the list of its cards (`gpu_state`:
the scout's last report, `host()`, with `gpuError` — nvidia-smi's words when it named no card,
scout 2.25+), the busiest processes and the nvidia-smi and btop snapshots (`monitoring/`; a btop
frame is still drawn here). One way natively and in a container: a controller in a container has
no machine to ask, and the controller runs no machine program of its own any more — the journal
tail and the user-service repair, its own, ask `paths.is_container` (`proxies/service/units.rs`);
`scripts/check_container_answers.py` holds every program the code runs to a decision. `ControllerMachine` names the
scout by the machine's name. A machine with no scout says so (`NO_SCOUT`: 409 for an action, the
reason in the panel for a reading); a scout that refuses or does not answer says that in its own
words (`fleet/scout.rs`). After a read of a path fails, that path is not asked again for
`FAIL_PAUSE` (10 s) — the monitor reads every second — per path, since an older scout lacks some
paths and answers the others. Needs scout 2.24+ for the driver, the processes and btop.
Owns: the per-path failure pause.
Key names: `MachineScout` (`host_id`, `host`, `scout`, `read`, `post`, `NO_SCOUT`), `machine_scout`.

## `fleet/gpu_driver.rs`, `fleet/gpu_driver/`

The NVIDIA driver of any machine of the fleet (#768; until then only of the controller's own, which has no card).
The scout reads the facts (`GET /api/host/driver`) and runs the install; the controller decides what they mean
(`facts.rs`: the two reboot reasons, a module Secure Boot refused) and what is offered (`offers.rs`).

- `MachineDriver` (`machine.rs`) is one machine by its id. First it asks the machine what it says of itself, for two
  seconds: one that is off is refused at once and by name, and one with a scout older than 2.24 or with no NVIDIA card
  is not asked about its packages. A machine that has a driver and names no card did not read them, which is not a
  machine without cards (`cards: null`). `listed` is the list for the page, from the records: nobody is asked.
  A look takes at most 42 seconds of requests, or 52 seconds if both job replies need identity checks.
  Both totals are below the proxy's 60-second limit.
- A press is that look and the order to install, and the page hears of it within the same minute (#787). All its questions end by
  one moment, 55 seconds after the press (`ScoutCall::ends_by`): each gets what is left of that time, and a second at least. The
  scout reads the packages before it answers, and the machine installs without the page. So an order that left and got no answer in that
  time is no failure: the page hears `driverInstallUnconfirmed`, that the driver may be installing by now, and looks again. A machine
  that took no connection has not heard the order and is said to be silent (`ScoutCall::post_or_lost`). The watcher has no page
  that waits, and its questions keep their own limits.
- `ScoutCall` checks the machine for the driver as for any order (#771). A fresh state must also name the requested
  `host.id`. A job read needs an identity question if the answer lacks a matching `X-Caravan-Host`.
  Each such question has five seconds. Before an install the controller asks only a scout that did not report
  `checksHostId`. That question keeps the usual ten seconds, or what is left of the press.
- `DriverOffers`: at most two rows, a newer version of the installed series (`same`) and the newest of a later series
  (`new`), with the same kind of kernel module (`-open` or not). The series is the first number of the version, not
  of the package's name: once a series ends, Ubuntu's package of it installs the next one under the old name. An epoch of
  Debian's before the version (`1:`) is no part of it. Of two versions of one package the epoch decides first which is newer, as
  for `apt`, which does not go back to a version without it; a driver whose own version is lower is no newer one under any epoch.
  Two packages count their epochs apart (`DriverReading::is_newer`).
- An install puts on the machine the version that the request names, and only when it is still offered: the machine is looked
  at anew first (`MachineDriver::offered`), and only the `StandingOffer` that comes of it installs. One request at a time asks
  a machine (`DriverMemory::asking`), and its scout runs one install at a time,
  so two presses are one install. One thing stays outside: the scout gives `apt` the package's name alone, so lists that
  are refreshed on the machine in the second between the look and `apt-get install` give the version of that second.
- `DriverMemory` keeps a look for two minutes, each machine's apart. A look during which an install ran, began or ended
  is not kept: its packages are of neither side.
- `DriverSwitches` (`switches.rs`): `check` and `install` of each machine, its last check and its last install by the
  watcher. `admin.json` keeps them in `gpuDriverAuto`: the controller's own machine's as the two words of before, every
  other's under `gpuDriverAuto.hosts.<id>`. A release of before writes the two words and leaves `hosts`. The switches of
  a machine that is removed go with it, the controller's own machine's too: of its section `hosts` alone stays, and a row of
  its own there goes as well. It has one when its computer was recorded twice, or was taken for another machine at first.
- `DriverWatch` (`watch.rs`) looks every six hours (`LLAMA_DRIVER_WATCH_SECONDS`) at each machine whose `check` is on,
  each on a thread of its own, so one that is off or slow holds up no other. By itself it installs only the `same`
  offer: after an install no model starts anew on the machine until a person restarts it, and a new series is a person's
  choice. The rule is one for every machine, the controller's own too, where the newest series was installed before.
  `install` is read twice: when the offer is found, and after the look that confirms it, right before the machine is asked.
- An install of the watcher's is its last one (`lastInstall`) once the machine has the package, not when it began. The watcher
  asks about the job every 10 s, for an hour at most, and then looks at the packages (`MachineDriver::how`). The job’s code
  alone is no answer: under Secure Boot the script of an older scout goes on after an `apt` that failed and ends with the code of
  its last command (`driver_packages.rs` of the scout ends with that of `apt` since #768). The next pass comes an interval after that. A controller that starts anew meanwhile forgets the install, and
  the last one stays the one of before.
- Three things are no end of that install, and the machine is asked on: a silence; an empty job, which a scout that started anew
  has while `apt` goes on without it; and another machine that answers at the address. What that one says is not taken, and the
  machine is looked up at every question, so its next report brings its new address. A job that began at another time is
  somebody else's: the watch ends, and `lastInstall` stays as it was.
- The answer to the request for an install may be lost, and the install run all the same. The machine is asked for it then, for
  two minutes, because its scout reads the packages before it begins; it is never asked to install once more. The job it had
  before is not taken for this one, and a press on the page is refused meanwhile, as one during an install is.

`GpuDriver` is the controller's own machine through `MachineScout`: what a request with no `hostId` asks, as before #768.
Owns: the looks and the requests under way (`App::driver`), `gpuDriverAuto` of the settings.
Key names: `MachineDriver`, `DriverOffers`, `DriverReading`, `DriverMemory`, `DriverSwitches`, `DriverWatch`, `GpuDriver`;
`DriverOutlook::next_boot` (`domain/driver_outlook.rs`) is what the next boot loads.

## `proxies/service/ports.rs`

Which local TCP ports are listening, and whose, read once from the kernel's own table
(`/proc/net/tcp` and `tcp6`) instead of `ss -ltnp` run per port: the scan of the cell range ran
`ss` a thousand times, and the container image has no `ss`, so there every port read as free.
A container on the host's network reads the host's table. The owner is found the way `ss` finds
it, by the socket's inode among the open files of the processes this user may see; anyone else's
socket is busy with an unknown owner, `(0, "?")`. Where there is no table (not Linux), `known` is
False and the cell-range scan reports the machine as not scanned rather than clean.
Owns: —.
Key names: `ListeningPorts` (`known`, `busy`, `owner`, `ports`).

## `fleet/cell_words.rs`

`CellWords` — one vocabulary for the words a cell writes, whoever carries them to the board: where its start is
(`progress_note`, from the last line that names a stage), and what killed it (`crash_kind`:
gpu-hang, gpu-oom, assert, killed — or crash). A scout carries the words (the crash note with its
last lines, the lines written while the port did not listen yet); the tables are matched in order,
the first hit wins, and every entry says why it stands where it does. It read the journal of the
controller's own cells too, until those moved to its machine's scout — which is why it outlived
`systemd_ctl`'s cell half.
What a start died of is not here. A fourth table (`FAILURE`) used to bucket it — exec, oom, model, port, crash — and the controller
sent the bucket to the board, where one fixed sentence of the page stood behind each: every load that failed fell into «model», and
the operator was told to re-download a whole file whose architecture llama.cpp did not know (issue #161). The board carries the
log's own lines now, and the page words them in the reader's language (`static/js/topology-nodes.js`, `classifyLlamaError`): a
bucket is a guess the page cannot correct with the line in front of it, and a guess made in another language cannot be corrected at
all. The crash kinds stay, because the board shows them as they are said, not as a sentence about them.
Owns: —.
Key functions: `CellWords.progress_note`, `CellWords.crash_kind`.

## `fleet/load_errors.rs`, `fleet/load_failures.rs`

Issue #155, part 2: a file whole by its header that still does not load (the owner's MiniCPM-o-4_5 F16 on llama.cpp, «done_getting_tensors:
wrong number of tensors») is told by a start alone, and a start tells it once — so the controller remembers it for the next one.
`LoadErrors` reads llama.cpp's load-error lines in one place: whatever stops its loader ends in `llama_model_load: error loading model:
<cause>`, and a table (`CAUSES`) names the causes that are the file's as a build reads it — wrong number of tensors, a missing or
misshapen tensor, an architecture, a vocabulary or a key the build does not know, data past the file's end, a duplicated tensor, an end
of file met early. The start's causes (memory to put the model in: «unable to allocate CUDA0 buffer»; a path the machine could not open),
a cause the table does not know and another engine's log name nothing: what is not known is not guessed. Read from what the scout
already reports of a failed start: the crash note's last lines first, then its reason and the cell's `lastError` (a run that died unseen,
#153, says its last words there too).
`LoadFailures` is the memory, `topology.loadFailures` of the admin store: `{host: {file: {runner: {version, error, line, at, size,
mtime}}}}` — the machine, the library's file, the engine, what the engine ran as on that machine, the cause in the table's words, the
log's own line, this controller's moment, and the file as the library last listed it. What an engine runs as (`RunsAs`, #383 step B2,
issue #421) is the version of its package in use on the machine — the one chosen for it, else the one its package pins, where the
machine reports it installed whole: `EngineUse`, as a start reads it. On a machine of no version, and on a scout older than 2.63.0
(`ScoutStart::RUNS_VERSIONS`), which runs its build of before whatever the start names, it is the line the machine says of llama.cpp's
build of before (`llamaBinaryVersion`), until #383's step B7 takes the build of before away; a record kept before B2 says that line as
`build`, and is read by it. `FleetReads::record` hands it each report (`follow`, with the whole document: the versions chosen for the
machine and the engines added by link are read beside the topology): a cell that failed and did not before — or failed again with
other words or another crash note — is read, and remembered when its log names a cause of the file, what its engine runs as is known
and the library lists the file; a run of the same file with the same engine on the same machine that loaded it (its server said its
window, which llama.cpp's says only once its model is loaded) lifts the record, and so does another version in use — one chosen for the
machine, the version taken off it, another build of before —, and a listing of the file with another size or date. What is not known
keeps nothing and lifts nothing: a version chosen for the machine that it lacks whole, an engine of no version whose machine says no
build of it from before (PrismML's runtime of before names no build it changes with), stored choices or engines added by link that do
not read, a file not listed. Every runner whose cells are llama.cpp's is covered (`covered`, the row's `llama_config`: llama.cpp's own
server, PrismML's fork, a fork added by link, #322), for their loader writes the lines `LoadErrors` reads; the other engines write no
such line — they remember nothing. A report of a running cell makes no memory where none is kept. The topology's machine row says the
records that stand (`standing`, with what its engines run as now and the library's rows of the read) as `loadFailures`:
`[{file, runner, version, error, line, at}]`, only where there is one. The engine is its runner's id, not a name: the rule knows no name
of a fork, and the page holds every runner's row. The page words them as its library's verdicts (library-lack.js).
Owns: the `loadFailures` section of the topology.
Key functions: `LoadErrors::of`, `LoadFailures::follow`, `LoadFailures::standing`.

## `fleet/llama_metrics.rs`

llama-server telemetry primitives. `parse_llamacpp_metrics` extracts a fixed set from the Prometheus
text: live gauges (requests processing/deferred, KV usage, lifetime-average t/s) plus the cumulative
token/second counters — those advance only at request completion, which is what per-request
throughput is later derived from. `runtime_metrics_sample` scrapes `127.0.0.1:<port>/metrics` (3s
timeout; a failed scrape is `ok:False`, never a fake zero). (`runtime_phase`, the legacy single
server's phase from its unit and four probes of its port, went in 1.3.485 with the `runtime` it
filled: no page read it.)
Owns: —.
Key functions: `parse_llamacpp_metrics`, `runtime_metrics_sample`.

## `models/hf.rs`, `models/hf/local.rs`, `models/hf/bundles.rs`

HuggingFace REST browser over the public API, with a 5-minute `TtlCache` and optional bearer auth
from `admin_state["hfToken"]` (token participates in the cache key). Every read of the hub takes its
headers from `_hf_headers`, `config.json` of a repository (`_fetch_repo_config`, the checkpoint's label comes
from it) included: a gated repository refuses any file to a request with no token whose owner has the terms.
`HubBrowser::search` answers two lists as one, by downloads, with modality hints (pipeline_tag/tags) straight from the
search response: the GGUF repositories the words find, and the models of any format of the author the word names (issue #745).
Hugging Face's `author=` tells capitals apart and its `search=` does not, so the author's models are taken from a hundred of what
`search=` finds without a filter, by the part of the id before `/`; where others' models crowd them out, the author is asked for by
the name their own model bears. Both questions are on their way at once; a refused one is said in `partial`. A query containing
`/` is a direct repo id unless it holds a `%`, which stands for any ending. `hf_list_files` lists a repo
tree (read to its end, page by page: `HubPages`), classifying `.gguf` files by the one rule the library
reads (`ModelListing::gguf_kind`; its words here: `model`, `mmproj`, `mtp` for the library's `draft`, `vocab`,
`tokenizer`, `vocoder` — issue #169: this page kept a copy of the rule, reading names alone, and the copies had
drifted apart, so LFM2.5-Audio's tokenizer, hidden in the library since #146, stood here as a model with a Q8_0 badge;
the hub sends no header, so the architecture the rule may ask for is empty, and what the library hides as no model of
its own this page shows, as a companion of the model it belongs to) and extracting the quant from the filename (the
`-00003-of-00006` tail of a split model's parts is cut off first: the parts of one model share one quant, and the quant names the folder a download lands in);
the rest of a repo with safetensors weights is the `safetensors` plan the page downloads as one
artifact (the weights, configs, tokenizer, a repository folder kept as a folder — not the README,
pictures, licences or the weights again as `.bin`/`.pt`). Beside it, one row for each place a package's table of
models gives the repository, stand its folders under `table` (#437): the runner and the word, the folder, and the files its cell reads,
by the table's rule over the hub's listing (`WholeFolder::check` on `HubListing`), a sharded checkpoint's index read off the hub with
every shard it names — `models/hf/bundles.rs` makes them. A row stands there once: the keys of before, `ctranslate2` for the Whisper
table and `translate` for the NLLB-200 table (#228), left the answer with #438. Every file entry, GGUF or not, carries what
the hub says of its bytes, read once by `HubHash`: `oid` (the LFS sha256, empty when none),
`gitOid` (the git blob id of an ordinary file) and `hashHidden` (a gated repo's mask).
`hf_local_check` says which files of a repository lie under `<models>/<model>/<author>/…`, each name with every place it lies at
(`copies`: `path`, `sizeBytes`, `referencedBy`, `readBy`, said by the clean-up's own rule, `ModelGc::name_copies`): one name may lie in two quants, and
what the page deletes is paths (#762; `### How a model's file goes`). It also names `checkpointFolders` — the folders there that hold safetensors weights —
which is all the page needs to offer the verify for a repo with no GGUF file — and `folders`: the models of the repository that are folders here, a
checkpoint or a folder of a package's table, each with its path, its weight and who loses it, told with the files' copies out of
one reading of the saved cells (#772): the row of such a model on the page only downloaded it, said nothing of the folder on the disk and had no bin.
They come of the walk a deletion takes its folders from (`ModelTables::dirs`), so a folder behind a link and one inside another model's folder are not
among them: a deletion refuses both. `linkedFrom` says which paths of the library lead to a folder, or into it, by a link (`Shelf::ways_here`): it is the copy
of another model as well, and the page draws no bin for it.
The name of the repository says the folder, so one with a step in it (`..`) is refused (#772).

**Two files of one name (#772).** A repository may keep `full/unet.gguf` beside `small/unet.gguf`. Everything knew a file by its name without the
folder: both went to `<model>/<author>/default/unet.gguf`, the second over the first, and one copy on the disk stood for the two.
`models/hf/namesakes.rs` holds both halves of the rule, and nothing asks by the name alone any more.

- *Where it lands.* `Namesakes::mark` writes `variant` on the listing's rows whose name another row has: the last folder of the path, the whole path
  joined by `-` where that folder is another's too, empty for the one at the repository's root. `DownloadFile::library_folder` puts it in place of the
  quant. A folder's name passes the check every part of a place passes; one that does not is no folder of its own. Nor is one called by the quant of the
  name, or `default` (`DownloadFile::shared_folder`), in whatever case of letters: every file of the name landed there before #772, so the folder tells
  none of them. Such a file lands where it did, and its copy is told by the sum and the size. The cases: `scripts/fixtures/hf-dest-dir-cases.json`.
- *Two files at one place.* A download is started with a `Landing` and with nothing else (`Downloads::start_with`, `claim`), and `Landing::of` refuses two
  files of one place in words that name both. So the page, an agent, an import by links and the resume of a job are all refused by the one rule.
  A second file for a place a running job writes another one to is refused as well, by the code `place-taken` (`Downloads::apart`, #793). A repeat was told by
  the place alone, so the second file was taken for the first: the page showed two downloads, both came to their end, and the file was not on the disk. A job
  keeps what each of its files is, by its place (`sources`), and no page is told that. A repeat is the same file of the same repository. A request
  a running job has in part starts a job of the rest.
- *Which file a copy is.* `Namesakes::origin` asks in this order: the sum a check read in it (`CopyProofs`), the folder a namesake has for its own, the
  size when one of them alone has it. When none of these tells, the copy is one of them or an older build of one: no file says that it is here,
  the watcher fetches nothing over it, and nothing deletes it by that file's bin. The cases: `contract/hf_namesakes.json`.

A copy that is in `default` from before stays there: a move would take a file from under an assembly that names it. The page (`HfCopies`,
`HfDownloads.destDir`), the watcher, the check of content and an agent's downloads go by this one rule.
Owns: `_hf_cache` (TtlCache 300s).
Key functions: `hf_search`, `hf_list_files`, `hf_local_check`, `_hf_request`
(shared by benchmarks).

## `models/hub.rs`: `HubHash`

What the hub says about the bytes of one file, said once. A tree entry's `oid` means three things: the
sha256 of the content in an LFS entry (`lfs.oid`), the git blob id (a sha1) in an ordinary entry, and
64 asterisks where a gated repository's terms have not been accepted. `HubHash` reads an entry into
one of four kinds — `sha256`, `git-sha1`, `hidden`, `none` — and writes them into the listing as
`oid` / `gitOid` / `hashHidden`; `from_entry` reads those back, so a mask that reached `oid` is no
hash. The mask used to read as a hash, and every file of a gated repo "differed".
Owns: —.
Key functions: `HubHash.from_tree_item`, `HubHash.from_entry`, `HubHash.fields`.

## `models/hub.rs`: `HubPages`

A list the hub sends in pages, read to its end. A repository's tree with file details comes 50 entries
to a page, and the hub names the next page in the `Link: <url>; rel="next"` header. The first page was
taken for the repository: `openbmb/MiniCPM-o-4_5-awq` (75 files) listed the folder `assets/` first, the
weights after it, and its checkpoint row read "34 files · 1.4 GB". `HubPages.read` asks for 100 to a page
(the most the hub allows with `expand`), follows only a next page of the hub's own API (the request carries
the operator's token) and fails when the list cannot be read to its end, instead of handing back the pages
read so far. `hf._hf_request(path, all_pages=True)` is its one caller; a search is read one page.
Owns: —.
Key functions: `HubPages.read`, `HubPages.next_url`, `HubPages.sized`.

## `models/hub.rs`: `HubAccess`

Why the hub shut the door on a download, and the page where a person opens it. A gated repository lists
its files and refuses them (401, 403) until the owner of the token accepts its terms on its page.
`HubAccess.is_wall` names the refusal — the same answer every time, so `models/downloads.rs` does not retry it —
and `HubAccess.after` reads the repository's record once: a wall at a gated repository becomes the job's
`access` (`{kind: "gated", url, repo, status, tokenSet}`), a wall at an open one, an unreadable record and
every other failure name no page.
Owns: —.
Key functions: `HubAccess.is_wall`, `HubAccess.after`, `HubAccess.page`.

## `models/verify/copy.rs`

A safetensors repository on the models disk, for the verify. `CheckpointLayout` is the server's twin
of the page's rule (`<model>/<author>/<label>/`, each file keeping its folder of the repository —
`HfDownloads.checkpointDir` / `checkpointFileDir`), held against it by one table of cases
(`scripts/test_hf_checkpoint_layout.py`). `CheckpointFinder` finds the copies: every folder under
`<model>/<author>/` that holds a file of the plan, whatever its label (the label comes from the repo
name and config.json at download time and a gated repo's cannot be read, so today's label may not be
the one the copy was filed under); it looks and stats, and reads nothing. `CheckpointFile` decides a
file's row — `same`, `differs`, `wrong-size`, `missing`, `size-only` (the hub gave no hash: checked by
size only, and the row says so) or `unreadable` — and says which rows need the hash computed.
`CheckpointResult` (`verify/job.rs`) is what a job knows of one copy as its rows come in, with a `summary` that counts
what is still `pending`.
Owns: —.
Key functions: `CheckpointFinder.copies`, `CheckpointFile.settled`, `CheckpointFile.judged`.

## `models/verify.rs`

Checking local files against Hugging Face by content, on a button press. A job runs in a thread with
progress in bytes; one job per repository (`models/verify/job.rs`). A start during a check gives its files to the job that
runs, which reads them too; one it took before is read again only when it was written since (#772: a download that ended
while its repository was being checked asked for a check of its files, and the running job, done with its own, said it was over).
The look for the next file and the end of a job are one step under the jobs' lock. GGUF files are hashed against the LFS sha256 (`files`, by
name, or by the path in the repository where another file has that name: `same`, `differs`, `unknown`, `unreadable`, each with the
`hash` kind the hub gave). Of several files of one name a download's check reads what landed (`start_landed`), and the button reads every copy. A
safetensors repository answers in `checkpoints`, one entry per folder holding a copy: a missing file
is named, a file of another size is named without being read, a file whose hash the hub gave is
compared (the sha256 of an LFS file, the git blob id of an ordinary one), and one whose hash is
hidden or absent is `size-only`. Rows that need no reading are settled when the job starts; the
digest cache is keyed by (kind, path, size, mtime in ns) and lives in process memory.
Owns: `_jobs`, `_hash_cache`.
Key functions: `start_verify`, `verify_status`, `file_digest`, `file_sha256`.

## `models/downloads.rs`, `models/downloads/interrupted.rs`

Background HuggingFace GGUF downloads. `start_hf_download` registers a job (id, repo, per-file and
total byte counters) and spawns one thread per job; the thread streams each file in 1 MiB
chunks into `<models>/<destDir>/`, updating progress under the jobs lock. A silently truncated
stream (HF CDN closing early) is detected by byte count and retried from the bytes on disk; when the
retries give up, the job is marked `error` and the partial stays, never under the model's name — so a
short GGUF is never served as a valid model. Finished job records are pruned
300s after completion by the `/api/hf/download/jobs` handler.
The job lives in memory; on the disk, beside the file in progress, its partial `<name>.part` and the
manifest `<name>.part.json` (repo, path, size) also name the files of the job after it (`rest`, since
2026-11-03). A restart leaves only the disk: the interrupted row is the job the partial was part of —
its file and the files after it that are neither on disk nor written by a running job — and Resume
starts that one job (`InterruptedJob`). Before, the row was the partial alone, and the resume of a
five-file set brought one file. A manifest whose list of the other files cannot be read is refused,
not guessed.
A cancel (`cancel_hf_download`, from `POST /api/hf/download/cancel`) raises a flag the thread
checks before each file and after each chunk: the job ends `cancelled`, is never retried, and the
bytes already fetched stay as a partial with its manifest — listed as interrupted and resumable at
once (the scan cache is dropped); a partial with no bytes is removed.
The hub's own wall (401, 403) is not retried and, at a gated repository, puts `access` on the failed job
(`HubAccess`): the page the /hf page opens so the terms can be accepted.
Owns: `_download_jobs` + `_download_jobs_lock`; job worker threads.
Key functions: `start_hf_download` (returns job id; status polled via `/api/hf/download/status`),
`cancel_hf_download`, `scan_interrupted_downloads`, `resume_interrupted_download`.

## `benchmarks/`

Model quality metadata for the HF browser. Three sources: Artificial Analysis Intelligence Index
(`quality/list.rs`: the site's list of models, one page for all of them; it stands for 1h, and the slug→score
map is kept on disk for a week, with a negative cache of a day), the Open LLM
Leaderboard v2 (the whole `open-llm-leaderboard/contents` dataset paged through datasets-server by a
**lazy background thread** — `_ensure_llm_lb` starts it on first use, 24h TTL), and arena ELO.
`hf_get_reference_models` serves a curated frontier-model list: hardcoded scores instantly, live AA
refresh only on explicit force (12h cache); a model the site's list has no index of keeps the hardcoded one. `hf_get_benchmarks` combines the sources per repo
(inferring base models for GGUF repos) and persists results as JSON under `state/bench-cache/` for 90 days. The index in a kept result is the one the
site's list had last (`Benchmarks::renewed`, #793).
Owns: `BenchMemory` in `App` (the fetched pages, the AA list, its slug map + negative cache, the frontier list, the leaderboard's
index + its loader thread), `state/bench-cache/` files.
Key functions: `hf_get_benchmarks`, `hf_get_aa_scores`, `hf_get_reference_models`,
`hf_bench_search`, `_ensure_llm_lb`/`_llm_lb_status` (used by the status route).

### Model nominations on /benchmarks (#777)

`GET /api/nominations` returns the scores, thresholds and pairs. The server collects launch facts before locking
`state/nominations.json`. This file holds tasks, reference answers, marks, timings and the last 200 changes with their
inverse edits. A request that carries a model's answer is refused. A write based on an outdated revision returns 409.
See [agent access](agent-access.md) for rights, operations and limits.

**The emoji of a nomination (#792).** Each nomination has one emoji or none, and no two have the same: it stands before the name on the page, and in the list
of a machine's builds beside the model that is first there. `nominations/emoji.rs` holds the rule, for the page and for an agent alike.

| What the book says | What the nomination has |
|---|---|
| No word `emoji` | The emoji of `Book::START`, for the first twelve. The book is not rewritten for it when the controller starts |
| `"emoji": "🚀"` | That one |
| `"emoji": ""` | None: somebody took it away, and an update of the caravan gives nothing back |

`save` takes one emoji in any spelling a keyboard has and writes the full one: `⚙` and `⚙️` are the same gear (`EngineIcon::one`, the rule of the marks of the engine IDs).
Words, two emoji and what is no text are refused with 400 (`nominationEmoji`), and so is the emoji of another nomination (`nominationEmojiTaken` with its ID in `nomination`).
A hidden nomination keeps its emoji, one deleted for good lets it go. An undo or «Restore» of a nomination whose emoji somebody took meanwhile brings the nomination back
without one. A release before #792 keeps the word in the book and has no rule for it: where a book says one emoji twice, the nomination that was given it has it, then
the one that is higher on the page.

**Model checks (#778).** Administrators use `POST /api/nominations/check`. Use `action: start` with the current
`revision`, a list of `participants`, either a list of `nominations` or a single `task`, and `when` set to `now` or
`night`. Use `action: stop` with the current check `number`, or `action: night` with a boolean `enabled`.
The human GET includes `check`. The agent API has no check controls. The book stores the queue by ID and commits
each mark with its progress. Consecutive marks share a history entry until a person or agent edits the book
or the judges’ scores go into it. The next mark begins another entry so undo respects the order of edits. While a run is active, the category
shows the last change other than the run's current entry. Automatic marks advance `check.done` without changing
the edit `revision`. Use the history entry's `id` for undo. A failed question leaves the previous mark alone.
An entry of one participant names it, and `count` says how many marks the entry holds. One of several says besides how many participants (`people`)
and how many tasks (`tasks`) it was of (`Change::join_check`, #779). An older entry has `count` alone, which is neither of the two.
The check moves on to the next participant after three consecutive failures to answer. The page reports
`check.skipped` and `check.offers[participant].missed`, counts by reason. A run whose program fell ends as `restarted`. After an update it goes on (#790, below). A scheduled run retains its queue.

**Which build is asked (#787).** `Plan::offer` takes the build whose version the page names of the participant, for a mark is compared with that version. Where no such build is
left it takes another one, and the mark brings the version of the build that answered. A window stands open for a while: whom it offered and nobody can ask any more is refused
by the word the page has over such a participant (`Plan::refused`), and a check that another one replaced meanwhile by `nomCheckChanged`.

**A check across a release (#790).** The program that leaves for a new release writes `check.handed`, the number of the check at work (`Checks::handing_over`, both ways out in
`release_watch.rs`). It writes no mark after that. The next program takes the sign off the file before anything else (`Checks::recover`) and goes on with that check: the same
number, queue and marks, and first the task that has no mark yet. A check of the night still stops at seven. Until the machines of the check have reported, nothing is asked and
the page says so (`check.resuming`). The switch hears a machine sooner than the check names its model: meanwhile a run with a check's passes keeps its card, and leaves it only for
a request that waits (`unwanted` in `wish_turn.rs`). Once the check is over the models from before it come back as ever.

- A program that ended in any other way left no sign: the check may have been what it fell over. The run ends as `restarted` and the models go back. A container that is stopped
  leaves none either.
- The sign is for one program and one check. The next program finds none, and a sign with another number is a leftover. A file of a release before has none.
- Where the file cannot be written, as on a full disk, no check is at work until it can.
- A program that has just started knows neither its machines nor the list of the models. A night that is due waits for the first report of every machine that is not silent and
  reads the list first (`Seats::all_known`, `ModelList::whole`): it would find nobody to ask, and the night would be over with that.

The local window opens at 02:00 and closes at 07:00. Daily runs select each participant’s own missing marks,
including tasks marked `skip`. A mark entered while a daily task waits removes that task from the queue.
A run requested for all tasks replaces existing marks. The next night therefore picks up work left by a stop or a restart.
Only visible participants with matching text builds in active on-demand groups can run. The switch hears a check
only when the group's real queues are empty. Another model's demand cancels an answer and the task is retried.
The book records the group’s residents and the cell requested for the check before its first start.
While the book holds a group, it still serves requests but skips automatic starts without a request.
After a stop, completion or controller restart, the check restores the former residents even on an empty card.
A running or queued request or a different model starting or running prevents restoration. After a restart,
the controller waits for each enabled group’s first report until the machine falls silent, then skips that machine.
The page shows `check.waiting` while the card is unavailable. The check gives an assembly up as not loaded after 600 seconds in which nobody brings it
(`Seats::STILL`). Live requests are waited out. So are the start of the assembly, which the switch gives 45 minutes (`OnDemandSwitch::START_LIMIT`), and the
pause of whoever holds its card (`GroupView::comes_to_check`, #793). One that did not stop when it was asked has no pause. Another start may keep the assembly's own from
beginning: one that the switch makes on the same machine, or a model on its way onto the card, whoever started it (`GroupView::behind_a_start`). All of those together are
waited for no longer than 45 minutes: the copying of files before a load has no limit that the controller knows of. The 45 minutes are of the group and not of a participant
(`Seats::may_last`): behind a start that hangs the first one waits for 55 minutes, and each of the next for ten. They begin anew once people use the group or a model of the check
is on its own way. A silent machine or proxy gives such a start no more time.
Three seconds after an answer (`Checks::PAUSE`) the worker checks the switch again before accepting the result.
On a transport or model error it also requests a fresh machine report. A confirmed crash retries the
same task once. Two crashes on one task count as one failure. Live requests never spend this retry. A failed book write delays the next attempt by 30 seconds.
The 300-second timer starts after sending the question. For a task with a reference answer, the controller
appends a request to put `ANSWER: <value>` on the last line of the reply. The stored question stays unchanged.
`checks/reply.rs` reads the value and compares it (#793). What the model wrote to itself is cut off first, as for the judges (`Unnamed::aloud`). It takes the last
line that begins with `ANSWER:` in capitals, whatever stands under it, or the last line of the reply with the word in any letters (`Final answer: 7`).
The words of `Reply::BEFORE` may stand before either (`FINAL ANSWER: 7`). `answer: 7` above that is a thought, and a reply cut off in its reasoning has no
answer. A reasoning that nobody closed has one where the very last line of the reply is the line that was asked for: some models never close theirs.
The comparison ignores case, extra whitespace, trailing periods, thousands separators and markup around the value or a word of it. A sign inside is no
markup: `>5` is not `5`, and `<` or `*` may be the whole answer. Where the value does not match, it is looked at once more without the stars at its edges:
bold type may have begun before the word (`**Result: ANSWER: 7**`), or was never closed. The brackets of a formula go the same way (`\(7\)`). Another print is the same
answer: the word alone in bold type (`**ANSWER**: 7`), a wide colon, the minus sign of a printer, a space at `%`, and the quotation marks of any language (`«Paris»`). A word or a
capital letter after an integer is a unit (`5 km`, `300K`), unless it makes another number of it, as in `5k` and `5 million`. Brackets and commas may be left out on either side,
and brackets on both have to be the same ones. F stands for L in a row of T and L, and not as a single letter. A missing or empty value, or `<value>` said again, gets `format`,
a match gets `yes` and a different value gets `no`. A mark that was given stays: a new comparison is for new answers. The examples are the table of
`checks_read_the_answer_line_like_the_original_checks`.
For a task with only a judging rule, the controller sends just the question, requires the answer store and records `pending`.
The worker skips tasks with neither a reference nor a rule. It commits the mark and progress first, marks any
previous text as superseded, then asks the answer store to keep the new text. A failed write leaves the mark
and sets `check.offers[participant].refused`. The next daily run retries pending marks only when both the current text
and judges’ scores are absent. Forgetting a password leaves the scores in place.
The group grants a temporary run only while live requests allow it. Once released, a build starts with its saved settings.

**How long a check takes (#784).** `Plan::time` counts it for the bar, the window and the nightly switch. A task takes the participant's mean time of an answer and the pause after it,
or 45 seconds in all where nobody has timed the participant. The time of an answer that waits for judges is not counted. The start of a model is added once per participant,
where the last start of the build was measured (`CellView::start_seconds`).

The bar knows more of the model that is asked now: in how many seconds it may be asked (`GroupView::check_begins_in`, #787). That is nothing where it stands on its card. Else it is
its start, and before it the rest of the pause of those who have the card: a model that answered somebody a moment ago keeps it for `sliceMinutes`. The rule is the one the switch
goes by, asked for its moment. What nobody knows is not added: how long an answer under way takes, whom a silent proxy serves, a change of models under way.

| Field of `check` | What it says |
|---|---|
| `left` | What is still in the queue of this run: `{people, seconds}`. Null unless the state is `running` or `scheduled`. What is to be passed over is not counted, as in `due`: the tasks that were taken off since, and those of whoever was hidden or switched off. A daily run that broke off in the morning has no queue and tells what is new by now |
| `due` | The same of the next nightly check |
| `step` | The place of the current task among those its participant gets of that nomination: `{at, of}` |
| `offers[id].seconds`, `startSeconds` | One task with its pause, and the start. The window adds them up for what is chosen in it |

**Engine output during checks.** The runner identifies engines that print parts of a conversation and builds
that request verbose output, including `-lv`, `--verbosity`, `--log-verbose` and `LLAMA_ARG_LOG_VERBOSITY`.
A file or directory opened by the engine itself, including `--log-prompts-dir` and `LLAMA_ARG_LOG_FILE`, precludes checks. The switch replaces an ordinary resident with a temporary process even if the
number of passes stays the same. The controller sends `quietCheck: true` only for this launch. The scout
writes one notice to the run log and disconnects both output streams. To diagnose a failed load, start the
build normally. The next ordinary start and the saved boot command keep their usual logging settings.

The offer gives `logFile` for known options that tell the engine to open a log file itself. It gives
`quietScout` if a quiet run needs a newer scout or the version is unknown. Ordinary runs need no upgrade.
Check any custom command for additional output destinations before using private tasks.

**Who is first (#792).** `nominations/places.rs` counts the first three places of each nomination, once, over the page a person reads (`Judging::seen`, `Book::page`,
`Benchmarks::nominations`). /benchmarks and the list of a machine's builds both take them from there, and no page counts its own.

- A nomination with tasks goes by them, in the order of the rows: the solved, the judges' mean, the time. A place is for whoever passed the threshold. A result of an
  older version of the engine keeps its place.
- A nomination without tasks goes by the numbers of its site. A site knows a model and not its builds, so a model has one place there. The build that has it is one that
  is still here, and of those the one that is higher at the caravan's own tasks.
- The last of those compared has no place: of two there is a first alone, of three a first and a second, and one alone has none.
- Plain and with a loop are two participants. Hidden ones and those whose answers all wait for judges are not compared.
- One file may be in several builds. A participant is the one that runs as it did (`Book::people`): with its file, its engine, its reasoning and as many passes, or with
  the loop inside the file whose count a person named (`Book::same_loop`). Of several such, and where there is none, it is the one in its former cell. Its emoji stands at
  that build, and by the engine of that build its results are out of date.

| Where it is told | What it says |
|---|---|
| `scores[nomination].scores[].place` | 1, 2 or 3 beside the score, by our own tasks. Without a place there is no field |
| `sources[site].order` | The participants the site has numbers of, one a model, the best first |
| `GET /api/nominations/places` | The answer for the list of builds, a few kilobytes: `nominations` that have an emoji (`own` for our tasks, `compared` for how many were compared), and `builds` by cell with the places of each: `place`, `passes`, and `solved` of `asked` with `mean`, or `number` |

`GET /api/nominations/places` has no tasks, no marks and not a word of the judges. A build with two of the three places in one nomination, plain and with a loop, has
the better one alone there. A build that is gone has its place on /benchmarks and none in that answer: its cell may be another build's by now. An agent gets neither the
field `place` nor `order` nor the address: it may be a judge tomorrow.

**One name.** `naming.rs` decides whose scores a model can carry. Check the folder's repository and each base
on the way in this order, up to two steps away.

1. The repository is in the table `EXCEPTIONS`: the name that stands there, or none.
2. The name of the repository, its author's left out, says the model was changed (`uncensored`, `abliterated`, `heretic`, `looped`, `varloop`,
   `loop` with a number): none.
3. The card has the label `pruning` or `expert-pruning`, in any capitals: none. A part was taken out of the model, and that is another model,
   whatever base its card names beside the label. A card without the label goes on to the next rule.
4. The card says `base_model:quantized:<base>`: the base is looked at in its turn. More than one such base: none.
5. The card says `adapter`, `finetune` or `merge`. On the folder's own card: none. On the card of a base: that model's own name, and none
   when it is the name of a model the card names and another author made (`tuner/Otter-7B`, made out of `acme/Otter-7B`), since the numbers
   under it are of that one. An author's own two models may share a name: `-it` is no part of it, and the sources measured the finished one.
6. The card says nothing of a base, or did not come. The candidate is the repository's own name.

The last base, two steps away, is held to the same rules, and what it was packed out of is not looked at.

Nominations require a successful card read for every repository on that path. A missing card leaves the participant
without external scores. A file name that signals a modified model also disqualifies it, as does a launch with layer
repetition. Only then can `SITE_NAMES` give a particular site its spelling of the same model. The response maps
participant IDs to model names in `models`. The page uses these names to display each external score once.

**The cards** are read before the sources. Only eligible participants and their bases are queried, even when
a participant's file has left the library. The Hugging Face page requests the Open LLM Leaderboard independently.
`Pace` allows eight requests at a time, 12 seconds each and 30 seconds for the pass. A failed refresh preserves
the last successful card. Unread cards keep their scores blank until a successful retry.

**Who is not known yet (#783).** `unidentified` in the answer names the participants whose card has not come. The word is `reading` while
the pass asks for the card or still comes to it, and `no_answer` after that. `again` is the time from which a look at the page has the first of
them asked for again: ten minutes after it was asked for. The words of the failure stand in the log alone. A participant that never has outside
scores (hidden, built in, a changed model) is not among them.

A page that Hugging Face does not show is an answer, and no silence (#787): 401, 403 and 404 give the word `no_page` (`HubAccess::no_page`). Such a card is asked for again after
12 hours, as one that was read, and `again` says nothing of it. Another token may open the page: once one is saved, whatever never came is asked for at once
(`CardMemory::forget`), and a refusal that was on its way to the token of before counts for nobody. A card that came before its page was closed stays.

**Refresh.** `benchmarks/nominations.rs` queues LiveBench, WebDev Arena, Kodus and the shared Artificial Analysis
model list. `attempt.rs` gives each successful reading 12 hours and each failure a ten-minute pause. The previous
numbers keep their date after failure. A reading dated later than now was made while the clock ran ahead: its age is not known, and it is read again at once (#787). Missing columns have their own error. The page polls while any source or
card is loading. It looks once more at the time `unidentified` names, and ten minutes after it heard that a source failed.
External scores never contribute to the local totals.

**What outlives a start (#783).** `benchmarks/kept.rs` keeps the words of the cards and the last tables of LiveBench, WebDev Arena and Kodus in
`logs/outside-marks-cache.json`. The index of Artificial Analysis has a file of its own beside it (`logs/aa-scores-cache.json`). Its columns are
shown whatever the age of that file. The scores and the misses in it still stand a week.

- The file is looked at once a run, for the first answer of the page. The controller's start does not wait for it.
- The thread that reads the sites writes it, after the cards and after each source, where the text is another. The locks are held for a copy only.
  A card that comes after its pass is over is written by whoever brought it.
- Each record bears the time it was read, and nothing later than now. What is younger than 12 hours is not asked for again. What is older is shown
  and read again. A failure is not written.
- A file that is missing, broken or of another `kind` costs one line of the log, and everything is read anew. A record that does not read, or says a
  word this controller does not know, is left out alone.
- `asked` is the day a card was last asked for, counted from 1970. After 90 days without a question the card is left out.

Raise `KeptReadings::KIND` when a record means something else, and when a reader takes one more column of its site: a table kept without the
column would say for 12 hours that the site has none.

The former `/api/benchmarks/page`, `/api/benchmarks/page/status` and `/api/benchmarks/page/refresh` routes are gone.
The HF browser still uses `/api/hf/benchmarks` and `/api/hf/reference-models`. Its text Elo comes from the separate
chatbot arena dataset via `Benchmarks::arena_elo`.

### What the models answered, shut under a password (#778)

`nominations/answers.rs` keeps the texts of the answers in `state/nomination-answers.json`, a file of its own with the rights 0600. The program shuts
an answer with no password (`Answers::keep`). Only the owner's password opens one (`Answers::unlock`, `shown`): the caravan has no other key.
[Security](security.md) says who gets what.

**The lock** is a pair of keys (`answers/lock.rs`). The open one stands in the file as it is, and shuts. The one that opens stands beside it under the
password (`common/under_password.rs`: scrypt and AES-256-GCM, as in a file of the settings). An answer is one sealed box of libsodium, made whole by the
crate `crypto_box`. Another password locks the same key anew and touches no answer. `Answers::name` tells one lock from the next.

The lock says of its two halves that they are a pair: `mark` is a digest of both (`Lock::read`). A file whose mark is of other halves does not read, so
nothing is shut and nothing opened with it. A lock with no mark, as earlier releases wrote it, reads and gets one from the first password that opens it
(`Answers::mark`).

```json
{"lock": {"open": "<base64>", "shut": {"enc": "aes-256-gcm/scrypt", "…": "…"}, "mark": "<sha256>"},
 "texts": {"<participant>": {"t2-1@1798261200": "<base64>"}},
 "remarked": {"<participant>": {"t2-1@1798261200": true}}}
```

**A line is named by its question**, `<task>@<when it was made>` (`Book::question`), and the box holds the participant and the question too. A lost book is
begun anew and counts its tasks from one again, so a number alone would put an old answer under a new question. A line somebody moved to another name
does not open there.

**What takes a text away.** A newer answer of the same participant to the same question. A password forgotten: then all of them. And a task or a nomination
deleted for good: the change names its questions in `erased`, which stays on the disk, and `Answers::follow` lets those go. The next write of the file
does it too, for the caravan may have been stopped between the two files. A task the book merely does not know keeps its texts. So does a task put away.
A mark put anew or taken back leaves the text and notes it in `remarked`: the page says that the mark is a later one.

**Limits.** 32 KiB of one answer: a longer one keeps its two halves, the beginning and the end, and says how many letters are missing. 32 MiB for all of
them, since each answer writes the file whole. With no room left `keep` refuses, and nothing goes by itself. One password is counted at a time: a count takes
32 MiB of memory, so a second one is refused at once with 429. No lock is held meanwhile.

**Refusals.** `keep` says one word: `password` (none is made up), `unread` (the file does not read), `task` (the book has no such task), `full`, `write`. A
person gets a sentence with a key (`answers/refusal.rs`). An answer whose mark is `pending` waits for its judges and opens to nobody, and so do the
texts of a round whose names are closed (#779). A file that does not read stays as it is: every change of it gets 409 with the reason, and the marks go on.

### Blind judges (#779)

Some tasks have no answer to compare with: a tale, a review of code, the look of a page. Their nomination says `check: judges`, each task has
`rule` (what is worth a 10) in the place of `answer`, and several agents score the answers from 0 to 10. None of them knows whose an answer is, and
nobody reads a score before all of them are done. `nominations/judging.rs` is the entry, and the parts stand beside it.

| File | What it does |
|---|---|
| `dealing.rs` | `give`: collects the answers that wait, mixes the spoiled ones in, gives each judge its own order and key. From the reading of the book to the round in its file it has the turn (`Judging::turn`) |
| `unnamed.rs`, `names.rs` | Cuts the names of participants, their files and the known families out of an answer; takes the model's thoughts away. `names.rs` reads a name in parts and says where each part is looked for |
| `origin.rs` | The phrases an answer says what it is and who made it with, in seven languages. A family or a maker is cut out of these |
| `desk.rs` | What a judge does with its key: `start`, `answers`, `scores`. The administrator who judges sits at the same desk with a session |
| `opening.rs` | `names`: opens the scores with the password and writes them into the book. `finish` and `revoke` end a round early |
| `closed.rs` | What waits until the names of a round are open: an undo of a mark its judges score, and the texts of its answers |
| `verdicts.rs` | Works out the mean, the mark and whether the judges parted, at every reading |
| `round.rs`, `key.rs`, `deck.rs`, `chance.rs`, `brief.rs`, `refused.rs` | A round of the file, a judge's key, the file of the answers, the order by chance, the text for an agent, the refusals |

**What lies on the disk.** Two things stand beside `state/nominations.json`, and neither goes with the transfer of the settings.

- `nomination-judging.json` holds the rounds. In the open stand the judges' names, their models, how many answers each has scored and when the keys
  go out. The scores, the reasons, which number is whose and which answers are spoiled are shut with the lock of the answers (#778), each line with
  a purpose, the round's own word, the judge and the number in it. All lines of scores are of one length.
- `nomination-judging/<round>.deck` holds the answers without names. It is shut with a key made for this file alone. That key stands under each
  judge's own key and under the owner's password.

A judge's key is 256 random bits and is told once, in the text for the agent. The file holds its fingerprint, and what the key opens is derived
from it in another way: the fingerprint opens nothing. The key goes with the last score, with the end of the round, after 24 hours by the
caravan's clock, or when the owner takes it back. Then the fingerprint and the line it opened are erased, and with the last judge the deck is.
A restart does not prolong the day. `Judging::watch` looks once a minute.

**A round.** One nomination has one round at a time whose names are closed.

| `kind` | Which answers | What the names do |
|---|---|---|
| `waiting` | Those nobody scored | Closed until the end |
| `again` | All of them, by judges who begin anew | Close again. The old scores go when the new judges are done, and come back if the round is taken back |
| `more` | Those that are scored, for one more judge | Stay open |

**What waits until the names are open.** `Judging::closed` tells the questions of every round whose judges are at work, or are done while nobody has
opened the names. An undo asks for it in the turn of a deal, as a deletion changes the book in it: answers taken away go to no judge, and a round that was
given a moment ago is known (#793). An undo, or a redo, that puts back a mark of such a task gets 409 and changes nothing: `judgesWorking` while judges are at work,
`judgesDone` after that. Both bring the `nomination` that is judged, for one row of a check may hold marks of several; where two of them are judged, it is the
one whose judges are at work. It goes by the task, for whose answers were dealt stands under the password. Every other change is undone as ever, and a round
nobody finished in its day holds nothing. The texts of a round are closed whatever the mark, for one participant and for all (`Answers::shown`), and the
owner's page is told of which tasks (`judging.closed`); one more judge (`more`) closes none. While the file of the rounds does not read, every task with a
`rule` is taken for one of a round.

The door (`Access::Judge`) lets a key in to `/api/judge/` alone. An unknown key, a dead one and somebody else's get the same 401. While the file of
the rounds does not read, every key gets the same 503, which names neither the file nor the reason: the owner reads both on the page. A judge names
itself and its model once, before it reads. A second model is refused, and so is a model that wrote some of the answers, by its name. A judge
names its model up to 5 times: with the fifth refusal its key is over, as it is after a day, and the others go on without it. A judge
that does not know its model says `null`. `answers` gives one task at a time, with every answer to it. `scores` takes the whole list or none of it.
A score sent again replaces the one before, so a request whose answer was lost is sent once more.

**What is cut out of an answer.** A word that is no other word tells the model wherever it stands ("Zorblax"). A short one, or a word of the
language ("Step", "North"), is cut with the version that follows it in the participant's name, and after "I am". Everything of the name that stands
behind it goes too: figures, sizes, packings, the words after them, whatever dash, colon or sign of emphasis joins them. Emphasis has its pair, before the
name or behind the figure (`Unnamed::paired`): a sign alone multiplies, and "7B * 2.0" keeps its figure. The letters and the figure of a
short name may stand apart ("Wy3", "Wy 3"). One of three letters goes however it is written, unless an answer may need the word: it is of a language, a
month, a person or a thing of a computer (`Names::SHORT`), or a family ("glm" is a library too). Those go with their version and after "I am".

Families and makers whose name is a word as well ("Gemini", "Google") are cut with a version, and in the phrases of `origin.rs`: "a model of the …
family", "the company … created me", "as …, I". Each phrase speaks of its writer, so "The company Google created Android" keeps its name. "As …, I" is cut
only where a sentence begins: "companies such as Google, I …" gives an example. A new phrase goes there with a line in both lists of its tests: what is
cut, and what stays.

A spoiled answer is read by the same rules as a model's: up to 64 KiB, of which a long one loses its middle (`Answers::kept_of`), so that neither its
length nor its fields tell which it is.

**What was done to a spoiled answer.** An item of `spoiled` is a text, or `{text, what}`: `what` says in up to 120 characters what was done to it. It lies in
the same box as the text (`Spoiled::kept_of`). The deck of the judges takes the text out of the box and nothing else, so no judge reads it. `names` tells
it to the owner. The judges of a spoiled answer stand there as in the rows of the models' answers (`Judging::jury`): those of the earliest round first.

**The scores in the book.** An answer that waits for judges has the mark `pending`. The opening writes `said` beside it, a line for each judge:
agent, model, score and round, without the reason. `pending` stays: the mean and the mark hang on who else was judged and are worked out at
every reading (`Verdicts::applied`). An answer is solved from a mean of 7. The judges parted when the highest score is 4 or more above the
lowest. The judges of the task's first round are the measure: an answer that lacks one of them waits. Of the judges added later only those who scored
every compared answer count. An agent sees the mark alone, a viewer the scores without the reasons.

**The order of the rows.** The participants of a category go by the solved and then by the time (`Scores::row`). Where judges check, their mean stands
between the two: a row has `mean`, the average of the means its tasks have, rounded once (`JudgesMean::shown`), and goes by that number. Two that read
alike are equal, and the time decides. A task nobody has scored yet is not in the average. No other row has a `mean`, the overall one neither. An agent
is told whether an answer passed and no mean of it (`Verdicts::bare`), so its rows have none and go by the solved and the time: neither their order
nor `best` tells it the mean. A round that closes the names closes the mean with them.

Whoever knows how long an answer took knows whose it is, so its time is told with the names. The plan of a check keeps to that too:
`check.offers[participant].seconds` is counted by the times the page tells and by no other (`Plan::of`). The scores are an entry of the history that nobody undoes, and an
earlier entry with one of the scored answers is not undone either (409): the scores would go with the answer.

**Another book.** A round names its questions and not the numbers of its tasks (`Book::asked`). A lost book is begun anew and counts from one
again. A round of the former book is on no page then, its judges' keys open nothing, and a new round of the same nomination may be given.
Nothing but its forgotten password takes it out of the file: with a copy of its book it goes on where it was.

**Two hands at once.** Whatever a request has read may be older than what it writes over, so every change looks again inside its own turn. A round puts
its scores into the book once, however many windows open it: an answer that has a line of this round, or of a later one, stays as it is
(`Change::together`). The number of a new round is above every number the book speaks of. `revoke` and `finish` say how many judges were done when the
owner was asked (`done`): with more of them by now nothing is changed, and the refusal (`judgesSince`) tells the new number (`Refused::since`).
They say too which round the question was about, by its end (`until`, #787). A question left in one window ends no round that was given in another: the refusal
is `judgesAnew`, and so is that of a round that is over. A request without `until` comes from a page of a release before, and is refused as such.
Before `finish` the owner was told whom it leaves out and how many scores go. With one more judge done that is another list, so the page asks again.

**What a round takes away.** `again` puts new scores in the place of the old ones. An answer it does not deal, for its text is gone or its participant is
hidden, loses the old scores and gets none. The page tells the owner how many there are before the round is given (`deals.again.stripped`).

**What may happen meanwhile.** A task put away or a participant hidden in the middle of a round is judged to the end, and its scores come back with
it. A task deleted for good takes its scores along. A model asked again has given another text: the old score is not its, and it waits again. Where
the new text found no room in the file, the one that stands there is of the mark before (`remarked`). No judge gets it, a score of it goes nowhere,
and the page counts the answer among those whose model has to be asked again (`Answers::current`). A changed password changes nothing for the
judges. A forgotten one ends every round, and the answers that waited are to be asked anew. The spoiled answers go with it: their lock stands beside
them in the book, and those of another lock are promised to nobody. While the rounds or the book do not read, no password is forgotten
(`Judging::hears`): the texts would be gone, and the rest could not hear of it. A file that does not read closes every score and is left
as it is. A round that is over and none of whose judges reads is refused: put into the book it would only take the scores that stood there before.

## `fleet/terminal.rs`

Pure ANSI terminal-frame renderer used for btop snapshots in the monitor panel. Emulates a rows×cols
screen: cursor addressing (`CSI H/f`), screen/line erase, SGR reset/bold/39 and 24-bit foreground
colors; everything else is dropped. Produces either HTML spans or plain text of the final frame.
Owns: —.
Key functions: `terminal_frame_to_html`, `terminal_frame_to_text`.

## `proxies/dsl.rs` and `proxies/routing_retired.rs`

`RouterDsl::router` validates the outputs and keeps just `id`, `name` and `outputs`. The default router
is `router:default`. An empty list of outputs stays empty (#114).
Previously the controller supplied a made-up output, `o1` «llama :8080» on `127.0.0.1:8080`, with no server behind it.
The proxy treated it as a server of the controller and asked it for `/slots` every 10 s.
`OutputPlaceholderRetired` (`proxies/output_placeholder_retired.rs`) takes it out of a file written before, at the start before the
proxy starts (`startup.rs`, `proxy_migrations`), in the file's writers' turn; the board's card says the absence in words
(`routerOutputsState`, routers.js). No address is made up either (issue #126): an output needs its id, one a request is sent to —
a machine's model, an engine's, a cell's of before — needs its host and its port, and one without them is refused with the reason
(`RouterDsl::output`; an empty id was named `o1`, a missing address was 127.0.0.1:8080); a pool's output (`cloud`) has no address
and says none. A client's record keeps no address (`RouterDsl::route`): a client calls a pool or a model by its name, and the
127.0.0.1:8080 every record was given went into the journal as where its requests had gone. `MadeUpAddressesRetired`
(`proxies/made_up_addresses_retired.rs`) clears a file written before, beside the placeholder's step: a client's record loses the
address it held and keeps everything else, a pool's output loses the address it never had, and an output the normalizer refuses
leaves with its reason in the log.

`RoutingRetired` removes obsolete router fields (`rules`, `graph` and derived `inputs`) from older client files.
It runs before the proxy starts, in the same writer queue as other changes to this file. It leaves the outputs
alone, logs the number of changed routers and skips the write on subsequent starts. An unreadable file
is left in place. Settings import applies the same cleanup to the incoming document (#774).

## `fleet/engine_actions.rs`

`EngineActions` — a model of an engine next to a machine's cells loaded or
unloaded from the board: the engine's port comes from the machine's host
record, the act goes to its scout (`POST /api/engines/<op>`, 15 s — the scout
answers before the engine does), and the engines the scout answers with,
the model marked as being acted on, go into the host record at once. What the
act came to arrives with the reports after it (`action`, `actionError`). A load
that would not fit into the cards' free memory comes back as `short` (scout
2.15+) — `EngineReport.short` keeps its numbers — and `force` loads it anyway;
`hold` says how long the model stays unused. `EngineActions.serve` starts or
stops the engine's server itself (scout 2.16+) the same way; `EngineReport`
keeps who runs it (`runBy`), whether it starts with the machine (`autostart`),
its start or stop under way or refused (`serverAction`, `serverError`), and a
stopped engine (`state: "stopped"`).
`EngineActions.pull` downloads a model into an engine (scout 2.17+); `act` unloads a
model or deletes it. No model is loaded from here since 2026-09-26: a cell in its
engine loads it when it starts, and `EngineReport` keeps no load — not the control,
not a mark of one, not how long a load would hold the model. `EngineReport` keeps
the download under way (`downloading`) and the last one refused (`downloadError`).
Key functions: `EngineActions.act`, `EngineActions.serve`, `EngineActions.pull`;
`POST /api/engines/unload|delete|pull|start|stop`.

## `fleet/engine_cells.rs`

`EngineCellPlan` — a cell reserved to run inside an engine next to it (2026-09-25). The operator
says where a new cell runs: the caravan itself, Ollama, or LM Studio on that machine; for an engine
the reserve takes the model too, and the slot is born with `{RUNNER, CELL_KIND: "command",
ENGINE_MODEL, ENGINE_PORT}` — the runner, the model as the engine names it, and the engine's port
from the machine's report. The engines a cell can run in are the runners with `engine_cell`
(`EngineCellMixin`); the registry sends it as `engineCell`. Refused in words, before a port is
taken: an engine no runner serves, a machine with no report, a scout older than 2.12, an engine not
reported, an engine not ready (each state its own words: stopped, not answering, asks for a token),
an engine that did not list its models or has none, no model, a model it does not have. The engine
is asked about before the model: a board that found nothing to choose from sends no model and hears
why. No slot `model` is written — the engine's model name is not a file (the garbage collector and
the start read that field).
`EngineCellFit` — whether the model of a cell in an engine fits into its machine's cards, asked
before the cell starts it (2026-09-26: the question the board's load asked moved to the start of the
cell that loads the model now). "At least": the model's file (`fileBytes` in the engine's report)
against the free memory of all the machine's cards together (`memoryFreeMiB`); `short()` is
`{model, needBytes, freeBytes, basis: "weights"}` when it would not fit, None when it would — and
None when a side is not known (no size, a card that does not say, no card), when the model is loaded
already, or when it runs on the engine's cloud. `server_cell_action` answers a `start` or `restart`
of such a cell with `{ok: false, …, short}` unless the request says `force: true` (a JSON true);
an autostart has nobody to ask and is not checked.
Key functions: `EngineCellPlan.from_body`, `EngineCellPlan.config`, `EngineCellPlan.kinds`,
`EngineCellFit.short`.

## `fleet/engine_outputs.rs`

The models of engines next to the cells (Ollama, LM Studio — found by the
machines' scouts, kept by `EngineReport`) that the operator made router
outputs: `EngineOutputs`. An output is `eng:<hash>` of (machine, engine kind,
model name) — no `:` or `/` of a model name in an id read by prefix, and no
port, so an engine that moves keeps its edges. An exposed model whose machine
is on the board is always an output, even when it cannot work (engine stopped,
model removed, engine on 127.0.0.1 of another machine): traffic says so (`OutputHealth`), and
the router's default is not rewritten each time an engine blinks. The proxy
reaches the engine at the machine's address, or at 127.0.0.1 when the engine
listens only there and the machine is the controller's own. `set` refuses a
model the machine's report does not list and a model Ollama runs on its own
cloud. `annotate` gives the board each model's output id, whether it is one,
and whether the proxy can reach its engine — and why not (`blockedBy`):
`loopback` (127.0.0.1 of another machine) or `firewall` (its ufw lets no one
in on the port, or only sources the controller's address is not among — scout
2.13+ reports the reading). On the controller's own machine neither applies;
an unread firewall, or a controller whose own address was never set, is no
verdict.
Owns: `topology.engineOutputs` (`{output id: {hostId, kind, model, port}}`).
Key functions: `EngineOutputs.output_id`, `set`, `outputs`, `annotate`;
`POST /api/engine-outputs/expose`.

## `fleet/machine_models.rs`

The models of a machine as its scout's entry lists them, and the router outputs
they become (1.3.506; step 2 of Papyrus caravan-scout-openai: the machine is a
provider, a pool's row names "machine + model"). The scout serves the machine's
models at one address by OpenAI's API (scout 2.27); both its reports carry the
list, `entryModels` (scout 2.28), with each model's places (scout 2.29).

`MachineModels.clean` keeps each model's name, state (running, starting,
failed, stopped; another word is `unknown`), places (`slots`, `busy`) and copies
(`{port, state, slots, busy}`) on the machine's record — None when the scout
does not say (older than 2.28), [] when it says the machine has none.
`loading: true` beside the state `running` is kept too, of a model and of a copy: its process is up and has not answered its health
yet (issue #751). It stands beside the state and does not change it, for `running` decides where a request goes; the pages draw such a
model as `starting`. An older scout sends no such word, and its models are drawn as before.
A scout looks once a second which of its cells start (`Cells::on_their_way`) and reports as soon as that changed: a start began, a model answered or
a start came to nothing (scout 2.91.0, `Heartbeat::pace`, #772). While anything starts it reports every 5 s besides; otherwise once a minute, and at
once when an assembly falls. A scout before it saw no start that began between two of its reports. With a page open the lamp then moved with the
controller's own look at the machine, every 5 s, and with none open the model stood as `starting` until the next report.
OpenAI's wrapper of each model (`object`, `created`, `owned_by`) is not kept.

`MachineOutputs.outputs` makes each listed model an output, `mm:<hash>` of
(machine, model name): no `:` or `/` of a name in an id read by prefix, and no
port — a cell moved to another port, or a copy added, touches no pool row that
names the model. The output's address is the machine's entry, its scout's
`agentUrl` — one with no port, or port 0, is no address, and its models get no output (issue #126); `upstreamType: "machine"`, `upstreamModel` the model's name, which
the proxy puts into every request, `hostId` its machine. What the model does and
the window it serves are its copies' (`ModelKind.cell_facts` of the cells the
controller knows by their ids): the first copy's jobs and inputs, the
smallest window — a request may land on any copy. A copy the controller has no
record of says nothing; a model none of whose copies says anything carries no
facts, and its pool's kind and window are not known. A machine whose scout gives
no address or no list has no such outputs, and its cells none either: since
2026-11-07 a cell is no output of its own (`srv:<port>` named the port it held
whether it ran or not; now it holds one only while it runs, Papyrus
`caravan-scout-port-lease`), and a pool reaches it through its machine's model —
the running copies' ports ride the output as `copyPorts`. `topology_nodes` gives each node its `entryModels`, as its record
keeps them: the board reads a model's state and copies there. Since 1.3.655 the
output also carries `copyPorts` — its running copies' ports: the model list reads
from it that a copy runs; nobody dials them from outside the machine since its cells
listen on its loopback (2026-11-08), and the proxy waits for an entry that does not
answer instead — and `stopped` when none of its copies runs or
starts, so a pool passes its row by (as a stopped cell's). A report that changes
what the entry lists rewrites the routers' outputs in the background
(`fleet_clients.CellsFollow.models`).
Key functions: `MachineModels.clean`, `MachineOutputs.output_id`, `entry_address`, `outputs`.

## `fleet/machine_rows.rs`

Step 3 of the owner's plan (1.3.655): the pools' rows name a machine's models, not
its cells' ports. `MachineRows.run(hosts)` — at the controller's start and on each
machine's report (`record_host_report`, `heard`) — moves every row
naming a cell whose port one machine's entry lists to that machine's model
(`mm:<hash>`); two rows of one pool that come to name one model merge into the
first, switched on when either was (`recable`); a port no machine lists, or two
list, stays. `renames(before, after)` follows a model renamed between two reports
of its machine: one the entry no longer lists whose every port now carries one
other name. The file is copied before each rewrite (`.bak-machine-rows-<stamp>`,
the newest 10 kept) and the log names each row moved. A report fills in `outputName`, follows a rename and
clears `deletedAt` on a returning model. A report that changes nothing makes no copy and writes nothing.
`MachineCells.of` tells the scout each cell's runner as this controller
names it (`runner_id`): copies are cells of one runner (scout 2.39).
Key functions: `listed`, `owners`, `renames`, `recable`, `run`, `heard`, `RowNames::fill`.

## `fleet/machine_cells.rs`

The cells the controller keeps for a machine, as the machine's scout is told them (1.3.629, scout 2.37; step 3 of
Papyrus caravan-scout-openai). Until then the scout's entry listed only the cells it had started since its own start
or kept a start for: on 2026-10-25 it named 8 of the 17 ports the pools' rows led to. The answer to every heartbeat
(`POST /api/topology/client-heartbeat`) now carries `cells: [{id, modelPath, config}]` — the machine's configured
cells by their ids (by port until 2026-11-07: a cell holds a port only while it runs), `config` holding only the fields a model's name is made of (`MachineCells.NAME_FIELDS`: MODEL_NAME,
ALIAS, RUNNER, WHISPER_MODEL, MOONSHINE_MODEL, MODEL_FILE); a cell's key or any other setting never leaves the
controller. The scout names the models itself (its `entry.ModelName`), so the rule has one copy.

`SlotModel` is what a kept cell has to serve: its model as its runner names it (`cell_model_ref`). Only a command cell can fall
back to the saved `model`. Its launch line `effective_command` is empty when the builder fails. A cell with neither is
reserved. The board draws `stopped` vs `reserved` by the same rule (`topology/server.rs`), so a cell is configured in one place.
Key functions: `SlotModel.path`, `command`, `configured`; `MachineCells.of`.

## `fleet/model_cache.rs` and `fleet/model_cache/facts.rs`

Model disk (#695). The scout reports `modelCache.reserveBytes` (20 GiB, 21,474,836,480 bytes).
Without this field keep the legacy controls and do not offer a joint selection.
`POST /api/topology/client-llama/cache-work` with `{hostId, how: "disk", path: mount}` checks the scout's
capability and sends `{how: "disk", path: mount}` to `POST /api/llama-node/cache/work`.
The mount must exist. The scout keeps both current folders already there. For a new location it uses
`caravan/llama-model-cache` and `caravan/engine-model-cache` under the mount. The selection switches
destinations together and leaves files where they are. It refuses when busy or when it would leave group copies behind. A scout of 2.82
refuses too when a folder it leaves holds a copy that a clearing would leave there (#770, «What a scout deletes by itself» below).
Manual folder operations keep their existing semantics. The old count and budget requests remain readable and
writable for compatibility. On a scout with `reserveBytes` they cause no eviction. The legacy `waiting`
flag stays true during relocation and when the shelf has no qualifying launch history.

Use the same controller POST with `{hostId, how: "preview", path: mount, shelf: "cache"|"work", needBytes, files}`
only for a selected model. Send the additional bytes and every required relative file name, including existing shared parts.
The controller checks support with a live GET and forwards the request without persisting a report.
The scout returns the estimate directly, without a `result` wrapper. It makes no reservation, removal or settings change.
The fields are `ok`, `disk`, `reserveBytes`, `needBytes`, `requiredBytes` before cleanup, `possible`, `candidates`
(ordered `shelf`, `file`, `bytes`, `lastRun` in Unix seconds or null), `candidateBytes`, `removeCount`,
`missingBytes` after those candidates and `remainingBytes` after a successful download. If insufficient,
`removeCount` is zero and `remainingBytes` is null. Only those first `removeCount` files would be removed.
A zero-byte hit needs no cleanup. Without reliable file names, additional bytes or mount, omit the estimate.
A busy transfer or unknown mount returns 409. Never infer eligibility from inventory or submit a list for deletion.
The download plans again using current files, protection and free space.

The Disk drawer reads the current assembly or the launch builder’s effective config. It expands the runner’s
`modelFiles` through `AssemblyParts`, counts a pack once and deduplicates shared paths. Only exact library bytes
enter the request. A reusable hit needs a matching completed one-file ledger entry on the target shelf.
The aggregate weight of a group cannot establish an individual file’s size. A path in `copies` alone proves
no ownership. Incomplete, ungrouped or ambiguous required parts suppress the estimate. Search and ordinary
reports do not call preview. A 409 offers a manual retry. A different host, assembly, destination or inventory
invalidates a pending result. Read-only viewers get no check button, disk chooser or maintenance actions.

On Linux the scout adds `drives` to `modelCache.disk` and `modelCache.work.disk`: the readings of each physical drive under them, taken
from UDisks2 over the system bus in the background, without a question for privileges. Temperatures are in kelvin, data totals in bytes.

Each group in `modelCache.inventory` and `modelCache.work.inventory` may carry `fileFacts`.
Match by shelf and exact relative `file` from `files`. Each entry gives its own `bytes`, boolean `inUse`
and `lastRun` in Unix seconds or null. The latest successful launch across assemblies naming the file
counts, including the parts of a split model. For older successful records without `lastRun`, the scout
reads `at`. An explicit null stays unknown. Neither a failed attempt nor a file timestamp dates a launch.
The controller preserves legacy rows without this array. Never substitute group figures for missing
measurements. Only an absolute path reported by a running process sets the file's `inUse`. The group's
`inUse` also protects relative requests during startup, which can cover both shelves. A reservation
alone does not imply use. The list grants no permission to remove files.

Inventory is per shelf, keyed by shelf and group name. A positive difference between `modelsBytes` and the
sum of inventory bytes is model data without a breakdown. Never add `managedBytes` or `work.bytes` to the
corresponding model and support figures. Conflicting totals have no stacked bar. The separate engine directory
measurements do not add to reported usage. Disk selection reads the machine’s mounts via
`GET /api/fleet/hardware?hostId=…` on demand, then asks for confirmation before the disk POST.

Each shelf reports `modelsBytes`, `madeBytes`, `inventory` and `disk`. The cache's `managedBytes` and
the work shelf's `bytes` already include made files. Engine data rows have independent optional `disk` readings.
Use the free bytes once per confirmed mount, never infer identity from size. An absent measurement means unknown.
A full and a ranged model response carry the same `X-Caravan-Source` validator for one file version. It is made of the disk, the
inode, the size and the times of the file where the controller reads it: another file has another validator, and the same file gets another
when its disk is given another number or its rights change. Concurrent starts and group requests reserve outstanding bytes in memory. A refusal
includes `missing N bytes` after eligible copies.

**Which copies go when room is needed (#763).** The scout sees its own disk alone. It asks the controller about every copy it recorded once
(`models/pair.rs`): one byte of `GET /api/models/download`, with `copyBytes`, the bytes of the copy.

| What it hears | What the copy is (`models/member.rs`) |
|---|---|
| A file of the same size, with the validator written down as the copy came | An ordinary copy: the library can give it again |
| A file of the same size, with another validator or none written down | The bytes decide. The first 32 MiB are compared at once, the rest when the copy's turn comes. The same bytes: an ordinary copy, and a start writes the new validator down. Others: the library replaced it |
| A file of another size | The library replaced it. The head `X-Caravan-Unpaired` says the word on it |
| 404 with a JSON body | No library has the file. `unpaired` says the word on the copy, `neededBy` the assemblies it stays for, and `legacy` where the controller's own launch config needs it |
| An empty 404, a refusal, no word or an unknown one, silence | Nobody can tell: the copy stays |

The word is the controller's (`models/unpaired.rs`), which sees every library and every saved assembly:

- `goes-first`: the copy goes before the ordinary ones. No library has its file and no assembly reads it, or the library has another whole file
  by its path.
- `waits`: it would, but the controller lets no such copy go. The machines show it and leave it. No controller says it from this release on. One
  put back to a release before it does, so the word stays in the protocol and on the page («stays for now»).
- `needed`: a saved assembly of any machine reads the file, and no library has it by its path. The rule of `models/gc/owners.rs` says who reads
  what, the same one by which files are deleted on /models and /hf. It reads the assembly's path plain (`models/gc.rs`, above).
- `moved`: a file of the same name and size lies in another folder of a library, or of the models folder. A folder behind a link is one of
  them (#772). Each folder is read once, however many links lead to it.
- `unknown`: the models folder or a library did not answer, is empty, is not the library it was, or could not be read to its end just now; the
  file is on its way into it; its place is a link that leads nowhere, or a folder on the way to it is a link to a disk that is away; the
  caravan did not read its settings file (`Store::unread`); no library has the file, and no assembly is saved at all; the library's
  file of that name changed in the last 10 minutes, or does not prove that it is whole (below).

The controller knows the assemblies of its settings file and no others. After a return to an old copy of the settings it sees the assemblies of that
copy alone, and the copies of models the others need may go.

**A file of the library that proves it is whole.** A file damaged there is no other model, and the copy may be the last whole one. Before the word
`goes-first` the controller opens the file, reads its header and then asks the same opened file when it changed. The memory of headers, by which the
pages show a model, is not asked: it knows a file by its path, its size and the second it was written at, and another file may have all three. Two
kinds of file prove it, by the place of each tensor:

- a GGUF, by the rule of llama.cpp's own reader (`GgufHeader::is_whole`). The tensors lie in the order of the list. The first begins where the data
  begin, each other at the next aligned place after the one before. The file ends with the last one, padded or not. The `fits` of the pages asks
  less: that each tensor lies within the file;
- a safetensors file (`SafetensorsHeader::fits`). Its header gives each tensor a type, a shape and two places, the tensors lie one after another
  whatever their order in the header, and the last ends where the file does.

Any other file (a Basalt pack, a JSON, a text) proves nothing, nor does a GGUF with no tensors, as the first part of a split model may be: a copy
that differs from it stays. Whether a type and a shape make as many bytes as the tensor has is not asked in a safetensors file. What the weights
hold is asked in neither.

The copies go in this order: what never came whole and nobody brings or waits for (`models/halfway.rs`), what the library replaced, what it lost,
and then the longest not run. While there is room, nothing goes. Before a copy goes everything is asked again: no cell, start or group
names it, it is the file it was, and the controller says the same of it. The journal names the copy, its size and why it went. The first silence
of the controller ends the questions, and what it said before that holds no more.

**A model in parts goes whole or stays whole** (`models/parts.rs`). An engine opens every part of it or none, so a part that is left alone only takes
the room. The parts no library has are one unit from the first look to the deletion: those of one folder with one name and one number of parts. All of
them stay when any part that lies there stays: an assembly needs it, nobody can tell of it, somebody on the machine reads or writes it, it changed, or
it is not the scout's own. The unit counts with all its bytes in what a start is told and in what a check of the space shows. Its place in the queue is
by the latest run of any part. A part the library has a file for goes by itself, as any copy of what the library has: the next start brings it again.
One compared by its first 32 MiB only may still turn out to be another file. Before a part no library has goes, such a part of its model is read to its
end, whether its own room is needed or not. The same file goes by itself. Another file has its own word, and by that one it goes first or keeps the rest.
One that could not be read to its end keeps the rest too.

**A copy no library has leaves its name first** (`models/leaving.rs`). Whether an assembly needs it the controller alone can say, and somebody may save
an assembly while the answer is on its way: the copy it names would go the next moment. So the scout does it in this order:

1. It writes down both names of the copy, and gives the file the second one, in the same folder: `.caravan-leaving-` and its own name.
2. It asks the controller about the copy once more, by the copy's own path.
3. When the word is still `goes-first`, it looks again that nobody on the machine needs the copy and that the room is still short. Then it deletes it.
4. In every other case the copy gets its name back: another word, silence, a deadline, an end of whoever asked for the room.

The border is the moment the controller reads its assemblies for that last answer, and the copy has left its name by then. An assembly saved before it
keeps the copy. One saved after it names a path where no file lies any more. A folder goes aside whole, and then all its files are asked about: an
assembly saved between two of those questions finds no folder there. The parts of a model go aside together, and each is asked about. Whether the room
is still short is asked once for all of them: with one gone the others are of no use.

A start or a group that asks for a copy which stands aside takes its name back at once and waits for nothing. A scout that ended meanwhile gives the
names back as it starts, before it compares its record with the disk. A file that came under the name meanwhile is not the scout's, and nobody writes
over it. A copy that is to have its name back stays aside then until that place is free; one that may go goes, and that file stays. All the time it
stands aside a copy is on the record, counted, and shown by its own name. A scout of a release before knows no such name: it counts the file and never
offers it to a start, and only a clean-up of the folder deletes it. The next release gives the name back.

What the library has a file for goes from its own place: no assembly is asked about for it, and the next start brings the file again. One look for room
at a time deletes copies on a machine; the others wait for it, but not while it reads whole files.

A file must have a direct entry in the corresponding download ledger. A copy somebody wrote into since it came (its inode, size or time of
writing is not that of `modelDownloadSources`) stays. An old folder entry also requires the exact completion marker. Extra files, unexpected
directories, incomplete paths and links exclude the folder. A folder is one copy, and is as the file that says the most of it: one that is needed,
or that nobody can tell of, keeps it; otherwise one lost file makes it lost. A small file of it that lies elsewhere does not: the models of a
family share those. Only the files of the marker and the marker can be unlinked. The scout removes directories only when empty.

An unfinished file or folder of a scout that ended in the middle of a copy goes first, with no question to the library. The next copy of the same
model clears its unfinished files before it counts the room. A part of a model whose other parts never came is a copy like any other once nobody
brings it or waits for it: a part that does not lie there keeps nothing.

Both shelves share one comparison worker. The scout reads whole files in the order they go and stops when enough bytes qualify. Beside what goes it
reads only the other parts of a model that goes (above). It reads none when
all the copies that may go do not make the room together: whoever asks hears that at once. Launch, report and upgrade alone need no comparison. The scout caches up to 4096 results in memory for unchanged local instances, URLs and source versions. It checks
the open file and its path by device, inode, length, link count and nanosecond change and modification times, before and after the read.

A preview asks about every copy on the disk, also when there is room, and writes nothing down. It names those that would go, each with `why`,
and the copies found not to match the library, each with its word (`unpaired`). A part of a model that another part keeps has the word `needed` and
the assemblies of that one, or else `unknown`: its own word would promise that it goes. Two counts say what that list leaves out: `alike`, the copies
compared by their first 32 MiB only, which may still differ further on, and `unknown`, those nobody can tell of. A copy is read whole once its
turn to go comes. A preview for more room than all the copies can give is answered at once, with what is missing (`missingBytes`); one for so
much less reads every copy that may go. A preview lasts 45 seconds at most, whatever the library does: the entry of the home network ends any
answer after 60. On timeout it returns 409. The current comparison can finish in memory
for a retry, with no deferred reservation or deletion. Starts and background comparisons have a three-hour budget with a 30-second stream
read timeout. An actual admission checks reservations, protection, source versions and disk space again.

The room for the copies of a group is looked for by itself (`models/search.rs`, #763). The ask names the seconds it waits for an answer,
`answerWithin`. When they are over and the look goes on, the answer is `checking`: the copy that is compared, the bytes of it and those
compared so far, or `{}` while no copy is. The look also finds out what has yet to come: the make-up of a folder, and the length of a file the
ask names none of, are questions to the library, and an ask waits for none. Each ask gives the look 60 seconds more. A look nobody asks about
ends, its comparison and its questions with it, and what it reserved is free. Nothing is held, and no copy comes, before an ask hears that there
is room. Old copies may go before that: the look deletes them as it finds the room, and they do not come back when nobody takes it.
`let-go` ends the look, and so does an ask for other files, or for the same ones of another size: the room is for what was weighed (`needBytes`).
The look is in memory: after a restart of the scout the next ask begins it again. Copies on their way for the same assembly are ended by nobody, so
an ask for other files is answered `checking` with `coming` until those came, unless the other files are all here. A controller of before names
no seconds. It is answered as it was: on the thread of its request, the comparison for 45 seconds at most, 409 on timeout, and the
comparison goes on for the next press.

A refusal that a person meets has a key beside its words (`rules::GroupCopies`), for the page to say it in the reader's language:

| key | what it says |
|---|---|
| `modelDiskNoRoom` | There is no room, in GiB: `need`, `free`, `reserve`, `missing`. `missing` is what lacks with every old copy that may go gone already, and those the library said nothing about with them: so it may be less than the other three come to, and the page's words say so. It is said at once, whether the library answers or not. |
| `modelLibrarySilent` | The library did not say what has to come, or whether an old copy may go, and three more looks, after 5, 15 and 30 seconds, met the same. That is no word on the room. |
| `modelFileNotInLibrary` | The library has no such file or folder (404), or the file is empty there. `file`: its name in the library. |
| `modelFolderNotListed` | The library has the folder and hands it to no machine: too many files, or a link that leads out (403, 409, 413). `file`: as above. |
| `modelFileNotOurs` | In the place of a copy lies a file or a folder the scout did not bring. `file`: its whole path on the machine. |
| `modelFileAndFolder` | The copy is a folder and the library has a file of that name, or the other way round. It may be the last copy, so a person moves it. `file`: as above. |
| `modelFolderMoving` | The folder of the models is being moved. |

The others are said in English as before: a disk that is gone or changed under the look, and a request no controller makes. A start keeps its words.

Work on files ends with whoever needs it (#763). A start asks whether its cell still stands wherever it waits: for a
comparison, for room, for another start's copy of the same file, between two tries, and twice a second while an answer
is silent. A file is needed while a start that stands, or a group's copies on their way, name it, whoever began its
copy. The word a group left on the shelf is no need: a copy its assembly's own start began ends with that start. A copy
or a comparison nobody needs stands still for 3 seconds, so that an assembly saved and started again goes on with it.
Then it ends: the unfinished file goes and the promised room is free, within 5 seconds of the stop. Whole parts of a
split model and whole files of a folder stay. A start at its last step may make the engine's process while the stop looks
for one, so the stop looks again once the cell has left the table: no start of it begins after that. A stopped start
promises no room and pins no file, and whoever needs room
waits up to 5 seconds for its unfinished file to go before any whole copy does. Room is read again at each step, first
come first served: a start is never refused for the files of one that came after it.

**What a scout deletes by itself, the library can bring again** (`models/last_copy.rs`, scout 2.82). Making room has the rules above: a copy no
library has may go there when the controller says so. Everywhere else a copy goes only when the library has its file, and one function answers that
for every way (`Round::stands`). It first asks about every file of the copy, one byte of `GET /api/models/download` with `copyBytes` and `pairOnly`:

| What it hears | What becomes of the copy |
|---|---|
| A file of the same size at rest, and `X-Caravan-Pieces` is what the copy's own pieces come to | It goes: it is that file, and a start brings it again |
| A file of the same size at rest, and other pieces | It stays, `other`: one of the two is damaged, or it is another version |
| A file of another size at rest, with the word `goes-first` or with `X-Caravan-Settled` | It goes: another whole file took its place in the library |
| A shorter file with `X-Caravan-Settled` whose bytes are the beginning of the copy | It stays, `other`: the file there was cut short |
| A file of another size with neither, or one with nothing in it | It stays, `other`: nobody can tell that it is whole |
| `X-Caravan-At-Rest: no` | It stays, `written`: the file was written into less than ten minutes ago, and may be written still |
| 404 | It stays, `none`. With `unpaired: unknown` in the body it stays `unknown`: a library did not answer when it was last looked at, or the controller's settings are unread |
| Silence, any other refusal, a file of the same size with no pieces said, no time left to ask | It stays, `unknown` |

The parts of one model go together or stay together, and so do the files of a folder, by the worst word on one of them. What never came whole goes
with no question. After the first silence nothing more is asked. A controller whose settings are unread (`Store::unread`) does not know all of its
libraries: it says no more of a file than `unpaired: unknown`, and every copy stays.

**The same length says little.** Room for a file is often taken before its bytes come, and a share may lose some of them. So the controller reads eight
pieces of 64 KiB of its file, the beginning, the end and six places in equal steps between them, and says their SHA-256 in one answer
(`rules/src/pieces.rs`; a file under 512 KiB is read whole). The scout reads the same places of its copy. A clearing of 160 confirmed files takes 160 comparisons and
160 short checks of the marks. A hole of a seventh of the file or more is always seen; a shorter one between two pieces is not. The controller opens the file once, reads it,
and only then asks how long it has lain so (`MachineCopy::heads`): a file that is written into meanwhile, or changed for another under its name, says
nothing for itself. A controller of before says no pieces, and no copy goes by it: update the controller before the scouts.

**Before deletion**, Clear and a stop check each model again just before taking the shelf lock. A folder change must leave everything in place if
one model cannot go. It checks all the files before locking the shelf and deciding whether the folder can be left. Each check asks for the first
byte at the same URL without `copyBytes`. A changed length or `X-Caravan-Source`, a missing answer or a missed deadline keeps the model
(`unknown`). Both rounds share 25 seconds. A change after the last answer cannot be seen.

**A small file with no header** cannot prove itself whole. `X-Caravan-Settled: yes` is the controller's word on it (`MachineCopy::reads_as_whole`): its
name does not end with `.gguf` or `.safetensors`, it does not begin as a GGUF, it has 64 MiB at the most, a `.json` reads to its end, and it has lain as
it is for ten minutes. A bigger file with no header is weights, and half of them look like the whole: a copy that differs from one stays, and a person
deletes it when the library's file is the one to have. Half of a small file looks like the whole too, and only the machine has something to hold it
against. So a scout reads such a file, when it is shorter than the copy, up to the first byte that differs from the copy (`ModelFetcher::is_cut`). None
differs: the file is the beginning of the copy, it was cut short in the library, and the copy stays. One differs: it is another version, and authors do
make them shorter. Two things nobody can tell this way: a new version that was cut short itself, and an honest one that only lost its end. Making room
reads none of these words: no such copy goes for the room of another model.

**A folder of copies that is the library's own** (`models/library_folder.rs`, `rules/src/copies_probe.rs`). The controller may run on the machine, or a
share with the library may be mounted there, and somebody may have named that folder for the copies. The library then «has» every copy, for it is the same
file. So before the first copy of a press goes, the scout finds out how its folder stands. A library's mark in the folder or above it says enough. The
controller's folder of models has no mark: there the scout puts an empty file of a random name into its folder, asks the controller about that name and
takes the file away. A library that sees it is that folder, or holds it. Then nothing goes, `itself`. Nobody can say it in time: nothing goes, `unknown`.
The folder of copies may also hold the library; the copies in it are copies then, and go by the table. Neither of the two is taken when a person names
the folder for copies (409, `modelFolderIsLibrary`), and «delete the files the scout did not download» is refused in both, and while nobody can say
(`modelFolderUnasked`): there those files are the models of the library. The other way round the controller refuses to add a folder with a scout's
record `.caravan-downloads.json` in it, above it or below it as a library, with `force` too (`copies`).

| When | What the scout does |
|---|---|
| "Clear", and the cache turned off | It asks for 25 seconds at the most, then it deletes. `kept` in its answer names the models that stay, each with its `pair` |
| A folder removed, or another one chosen without its files | It asks for as long. One copy that would stay keeps the folder and every copy in it: 409, the key `modelFolderKeepsCopies`, the names in `params` under the reason they stay for. Nobody looks into a folder the scout has left, so it leaves no copy there. A folder that is the library's own may be left: its files stay in it, go off the scout's record, and `kept` names them |
| A disk chosen for both folders | Nothing is deleted, but the folders are left: it refuses as above |
| A folder moved with its files | Nobody is asked: the files go along. The old ones go only when `state.json` has the new folder, and the disk has `state.json`. When it cannot be written, the new copies are taken back, the old folder stays and `moveError` says why |
| The stop of an assembly that keeps no copies | It answers at once. The questions and the deletion go on a thread of their own, and before a file goes the scout looks again who needs it. When the scout is restarted meanwhile, the copy stays, and goes in its turn when room is needed |
| A start that failed in words that call its file damaged | It deletes the copy, to bring it anew, only when the library has every part of it that lies here |
| The scout's own start | It deletes no copy. It used to delete what none of the cells it took back held, and a cell that ran and was not on the record lost its files. The processes nobody owns are ended as before |
| A person deletes one model of the SSD cache | The copy goes, the last one too: they named it. The window asks first what the library has (`GET /api/llama-node/cache/work/pair`, 5 seconds) and says when it is the last |

**A model folder is whole while everything its listing names lies in it** (`ModelFetcher::built_by`), whoever wrote into one of the files since. A scout
that ends in the middle of a deletion leaves a folder with a part of its files: the listing goes last, so the next start sees what is missing, brings it
into the folder and deletes nothing. A folder that came whole and waits for its name (`<folder>.part`) is the model too, and is asked about by the
model's own name. When it takes the name, the folder that had it steps aside first (`.<folder>.caravan.tmp`) and goes last; a scout that starts gives the
name when it is free.

`modelCache` of such a scout says `keepsLastCopies: true`. One of before deletes any copy in all these cases, and the pages say so there.

**A start and a copy that is not the library's file** (`models/own_copy.rs`). The file in the library may be cut short or still be on its way there,
and then the copy on the machine is the last whole one. A start that finds a whole copy decides once, before it looks for room:

- the copy has the size the start names, and the assembly keeps its copies: the process starts with it. When the run opens its log, a background
  check compares up to eight pieces of 64 KiB per file (`Pieces`, ten seconds for the whole set). A difference is reported to that same open log,
  even if it has since rotated. Silence proves nothing. Matching pieces leave no record of equality. Asking for space or holding files for a group
  opens no run log and makes no such check;
- a file listed in a downloaded folder stays with the folder. All parts must be listed and present. A start can read them without keeping its own
  copies. Stopping it leaves the folder intact. An unlisted file belongs to whoever put it there;
- for a folder requested as a whole, the same list ends the comparison;
- the library's file stands for the copy by the table above, and so does every file of the model: the new files come beside the copy, the controller is
  asked once more, and they take its place together, the first part last. A start that is stopped on the way leaves the copy;
- else the start reads the copy that is here. The first line of the run's log says why. Only where the library has another file that has lain there for ten minutes does it say how to have that one: delete the copy. A person who followed that while the library is silent, or while its file is being written, could lose the last copy, and in a folder of the library its own file.
  The scout writes it there before the process starts, marked `[caravan-scout]`, and into its own journal too. No reason of a crash is read from
  such a line. The questions take 10 seconds at the most, so a silent library does not hold a start that has its model.

A link in a listing may replace a nonempty file only by the same rule. A file and a folder with the same name cannot stand for each other.
The start refuses the change before downloading and asks the operator to move the copy somewhere safe.

**A record of the scout that does not read.** `state.json` names the cells that run, the copies held for groups and the folders chosen. A disk that
does not give the file is asked again for up to 10 seconds. A file that is not read then, or whose text is broken, gets another name beside it
(`state.json.unread`, `state.json.unread-2`, …), and the scout begins with an empty record. When the file cannot be renamed it stays as it is, and the
scout writes no record until its next start. The folders of the copies are in that record alone, so a change of one is taken only when it is written down
(`ScoutState::settle`), and refused in words when it is not. `uninstall.sh` leaves `state.json` when it did not see every cell stop, and says how to remove it.

`ModelCacheFacts.clean` keeps it on the machine's record: the setting `keep`, what the scout holds
(`managedBytes`), the files of the cache folder that it did not download (`foreign`: `files`, `bytes` and
the eight biggest `folders`), the disk (`disk`: `totalBytes`, `freeBytes`), and since scout 2.49 which library
models the machine holds a copy of (`copies`: `files`, the library-relative names, and `more` when the cache holds more
names than one report carries — the flag travels with the names, because a name missing from a list that was cut short
says nothing, and the board is told so rather than handed an absence nobody measured; one shape either way, so the page
never reads the absence of a key as a second kind of answer). The board's one rule on an assembly's model reads them
(#170: `MachineModels.lack`, worded by `library-lack.js` — a file the library lacks while the cell's machine keeps it is
started from that copy and says so, and is refused only when the file is nowhere), and the Quant step of a new launch offers such a file
(#749: `QuantRow.copied`). None when the scout does not
say (older than 2.34) or says a setting that is no setting; a part it said in a form that cannot be read
is None inside — never a made-up zero (a disk with 0 bytes free and a disk nobody measured are two different
things on a screen). A folder row that cannot be read is dropped and does not take a place of the eight.
The pull (`/api/state`) and the heartbeat carry the same block, so the record does not blink between them.

Since 2026-11-25 (#258) the block also says the engine's own data folders the operator named (`engineData`:
`dirs`, each `{dir, exists, bytes?, files?}`, and the totals `bytes`, `files` over the folders that stand).
An engine writes its own data outside the library too — Strata's `Strata-data` with its draft layer and packs,
made by its own setup, which no start of the caravan names — and the disk's weight did not add up to the
library's. Where the data lies is the machine's knowledge, not the engine's rule (a home moves, the data
stays), so the operator names the folders: `ModelCache.engine_data(host, dirs)` →
`POST /api/topology/client-llama/engine-data` → the scout's `POST /api/llama-node/engine-data` (the list in
its `state.json`, an empty list forgets). The scout only looks — walks, weighs, counts; a folder that is gone
is named as gone (`exists: false`), never weighed as zero; nothing is made, moved or deleted. A folder inside
the model cache's or the chosen SSD cache's folder, or holding one of them, is refused: its files would be
counted twice. `ModelCacheFacts::engine_data` keeps the block as the scout says it; `HostFigures` strips the
weights from the file (the paths are the operator's setting and stay), and `MachineSettings` gives the list
back to a scout paired anew (`engineDataDirs`). The machine page draws it as a card of its own under the SSD
cache's (`ModelDisk.engineDataCard`, `node-engine-data`): the paths whole, their weight, a gone folder in red,
one button that names the list — no move, no delete.

`ModelCache` carries the operator's word to the scout: `keep(host, n)` →
`POST /api/topology/client-llama/cache-keep` (legacy preference) and `delete_foreign(host, bytes)` →
`POST /api/topology/client-llama/cache-delete-foreign` (the scout deletes the files it did not download, only
when their size is still the size the operator was shown; it refuses with 409 otherwise, and nothing is
deleted). The number is checked here (a whole number), nothing else: the range and the refusals are the
scout's, and its words reach the caller unchanged (`Scout.post`). After an answer the machine's figures are
asked again and stored in its record, so a board read a moment later shows them and does not wait for the next
report. `topology_nodes` gives each node its `modelCache` (`static/js/model-cache.js` draws it).

For legacy clients `budgetBytes` and `budgetMaxBytes` retain the previous validation rules.
`off(host, off, library)` → `POST /api/topology/client-llama/cache-off` (the owner, 2026-11-02: no copies on this machine's disk; a model is read where
`library` lies there, a start that cannot read it so is refused in words, and a cell started there is not mapped, as any read over the network) and
`clear(host)` → `POST /api/topology/client-llama/cache-clear` (the copies the library has go, but for what a running cell holds; `result.kept` names the others).
`pair_of_quant(host, name)` → `GET /api/topology/client-llama/cache-work-pair` (what the library has of one model of the SSD cache, as the machine's scout finds it
out for the window that deletes the copy; `look` is null from a scout of before 2.82, which asked nobody).
`look_at_library(host, path)` → `GET /api/topology/client-llama/cache-library` (issue #119: the folder looked at by the scout's
`GET /api/llama-node/cache/library` before the board's last question — there or not, the library's mark, how many models; `look` is
null from a scout older than the look, which `ScoutCall::read_if_known` tells from a failure by its 404. The scout reads no package: the
ask tells it the formats of one weight file the packages declare, `formats` by commas (#435), and it counts GGUF and those).
`budget(host, bytes)` → `POST /api/topology/client-llama/cache-budget` (a whole number of bytes, or None to
take it off; legacy preference) and `move(host, path)` → `POST /api/topology/client-llama/cache-dir`
(the scout deletes what it downloaded into the folder it leaves — this controller's copies, which a start
brings into the new folder — and refuses while a cell is bringing its model, and when a copy there is not known to be in the
library: that refusal keeps its 409 and its key on the way to the page, `ScoutCall::post`; 300 s for a long deletion).
A path renamed inside a store (`models/moves/`, issue #216) is followed on every machine that reports a cache:
`rename_copies(from, to)` → `POST /api/llama-node/cache/rename` (scout 2.55.0), and the scout renames its copies on both
shelves with their records; a scout older than that, one whose shelf refuses (a running cell reads the copy, the new path
is taken, a start is bringing its model) and one that does not answer are said so in the job, and the rename stands.

Since 2026-12-01 (#303, epic #299) the shelf of an on-demand group's machine is also told what to keep for assemblies that are not its own.
`hold_work(host, request, within, limit)` → `POST /api/llama-node/cache/work/hold` asks it to hold one assembly's copies and bring them now, and to
answer `within` so many seconds though it still looks for the room (issue #763); the request itself waits `limit`. The body is
that assembly's own start request: which files an assembly reads is its start's answer (`StartRequest::files`), and a list of files kept
beside the start is a second fact that would one day disagree with the first. The body is built by the same builder as the start,
`ScoutStart::of_group` — the whole story, 2026-12-01: the ask goes before the assembly is written into the group, so a payload built from the
document goes without `workFolder`, and the shelf answers for the model cache, in the words of a shelf that keeps no such word. `workFolder` is said in
one place, `ScoutStart::work_disk`, before the start goes one of its two ways: by the line its runner writes, or by the line an engine ID says itself
(issue #756). Until then only the runner's way said it, and a group refused every build on an ID with a line of its own. A start by such a line reads
no `cell.work_folder` of its engine's package: those words are about the line the runner writes. So outside a group it says no `workFolder` and stays as
it was, and in a group it says it for the group. `let_work_go(host, cell)` →
`POST /api/llama-node/cache/work/let-go` takes the word back and deletes nothing. The ask may cost old copies, as a start's own may: they go where the
files do not fit beside them, and they are gone though the wait is cancelled or the group refuses the assembly after all. The ask comes when the assembly joins the group
(`OnDemandGroups::hold_copies`, before anything of the change is written) and is taken back when it leaves, so the operator hears «this disk
has no place for them» at the add, in the shelf's words (409, the group left exactly as it stood), and not at the first request that waited
minutes for a copy. Where the machine still looks for the room, the assembly waits to join («who joins a group», below). A group of no assembly asks nothing of a disk: the ask comes with the first assembly put in it. A machine with no folder
for a group's files is said earlier still, in the list of groups (`admits`, issue #756): `GroupRules::admit` (`on_demand/verdicts.rs`) asks the
rules of a join and last `ModelCache::refuse_without_work`, the function the add refuses by, on the same record of the machine. The add keeps
its own order — its rules, the group's card where it is switched on in the same change, the folder, the shelf — and a move between two groups
of one machine asks for no folder. What only the machine says is heard at the add, or at the end of a wait: no room, a model the library has no more, a
file in its place that the caravan did not bring, a library that does not answer, a folder of models that is being moved (the table of keys above). Two
refusals of before are waits since #763, but from a scout of before: an old copy compared with the library to free its place, and the copies of an earlier
ask that are still coming. The shelf keeps the word
in its `state.json` (`workHeld`), by the assembly's name, and **not** in the log of starts — that log holds twenty starts, and a group's copy
is not held for twenty starts — so the files of an assembly of a group, and what a cell was made from them, are never what a trim or another
copy gives its place up to, whether the log remembers the assembly or forgot it entirely. `ModelCacheFacts::held` keeps the shelf's report of
it on the machine's record: `held.assemblies` how many it holds files for, `held.cells` a page of them by name, `heldMore` when the page was
cut short. A shelf that is never asked says `assemblies: null` — «asked, and nothing to hold» and «this shelf is never asked» are two answers,
and only the first is a zero. An assembly taken out of a group loses the word and nothing else: its files stay on the shelf and become ordinary
copies of it, which a trim that needs the place may take; deleting them is no one's call here.
Key functions: `ModelCacheFacts.clean`, `foreign`, `disk`, `engine_data`, `held`; `ModelCache.keep`, `budget`, `move`, `delete_foreign`,
`look_at_library`, `refresh`, `delete_work_copies`, `rename_copies`, `engine_data`, `hold_work`, `let_work_go`.

## `proxies/config.rs`, `proxies/config/`, `store/proxies.rs`

`agent-proxies.json` I/O and mutation — routes, routers, policy. The controller **owns** this file; the
proxy only reads it (by its stamp, on each request). Every change funnels through `ProxiesConfig::change`
(or `change_loaded`, the same on the normalised reading), the single choke point: one read-modify-write in the
file's writers' turn (`ProxyStore::change` over `store/turn.rs`), given what the file holds then, not a copy read before — a report's
or the board tick's save of the outputs wrote its copy over a router saved in the same moment (issue #107). What
a change needs of the fleet or another document is read before its turn; a change asked inside another is
refused, not left to wait for itself. A change that changes nothing, or whose text the file holds already,
writes nothing and keeps no copy; a file that is there and does not read is refused, not written over. The
controller normalizes the routers and clients, keeps the built-in client and updates the cloud fallback marks.
The startup cleanup and a settings import both use the file's writer queue.
`sync_router_outputs` auto-derives every router's outputs: one per engine model the operator made an output, one
`mm:<hash>` per model of each machine's entry (`MachineOutputs`), and one `cb:<pool id>` per pool
(`pool_output`). If the cloud file has not been read yet, the existing pool outputs stay in place (#769). A machine’s model output
carries what its model does (1.3.502, `ModelKind.cell_facts`, common/model_kinds.rs) from its copies' cells: its
`jobs` by the record rule (`model_jobs.cell_jobs`, the twin of the board's `cellJobs`), a chat
cell's `inputs` by llama.cpp's own `/props`, the `languages` and `maxAudioMs` it says on its health
path, the `contextLength` it serves — each only when known, kept by `RouterDsl::output`
through `ModelKind.clean_facts`. Until 2026-11-07 a cell that stood still carried `stopped: true` (`STANDING_PHASES`, 1.3.645) and a
pool passed its row by; a cell is no output now, and a machine's model none of whose copies runs says so by its state. A read of the board shows the outputs
as they follow the board and saves nothing (issue #85, `topology.RouterOutputs.shown`). They are saved
(`RouterOutputs.follow`) by a write that shows the board (`Asked.send_with_board`), at the controller's start, by a machine's
report — heartbeat or pull — that changed
what its cells do (`fleet_clients.CellsFollow`, 1.3.647): in the background, one rewrite at a time and one more for a
report that came during it (`scout_poll.Rerun`), so a cell its machine started by itself loses its mark within a
report; and by a tick once anything else they are made of has changed (`BoardWatch::pass`, #769). The proxy tells the entry's clients a model's kind from them, and
counts a cell's window in its pool's; the topology build marks each pool with its `kind`
(`annotate_pool_kinds`: jobs and a chat's inputs, `{"mixed": true}`, or None) for Routing.

`POST /api/agent-proxies/config` uses `ProxiesConfig::save`. `ProxyRevisions` reports the version of the
stored client list as `proxyRevisions.routes` in the topology. The controller checks a supplied revision
in the same turn as the write. If another writer changed the list, the request gets 409 and the current
topology. Older clients can omit the revision and can still send a `routers` list. Each router passes
through `RouterDsl::router`, so an old copy cannot restore retired settings. The proxy reads the file
without a restart.

## `cloud/data.rs`, `cloud/presets.rs`, `common/cloud_file.rs`, `common/cloud_sources.rs`

Cloud provider data layer — pure data, no OAuth flows and no router logic. Two stores: accounts and
pools in `cloud-providers.json` (with migration from the legacy flat `providers[]` shape; the pools
themselves are `cloud/pools.rs`'s), and credentials in `provider-secrets.json` written 0600.
`CLOUD_PROVIDER_PRESETS` defines the known account types (openai-subscription with its sign-in by
code — token, client and revoke addresses — openai, ollama, anthropic, openrouter, custom) including
auth header/prefix and test path. Only a plan that signs in by code may use OAuth
(`device_login_preset(accountType)`): the first subscriptions were made as type `openai` with
accountType `openai-subscription` and keep it, while a new `openai` account takes a key.
The `qwen-token` preset uses QwenCloud's dedicated Token Plan gateway for new accounts; existing accounts keep their saved
base URL. Its form permits editing that address for legacy keys and links to the Individual usage console. Model calls use
the plan API key, not the OAuth token of a QwenCloud console login.
`account_auth_headers` builds request headers from either an API key or the stored OAuth access
token. An account stands in no pool by itself: a pool's step names it (`upsert_cloud_account` keeps
no reserve of its own any more — the levels are the steps'). `delete_cloud_account` takes every step
that names the account out of its pool (`PoolDesk.remove_account`), ends the account's sign-in in
progress (`oauth.end_pending_logins`), and once the account is gone ends its own sign-in at the
provider (`oauth.SignOut`); it answers how that went. `cloud_accounts_state` tells the board which
accounts that is (`signOutOnDelete`), whether an account is a subscription, and the steps of the
pools that name it (`usedIn`) — what its deletion takes.
The keys the file keeps beside accounts and pools — the models' levels, Routing's added models,
the board's providers, what the operator said key models do — are one table, `CloudFileKeys`
(common/misc.rs), read and written by this module and read by the proxy: until
1.3.498 three lists named them, and a key one of them lacked was dropped by the next save. A key that is not in
the table is not read and does not outlive the next change of the file: so go the models' `schedules` of a file written before #766.

### How the pools' file is written (#762)

`cloud-providers.json` holds the accounts, the pools, the levels and the board's reader. `CloudData::change` is its one door: the file
is read, changed and written in one turn of its writers. Everybody takes it: the edits of Routing, the accounts, a machine's report that
renames a model (`fleet/machine_rows.rs`, `fleet/cell_outputs.rs`), the rewrites at the controller's start and a settings import
(`CloudStore::replace`). There is no other way to write the file: `CloudStore` keeps its path to itself. Until then every writer read, changed and wrote
by itself: of 1000 edits by two hands beside the machines' reports 57 were lost, and 41 of 510 reports. Everyone was answered «saved».

- **Two turns, one order.** The pools' turn is the outer one, the clients' (`agent-proxies.json`) the inner one. A change that touches both files takes
  the pools' first and the clients' inside it: a pool deleted with its client exclusions, the one rewrite of old clients at the start. The other way round is refused
  with 500, not waited for: two threads that take the two in opposite orders would wait for each other for good. The refusal is `WritersTurn::take`'s, and
  no caller that holds the clients' turn asks for the pools'.
- **In the turn there is no network and no program started.** A pool's delete starts the proxy after its turn. A machine's report waits for nothing but
  another change of the file.
- **A change that changes nothing writes nothing**: the file stays to the byte. A machine reports once a minute, and is asked every 5 s while
  a board is watched; the copy `.bak-machine-rows-<stamp>` is made only before a real write.
- **A refusal inside a change** — a taken name, a row that is gone — leaves both files to the byte.
- **A file that is there and does not read** takes no change and stays as it is (above, `store/turn.rs`).

A turn keeps two edits from overwriting each other, not an old page from saving an old pool. So the board says the version of each pool
(`topology.pools[].revision`, a digest of its rows and settings; nothing of it stands in the file), and the page sends it back. A pool changed since then
answers 409 `{error, stale: true, topology}`, and the page makes its edit again on that board. The order of the pools has no version:
the page sends what it drew (`was`). A request that says neither — a script's, an agent's — goes through as before.

What the machines do is not in the version. A model that starts or stops, a group switched off, a machine that falls silent and is heard again (#761)
change who takes the pool's next request, and no row of the pool: an edit made from what the page read before stands. Of all a machine reports, only
its model's name changes the version: the pools' rows follow it (`fleet/machine_rows.rs`).

Owns: `cloud-providers.json`, `provider-secrets.json`, `CLOUD_PROVIDER_PRESETS`.
Key functions: `CloudData::load`, `CloudData::change`, `CloudData::secrets` (read-only: the secrets
file is written only through `CredentialVault`, rust/crates/files/src/credential_vault.rs; the controller's one is `App::vault`, and a sign-in it could not
write yet is among what is read),
`account_secret_entry`, `upsert_cloud_account` + `delete_cloud_account`, `account_auth_headers`,
`account_credential_summary`, `cloud_accounts_state` (a secret-free view for the UI).

## `proxies/token_history.rs`

Token-rate history (`state/token-history.json`), fed by the proxy's own records.
`record_token_history` appends one entry per **completed** proxy request from llama.cpp's exact
per-request `timings` on the proxy's recent items, attributed by proxy port, deduped by request id,
trimmed to 14 days / 12,000 entries on save — the authoritative per-request source, no
time-correlation guesswork. (The controller-side counters that scraped the controller's own
llama-servers every second, and fed a Token Speed series of their own, went with its cells in
step 6.9: a cell's rates now come from its machine's scout.)
Owns: `TokenHistoryMemory` in `App`, `state/token-history.json`.
Key functions: `load_token_history`, `save_token_history`, `record_token_history`,
`token_history_query`.

## `proxies/stats.rs`, `proxies/stats/logs.rs`

Read-only views over the **proxy's** artifacts: `state/agent-proxy-state.json` and
`logs/proxy-events/*.jsonl`. The controller never writes these — the proxy owns them.
`agent_proxy_sample` loads the live state file; `summarize_proxy_item` normalizes an active/recent
request record (upstream host/port recovery, usage tokens, phase) for the dashboard. An address nothing says is null, never
127.0.0.1:8080, and a provider's leg, a pool's own answer or a refused request (`upstreamType` `cloud`) names none: what a proxy
before issue #126 wrote there was its client's record's made-up address. `RecordPlace` is that rule, on the monitor and on the rows
of the journal's thirty days alike (`load_agent_proxy_logs`).
`load_agent_proxy_logs` reads one date's JSONL (filterable, capped at 2000 rows; `event` names one event or several, comma-separated — the request history reads `finished,blocked`);
`proxy_daily_stats` folds a day's `received`/`blocked`/`finished` events into per-route
total/failed/paused counts (paused = blocked by route mode, not a real failure). (Matching the
journal of the controller's own single server to requests by time went with that server in
step 6.9.) One reading of each day file (`_day_seen`: a finished day once, today's file only for
its added bytes) serves two answers: `proxy_ports_last_seen` — each port's last successful request,
the board's proof that a route is used — and `embeddings_last_called` — the last call for
/v1/embeddings whatever came of it, 0 for none in 7 days: Routing's unset embeddings slot is
red only then (2026-10-08).
Owns: — (reader only).
Key functions: `agent_proxy_sample`, `summarize_proxy_item`, `proxy_usage_tokens`,
`list_agent_proxy_log_dates`, `load_agent_proxy_logs`, `proxy_daily_stats`, `proxy_ports_last_seen`,
`embeddings_last_called`.

## `proxies/latency.rs`

The caravan's own time per proxy port, read back from the proxy's journal for the route window
(`GET /api/agent-proxy-latency`). Each finished record carries `latency` since 1.3.437
(`rust/crates/proxy/src/clock.rs`); `ProxyLatencyDigest.summary(port, range)` answers the median
and the 90th percentile (nearest rank) of `prepMs`, `connectMs`, `headersMs`, `firstChunkMs` and
`cpuMs`, each with its count and `null` when nothing was measured, and `connReused` as `{n,
reused}` over the provider requests. A day file is read once per process, today's only past the
bytes already read and only up to its last whole line — the proxy may be mid-write; a file that
shrank is read again, a removed one forgotten. Only the samples are kept. Requests from before
1.3.437 have no `latency` and are not counted: they were not measured, and zero would draw a
caravan faster than it is.
Owns: the per-day sample cache, `proxy_latency` (the process's one digest).
Key functions: `ProxyLatencyDigest.summary`.

## `monitoring/`

The local system monitor. `MonitorSampler` (`monitoring/sampler.rs`) — a thread started at the controller's start — collects
one sample per second (`MONITOR_SAMPLE_INTERVAL`): CPU from `/proc/stat` deltas, loadavg, GPU (the
last sample of the machine's scout — `gpu_sample` maps it to the names the charts draw), the proxy
state file and config (recording token history as a side effect), memory, disk/net rates, and the
busiest processes (listed by the scout); `correlate_activity` then groups the proxy's active and recent
requests by route and counts the local and cloud ones in flight. A figure measured between two readings — the processor's share
(`cpu.total`, each core), the disk and network rates — is `null` where the two do not give one: the first sample after a start, a
machine without `/proc` (macOS: its counters are `{}`), a counter that went back; the memory's used share (`usedPct`) is `null`
where its total is not known. Never a made-up 0: the board's Server card drew such a figure as an idle processor, an empty machine
and 0 B/s (issue #137), and now draws a gap with «—» over it. A card's figures (`gpu_sample` → `card_figures`: utilisation, memory,
temperature, power) are `null` where the card did not report them — the scout names its refusals null, and the controller drew them
as 0, an unread card shown idle; `memoryPct` is `null` where the card's memory used part or total is not said, or the total is
nothing, and `correlate_activity` passes all six figures as the sample names them (issue #211). A measured 0 stays 0; the counts of
requests in flight are a measured 0 — the proxy's records say nothing is in flight, not that nobody looked. (Until step 6.9 the sample also
carried the controller's own single server — its connected clients via `ss`, its slots and journal,
its token counters — and `correlate_activity` matched requests to its busy slots and, by time, to
its journal timings, whichever server had served them.) `append_incidents_from_sample` derives incidents (failed / client_disconnected /
upstream_timeout / slow first byte ≥30s / slow request ≥120s, each with a cause) and appends deduped
records to `state/incident-log.jsonl` (30-day retention). The cause follows what answered (`IncidentCause`, `incidents.rs`): a cloud
provider, a model server on a machine, or — when the record names neither — no guess at all; the board's copy answers the same cases
(`contract/incident_cause.json`). A record is kept at its sample's moment, and `/api/system-monitor` says an incident once: in the
first answer whose `newestSample` is as new as it (the board drew one record twice, issue #78). The sample ring is trimmed to the configurable
retention; `state/monitor-history.json` keeps it at a point per ten seconds (`HistoryFile`, `monitoring/history_file.rs`: a point
stands for its seconds, `covers`, and keeps the requests any of them saw), written when the process ends (`persist_now`: a delivery,
a SIGTERM) and once in half an hour against a crash (`HistoryFile::CHECKPOINT_EVERY`); every 10 min until 2026-11-14, an hour of
samples a second, 6.1 MB, each time. On startup the points of the retention are read back, and the stretch between the newest and
the start is a point of its own, `lost` (`restart` after a write on the way out, `crash` after a checkpoint): the board's charts lay
samples out by the time each stands for (`SampleSpan`, `charts.js`) and draw that stretch empty, with its words. Also hosts
the dashboard hardware state (`gpu_state`: the cards its scout last reported, with the reason when
there are none) and on-demand `monitor_snapshot` (taken by the scout: nvidia-smi, or a btop frame
rendered here via `fleet/terminal.rs` with the scout's `top` as the fallback).
Owns: `MonitorMemory` and `IncidentMemory` in `App`, `state/monitor-history.json`, `state/incident-log.jsonl`.
Key functions: `monitor_sampler_loop`, `collect_monitor_sample`, `system_monitor_state` (the
`/api/system-monitor` payload), `correlate_activity`, `append_incidents_from_sample`,
`gpu_state`/`cpu_state`/`memory_state`, `monitor_snapshot`,
`set_monitor_retention`.

## `metrics.rs`

Prometheus text exposition for `GET /metrics` — cheap reads only, no probes: the proxy's
live state file (route activity/queues), today's proxy log (request counters), the topology store
(hosts, cells), the cached `gpu_state()` and models-disk usage. A machine's online gauge uses the
board's own rule (`HostRecord.liveness` over `HOST_REPORT_TTL`), so the two cannot disagree. When sign-in is enabled the
endpoint authenticates with the **fleet token** (`X-Caravan-Token` or `Authorization: Bearer`), so
an external Prometheus can scrape without a browser session.
Owns: —.
Key functions: `build_metrics_text`.

## `proxies/queue_thresholds.rs`

Queue-wait thresholds per proxy port. `QueueThresholds.compute` turns the policy percentages (with
per-route overrides) × each route's `clientTimeoutSeconds` — the operator's wait budget on the port
— into queue-abort / priority-preempt / cloud-fallback seconds, keeps them, and mirrors them into
`agent-proxies.json` as `computedThresholds` (a readable mirror, not the source of truth).
`refresh_forever` recomputes every **6 hours**; `latest()` is the one reader. The proxy goes by none of them since 2026-11-02: the entry has no
preemption and no spill. The budget used to be
synced first from each agent's own OpenClaw config, fetched from OpenClaw config managers on the
client machines; the managers went on 2026-09-24.
Owns: the `QUEUE_THRESHOLDS` object (last result + its lock).
Key functions: `QueueThresholds.compute`, `latest`, `refresh_forever`; `compute_queue_thresholds`
(the callers' name).

## `fleet/scout_poll.rs`

`Rerun` runs work off the request path that may not drop a kick: one run at a time, and a kick during a
run makes one more run after it (1.3.647) — the routers' outputs saved when a report changed a cell, and once
at the controller's start (`RouterOutputs.follow_soon`). `idle(timeout)` waits until no run is in flight.
Until issue #85 (stage 4, 2026-11-15) `ScoutPoller` here pulled the scouts' state when a read of the board
kicked it; the board's watch does that now (`topology/watch.rs`).
Owns: its memory in `App` — the running flag and the one more run.
Key functions: `Rerun.kick`, `Rerun.idle`.

## `topology/watch.rs`

`BoardWatch`: whether a board is being watched — a read of `/api/topology` within `WINDOW` (30 s) — and
the controller's tick, every `board_tick` (5 s, `CARAVAN_BOARD_TICK`). While a board is watched it pulls each scout's
`/api/state` (`FleetReads.refresh_from_scouts`). A read only says a board is watched
(`seen`): until issue #85 each read kicked a pull and saved the outputs, so every open tab made the fleet
report faster, and a read wrote.

The same tick saves the routers' outputs (`RouterOutputs.follow`) when something they are made of has changed since the pass before, watched or
not (`written::Seen`): the settings file was written (`Store::replacements` — the machines, their engines, the builds), the clients' or the pools' file
is another (`Look::number`), or the list of the models is (`ModelList::stamp_of`). Until #769 it did so while a board was watched alone: a look at the
board decided whether the clients' file was written, and an engine that had moved to another port was called at the one before until somebody looked.

It does so too while a model at work has not said what it is (`WrittenOutputs::unsaid`). What a model takes and does (`inputs`, `jobs`, `languages`,
`maxAudioMs`) it says itself, asked as the outputs are assembled (`TopologyServer::cells`). One that is silent then, loads its model or is not well says
nothing, and the outputs are written without it. Its later answer changes nothing the tick looks at, so whoever assembles the outputs — the tick, a person's
change, a group — leaves the mark, and the assembly after its answer takes the mark off. The file is whole meanwhile and nothing is owed: the groups and the
engines' moves go on. Once each model has said what it is the tick asks nobody. The pause before a silent model is asked again is as long as it has been
silent, 5 s at the least and 15 min at the most (`written::Silences`), and a change is followed at once, whatever the pause. A scout older than 2.83.0 holds each
question open until the model answers, five files of it: asked by every tick a model that hangs took all the files the scout may open. A newer one ends a question
with its asker. A clock set back leaves no pause longer than the 15 min, and a silence that then seems to begin later than now begins now.
Owns: the moment of the last read (`App.board_watch`).
Key functions: `BoardWatch.seen`, `watched`, `pass`.

## `topology/version.rs`, `topology/changes.rs`

`BoardVersion` is the board's version: this run's epoch (its start to the microsecond, and the process)
and a count of the different pictures it answered — the same while the picture says the same, its moment
aside, and the read's weak `ETag`, so `If-None-Match` gets a 304 (issue #85, stage 3). It keeps the item
sums of the last 16 pictures (`KEPT`): a read that names one of them in `since` is answered with what
changed since (`changes`, stage 4), any other version with the whole picture. `PictureItems` reads a
picture by its items — each machine without its cells, each cell of a machine (by `cellId`; a machine's
cells are one item when one of them has none), each scout's report and each other part of the answer —,
sums each, and answers the items that changed, the parts that went and the order of what there is; the
page lays them over its copy in one place (`TopologyMerge`, static/js/topology-merge.js).
Owns: the epoch, the count and the kept sums (`App.board_version`).
Key functions: `BoardVersion.of`, `changes`, `tag`, `asked`; `PictureItems.sums`, `whole`, `changes`.

## `cloud/oauth.rs`, `cloud/oauth/device.rs`

Signing a cloud account in and out. A ChatGPT subscription signs in by a one-time code
(`DeviceLogin`, OpenAI's device authorization for the Codex app — `codex login --device-auth`):
`start_device_login` asks OpenAI for a code, the board shows OpenAI's page and the code, the
operator enters it on any computer, and the login's thread asks OpenAI every `interval` seconds
(403 = not entered yet) until it gets the authorization code with its PKCE verifier, trades it at
the account's token URL with the device redirect, and ends with `_finish_login` (tokens stored with
the email from the id_token, and the account's model list fetched — the next thing a row of a pool asks
for is a model) — unless its account was deleted meanwhile. Nothing returns to localhost, so a controller on a NAS or in a container finishes it by
itself. Which accounts have it is `cloud.device_login_spec` (by accountType). The device paths need
a named User-Agent: Cloudflare in front of auth.openai.com refuses urllib's own. A failed step says
its reason through `LoginFailure` — the HTTP status and the protocol's error word, never the
provider's free text, which can quote the code.

The other way, a return to `http://localhost:1455`, is gone since 1.3.455: it finished only in a
browser on the controller's own machine, which a NAS or a container does not have.

One login per account at a time: a new start ends the pending one, and so does deleting the
account. `oauth_login_status` is what the board polls; a login it does not hold is `unknown`.
`EndedLogins` keeps, for 30 minutes, why a login ended without a login — `replaced` by a newer start
or `removed` with its account — so a window still waiting on that code says so instead of waiting
15 minutes. A login that already ended on its own keeps its own answer. `refresh_oauth_token`
renews through the credential vault's per-account lock; `cloud_api` calls it before authenticated
requests.

`SignOut` ends a deleted account's sign-in at the provider — the request `codex logout` sends: the
refresh token with the client it was issued to (`token_type_hint: refresh_token`), or the access
token when there is none, POSTed as JSON to the plan's `revokeUrl` (`https://auth.openai.com/oauth/revoke`),
10 s at most. Only the account's own tokens, as the vault removed them, and only to its plan's
address: a test alias signs in through its original and a pool has none of its own. The account is
deleted first either way; a provider that refuses or does not answer is reported as `{ok: false, error}`.
Owns: `_oauth_sessions` + `_oauth_lock`, `ENDED`; one thread per sign-in by code.
Key names: `DeviceLogin`, `SignOut`, `EndedLogins`, `start_device_login`, `oauth_login_status`,
`end_pending_logins`, `refresh_oauth_token`.

## `cloud/api.rs`, `cloud/subscription.rs`, `cloud/reports.rs`, `cloud/spend.rs`, `cloud/upstream_errors.rs`, `cloud/usage_stats.rs`

Live calls against the provider APIs. `test_account_key` probes the preset test path (401/403 =
rejected; 404/405 counts as validated); `set_account_key` stores a key only after it passes, through
`CredentialVault.put_api_key` under the lock a renewed token is written under (a read and a write-back of the
whole file here put a spent refresh token back when the proxy renewed in between — until 2026-10-07).
`fetch_account_models` handles OpenAI- and Ollama-shaped listings with an OAuth pre-refresh;
`fetch_subscription_models`/`fetch_subscription_usage` talk to the ChatGPT backend for subscription
accounts (each limit carries `windowSeconds`, the length a step's switch level is keyed by). Both model fetchers
narrow an entry through `_catalogue_entry`: id, name, and `contextLength` only when the provider names
a window (`declared_window`) — the subscription's `context_window`, not its `max_context_window`. A
pool's window, when it takes the providers' figure, is the smallest one its enabled steps' models
name, and none when one names none (`CloudPools.window`, rust/crates/rules/src/cloud_pools.rs). `fetch_account_costs` and `fetch_openrouter_limits` read spend/credit endpoints.
`check_account_models` reads the account's list into the catalogue at once (`POST /api/cloud-accounts/check-models`, which no
page asks since #787), with how many chat models it has (`ChatModels`, `cloud/catalog.rs`) and how many it left out —
nothing else follows from a list: no model is created, shown or removed by it.
`annotate_cloud_topology` marks the pools' steps whose model the provider no longer lists (`unlisted`,
only when a fetched list exists — no list, no verdict) and the accounts' `modelsCheckedAt`, and kicks
stale lists' refreshes. `CloudLeg` reads which account and which model a finished cloud request went
to: the record names the step's account and the model sent; an older record names the account and
the client's model, and the pool the model block became knows the model; a pool's own refusal that
names no account went to none (until 2026-10-11 the pool's first step took it as its own request).
`cloud_spend_summary` (the 30 days per account and model) and `cloud_upstream_errors` (24 h of
refused or failed requests per account, the caravan's own refusals as their own rows) read through it.
`cloud_spend_summary` prices a request by `ModelPrices` (common/model_prices.rs: the operator's own
price, else the LiteLLM table, else none — `known` False, adds 0 and is COUNTED as `unpriced`): the same rule as
`usage_stats`, where it used to be the table alone. Since 1.3.585 both price the cache too: the journal row's `usage` holds `prompt` (ALL the
input, the cached and the written parts in it — OpenAI's meaning), `completion`, and, where the answer had them, `cacheRead` and `cacheWrite`;
`ModelPrices.cost(model, prompt, completion, cache_read, cache_write)` prices the plain rest of the prompt at the input price, what was read at the
cache-read price and what was written at the cache-write price — the table's own (`cacheReadPer1M`, `cacheWritePer1M`), or the row's input price
where it names none (the operator's own row never does). A count above its prompt is cut to it. An account the operator gave a credit
(common/account_credit.rs: `credit` `{amountUsd, asOf}` on the account, from `creditUsd` of
`/api/cloud-accounts/save`; the provider tells no balance) also gets `sinceCredit` — what went through the caravan from the
moment the figure was typed, read back as far as that takes (`partial` when the proxy's logs, kept
`LOG_RETENTION_DAYS`, do not reach so far) — and always has a row, even with no traffic, so "nothing spent" is an answer
of the reading (named for the figure it counts from) and not the absence of one.
`usage_stats` is the statistics panel: a single pass over the last N days of proxy event logs'
`finished` events — cloud requests priced from LiteLLM pricing (manual `apiPricing` overrides win),
local requests counted in tokens plus a "would have cost" estimate from `localPricing` — aggregated
per account, model, and day; capped by log retention.
Owns: — (reads proxy logs, writes secrets via `cloud/data.rs`).
Key functions: `test_account_key`, `set_account_key`, `fetch_account_models`,
`fetch_subscription_models`, `fetch_subscription_usage`, `fetch_account_costs`,
`fetch_openrouter_limits`, `check_account_models`, `annotate_cloud_topology`, `CloudLeg`,
`cloud_spend_summary`, `cloud_upstream_errors`, `usage_stats`.

## `cloud/pools.rs`, `cloud/pool_edits.rs`, `cloud/pool_edits/accounts.rs`, `cloud/pool_state.rs`

`PoolDesk` — the pools on the controller's files (the operator, 2026-10-10): a pool is what an
agent's cable goes to, an ordered chain of steps, each one account with ONE model and its own switch
levels (`CloudPools`, rust/crates/rules/src/cloud_pools.rs, read the same way by the proxy). The proxy
chooses the step per request (rust/crates/proxy/src/pool_steps/mod.rs); this desk never routes. `create(name,
account, model)` makes a pool with its first step (its id from its name, the model's name by
default). A pool's name is the model id a consumer of the entry calls it by
(rust/crates/rules/src/entry_models.rs), so no two pools share a name, compared without case: a name the
operator gave that another pool carries is refused (409) — on `create` and on a rename by
`save_pool` — and the default name gets a number instead (`gpt-6-sol 2`); `add_step` puts a step at the end — the same account may stand twice; `remove_step`;
`save_pool` takes the pool as the board edits it — name, the window (`contextLength`,
`contextAuto`), the steps in their new order with their switches, levels and models (no hand pick:
the pool goes by its order, the operator 2026-10-11) — and refuses a step the pool does not have (a new one comes by `add_step`) and a list that leaves
out a step it has (400 with the step's name; until #762 such a step left the pool without a word). `save_pool`, `connect_row` and `remove_step` take the
version of the pool the page drew, `order` the order it drew (`### How the pools' file is written`); `set_level` sets
one window's level of one step, `stop` or `switch` (`LEVELS`; 0 lifts it; only a subscription's step
takes one — elsewhere it would be a setting that does nothing). The switch is kept at or above the
stop (`CloudPools.levels`): a stop raised past it takes it along. A subscription's new step starts with
10% of each window as both (`UsageReserve.NEW_STEP`). `delete(pool_id)` removes the pool and clears client exclusions for its id.
`remove_account` takes an account's steps out of every pool. `state()` is every pool as the board draws it: each
step with the levels its subscription has reached now — the proxy's last reading, judged by the rule
the proxy enforces (`stopReached`, `switchReached`) — the client references (`inUse`) and the levels' ceiling; `runtime()` is the proxy's word on each pool while the proxy is
alive to say it, and `next` in it is which row of each takes the next request (`NextRow`, rust/crates/admin/src/cloud/next_row.rs, #754). `migrate()` rewrites a file of the old form once (stamped `pools-of-steps-2026-10`):
an exposed model block or one a client still names becomes a pool with the block's id. Its rows are the members of the subscription pool it belonged to, or its
one account, each with the block's model and the account's reserve as its levels; the other blocks
were copies of a provider's list and go. `clone_test` keeps the legacy routing-test aliases.

In Routing (1.3.503): `create` also takes its first row as a row takes it (`target`: an account's
model or a local output — a model carried onto the Pools column), named after `name_after`, the board's
word for the model, else the model id. A pool still under the board's name ("Pool", "Pool 2"…,
`default_named`) whose first cable `add_row` or `connect_row` draws takes that word as its name
(`_named_after`; " 2" when taken): a pool's name is what its clients call, so only a pool no row of
which was cabled before is renamed, and a name the operator typed never is. `order(ids)` is the pools'
order a carried card leaves, refused 409 unless `ids` names every pool once, and where `was`, the order the page drew, is not the order there is. `arrange()` — "⇅ Arrange"
— puts each account's added models in the order the pools' rows name them (`AddedModels.put_first`), the pools in the
operator's order, then the rest (until 1.3.675 the pools went in the order the clients' sets named them).

What a key's model does (1.3.631): `set_jobs(account, model, jobs)` keeps the operator's word
(`AccountModelJobs`, rust/crates/rules/src/cloud_models.rs, under `modelJobs`) — the jobs a provider
serves behind a key (`OFFERED`: `llm`, `embed`, `asr`, `speech-translate`, `tts`); an empty list takes
it back. A subscription's, an Anthropic key's and a DeepSeek key's models take no word (`ModelKind.fixed`: their type
says it), a word not offered is refused, and neither touches the file. `model_jobs()` is what Routing's
strip draws (`offered`, `set`, `fixed` by account), `said_jobs()` the store the board reads its pools'
kinds with (`annotate_pool_kinds`), by the rule the entry reads them (`cloud_auth.load_pool_kind`);
`remove_account` forgets an account's words with its levels.
Owns: nothing in memory; the pools live in `cloud-providers.json`.
Key names: `PoolDesk` (`create`, `add_step`, `add_row`, `connect_row`, `remove_step`, `save_pool`, `set_level`,
`set_jobs`, `model_jobs`, `said_jobs`, `order`, `arrange`, `default_named`, `delete`, `remove_account`, `state`,
`runtime`, `migrate`, `clone_test`).

## `cloud/refs.rs`

`CloudModelRefs` reads direct references (`providerId`) and cloud fallbacks (`cloudFallbackProviderId`)
from one snapshot of the client list. `GET /api/pools/refs` returns these as `refs.routes` and
`refs.fallbacks`. Its separate `clients` list names the clients that can call the pool through the entry.
The board uses those names in the delete confirmation. `POST /api/pools/delete` takes the pool id.
`PoolDesk::delete` clears exclusions for that id before removing the pool, so a new pool with the same
name starts with no inherited exclusions. Accounts stay connected.

## `cloud/pool_ports.rs`

A pool's own ports are gone (the owner, 2026-10-12: every client comes in through one address with its
own key). Such a port was a route of kind `service`, open without a key, straight into one pool; its
"+ port" button went with the main board's pools column in 1.3.486. `PoolPortsRetired().migrate()`
runs among the start-up steps on the proxy's document, before the proxy starts (`startup.rs`, `proxy_migrations`): it takes every such route out of
`agent-proxies.json` and answers `[{port, label, pool}]` for the log line, or None when there was none
(nothing is written then). The controller refuses the kind on a save (`router_dsl`, 400 — an old tab
cannot bring one back) and passes it by on a reading; the proxy reads no route of that kind
(`rust/crates/rules/src/route.rs`).
Owns: —.
Key names: `PoolPortsRetired`.

## `cloud/catalog.rs`

Provider model-catalog cache + upstream endpoint health, one small state file
(`state/model-catalog.json`). Three jobs: (1) per-account
model lists with a 10-minute TTL refreshed by a background thread whenever the board reads the
topology (`kick_refresh` + a guarded fetcher) — what Routing's Models column offers (`GET
/api/cloud-accounts/catalogue`, chat models first by `ChatModels`) and what a step's model is checked
against: a step whose model fell out of the list paints "unlisted"; (2) a circuit breaker around
every provider endpoint (`guarded_call(key, fn)`: 3 consecutive failures of the PROVIDER open the breaker with
exponential 6 h→48 h backoff; a failure of the road to it — no route, no name, a refused or timed-out
connection, `is_network_failure`, 1.3.584 — is shown (the count and the error in the panel) but does not count and never blocks,
and the next success clears it: on 2026-10-18 twenty minutes of "Network is unreachable" turned the Anthropic model list off
for six hours, after the network was back. The two counts are kept apart (`failCount` for the card, `hardFails` for the breaker);
`endpoints_report` feeds the "API issues" panel and
`retry_endpoint` the panel's retry button — 401/403 on spend/limit endpoints stay soft); (3) the
codex `client_version`: `CARAVAN_CODEX_CLIENT_VERSION` env verbatim, else
max(npm `@openai/codex` latest cached 24 h, floor 0.160.0) — the floor matters because npm lags
behind the version gate newer subscription models require. A read of the board says the version as it is kept
(`known_client_version`) and has a copy a day old asked again in a thread: until #654 the read itself waited for npm, 8 s for each of
its addresses, and a silent network held every board. A call to the subscription waits for npm (`codex_client_version`).
Owns: `state/model-catalog.json`, the refresh thread, breaker state.
Key functions: `guarded_call`, `record_ok`/`record_fail`, `endpoint_blocked`, `endpoints_report`,
`retry_endpoint`, `codex_client_version`, `known_client_version`, `cached_model_ids`, `store_models`,
`models_stale`, `kick_refresh`.

## `cloud/pricing.rs`

The LiteLLM model-pricing table (`model_prices_and_context_window.json` from GitHub raw), reduced to
`{model: {inputPer1M, outputPer1M, provider[, cacheReadPer1M, cacheWritePer1M]}}` and cached on disk for 24h at
`logs/model-pricing-cache.json`. The cache prices are the table's `cache_read_input_token_cost` and `cache_creation_input_token_cost` (1.3.585); a row
that names none has none, and a price that is text, negative or a boolean is no price. The file says its `shape` (`PRICING_SHAPE`, 2): a file of any
other shape is refetched even inside its day, because a table of the older shape would price every cached token as a plain one. When the fetch fails
the old table is returned (an old price is better than none — no price reads as a spend of nothing), and `{}` only where there is none — pricing is a
non-critical feature.
Owns: the pricing cache file.
Key functions: `fetch_model_pricing`, `per_million`.

## `fleet/remote_cells.rs`

Remote-node probes and the in-memory telemetry rings behind topology cards. Probes, each behind its
own `TtlCache` and each through the cell's machine's scout (`cell_doorway.rs`, since 2026-11-08 — a cell listens on its
machine's loopback): `llama_health` (ok / loading — llama.cpp
answers 503 while loading into VRAM — / down, 3s), `llama_modalities` (`/props`, the
authoritative vision/audio source, 300s), and `command_cell_health` (HEALTH_PATH JSON with
download/load progress bytes, or, when unset, whether its port listens as its scout sees it on the loopback — `listening`
of its report; `unknown` when the scout could not read its listeners), and `cell_about` (what a cell
this controller holds no settings for says it is: engine, model, kinds — and since 1.3.502 its
`langs`, `maxAudioMs` and `targetLang`, which the entry tells its clients of an ear, 30s). What a cell says it is stands that long, "none" among it, for the
process that said it; that it did not answer, loads its model or fails at the page (a 5xx, 501 aside), stands 3 s (`CellAnswer`): remembered as
«says none», one question it was silent to hid its `inputs` for a minute (issue #769). `llama_health` and `command_cell_health`
ask a build where its start told the machine that it says it is ready (`EngineIds::health_path`, issue #755): at the address of its engine ID's own
line, else at its runner's. A 401 or 403 on a health path is
`broken` — "the cell refuses the caravan": a server started with a key of its own, which the
proxy's requests meet as well — not the `ok` any answer below 500 used to be (2026-09-26). A 503 that says «Loading model» is
`loading`, not `broken`: llama.cpp's server, and InferSSD's fork of it, listens before it loads its model and answers so meanwhile, and
every InferSSD start read «does not answer» for those seconds (issue #141). One rule for it, `rules::LoadingModel`, which the proxy
waits on too; a 503 with other words, or none, is still a server that does not answer. The history rings —
`gpu` (mem/util/power per `node:gpuIndex`) and `tps` (prompt/gen t/s per `node:cell`) — take one sample a scout report, at
that report's moment, on the controller's own tick (`sample_reports`, every `HISTORY_TICK`, 2 s): a read of the board takes
none. Until issue #85 (2026-11-14) every topology build appended a sample — each open tab made the histories run faster, and a
read changed what the next one said. The tick also drops what is older than 600 s, so a machine gone quiet keeps no samples
standing; 300 rows kept / 150 shown (`gpu_history`, `tps_history`). A cell none of whose samples measured a speed has no
`tpsHistory` on the board at all (the stopped cells sent 150 rows of nulls), and the processor's ring went: nothing drew it. A cell that says it answers no
request (`requestsProcessing` 0 on its entry) records zeros in `_tps_history`, not the rates its scout keeps while it is idle (`TokenRates`, 1.3.590):
a cell that says no count is recorded as it reports.
Owns: the three probe caches, the two history rings and what report each machine's were last taken from. (The TCP probe of a cell's port from here,
`probe_port`, and the "closed long enough to say so" memory behind `reachable`, `port_answers.rs`, went 2026-11-08 with the
direct way.)
Key functions: `llama_health`, `command_cell_health`, `llama_modalities`, `cell_about`, the `_record_*_history` feeders used by
topology.

## `fleet/cell_assets.rs`

The cell servers themselves — the launchers and HTTP servers a command cell runs (moonshine,
whisper, tts). `cells/` in this repo is their one home, and this module is how they reach every
host: `CellAssets::manifest` hashes them and `CellAssets::bytes` serves one, and a scout writes what a
runner needs into its `$HOME` before the cell starts (`rust/crates/scout/src/starts/assets.rs`), so one
command string works everywhere. The controller runs no cell, so it keeps no copy of its own there.
The served set is an explicit allowlist (`CELL_ASSETS`, `RUNNER_ASSETS`) rather than a directory
listing, because these endpoints hand files to the whole fleet and a stray file dropped into
`cells/` must not become fleet-readable by accident. On the scout writes go through temp+replace, and a
failure never blocks a start: an out-of-date cell beats no cell.
Before this, each host obtained these files independently — clients from their caravan-scout clone,
the controller from somebody copying one in by hand — and the copies drifted for months with no
error anywhere.

`engine_cell_server.py` (2026-09-25) is the cell whose model runs inside an engine next to it —
Ollama or LM Studio, listening on 127.0.0.1 only. The cell is the way in: it binds the cell's port,
forwards what it is sent to the engine with the cell's model named in every request (a caller need
not know what the engine calls it, and `/v1/models` lists only that model), and streams a reply
through as it arrives. Starting it loads the model and holds it (Ollama: keep_alive -1, set again
after each request on an OpenAI-style path, which resets Ollama's timer; LM Studio: the REST load,
which has no idle limit); stopping unloads it. `/health` asks the engine every 5 s whether the model
is still there and reports an error with the reason when it is not; while the cell waits for the
engine (up to 90 s — the machine may be bringing both up) it says what it waits on. Standard
library only; `run_engine.sh` only starts it, and exists because a scout brings a cell's files into
$HOME by the `run_<name>.sh` its command names — a bare `python3 …server.py` would name none, and
the server would never reach the machine. Runners `ollama` and `lmstudio` get the launcher,
`cell_base.py` and this.

The voice models — the ones that ANSWER IN A VOICE (1.3.551 as custom commands with presets; 1.3.553 as runners) —
have their own tabs. Their packages declare the command in `[start]` and `PackageRunner` builds the launch line (#399).
`lfm-audio` carries `run_lfm_audio.sh`, `cell_base.py` and `lfm_audio_server.py`, the one cell server of the five: the
HTTP front of LFM2.5-Audio. The groups of `personaplex`, `lfm-audio` and `qwen3-omni` are their packages' (`[assets]`, #229): the
launcher and the server lie in `engines/<id>/`, and `cell_base.py`, `engine_home.sh` stay in `cells/`, named by the package; the
packages `step-audio2` and `qwen3-tts` keep no file of their own, and their cells take the group of `qwen3-omni` by the launcher
their line names. The others are the launcher alone: NVIDIA's `moshi.server`, `vllm serve --omni` (one launcher
under both vLLM-Omni runners, each with its recipe) and `llama-omni-server` (built by its package's install) serve themselves. A
scout asks the manifest which group the cell's runner names and fetches it, so a new voice server needs no scout release;
`group_for_command` reads the launcher out of a command and still serves a custom command that names one of these
launchers (the cells made from the 1.3.551 presets). The board's ⇪ stale-source check (`cell_source_state`) compares the
cell's stamp with the group of ITS launcher, not with the runner id `custom`, which stands for the TTS server alone; a cell
that serves itself reports no stamp, and its state is "unknown", never "stale". A launcher whose engine has no package yet
installs it into a folder of its own at the first start and writes a completion marker only when the install is DONE: a start
that stopped halfway is finished by the next one; the launcher of an engine with a package installs nothing and runs on the
version the scout installed (docs/engine-packages.md). `scripts/test_voice_launchers.py` runs the four launchers against stand-in `uv`, `git`,
`cmake` and `python`; `contract/runner_lines.json` and `contract/runner_cards.json` hold the runners (the line a start runs, what
the board's cards are told). How a server is added:
[adding-a-runner.md](adding-a-runner.md).
Owns: `cells/` and what `/api/cell-assets` exposes.
Key names: `CellAssets` (`manifest`, `bytes`, `server_stamp`, `source_state`, `group_for_command`).

## `fleet/server_cells.rs`, `fleet/server_cells/kept.rs`

Server slot/cell bookkeeping — pure data layer; the start/stop actions live in `fleet/cell_ops.rs`. Slots
are persistent `"hostId:port"` records in `topology_store()["serverSlots"]` so a proxy cable stays
attached while a server is stopped or its model changes. Port allocation starts at the configured base (default 22001; `CARAVAN_CELL_BASE_PORT`) and
collisions raise 409. `upsert_server_slot` deliberately keeps empty-string config values (an empty
field is a *removed* flag — dropping it would make the edit form re-inherit the controller default),
and keeps a ≤10-entry command history for command cells (one-click revert). A cell of the
controller's own host id is refused (`refuse_controller_host`, `CONTROLLER_RUNS_NO_CELLS`): since
step 6.8 the controller's machine runs its cells through its scout. A reserve that names an engine
(`{hostId, engine, model}`) is a cell in that engine: `reserve_server_cell` checks its plan
(`fleet/engine_cells.rs`) before it takes a port, and the slot is born configured.
Owns: the `serverSlots` records inside admin state.
Key functions: `server_slot_key`, `next_server_cell_port`, `used_server_cell_ports`,
`assert_server_cell_port_available`, `upsert_server_slot`, `reserve_server_cell`,
`move_server_cell`, `delete_server_slot`, `refuse_controller_host`, `reassign_server_slot_port`
(fleet-wide free check). A pool row follows the machine's model across a change of port.
Moving all its assemblies to another machine moves the row to the new output. If a copy stays, so does the row.

`KeptCells` (1.3.504, `fleet/server_cells/kept.rs`) makes a slot of each cell a scout keeps that the controller lacks. A stopped cell
is drawn from its slot alone — the scout drops a stopped cell from its report — and a controller that
did not start a cell had none: on 2026-10-12 the controller moved to the NAS had no slot of a machine's
cells, and each went off the board as it was stopped, with its switch and Routing's cable to it.
The scout reports the start request it keeps for each autostart cell (`autostartRequests`, scout
2.26); `adopt(host, requests)` — run on every report, the heartbeat's and the pull's
(`record_host_report`) — makes a slot from each it lacks, the settings whole (an empty value too), the
model and the cache switch, marked `adoptedFrom: "scout"`. A build goes into the request with its engine ID and its values by alias ID
(`ScoutStart::payload`), and the scout reports them back (`Autostart::requests`, 2.75.0): the slot is the build's own, its window of 16384 and not
the 8192 its fields would make again, on the engine ID it was put on (the reader's Important 4 on !1149). A request of before says
neither, and the slot is read by its fields on its engine's first ID, as before. A slot that exists is never touched. Each request
is taken on its own (the reader's B on !1149): one this controller cannot take — an engine ID it has no row for, a value of an alias
it does not have — stops no other. Its cell waits with the reason, `adoptRefused` (`KeptCells::REFUSED`: `{reason, at, request}`, the
request as the scout sent it), and no field, ID or value of the request is read into it: no first engine ID, no alias left out, no
move onto the fields. A start of it is refused by the reason (`CellOps::start_body`: 409 to a start from the board, `refused: true`
to its scout's question), so its scout keeps the request and starts nothing in its place. The request is tried again at each report, and the
cell is made once it can be; the same reason and request write nothing again. Settings saved for the cell take the reason away.
Settings beside a reason are the cell's record all the same (`KeptCells::waits`): the release before, which knows no `adoptRefused`,
saves them and leaves the reason there, and no report takes such a record again, nor does the reason refuse its start. The log names
the cell and the reason. A record that waits is its machine's, the one whose scout keeps its request (its `hostId`; the review's finding
3 on !1149): another machine's report of the same cell neither takes it nor writes over it, and the log names both machines — said
by the report that makes the claim, the one whose machine's record before did not list the cell among those its scout starts
(`KeptCells::claim`), not by each report after it: a machine reports every minute. The answer to its machine's report says the cell,
`startRefused` in the words its start hears (`MachineCells::of`, finding 2), so that its scout holds the refusal while the
controller is silent. The scout keeps the first 500 cells of the list (`KnownCells::MAX`, a bounded `state.json`), and marks a longer
list as cut: a cell past the cut has no last word there, and is not started while the controller is silent either (the review's I2 on
!1149). The cells of its machine do not move while it waits (`move_host_cells`: 409, each such cell named with its
reason), and no on-demand group takes it (`GroupRules::admit_for`, finding 4). A port
another slot holds, or one no cell may take (the controller's own, an excluded one), makes none — it
would point one cell's cables at another server — and the log says so. `KEPT_CELLS` is the reports'
instance.

`AssemblyRuns` (issue #158, `fleet/server_cells/runs.rs`) keeps in each slot when its last run ended, as the machine's reports say it:
`FleetReads::record` hands it the record before and the report, and a run the report no longer names running or on its way —
a stop from the board, a crash, a start that failed, a machine that went down — ended. The slot's `runs` says what was last heard:
`state` running, stopped (with `stoppedAt`, this controller's clock at that report) or lost (it ended while the machine was not
heard steadily, `HostRecord::liveness`, or while the controller did not run: no moment is made up for it); `since` marks a slot made
here (`upsert_slot`), whose runs were all this controller's to hear, and a slot adopted from a scout has none. A parked row of the
topology says its last run by the record of runs (`LastStops`, below), and by the slot where that record knows no run of it, or does not
know the moment of a later stop of the slot, which is then the last one and has no `from`:
`lastStop` is `known` with `at` and `from`, `never`, or `unknown`; so says the row of an assembly whose start failed or whose process died
(issue #737). The slot reckons no end of a process itself: `stoppedAt` is the end the record of runs says. Its own is the end of a start that
came to no process, which the switch of an on-demand card goes by. A run heard to begin (running or on its way, not failed) also
erases the slot's last refusal of a start (`StartRefusal::erase`, issue #346): one place for every start, the machine's own watchdog's too.

`AssemblyRuns` also reads from the machine's word whether it starts a fallen run again by itself (`owed`, issue #772). It does while it says which
start it owes (`crash.retryTry`), and while its watchdog, which looks every 2 s, has not looked at the fall yet (`just_fell`: `crashed`, and neither
`retryTry` nor `gaveUp`). A start that came to no process crashed nowhere, and nobody owes it another. The groups wait for that start (`on_demand/hands.rs`),
and the cell's row says the moment before the watchdog's look as `justFell`: Routing says then that the model comes up, not that nobody starts it.
The cause of the fall stays in `crash.reason`. If the next start fails before it makes a process, `crash.startFailed` says why separately.
The controller keeps the first cause for the group and hides both messages from read-only accounts (#772).

## `fleet/machine_runs.rs`, `domain/machine_runs.rs`, `domain/run_record.rs`, `domain/run_lines.rs`, `store/run_journal.rs`, `store/json_lines.rs`

Which assembly ran when and on which card (issue #737): the strip of the last day under the cards of an on-demand group, the last run in the row of an
assembly, and the start a running one counts from. All three read one record, so they cannot say two things of one run.

- **The memory is the owner** (`domain/run_record.rs` `RunRecord`, held by `App.journal.runs`). `FleetReads::record` hands each current report to `MachineRuns::follow`. For five seconds after a report arrives, the controller ignores
  older reports from that machine (#772). This covers a heartbeat still in flight after a stop. The comparison uses the scout's own timestamps.
  Equal or missing timestamps preserve arrival order. After five seconds the controller accepts a machine's clock set back. A report kept in the time ahead
  says that the controller's own clock was set back, and then nothing is late.
  Stops and model changes wait for the report, so the controller processes it without waiting for a disk write.
- **Two locks, never one under the other.** What the document says beside a report — the names and the cards of its cells, the deaths noted at the machine's last
  report — is copied out of it first and it is let go; the record takes the report under its own lock; then the document takes the report with what the record
  made of it (`Followed`). Whatever reads both reads them one after the other too.
  `MachineRuns::day` (`GET /api/machine-runs`), `runsRevision` and the rows of the topology (`LastStops`) read the memory too.
- **A run is a process** (`domain/machine_runs.rs` `RunReport::changes`): a cell, the number of its process, its start. Another number is another run, however
  close the two starts; the same number with a start after the last report is another too. The same number that says it began before that report is the
  process that was there, whether or not anybody was silent between the two, and the run keeps the start it was first heard with. A scout that says no number
  is told by the start, within the two seconds two reports may differ by; one that says neither, by the cell alone. Files copied before a start are no run.
- **A late report begins no run** (issue #781). A scout waits for a model that hangs before it reports, and every start its report is reckoned to is later by as
  much. `HostReport::steady` holds a start to the one the report before said, before the record hears it: of one process by its number while the two are less
  than a minute apart, of one with no number within the two seconds.
- **A death is counted once.** The scout says that a process is gone at once, and counts its death (`crash.count`) at its watchdog's next pass. The run that ended
  between the two keeps the count it was gone with (`End::uncounted`), and the next larger count has it, as long as every report since names the cell fallen:
  somebody who stops or starts it by hand has the scout count anew. Deaths beyond that are of starts that began and died between two reports: runs with no
  known start (`from` null).
- **Its end** is the report that no longer names it, and no later than the start of the next process of its cell or its card. After a silence longer than a
  report speaks (`HOST_REPORT_TTL`, 180 s) it ended somewhere in the silence: at the last report before, for the strip, and at no moment for the row. The silence
  is a line of its own with its owner: the machine's, or the controller's while it has not listened for as long as a report speaks.
- **The name and the cards** are asked once, as the run begins: its settings may be changed or deleted by its end. The cards are the ones the machine finds the
  process on, all of them, and the ones its settings name until it does. A run of a cell its scout had before this controller kept a record of it
  (`KeptCells::adopt_after`) is called by its model's file, and by the record from the first report after there is one. Until then the answer says `kept` false: of a
  command that only starts, a machine says the first letters of its line there. They are its name whole. Out of a report and out of the
  journal alike the secrets among them are hidden (`ShownLine::model`), and a viewer is told no name of such a run (`ViewerSight`).
- **The journal** is the copy of that memory for the next controller: `state/assembly-runs.jsonl` (`CARAVAN_RUN_JOURNAL`, 0600), one JSON object a line
  (`RunLine`). A line of a run says all that is known of it under its number — as it begins, as its machine finds it on another card, as it ends —, and the last of
  them holds: what goes on goes on after a restart with its name, its start and its cards, and nothing of it is asked of the settings anew. The other kinds are
  a silence; the moment the record begins; when each machine was last heard: at the start, on the way out and every ten minutes, for without it a run that ended
  while no controller ran would have no end; and the last word of a controller that ends (`left`): whatever it heard is in the lines above.
- **One thread has the file** (`run-journal`, `fleet/listening.rs`; `RunJournal::pass`). It reads it once, as the controller starts, and writes every second what was said
  since. A report heard before the file is read is followed at once, and again over what the file says once it is: a run that is in both is one, under the number
  it had. Until then the answer says `failed`, and a stopped assembly says the word of its slot.
- **On the way out** what waits goes to the file with the last word after it. Reports are taken while the disk writes; one that came meanwhile goes there the same way,
  with another last word, until a write in which none came. From then on a report is refused with 503: the next controller asks every machine as it starts
  (`Listening::begin`). All of that waits for the disk no longer than 3 s; the container gives the whole way out 10 s (Docker's own patience,
  `deploy/nas/compose.yaml` sets no other). The document is saved before it, and once more after it where a report came meanwhile (`Leaving::save`): the next
  controller counts the deaths of a cell from what the document says of them.
- **What nobody heard is said.** The last word says that all its controller heard is above it. It says nothing of what the machines did after it, so the next controller
  believes it only where the time nobody listened to them is known to be under 3 s (`Known::BELIEVED`). The one who knows is the release before: it hands the next
  one, with the sockets, how long its way out took (`wayOutMs` in `CARAVAN_HAND_OVER`, `Leaving::took`), from before it wrote the settings to its `exec`, and the next
  one adds what it did before it listened (`Listening::begin`). Both count by the clock that only goes forward: the time of day may be put back. What the system
  takes to load the program is in neither. A controller whose own last word is not in the file hands no length: what stands at its end may be the word of the one
  before it.
  In every other case the word does not hold: the container was started again, by hand or by itself, the program was killed, the power went, the disk took longer
  than 3 s, or the release before says no such thing, as after a rollback. Then the first report of each machine has a silence before it, from the machine's last
  word in the file and however short, and a run it no longer names ended at a moment nobody knows (`RunRecord::misses`). The mark stays on the machine until a
  report later than that word: an earlier one is of a clock put back, and nothing can be drawn before it. A machine that was silent through the whole of a
  controller's time is named in its last word: that one vouches for itself alone. The log says which of the two it was, once, as the file is read:
  `run journal: nobody listened to the machines for 840 ms: the last word of the controller before is believed (believed under 3000 ms)`.
- **Neither grows without end.** The memory holds the newest 5000 runs that ended and silences, the runs that go on, and the last run of each of the 1000 assemblies
  that ran last. Lines are added at the end of the file while it holds no more than 5500 in all; then it is written anew from the memory. So it is after a write
  that failed, for a piece of a line may have been left, and when more than 1000 lines wait for a disk that refuses. Nothing is lost by that: the memory has them
  all. A file written anew holds what the memory holds and no more: 5000 lines, the last runs older than those, 1000 at the most, the runs that go on and three
  marks. A file that cannot be written anew takes no line past 5500. A disk that refused is asked again after a minute.
- **`since`** is where the record is whole from: its beginning; the oldest run left once older ones went; or the line after one that does not read, and it stays
  there when the file is written anew: its lines stand in the order they were said, the runs that go on among them, so the line after a damaged one is never of an
  earlier time. Before that moment the strip says «no data», never «nobody ran». A torn last line moves nothing: the power went as it was
  written, and the next report says again what it said.
- **`runsRevision`** of a machine in `GET /api/topology` is the `revision` of that answer. It changes when a run begins or ends, when the cards of one are found,
  after a silence, when an assembly of the machine is called otherwise and once the journal is read; never by the clock. A page asks for the day again only then.
- **A rollback.** A release from before the journal keeps its stops in the slots and hands no length. So the time it ran is a silence on every machine, whatever it
  heard. The next one that reads the journal may find a stop in a slot later than all the file knows of its machine (`RunRecord::stopped_since`): the run that went on
  ended then. The row of an assembly takes the later of the two stops, its slot's and the record's, at every reading (`LastStops::word`): the slot's is the last
  while the record does not know that moment, and when that run began nobody says. A slot keeps the moment of a start that failed before there was a process, too. The
  record has no run of it, so a controller killed within ten minutes of it leaves the row that moment with no start, until the next run.

`JsonLines` is the file both journals stand on, this one and the journal of actions (`store/journal.rs`, issue #488): whole lines, its owner's alone, a torn line
counted and never joined to the next. How long the file grows and what is done with a refusal is each journal's own.
Owns: `state/assembly-runs.jsonl`; `RunsMemory` in the app.

## `fleet/cell_outputs.rs`

What a deleted cell takes with it. Until 2026-11-07 a machine's cell was named by its output id, `srv:<port>`, in the routers'
outputs and the pools' rows, and `CellOutputs` followed a cell that moved to another port or swapped
ports with another (`move`, `swap`, 1.3.499). A cell has a port only while it runs since then (Papyrus `caravan-scout-port-lease`,
steps 2–3): it is no output, there is nothing to move or swap, and the port picker is gone. A pool's row names the machine's
model (`mm:<hash>`) instead; a row of before that named `srv:<port>` names the cell `c<port>`, and `MachineRows` cables it to that
cell's model (`fleet/machine_rows.rs`).
A row keeps its output and the reported model name (`outputName`). The controller learns the name when
the row is connected and when the machine reports. At startup it fills in names for older files, keeping a
copy beside the file before writing. The pool revision covers editable settings only. A name or deletion
timestamp supplied by the server cannot invalidate a pending reorder.

`CellOutputs` groups copies by machine and model before the assemblies change. It reads the reports and
falls back to the saved assembly before the first report and for a disconnected machine. The settings lock is released before writing
the pools file. A late report cannot bring a deleted assembly back.

`POST /api/pools/replacements` reads the affected pools and possible replacements without changing files.
`Replacements` checks the choices again before removing the first assembly or file. With no answer,
`CellOutputs::answered` stamps `deletedAt` in epoch seconds on the last copy's rows. Other answers remove
the rows or replace them in place, keeping the upper row of a duplicate. Only a successful deletion of the
last copy changes the rows. `POST /api/pools/replace` checks the missing row and target again before
applying a later choice to one or all pools. See [Pools](pools.md#when-the-last-assembly-goes).

## `fleet/clients.rs`, `fleet/reports.rs`, `fleet/reports/`, `fleet/scout.rs`, `fleet/start.rs`, `fleet/llama_node.rs`

Client fleet management over the route-agent HTTP API. `client_llama_start` implements Variant 2 —
the controller is the single command builder: it ships the resolved `build_remote_llama_args` list
(path placeholders substituted by the agent after download; for a build still on its fields, YaRN flags when the controller
can read the model's header) with the engine's environment (`env`), or, for command cells, the raw command +
health path; slot moves/reservations happen first. A machine is two records under one id
(`HostRecord`, since 2026-09-24): its HOST record in `topology.hosts` is what its scout reports —
GPUs, compute apps (with the process's name, scout 2.12+), the engines next to its cells (Ollama,
LM Studio — `EngineReport` in `domain/engine.rs` keeps them typed, and None for a scout
that cannot look, never "none"), CPU/RAM, cells, build versions, address, and its NVIDIA driver as
the next boot will meet it (`driver`, scout 2.19+, kept in its own shapes by `DriverOutlook.clean`), and, for each cell that runs, what the
cell's own memory scope holds and against what ceilings it holds it (`memory`, scout 2.50+: `ScopeMemory` in
`scout/src/process/scope_memory.rs` reads the cell's cgroup, `HostReport::scope_memory` in `fleet/reports/record.rs` keeps the figures it can
weigh and drops the rest — no figure is guessed where the scout said none, and `CellMemory.scopeOf` on the board is the one place that calls a
charge squeezed; a squeeze of a cell is a state of that cell, not an incident, so it joins no ⚠ of the board's own) —
and `record_host_report` /
`host_from_report` replace it with each report — in memory at once; the file takes it without its figures
(`HostFigures`), when that changed: a machine first heard of, a cell that started, a change of its settings; its CLIENT record in `topology.clients` is the
operator's — name, agents — and no report touches it (old scouts still send agents; they are not
read). `topology_hosts` computes a host's liveness on read (`online` within `HOST_REPORT_TTL`,
180 s — three scout heartbeats — else `stale`; `waiting` for a record read from the file, with no report since the controller
started — the board says so and draws none of its figures, its cards carry no derived figure either (`fleetUsedMiB`,
`nonFleetUsedMiB`, `outside`: `TopologyNodes.bind_servers`, `measured`), and its page says under each lane that the figures come
with the first report; never stored). The controller asks every scout at once when it starts
(`FleetReads::refresh_from_scouts` on a thread of its own), so a machine that answers waits a moment at most; it returns the machines in the
board's order, by address as a number (`HostRecord.board_order`; a silent machine keeps its place,
one without an IP goes last); `topology_clients` has none — a
client's agents' traffic shows whether it works. `client_vllm` / `client_vllm_update` answer for the
venv of before per machine through its scout (2.9+; the System page showed it until #768): the machines, this controller's own by
default (`ControllerMachine`), and a legible refusal for an older scout.
`refresh_hosts_from_scouts` pulls each scout's
`/api/state` so the board stays current between heartbeats; it runs on the board's tick while a board
is watched (`BoardWatch`, `topology/watch.rs`), never inside a board read, and `scout_payload_from_state`
turns what it reads into the shape of a heartbeat. The pull refreshes only the machines the board
holds (`record_host_report(..., only_known=True)` makes none) and skips a scout that holds no
controller: a ✕ on the NAS board was undone by a pull in flight, and the scout, let go and open to
anyone, kept the machine "online" through every next pull (2026-10-11). Which fields a report carries: the scout's
`rust/crates/scout/src/report.rs`, read here by `fleet/reports/record.rs`; `scripts/test_rust_whole.py` runs the
three programs together and holds that joint. Agents and their ports are made by hand; removing an agent takes its
assignment row and leaves its ports free. Deleting a client leaves the host record alone. A machine
joins and leaves through `ScoutPairing` (`fleet/scout_pairing.rs`, below).
Owns: the `clients`/`hosts`/`assignments` sections of admin state.
Key functions: `client_llama_start`, `client_llama_stop`, `client_monitor`,
`client_llama_list_cache`/`client_llama_purge_cache`,
`record_host_report`, `topology_hosts`, `topology_clients`, `refresh_hosts_from_scouts`,
`topology_client_delete`/`topology_client_agent_delete`, `set_topology_client_alias`; `SCOUT_PAIRING`.

### A request to a known machine (#771)

`ScoutCall` takes the address and the capability `checksHostId` from one host record, then releases the document lock.
The fleet token is common to every scout. Each request also carries `X-Caravan-Host`, the percent-encoded UTF-8
record id from the scout's report. A board alias, the display name and the network name never decide identity.
A scout checks the token first where required. It answers a wrong addressee with HTTP 421 and `scoutHostId`
before reading the requested data or acting. The controller names both machines by their board names and logs
a change of answering machine once. A confirmed answer, including a refusal, clears the warning for that
address. Each failed scheduled shutdown also goes to the journal. A pulled state must identify its machine
before the controller keeps it. The same rule applies to the samples in the ten-minute chart.

Starting with scout 2.89.0, the controller names the machine at its cell door too, including for the page
and the WebSocket handshake. The door checks and removes that header. Earlier scouts and scouts with no
reported version receive no such header at the cell door, since they could pass it on to the engine.

A scout that reports this check needs no preliminary question. Its POST paths carry `?addressed` so an older
scout that has since taken its address sees an unknown path. On that refusal the controller asks who answered
and never repeats the order. Without the capability, the controller gives `GET /api/pairing` ten seconds to name
the expected `hostId` before each POST. An old scout cannot check an address change between the two requests.
A scout that checked the addressee returns its own `X-Caravan-Host`. Before storing measurements or cache
figures without that confirmation, the controller asks who answered. An older scout
may have taken over an address since the last report. Display-only reads have no extra probe. The next report replaces the capability,
including after a downgrade. If the identity question for a scout update goes unanswered, the next eligible
report retries the offer under the same limits as a busy scout (120 seconds apart, up to 15 tries).

## `fleet/scout_pairing.rs`

`ScoutPairing` — the one way a machine joins the fleet as a scout host. The machine only installs
its scout (the command of ＋ Add scout); the operator enters its address on the board, and
`connect` reads the scout's open `/api/pairing`, hands it the controller's address and the fleet
token (`POST /api/controller-url`) and returns once the scout's first heartbeat has made the host
record. `controller_url_for` picks the address the scout will reach: 127.0.0.1 for a scout on the
controller's machine, else the controller's name when it is reached by one through a reverse proxy
(`LLAMA_TOPOLOGY_SERVER_URL`, the NAS's `https://caravan.example.org` — its own port listens on
loopback only), else `LLAMA_TOPOLOGY_SERVER_IP`, else the interface that routes towards it. A name
that is not a plain `http(s)://host[:port]` is refused (500, naming the setting), not handed out: a
scout puts its own paths after it. A scout that took the name and cannot reach it is told to check
the name, the reverse proxy and the home certificate, not to open a port.
`disconnect` asks the scout to let go (`/api/unpair`) and forgets the host record — a silent scout's
machine only forgotten, a refusing scout's kept. If another machine answers, only the requested record goes and the answering scout stays paired. The response names it in `otherMachine`. Every failure is worded with what to do.
`scripts/test_rust_admin_conformance.py` stands a fake scout behind it.

## `fleet/scout_scan.rs`

`ScoutScan` — the 🔍 on the board's Add scout row (the owner, 2026-10-11): which machines of a private
network answer as a caravan-scout. `scan(networks, port)` knocks on every address of the networks asked
— networks or addresses typed by commas or spaces, or, when none, the controller's own /24s (the address
it reaches the network from and `LLAMA_TOPOLOGY_SERVER_IP`) — and asks those that take the connection
the scout's open `/api/pairing`. Only private IPv4 networks are scanned, at most 1024 addresses in one
scan; anything else is refused with 400. A found scout is `free`, `here` (its machine is on this board)
or `taken` (another controller holds it); nothing is changed — Connect on the board pairs a free one
through `ScoutPairing`. `POST /api/topology/scout/scan` answers `{networks, port, scanned, found}`.

## `fleet/launch_files.rs`

`LaunchFiles` — the files a cell's launch uses, each under its role on the card (`MODEL_FILE` →
model, `MMPROJ_FILE` → mmproj, `SPEC_DRAFT_MODEL_FILE` → draft), and how they stand against
Hugging Face: `fresh(report, models_dir)` reads the model watcher's report (keyed by the path
relative to the models directory; an absolute path inside it is brought to that key, one outside
is not checked) and keeps only what differs (`size`, `date`) or was not checked (`unknown`) — a
"matches" is never drawn. `disk_newer(reported)` keeps the roles a scout names as changed on disk
since its cell started (scout 2.11+; an older scout says nothing, which is not "unchanged").
`topology_server` puts both on every cell's card (`launchFresh` running and stopped,
`launchDiskNewer` running only) — the ⇪ and ⟳ chips the controller's own cells had until step 6.9.

## `topology/`

Assembly of the `/api/topology` tree — the first aggregator layer. `topology_server` builds the
fleet's cells: every cell a scout reports (running or starting — health, live metrics, context
usage, modalities, crash note read with `CellWords`, TPS history) and every stored slot that is not live, as a parked card
(its trained window from the GGUF header, ≈VRAM from the file's size), plus the controller's own GPU
read for its machine's node. Since step 6.9 there is one kind of cell: the controller's own cells,
their unit status, journal errors, load progress and freshness chips went with them. `topology_nodes` produces the
host-centric spine: one node per machine with a scout, servers bound to GPUs via compute apps, and
the rest of each card's memory named by who holds it (`outside`, from `GpuOwners` in
`domain/engine.rs`: an engine of the machine by the processes its scout names, else the
process's own name); a node carries its machine's `engines` as the host record keeps them. The
controller has no node of its own since step 6.9 — its machine is its scout's host node, marked
`controllerMachine` (with the controller's own `gpuError` for it). A node also carries
`driverWarnings` — `DriverOutlook` in `domain/driver_outlook.rs` reading its scout's
`driver` facts (2026-09-26: a kernel the automatic updates installed booted without its
Canonical-signed modules, and Secure Boot refused the DKMS build signed by the machine's unenrolled
key): `nextBootNoDriver` when a new kernel boots next and has no nvidia module (`missing`) or one
Secure Boot will refuse (`unsigned`, `untrusted-key` — signed by the DKMS key the firmware does not
know), with the `linux-modules-nvidia-<branch>[-open]-<kernel>` package that fixes it when the driver
package is known; `rebootForDriver` when the driver installed is not the one loaded. It says
nothing it cannot tell: Secure Boot unknown, a signer it does not know, a key whose enrolment is
unknown, the same kernel booting next. A node carries its machine's `temperatures` (#340) when its scout
says them (2.68.0+): `[{sensor, part, tempC}]`, each part once, as `rules::Temperatures` keeps a report's list (the rule and
the decision of which sensors count are in `rules/src/machine_temperatures.rs`, its cases in
`contract/machine_temperatures.json`); a scout that sends no list at all (before 2.68.0) gives the node no field, an empty
list `[]` is kept and passed on, and the list is a figure
(`HostFigures`): the file keeps none, so a machine read from it has none until its next report. Beside an empty list the node carries
`temperaturesUnread` (#371), the scout's word for why it read nothing (`rules::TemperaturesUnread`: `no-sensors`, `no-hwmon`, `root-only`,
`no-reader`): kept only as a word the rule knows, so an empty list from a scout before the word has none, which the page says as such. A node
carries the inventory of before (#422, `domain/before_inventory.rs`): `homesBefore`, the homes of before its scout says still stand on the
machine (`ReportedHomes`, scout 2.71.0; `[]` for none, no field from a scout before), and `cellsWithoutVersion`, the assemblies saved for the
machine whose start names no version of their package (`VersionlessCells`, `EngineUse::Before`), only where there is one. `topology_state`
pulls it together and writes nothing (issue #85): it says a board is watched (`refresh_hosts`, `BoardWatch`),
shows the address of the router's first non-cloud output when that output has a nonzero port (`BoardProxies`),
shows the router outputs as they follow the available providers (`RouterOutputs.shown`; `RouterOutputs.sync`
saves them once, via a fresh read-modify-write to avoid clobbering concurrent edits, from a write, a report,
the start and the tick that follows changes), and returns servers, nodes, proxies, routers, policy,
clients, assignments, aliases, layout and cloud state.
`apply_topology_assignments` validates and stores agent→proxy assignments; nothing is sent to the
machine (the scout's apply went with its word about agents — an agent is pointed at its port by hand).
Owns: — (aggregates; writes only via `proxies_config`/`state`).
Key functions: `topology_state`, `topology_server`, `topology_nodes`,
`normalize_topology_assignment`, `apply_topology_assignments`.

## `fleet/cell_talk.rs`, `fleet/cell_talk/`

The voice window on the controller's side (1.3.606): a running cell asked by voice or by text on
the operator's behalf, `POST /api/cell-talk`. The page may not ask a cell itself — the board is
https, a cell plain http on its machine — so it records and sends here, as a client's card asks the
entry through `AsConsumer`. `TALK_MODES` is the one table of the window's ways of talking: what each
takes (a recording or a text), what comes back, the one path it asks and how it reads the answer —
`spoken-chat` and `heard-chat` (`/v1/chat/completions`, the recording as an `input_audio` part,
`modalities` text and audio for the first), `speech` (`/v1/audio/speech`, a wav back),
`transcription` and `speech-translation` (`/v1/audio/transcriptions` as a form). A runner names the
modes its server answers in `TalkSpec` (`domain/runner/specs.rs`), with its voices by mode, the
request field that names one (Qwen3-Omni's `speaker`), its system prompt and how many messages a
request carries, the cue that begins a spoken answer (Step-Audio 2's `<tts_start>`) and the model's
own tokens its words carry; `talk_modes_json` goes to the board in `/api/state`. `CellTalk.talk` finds the cell
in its machine's report (running, with a config — without one the board does not know what runs
there), refuses a mode its runner does not answer, reads the window's body (`TalkAsk`: base64,
sizes, roles) and asks through the cell's machine's scout (`cell_doorway.rs`), timing the answer until it began and in all. The cell's refusal is handed on
as an answer (`status`, its words in `error`); no answer at all is 502. `cell_talk/request.rs` makes the window's body into the bytes the
cell's endpoint takes (`request`), and says before that whether a cell that may still be stopped would take it at all (`check`, #746).
The body and the bytes are let go once they are sent (`HttpClient::send`), before the answer is waited for: a picture is megabytes, an
answer takes minutes.

A cell that keeps voices (Qwen3-TTS, 1.3.608; the voice-clone runner's, 1.3.611, which speaks vLLM-Omni's
requests for it — `engines/voice-clone/tts_server.py`) says so in its `TalkSpec`: where its server lists them
(`voices_path`, vLLM-Omni's `GET /v1/audio/voices`) and that it speaks in the voice of a sample
(`clone`). `speech` then takes a sample (`sample`, a wav in base64, and `sampleText`, its words) and
asks with vLLM-Omni's `ref_audio` (a data URL) and `ref_text` — or `x_vector_only_mode` without
words; a sample to another mode or runner is refused, not dropped (the answer would come back in
another voice). `CellTalk.voices` reads the cell's list (`VoiceList`: the model's voices, and those
kept from a sample with their words; vLLM-Omni's `default` is no voice), and `CellTalk.store_voice`
keeps a voice under a name (`POST` of the same path as a form, `FormBody`), a name of
`TalkSpec.VOICE_NAME` — the rule the window reads from the runner row. Both a sample and a kept
voice need `consent: true`, the operator's word that the voice is theirs or its owner agreed
(`Consent`); a kept voice is stored with `Consent.ID`. Routes: `GET /api/cell-talk/voices`,
`POST /api/cell-talk/voice`.
Key classes: `TalkMode` and its five modes, `TalkAsk`, `TalkRequest`, `CellTalk`, `VoiceList`, `FormBody`, `Consent`.

## `fleet/on_demand/` — who has a card of a group, and who leaves it

An on-demand group shares its cards between its assemblies by what is asked of them (epic #299). `switch.rs` goes over every group once a
second: `lanes.rs` keeps each card's lane to what the machine says, `swap.rs` and `starting.rs` carry on the swap under way, and `plan.rs`
decides the next one. The rule itself is `rules::on_demand` and knows no machine: `CardShare` is given who is on the card, since when,
what each holds, and the room beside them.

**Who leaves** (issue #751). `CardShare::place` names who leaves an occupied card for the next assembly in line and the first moment each
may; `CardShare::step` is the same choice at this moment. One of them alone had to be enough before, so an assembly larger than any single
resident never got the card. Now:

- a resident may leave once its slice on the card is over, nothing of it runs or waits, its agent has been quiet its pause, and what it
  holds is known (`Stay`, contract/on_demand_stay.json);
- of the sets that free enough — of the card, for the start and for all who stay at work (below), and of the machine's RAM — the one that
  can leave soonest goes, of those the smallest, of those the one silent the longest;
- all of them leave together. They are held at once, the answers of all end, all stop, and then the next one starts. While one of them may
  not leave, nobody does;
- the request that went away before the first stop stops nobody;
- nor does the next one that a person started on another card meanwhile: it is waited for where it loads, and is not started here too
  (`CellView::elsewhere`, issue #755);
- right before the first stop the place is weighed once more, by the machine's last word (`GroupSwap::has_room`, issue #755). Another group of the
  machine may have taken its memory since, or the settings of the next one changed. Too little, and nobody stops: the rule gives the card anew;
- where one does not stop (`GroupSwap::unstopped`), the next one does not start, the swap rests for 30 s from the answer (`PAUSE`), those that stopped come
  back by the ordinary rules, and the one that stayed is asked first the next time.

**While the clients' file does not take the marks nobody swaps** (issue #769). The proxy goes by the marks in `agent-proxies.json`. Broken by a hand, the file kept those of
before: the group stopped a model whose requests still came to it, started the next one, and that one's requests waited their whole limit. So a pass
of the groups asks first whether the file holds the outputs last written and would take others (`RouterOutputs::stand`). While it does not, a pass takes
nobody off a card, starts nobody, and switches off nobody that is idle; the marks in the file are right, and the model on the card answers as before. A
person's «Start» and «Stop» go to the machine all the same, and their marks are written once the file reads. The same goes for a restart by an engine's
move (`engine_moves/turn.rs`, `drained`): the build goes on at work until its hold is in the file, and the restart stays in `draining`. A hold the
file took late counts from the moment it took it (`WrittenOutputs::heard`): until then the proxy let requests in, and those are answers the stop waits for.
The pools' file holds up nobody: the marks are written without it.

An assembly of the group that works on a card outside it works on there meanwhile (#793, `GroupSwap::keep_to`). Stopped there, it could not start on
the group's card before the file takes the marks, and nobody answered to its name. One that was held to stop there and was not told yet is let back. The
rule is that of a group switched on: one switched off lets go of what a person told it to, as ever.

An occupied card is kept for the first in line that can have it, and no assembly starts there without a request meanwhile. It is kept for
none of these: one that somebody did not stop for (`Place::Stuck`), one the card is too small for whoever leaves (`no-room`), one whose way
is barred by a resident of unknown size (`unmeasured`), and one that failed on a card given to it alone (`failed`, below).

**Which memory is short** (issue #755). `Room::shortages` names every memory that does not hold a start, the machine's before the card's, where one name
was said for both. With everybody gone that may go, `NoPlace::NoRoom` carries a `Shortfall`: each memory that stays short, what the start needs, what there
would be, and those counted as gone. A memory is said to be short only where everybody's part of it is measured: a part nobody measured may be enough yet, and
then those of unknown size are named instead (`Unmeasured`). `waits` and `place` say the same (`Line::card_reason`, `Place::json`). Figures are said by a word of now
alone (`Line::told`); while residents may still leave, and while they end their answers, the memory is named without them (`short_now`).

**What a running assembly holds** is `CellView::holds`, not what its next start needs (`CellView::start_need`). Settings saved over a
running process change the next start alone. So a resident is weighed by what its machine finds it to hold now, and by the measurement of
this very run (`lastRun.at` is the report's `ready`) even where that is `stale` for the next start. One that loads still, up to
`START_LIMIT`, and one nobody measured keep their place. A run measured with `vramMiB: []` holds nothing of any card: its machine read the
cards and found no process of it there, and `null` would say it did not read them. A model on the processor is in nobody's way, and where it
waits itself it needs nothing of the card.

**What it gives back of the machine's memory** (issue #761) is what its processes hold for themselves now: `ownRamBytes` of the machine's last report, the
same one its free memory is read from. The scout asks the kernel for it (`OwnMemory`): `Pss_Anon` of `/proc/<pid>/smaps_rollup`, summed over
every process of the assembly. For each process the scout adds `max(0, Pss_Shmem - Shared_Dirty / 2)` in KiB from that same reading.
Without either figure only `Pss_Anon` counts. The estimate can be low when processes of the same assembly share dirty pages and leave together.
Locked pages (`Locked`) may belong to the same file mapped by another process and are never added separately (#772). Before #761 the measurement of its start
stood here. A model that had grown by 3 GiB since was said to give back too little, and nobody left for the next one; a model whose start had read 20 GiB of
its file was stopped for 20 GiB that did not come back. The measurement of its start still stands where the report has no such figure — an older scout, a Mac, a
process the scout may not read — and while the run may load still. The most it ever held (`peak`) never does: the files it read are in it.

**Beside somebody, or in turn** (issue #761). A model takes more of its card while it answers than when it got ready. Before #761 the starts alone were weighed:
two models that took 15 496 and 16 882 MiB at work stood side by side on a card of 32 607, and one of them fell for want of memory, again and again. Now one comes
beside others only where the card holds all of them at work too. `SharedRoom` is the one count of it, for a model somebody asks, for one the group starts by
itself (`take_idle`), and right before the first stop (`GroupSwap::has_room`): what is free on the card now, less what each of those who stay may still grow by,
is not less than the next one takes at work. A driver's reserve and the programs of others are in «free» already.
Both figures, what is free and what each process holds, are of one look of the scout at its cards (`Machine::look`, kept 5 s), and it asks for the processes
first. What a model takes between the two answers is gone from the card while nobody is said to hold it, and the next one waits for the next report. Read
apart and kept 10 s and 5 s, they showed the card as before a model grew and the model as after: that much room was not there, and the next one fell in it.

- What a model takes at work is the most its runs were seen to hold of a card (`peak`, #712), whichever card it was (`AtWork::of`). Those who stay grow to it from
  what they hold now. For a run whose settings were changed since, its own largest measurement still counts.
- Where nobody measured that, or the settings changed since, it is the last start with a margin: 5 % of it, and not less than 1 GiB. It is the margin the launch
  window warns by (`PeakWarning::needed`), and there is no second number. A model that takes nothing of the card has none.
- A model that has not answered yet has the margin too: the most it was seen to hold is no more than its start took, so nobody saw it at work. That is a model
  new in the group, and one whose settings were just changed. By its bare start another would come beside it, and its first answer would bring one of the two
  down. Once an answer takes more than the start did, the measurement itself counts, less than the margin or more.
- This count decides «beside, or in turn» and nothing else. It refuses no model: one that takes more than its whole card at work gets the card alone, and
  «too small, whoever leaves» (`no-room`) goes by the start, as before. So does the machine's RAM.
- Those who stand side by side already stay so, though a measurement has grown. The new figure counts from the next arrangement on.
- A figure nobody knows adds nothing to the count. A model whose start was never measured is the case below.

The one that waits for this alone says `at-work` in `waits`, not `no-room`: there is memory for its start, and it waits its turn. `lacks` names the card with
`needMiB`, what it takes at work, and `leftMiB`, what those of `beside` would leave of it then. Both are left out where the word of the machine or of the proxy is
not of now. While those who leave end their answers, `draining` says by `why` which of the two reasons it is. `place` is the same for both: who leaves, and when.

**An assembly of unknown size** — never measured, or changed since — takes the card alone: everybody who holds something of it leaves first,
under the same conditions, and it starts on the free card. Which card: the one its settings name; where the group does not hold that one, the one
the group put it on last (`Mover::fit`, issue #760) — a new engine version makes every measurement another's, and a model that answered on the group's
card goes on answering there. Neither — it is refused in words. Its run is measured there, and from then on it is weighed like any other. Where
its process ran on a card of its own and ended, or did not answer in `START_LIMIT`, nobody leaves for it again with the same settings (`GroupSwap::bar`):
its requests hear why at once, and it starts only where nobody has to leave, for the card's memory or for the machine's (`goes_beside`). The memory of it
is this process's; other settings, the group switched off and on, or a good start end it. A person's stop, a silent machine and «already running» are no
failures of its own. One whose settings were changed while the card was freed for it is of unknown size from that moment: before the first stop everybody
else is asked to leave too, and a start planned beside somebody is given back to the rule (`OnDemandSwitch::outdated`, issue #755).

A start that came to no process says nothing of the settings (issue #787): no file of its model, no room for it on the machine's disk, a machine that would
not take it. What refused it passes, so nobody leaves for it for 10 min (`Unfit::till`), and then it is tried as any. Until 2026-12-27 it was refused for good like
one that fell: the file was put back, and the group freed no card for that model until a person changed its settings. A refusal of a start does not make good a fall
of the same settings before it.

**Before anybody leaves** (issue #787) the group asks whether the start would be refused by this controller itself (`CardHands::can_start`,
`CellOps::check_start`): every half a minute a model at work left the card for one that could not start. The request of the start is made as the start makes it,
but for the word of the group, which asks, and it is not sent. It is made for the card the start goes on: with the settings as they stand once that card is kept with
the slot (`OnDemandGroups::slot_on`; `place`, which keeps it, counts it by the same `GroupRules::position`), and nothing is written. The card of its last start or of its
settings may be gone from the machine, and refuses nothing. A pair goes by the first of its cards, whichever of the two is given up for it; one that comes where a pair
leaves, by the card it will be given of both (`CellView::on_either`). Then the model is looked for. It is gone only where everybody who may have it said so: this
controller's disk and every library, each of them read whole (`Locations::lacks`), and the SSD cache of the machine, for the models of a group start from that
shelf alone (`MachineShelves::lacks`). A library that does not read, one that named a part of its files, a scout that does not name its copies: what is not known
refuses nothing, the machine is asked and says it. The question is asked by the pass that would ask others to leave (`OnDemandSwitch::may_come`), once more
when their answers have ended, right before the first stop, and before a pair of cards is given up or taken (`release_for_pair`). The requests of the refused one hear why at once,
by the key of the words, and for 30 s; the others serve on, and the card goes to the next in line. A start on a free card is asked about too, but what the
files say against it is not heard there: it costs nobody the card, and its machine may know more.

**The disk with the models may hang** (issue #793, `disk_look.rs`). A pass of the groups holds the lock that the groups of every machine, their list and their
settings wait for, and it looked at the files with that lock in its hand. So each look is taken on a thread of its own (`DiskLook`), and whoever asks waits for it
for 1 s at most. While one is under way no other begins. A pass that has no word yet takes nobody off a card and starts nothing; those held to leave already are
held on. After 30 s (`ScoutHands::DISK_SECONDS`) the requests of the one that would start hear that the disk does not answer, and those that were held go on
with their work. A start reads its files again under the lock, so it is asked only right after such a look ended. The list of the groups looks for the files that no
library has before it takes the lock (`MissingFiles::of`), and a file the disk has yet to answer about is not said to be missing.
Two more ways to that disk led through the lock. The switch writes the marks of the outputs with the lock in its hand, and the outputs were taken from the whole
answer about the machines, with the size and the place of each model: now they are made without a look at a file (`topology/server/outputs.rs`). The rule of the
cards read the kind of model from the file of each assembly on a pair of cards: it goes by the word of the last look (`pair_files.rs`, `OnDemandGroups::read_pairs`),
taken before the lock and in one wait for all of them. Nothing is refused for a word nobody has: the look before the start judges such an assembly.

**The machine's word** (`word.rs`, `reports/cards_read.rs`). A start is weighed by a report whose cards were read after the last run on
them got ready or left: `gpusReadAt` and `ready` are times of the machine's own clock and are compared with each other alone
(`GroupSwap::weighs`). A run ready later than the report itself was made (`time`, the same clock) got ready before somebody set that clock back, and is
compared with nothing (`GroupView::ready_since`, issue #755). While a request waits for such a word, the controller asks the machine for it (`needs_word`), one question at a time and no more
often than once in 3 s; a machine's own report comes once a minute. A start on its way holds the question up only by a report newer than the group's own last change: the one of
before may name a start that is over (issue #755). A scout older than #751 sends no `gpusReadAt`: its group works by the
time its reports come, as before. A swap of one for another waits for no new word — what the one that left held counts at once
(`room_of`); only a start that finds too little memory waits, and one that finds it beside residents goes back to the queue.

**A silent machine** (`silence.rs`, issue #761). A machine is silent once its last report is more than three minutes old (`CARAVAN_HOST_REPORT_TTL`, 180 s; a
scout reports once a minute). One this controller has not heard since its own start is silent once as long has passed since that start: until then its first
report may be on its way, and a controller started again refuses nobody. `Silence::since` is the one rule: the marks of the groups' models, the page's words
and who takes a pool's next request (`cloud/next_row.rs`) all go by it. Every model of a group that is on, the one on its card too, has the mark `silent`
then. A new request to it is refused at once, one that waits in its queue hears the same within two seconds, and a pool goes on to its next row. Before #761
the mark stayed `held`, and a request waited for as long as the pool's patience let it. The group asks a silent machine nothing and moves no card of it.
Silence is no failure of a model: it writes down no failed start and forgets none, and the minutes of it do not count against a start under way
(`GroupSwap::unheard`). The machine's next report puts the marks back, with nobody's help. A group switched off says that it is off, as ever.
It also waits for the machine to report again before asking it to stop an assembly that was leaving the card (#772).

**A start or a restart past the group** (`by_hand.rs`): the board's button, an agent. `cell_ops/starts.rs` tells the group
before the stop, and until a report names the new run the assembly is on its way onto its card (`CellView::coming`). So a restarted
assembly keeps its card, and the one that waits waits for it by the ordinary rule. It ends too where the machine refuses the start, or where a
report of 10 s after it names neither a run nor a start. Each such start has a mark of its own: of two asked in the same second the machine takes one,
and the refusal of the other ends nothing of it (issue #755).

**A restart during a load** (#772). Until a run answers its health check, the scout keeps its process ID and launch time in the cell's record.
A new scout that finds the same process still loading continues the measurement from that launch. A run already answering when found has no
measured load time. An old record without this information keeps its old meaning. Even before the first pass of the switch, a loading run
stays held. The proxy waits for it.

**A start the machine makes, whoever asked it** (`awaiting.rs`, issue #755). Once the machine took a start, the group asks it for a word a second
(`CardHands::readiness`). A start the group did not ask — the machine's own after a fall, a person's, an agent's — is waited for the same way from
the moment a request waits for it (`GroupSwap::adopt`): the group asks for no second one, and its requests wait. Such a start (`Lane::adopted`) holds up
no other, is not taken back when its requests leave, and has no entry in the journal of swaps. The card opened is the one the machine found the run on, where that
is another card of the group than the one chosen (`opened`). What the machine says:

| it says | what it is | what the requests get |
|---|---|---|
| `Ready` | it answered its health; a run the scout took over after its own restart is asked its health by the controller, where its start said it (`EngineIds::health_path`), and only an answer of 2xx is one: 404 and 409 the scout says itself, of a run that is no more. A command with no address of its health is ready as soon as its port listens | the card opens to them |
| `Coming` | its start is on its way, and no process of it runs yet: its files are looked for, or come | they wait |
| `NotYet` | its process runs and loads, or fell once and its machine starts it again in 10 s | they wait |
| `FellAgain` | it fell twice in a row (`ScoutHands::FALLS`) | a refusal with the reason, for 10 min |
| `Failed` | its process ran and ended (`AssemblyRuns::ran`), and the machine does not start it again | a refusal with the reason, for 30 s |
| `Unmade` | its start came to no process: its model was not found, or there was no room for it (issue #787) | a refusal with the reason, for 30 s |
| `Stopped` | somebody stopped it: the machine names it among `stopped` | a refusal, «was stopped while it was loading», for 30 s; the card is given to the next |
| `Lost` | neither a run nor a stop: the machine's program was started again while it copied the files | they wait, the machine is asked for a new report at once, and the rule starts it anew |
| `Absent` | the same of a scout before 23.12.2026, which does not name who was stopped | of a start the group asked, they wait, as before; one it did not ask is let go of, and the rule starts it anew |
| `Silent` | no answer to this question; its reports still come | they wait; once no report comes for three minutes, a refusal (above) |

`Stopped`, `Lost` and, of a start the group did not ask, `Absent` are facts after 5 s and two answers in a row (`GONE_FOR`): a person who starts a model again presses «Stop» and «Start» a second or two
apart. Silence neither counts nor starts the count anew.

**How long a refusal stands** (`failures.rs`): 30 s (`RETRY_DELAY`), then a new request is tried again. One that fell twice in a row is refused for 10 min
(`FELL_DELAY`), as long as its machine counts the falls of a run: each try of it takes somebody off the card and loads for minutes. Readiness, other settings, a
start somebody asks and the group switched off and on end it at once; the machine's own third try does not. One of unknown size whose start came to no process
is refused for 10 min too, while somebody would have to leave for it. `waits` says the moment it ends (`retryAt`), and the mark
the proxy reads says it for the long one alone: a program hears `Retry-After` then, or in a stream already begun the words alone (docs/backend-proxy.md).

**A fallen assembly coming back by itself** (`after_fall.rs`, issue #755). Its machine's watchdog asks before each try (`GET /api/fleet/cell-start?fell=1`).
`OnDemandGroups::lets_back` goes over the pass on copies, with one request of the assembly more: where the group would start it for that request now, on a card nobody
leaves for it, the machine may; the answer keeps that card for it until a report names the run, as a start by hand does. Else the start is refused (`onDemandStartAfterFall`), the
machine says so beside the reason of the fall (`crash.refused`), and owes no try more: a request brings the assembly in its turn. A boot asks without `fell`
and is not refused by this rule, for the last report is of before the machine went down. The scout allows 5 s to connect and, after a fall,
45 s for the controller to answer. At boot the answer still has 5 s (#772).
The answer is kept until a report names the run it was given for (`RunEngine::told`, beside the starts sent from here, `sentSettings`; #793). A watchdog that got
no answer starts the process as it ran: that run is taken by the settings and the version of the run before, not by what is saved now. The scout's count of falls
tells it from a run of a boot (`AssemblyRuns::raised`). Of a run its machine began at its boot with no answer nobody says the settings: it is taken by the saved ones.

**What the list says** (`waits.rs`, `place.rs`, `marks.rs`). `GET /api/on-demand/groups` answers `place` for each assembly whose card is
occupied: which card, who `leaves` it and the first moment each may, `at` — the moment of the last of them —, and `why` nobody does. It is the
pass's own weighing, so the page repeats no rule (static/js/on-demand.js). It is null while nothing can be promised: the machine's or the
proxy's word is not of now, the card is in a swap already, or the assembly takes a pair of cards. Of a silent machine `waits` says so for every
assembly, whether a request waits or not: `reason` `silent`, `machine` — its name on the board —, `since` — when it was last heard; `goes` says
`silent` too. In the journal and in `waits` one that
leaves is said as ever (`from`, `holder`); several are said beside it (`fromAll`, `holders`).

**Who writes the marks** (`marks.rs`). The machines' outputs with their marks are written by a pass that sees them changed, by a report that changed what a
machine's cells do, and by a save of the board. Whoever writes them says which marks these were, in the writers' turn (`OnDemandMemory::wrote`, issue #755): so
the next pass puts right what another wrote a moment before. An assembly is `open` where a report newer than the switch's last change names it up and loaded,
else where the switch itself opened its card; while it loads it is `held`, whoever started it.

**When the group changes** (#772). Switching a group on or off publishes its marks to the proxy before the request returns.
While a process answers under its previous name, the group reads demand for the name its machine reports.
After a confirmed manual stop the group gives up the resident immediately. A waiting request still needs a fresh reading
to use its memory. If the first request for that reading times out, `needs_word` asks again at its usual rate.

A pair of cards (`pairs.rs`) is cleared one resident at a time, by the pauses alone. While the first resident drains,
both cards are reserved for the pair. The list shows the actual residents of each. A restart on a known single card
leaves the other card usable. A restart of a pair or one whose location is unknown keeps both cards busy.
Tests: `switch/several/`, `switch/reading/`, `switch/rare/`, `switch/fallen/`, `switch/silent/`, rules' own in `rules/src/on_demand.rs`.

## `fleet/on_demand/` — who joins a group, who waits to, and who leaves it

An assembly joins a group once its machine keeps its files (`shelf.rs`, #303). To find the room for them the machine may have to compare old copies
with the library, minutes of it. Before #763 the add held the groups' one lock all that time: no group of the fleet changed its model, the list of groups
did not answer, and the entry of the home network ended the add itself after 60 s. Now a press waits for no comparison, and none of the doors below asks
a machine under that lock.

**The add** (`joining.rs`). The rules of a join are held to the document first, then the machine is asked, and the rules once more as the assembly is
written (`let_in`). A group made with assemblies in it goes the same way. The machine is told to look for 3 s, all the assemblies of one request together
(`Ask::PRESS`). That is no limit of the press: it first waits for the turn of its assembly (below), and a machine that takes the request and says nothing has
120 s for each assembly. The entry of the home network ends such a press after 60 s, and it goes on here. What the machine says (`Held`):

| it says | what it is | what comes of it |
|---|---|---|
| `Taken` | it keeps the files, and they are on their way | the assembly is in the group |
| `Checking` | it still looks for the room, or brings the files of the assembly's former settings first | the assembly waits |
| `Refused` | 409: no room, a silent library, a file that is not its own | the refusal of the add; the group is as it was, and what this request had been promised is taken back |
| `Skipped` | a scout of before #303, or settings that make no start | the assembly is in the group, and its files come at its first start |
| `Silent` | no answer, or 5xx | the assembly is in the group, and its files come at its first start; one that waits already waits on, pressed again or not |

An answer settles only what the machine was asked (`BuildRead`, `Comes::Outdated`). The assembly's settings, its engine ID or an alias of its line may be saved while the
machine answers: then neither «I keep them» nor a refusal says anything of the files of now. The assembly waits, the machine lets go of the files of before, and
the next look of the pass asks for those of now. The folder for the models of groups is looked at once more too: where the machine has none by then, the add is refused.
All of it is compared in the very write that acts on it (`HeldCopies::waits`), a refusal and the end of a row too: nothing read under the lock before is taken for what
stands there now. After a refusal the rest of a list is not asked for. Where it was of files of before, they all wait, and the pass asks.

**A wait** (`pending.rs`) is a row of `topology.onDemandJoins`, by the assembly's id: `{groupId, switchOn}`. It outlives the page and a restart of the
controller. The section stands apart from the groups' records, so a controller of before reads the groups as it did and writes back the section it does
not know. An assembly waits for one group: an add to another is refused (`onDemandJoinWaits`). An import of settings brings no row (`settings/import.rs`).

**The pass over those that wait** (`joins.rs`) goes once a second, on a thread of its own: a slow machine holds up no pass of the switch. It asks each
machine again and has its answer at once; one that hangs keeps the others that wait for 15 s (`Ask::AGAIN`). No door that changes a group, an assembly or a card
knows of a wait: the rules are held to the document anew at every ask.

- The group or the assembly is no more: the row goes, and the machine is told to keep nothing.
- The group went to another machine with all of its machine's while the old one was asked: that answer is of a disk the group has left. It lets nobody
  in and refuses nobody (`Kept::still_there`); the row stands, and the next look asks the machine the group is on. An add is refused then
  (`onDemandJoinGroupLeft`): whoever pressed is there to press again.
- A rule says no by now — another machine, the processor, a name another of the group answers to, no folder chosen: the wait ends in the words of that rule.
- The settings changed: the ask names the files of the settings of now, and the machine looks for those. Files of the former settings that are on their way
  come first (`coming` in the list): nobody ends them.
- What runs on the cards is weighed only as the assembly joins.
- The machine does not report or answers with an error: it is said (`silent`), and the wait goes on.
- The machine keeps the files: the assembly joins by the rules of an add. The group comes on with it where the add asked for that and nobody pressed the
  group's switch since. The last press wins: one of the switch, while the machine still answers the add (`Presses`) or during the wait (`Pending::switched`), takes that wish
  back. The same add pressed again takes nothing from the wait: it may add the wish.

A refusal stands in the row (`refused`: `{error, key?, params?}`) until somebody has read it: `POST /api/on-demand/group/remove` with `waiting`, or another
add. It goes without a reader where the assembly is a group's by now, and where its group is gone from the document: a controller of before deleted it, or
a settings file came without it. What the machine said last, the copy and how far, is the pass's own memory (`Looks`): after a restart it is asked again in a second. The list
says all of it as `joining` (`GroupRules::joining`). The assemblies of a group that went to another machine with all of its machine's have a row too, `moved`:
the pass tells the new machine to keep their files. It is in no list, and a refusal of it is a line of the journal.

**Turns** (`turns.rs`). What the document says of an assembly's group and what the machine heard last of its files change together. The doors that change both
wait for each other assembly by assembly: an add, a group made, a removal, a group deleted, an assembly deleted, a move to another machine, the pass. A turn is taken
before the groups' lock and never under it; the lock is held for the writing alone. A late «let go» cannot undo a newer «keep»: `take_back` reads
the document in the assembly's turn, and says nothing to a machine one of whose groups holds the assembly or waits for it. A removal takes the turn of
the group as well. It gives the group its turn back after sending the stop or handing it to the switch, before asking the machine
to release the files. The assembly keeps its own turn until that last answer.

The switch also skips a group reserved for an engine restart (#767). Creation and addition check for a restart under the membership lock
before asking for copies and again before writing the group. A press gets 409 `engineRestartBusy`. A pending join keeps its row and
its copies for the next pass. Removal and deletion check before changing the document or asking the machine to stop or release anything.
A restart on a machine that went silent may never end, and does not hold a person's word that takes from the group (`EngineMoves::lets_go`, #772): the group
is switched off or deleted, an assembly leaves it. The first and the last of these drop that restart in the same write (`put_off`): what a person put
off does not start by itself once the machine answers. An assembly of a deleted group is still owed the start its restart began with.
A restart takes no assembly turn. Once it owns its place it never waits for the membership lock while ordering a start against a manual stop.

**Who leaves** (`leaving.rs`). `Leaving` says what it does to the machine: `Stops` the assembly there, `Kept` — it is gone from that machine, and no stop is sent —,
`Waited` — it was no assembly of the group yet —, or `Read`, a refusal somebody closed. An assembly that is deleted leaves its group too, and the machine of
that group is told, not the one the assembly stood on last.

For a running assembly, `Draining` removes it from the list at once and blocks new requests (#772). The reply says
`stopped.sent: false`. The switch waits for a proxy reading after the mark and for both proxy and page answers to end. It uses
a stop already in flight. Switching the group off keeps that obligation. A move or a new membership cancels it, but for a stop
that was sent (below). Deleting the group or restarting the controller clears this in-memory record. An outside run on a
switched-on group's cards still follows #355.

**Put back while its machine stops it** (#793). A stop that was sent cannot be taken back, and the requests of those seconds broke off with a 502. So an assembly
put into a group again, the same or another, brings its stop along (`OnDemandMemory::stops_follow`). Its name is `held`, and the group decides nothing before
the machine has answered (`OnDemandSwitch::waits_for_stop`). One that stopped has left its card then, whatever a report made before says, and its requests start
it anew. One that did not stop serves on. Taken out once more meanwhile, it is not told to stop twice.

**A name that two assemblies answer to** (#793, `departure.rs`). A mark is the name's, and the machine's entry gives a request to any running assembly that answers
to it. So while another such assembly runs, the name of the one taken out stays open. At a moment with no answer on the name it becomes `held`. Once the proxy has
heard that and still nothing runs, the stop is sent, and the requests that came meanwhile go to the other one. A request that came in before the hold was heard is
answered, with the name open again. Under answers that overlap no such moment comes, and the one taken out stands on the group's card. So the name is open for
the group's `waitSeconds` from the removal, and no longer than until somebody of the group waits for that card (`GroupSwap::waited_for`). Then it is held and opens no
more: the answers begun go on to their ends, and the stop follows. While the machine is silent the name is open, for nobody can stop the one that leaves. Where the
other assembly is of another group, the hold takes the place of that group's `open`, and of no other mark of it.

A stop can take 40 s. «Stop it and switch on» (`clearing.rs`) keeps the turn of the assembly and the group but releases the groups' lock
while the machine stops it. The switch asks for its own stops on separate threads (`stopping.rs`). A later pass reads the result.
The run stays held even if the waiting request leaves, the group is switched off and on, or the next assembly leaves the group.
The switch still starts a run (10 s) and asks whether it is ready (5 s) under the groups' lock. It also polls machines synchronously
at the end of the tick, after releasing that lock (`OnDemandSwitch::tick`).
Tests: `copies/`, `copies/waits/`, `switch/leaving/`, `switch/delayed/`.

## `fleet/on_demand/page_talk.rs`, `fleet/on_demand/page_messages.rs`, `fleet/on_demand/message_number.rs`, `fleet/on_demand/message_end.rs`

A person writes on a machine's page to an assembly of an on-demand group switched on, and the assembly may be stopped (#746).
`POST /api/cell-talk/message` keeps the message and answers at once; the page then asks by the number what became of it
(`GET` of the same path), because no request may wait for a card: the proxy of the NAS breaks off one that takes about a minute.

The page gives the number (`id`, `MessageNumber`; issue #772). Until then the controller drew it and said it in the answer, so a page whose
answer was lost called its message «not taken» while the model came up for it, and a page closed before the answer could not take it back. A number
known already is not queued again: a message sent twice is one, and whoever sends it hears what became of the first. `cancel` of a number not met yet
keeps it as taken back (`Kept.taken_back`, the bounds of the ends), and its message waits for nobody when it comes. A message without a number, from a
page opened before the release, gets one drawn here.

`PageMessages` is the list, in the controller's memory alone: the messages that wait, the answers under way, and the ends kept for their
pages. What waits and what is being answered is part of the demand the group's rule of turns reads: `Demand::of_cell` is the programs'
requests, as the proxy's state file says them, and the pages' in one queue. So the rule brings an assembly for a message as it does for a
program, and no second rule moves a card. The pages' share is read anew at every pass, whether or not the proxy wrote since; the moment of
the reading stays the proxy's, and a silent proxy still decides nothing. `GET /api/on-demand/groups` says the sum in `queue` and the
pages' share in `queue.page`, while there is any.

`PageTalk` is the desk. Once a second, right after the rule's pass (`OnDemandSwitch::watch`), it weighs each message that waits, in the
order the proxy weighs a program's request (`proxy/src/admission.rs`). A failed start, a silent machine or a group switched off ends it with the
reason in words. An assembly that is on its card and answers gets it, through `CellTalk`, on a thread of the answer's own; whether it answers its
scout says (`ready`), and where the scout does not, its health is asked, once a pass. Then comes the limit of the wait, `queueLimitSec`. A
message that waits holds no thread and no connection (the lesson of #735).

An answer to a page keeps its assembly on the card until it ends, and its agent's pause counts from that end: the answer to a message, and
the answer of `/api/cell-talk` too (`PageTalk::at_once`), which is refused, 409 `cellTalkNotOnCard`, while the assembly is not on its card, and 503 with
the machine's name while that machine is silent.
During an engine restart the direct door immediately answers 409 `cellTalkRestarting`. It checks the hold before and after registering the
answer. If the hold appeared in between, the registration is dropped. The machine page submits to the same message queue even outside a group.
A running cell outside a group is also accepted if the hold ended between those requests. A stopped cell without a hold still has no queue.
The queue remembers whether the message came from outside a group, so removal from a group still ends a group message. Outside a group the
message waits for readiness, with the same cancellation, expiry and queue limit. A failed start ends it with the engine restart's refusal,
a manual stop or deletion ends it immediately, and an old process still serving after a preflight refusal can answer it. A machine silent for three
minutes ends it with the words a group says (`Silence::of_host`; issue #772): its last report knows nothing of the restart, and a message weighed by it
waited for its limit, or read that the build had been stopped.
That the assembly is on its card and that its answer began are one action under the list's lock (`begin`, `take`). A pass writes its
decision to take an assembly off after it read the requests, and stops the assembly no sooner than the next pass, which reads them again:
an answer that began in between is waited for, and none begins after. A live talk (`/api/cell-live`) is not counted.
An engine restart on a version move counts neither live voice calls nor connections to the model's own page and interrupts both.

At most 32 messages wait or are being answered, 64 MiB together. The ends have a bound of their own, 64 of them, 64 MiB and an hour, and
the oldest go first, so a long talk with a working model meets no refusal. A message whose page asks nothing of it for 300 s is let go; a
hidden tab asks about once a minute. A restart of the controller, by a release too, loses the list: the number is `unknown`, and the page
gives the words back to whoever wrote them.

A message taken back before the first assembly stopped for it changes no card (`OnDemandSwitch::draining`, issue #751). After that the swap goes on, but
for a start that still waits for the card's memory (`GroupSwap::revoked`); a pair of cards goes back to the assembly on it. After each start of its own the switch asks the
machine for its report (`FleetReads::pull_after`): a cell is asked only once a report says it runs, and the last one may be a minute old.
Owns: the list of messages, in memory.
Key names: `PageMessages`, `Talking`, `MessageEnd`, `RefusedWhy`, `PageTalk`, `Demand` (`of_cell`, `of_page`).

## `nominations/variant.rs`, `fleet/on_demand/wishes.rs`, `fleet/on_demand/wish_turn.rs`, `fleet/server_cells/variant_run.rs`

A participant of a nomination may be a build with another number of passes through its model's layers (loop). A check starts the saved build with that
number (#778): the settings saved stay, no second build is made, and once the check is over the next start goes by the saved line.

**The door of a check** is `Variant`: `start`, `start_saved`, `ready`, `end`, `restore`. Its module's comment is the contract, with every word a refusal has. A build
whose file loops by itself, on an engine that reads no count, is one participant whatever number is asked. The file's name tells of such a loop; else a person
does, who names its count while the build's line names none (`Book::same_loop`). A check starts either as it is saved (`Plan::as_saved`).

**The number on the line.** `domain/runner/passes.rs` writes it where it reads it: in place of the count the saved line holds, by the switch of the engine
(`Runner::passes_role`), by the word of the model's file (`Runner::pass_words`), else `--loop-passes`. A start with a number is `CellOps::start_passes`. The
line it would be asked with is read back first, and a line that does not say the number is refused, so a check never runs with the saved number under
another's name.

**Whose run it is.** A machine cannot tell a check's run from a run of the build, for the cell is one. `VariantRun` keeps it in the build's slot
(`variantRun`), on the disk before the machine is asked. The record is bound to one process. Another one that comes later than 80 s after the asking, and after the
start of that process, is a run of the build's own: the machine rebooted and brought the build up by its saved line. One that comes sooner is told from the
check's by nothing (`unsure`, below).
In a machine's record the node of such a run carries `checkPasses`. Whoever keeps something of the build's own runs in its
slot — the measurement of its start, its peak, a file that did not load, the mark of its model, when its own run stopped — reads the record without that node
(`VariantRun::apart`). A controller that starts again finds the record, knows of no check, and stops the run. The record of runs (`MachineRuns`) keeps
whatever stood on a card, a check's run too, and the row of the build reads its last stop there: after a check it says «stopped» by the end of the check's run.

A report sampled before the machine was asked for such a run may come after it, as late as a minute from a machine that hangs, and it names the run of
before. It must not take the record away: the run with a check's number would answer everybody. So the record keeps those processes, as the record of runs has
them, and the fall said last (`Before`, the field `before`), and for 80 s after the asking a report is read without them. The process that fell and whose place
the machine's watchdog gave to another is one of them from then on, and the 80 s go anew from the start of that other one, or from the first word of it where
the machine does not say when it began (`VariantRun::is_young`, `namedAt`).

Another process may come in the place of the one named first in that time, and no watchdog put it there: a run of before that nobody had named was said late, or
the machine rebooted and brought the build up by its saved line. Nothing tells one from the other. So the record goes over to that process and says so (`unsure`):
with how many passes it runs nobody can say. Its entry stays held and its check asks it nothing, the group stops it, and starts it anew while the check still
asks for it. An unsure run is over with its stop alone, however long that takes, and both processes are runs of before from then on.

A scout of 2.93.0 says how long its machine is up (`uptimeSec`, #787). A machine that booted after the asking has no run of the check, so whatever it names of the
build then is unsure: the first process it names, where it rebooted before it had named the check's, and a start or a fall by the saved line. It is unsure and
not over, for a late report puts the boot later than it was: the price is one start more. The fall of such a run is no word on the check's one: the group asks
the machine for its whole report before it says so (`OnDemandSwitch::is_of_a_boot`), and gives the card anew. No page names a number of passes of an unsure run:
`check` is `{passes: null, unsure: true}` of it (`Wishes::said_of_run`), and `{passes: null}` alone is a run by the saved line, which serves everybody.

Until the first report after a boot the caravan has the word of before, and that names the check's run. So a check goes by no such word. After an answer of a run
with its own number, and after every question that failed, it asks the machine what runs there (`Seats::hears`), and writes a mark only if three things hold. By
that word the run is the one the check asked for (`GroupView::stands_for_check`): a pass of the groups may have read the word of before, and gives the model its
place at its end, when it has waited for whatever it asked of the machines. The passes still give the check that model. And no pass took the model away since the
question (`Wishes::sits`): the run asked for may stand in that place again before the check looks, and what came of the question was the other's. A machine that
does not answer is waited for, for as long as the check may go on. The question that failed with it is asked once more: the machine went away, and the model did
not refuse. An answer of the build as it is saved needs no such word, for that line brings the same run up after a boot.

A report sampled before the stop of such a run may come after it, when the slot keeps no record any more. So the machine's record keeps, in the place of the
run, whose it was (`StoppedRun`, the node's `checkStopped`): a report of the next minute that names that process, or a fall while the machine was asked for no
other start, is read without that node. The first younger report takes the word away. While the word stands, what the machine says it has free is of before the
stop: a group gives no card and refuses nobody by it, and asks the machine for its word of now (`CellView::stopped_since`).

A stop takes seconds, and a check may ask for the next run of the build while the machine answers. So a stop takes away the record that was there as its machine
was asked, and no later one (`VariantRun::stopped`, by the moment of the asking).

**The turn.** What a check asks is a wish (`Wishes`, in this controller's memory alone), and a pass of the groups goes by it as by one more request, the last in
line:

- a check has a share in the demand of its group only while nobody who works with the models waits in it (`Demand::live` tells the two apart);
- it takes a card only once nobody was answered there for as long as the slice of the group, or its pause where that is longer: who writes to a model thinks
  between two messages;
- a run with a check's number has its card to itself, for nobody measured what it takes;
- it answers the check alone. Its mark is `held`, so the entry keeps the requests for the build, and a person's message on the machine's page waits in the
  same queue. The run leaves at once for any request of the group, one to a model on the other card of the group too, and the build starts by its saved line. A
  live voice talk and the model's own page go past that queue, so they are refused in words while such a run stands (`RunningCell::for_people`). The entry of
  the machine itself and the port of the model know of no check: whoever asks there is answered by the run that stands, with the check's number;
- a check asks nothing while somebody is answered on a card of its group, and for 5 s after (`OnDemandSwitch::seated`): a pass a second knows of a short
  request only that it was answered, and the check's own answer took longer beside it;
- what a check brought has no slice to stay for (`GroupSwap::brought`), until somebody who works with the models asks for it;
- a start that came to nothing closes the wish with a word and says nothing of the build: its requests are served as before. A run that got ready and fell
  later closes it with the same word (`CellView::fell_for`), and the group does not start it again.

A build in no group any more, and a run with a check's number that fell, are stopped past the lanes (`OnDemandSwitch::sweep`): the machine keeps a fallen cell
as failed, and that is no word on the build. Such a stop is asked once, as one of a lane is, and again 30 s after its machine said no; the group does not start
the build while it is under way. A person's «Start», «Stop» or «Restart» ends the check, and their order is carried out.

`ready` reads this controller's memory: it asks no machine and reads no document, and a pass once a second writes what it says. The word is as old as the
pass's reading of the requests, not as its end: a pass waits for a machine that takes a start or says whether its model is ready, and nobody knows meanwhile
who came. A word older than 3 s is no leave to ask (`Wishes::ready`).

**What the pages say.** A run of a check says `check: {passes}` in the row of its build, in `GET /api/topology` and in `GET /api/on-demand/groups`; null is a check of
the saved number of passes, including a quiet run. The machine's page says it in the state line of the path (static/js/check-run.js).

`fleet/agent_run.rs` is not the way of a check: it makes a build of its own for the draft of an agent, under that agent's key, and starts a build that is kept by its
saved line alone.
Tests: `switch/check/`, `switch/page/check/`, `variant_run/`, and those in `nominations/variant.rs`.

## `fleet/cell_doorway.rs`

The way from the controller to one cell: through its machine's scout. Since step 7 of the owner's plan (Papyrus
`caravan-scout-port-lease`, 2026-11-08) a cell listens on its machine's loopback alone (`rules::CellDoor::LISTEN`, which
the command builders write as `--host` and every cell server of `cells/` binds), and the machine shows the network one
port of the caravan, its scout's. `CellDoorway::of(app, host, cell)` is the scout's address as its machine reported it
(`agentUrl`), the fleet token's field, and the cell's name; `url(path)` is `<agentUrl>/api/cell/<cell><path>`, the scout's
door, which hands the request to the cell on the loopback as it came and every byte after it both ways (the scout's
`cells/door.rs`). A question ends with its asker: the door sees that whoever asked has left whatever the cell does, over a long
request the cell does not read too, and closes the cell's side half a second later (`cells/passage.rs`, issue #781). A cell stopped
in its tracks does not even take the connection: while the door waits for it, 5 s at the most, it looks at the asker once a second
(`Door::reached`, issue #772). Only an end that stands behind a body nobody has read yet is not seen there. So nothing
of the controller's may end its half of such a connection and go on waiting: it is answered only while it takes the answer.
Everything the controller asks a cell goes this way: the health and the `/props` the board's cell rows
read (`RemoteCells`), the voice and text questions of the Talk tab (`CellTalk`), and a live talk's WebSocket
(`CellLive`). A machine that reported no scout address with its port has no way to its cells: a row then says its health is
not known, never "down". Before, each of these asked `<machine ip>:<the cell's port>` straight over the network, and only
the owner's firewall rule kept anyone else out; the board drew whom the firewall let in (`firewall`), whether the
controller reached the port (`reachable`) and the rule to open it. Those words are gone with the way. A scout older than
2.48.0 has no door: a start on its machine is refused with "update the scout" (`ScoutStart::OPENS_ITS_CELLS`), and the
scout takes the release at its machine's next report. Every slot loses its `HOST` once, at the start
(`ListenAddressRetired`): the address is the caravan's word, not a setting of the cell, and EXTRA_ARGS cannot say
`--host` or `--port` again (`LlamaArgs::CARAVANS_OWN`).

## `fleet/cell_live.rs`

A live talk with a running cell over the cell's own WebSocket, through the controller (1.3.612): `GET /api/cell-live`
opened as a WebSocket. A runner says it talks live in its `LiveSpec` (`domain/runner/specs.rs`: the cell's path —
MiniCPM-o's `/backend` — and the protocol the board's window speaks there). `CellLive` finds the cell as the voice
window does (`CellTalk.cell`: running, with a config), opens its WebSocket through the scout's door (`cell_doorway.rs`) with the browser's own handshake (`LiveAsk`:
the key, the version, the extensions and the protocol go on; the page's Origin and the board's cookie do not), checks
the 101 and its accept (`CellAnswer`; anything else is 502 with the cell's line) and hands that answer to the browser.
From then on it passes the bytes both ways, unparsed — the client's masked frames one way, the server's frames the
other — until a side ends or both are silent for five minutes (`BothWays`, `fleet/both_ways.rs`, which a cell's page passes its
bytes with too: the bytes each way, and what ended it, go to the log). A plain GET of the path answers what a talk would reach and the cell's answer to its health, so the window
can tell a door that drops WebSocket from a cell that is down. The health is asked where the build's run says it (`CellTalk::health_path`, the one
place the talk asks it by too): an engine ID with a line of its own may name another path than its engine does (issue #772). Admins only (`RouteAccess.ADMIN_GET`): a talk sets the
model talking, as the voice window's POST does; the session cookie is SameSite=Lax, which a browser does not send with
a WebSocket another site opens.
Key classes: `LiveAsk`, `CellAnswer`, `CellLive`.

## `fleet/cell_page.rs`

A cell's own page, reached by its name through the controller (the owner's choice of 2026-11-08, Papyrus
`caravan-duplex-https`). PersonaPlex serves its page from the root of its server and finds its files and its WebSocket
(`/api/chat`) from the root of the name it is opened at; a browser gives a microphone to a secure page alone. So the page has
an https name of its own on the reverse proxy — the cell's `PAGE_URL` — and the proxy leads that name to the controller, as it
leads the board's, passing the browser's `Host`, `Upgrade` and `Connection` on as they came (DSM's rule does:
`proxy_set_header Host $http_host`). Before every rule of the board's, the server asks `CellPages::asked(head)` (`web/server.rs`
`Connection::one`): a request that came over https through a reverse proxy (`X-Forwarded-Proto: https`, its first scheme)
and whose `Host` is the name of a cell's page (`PageName`: the host of the address, in small letters, the port cut off — the
same name a browser puts in `Host`; held to `contract/cell_page.json`, column `name`) goes to that cell whole, whatever its
path, the WebSocket too. Of the cells the board keeps a config of, those whose runner serves a page (`PageSpec`) and whose
address has the name; of those, the one that runs (`CellTalk.cell`). None runs: its refusal (409 «cell … is not running …»), or
all their words; two run: 409, naming both, and nothing is guessed. `PageAsk::answer` opens a connection of its own to the
cell's machine's scout (`CellDoorway::dial`), writes the head for the scout's door (`/api/cell/<cell><path>`, the scout's
address, the fleet token; the browser's `Host` and any token it sent stay here, every other field goes on), then the body's
first bytes, and passes the bytes both ways (`BothWays`) until a side ends; the connection ends with it, as the scout's door
ends its own. A WebSocket's talk is in the log, its start and its end (`cell-page <cell> (<name>) /api/chat … opened`, `… ended
(cell): N B up, M B down, S s`); a page's files are not, a refusal is. The page is open to whoever reaches its name, as it was
while the proxy led to the cell's own port: the board's session stays with the board's name, as its host-only cookie does. A
request that did not come over https through a reverse proxy is no page's — the page needs https for its microphone anyway —
so a scout, the proxy or a client that asks the controller at an address some page names by mistake is answered as before, and
the board stays reachable at its plain address even if a page took its https name.
Key classes: `CellPages`, `PageAsk`; `PageName`, `PageSpec` (`domain/runner/specs.rs`), `BothWays` (`fleet/both_ways.rs`).

## `fleet/model_card.rs`

What a port answers a client on `GET /v1/models`, asked on the operator's behalf
(`GET /api/agent-proxy-model-card?port=`). The controller asks the entry with the route's key: a client has no port of its own, and the key
never reaches the page. The answer is parsed (`entries`: every window name found, the one a client
reads first, the running server's `meta.n_ctx`, the trained window) and kept raw; a port that does
not answer is an answer too (`ok: false`, `status`, `error`). `windowLinks` lists every path on
which the port states its window: `Windows::paths` (`common/window.rs`), by what the port's question
reaches (`PortQuestion`, `topology/windows.rs`). Retrieve-model links use the ids the port itself just
named, so a port that did not answer gets none. Since 2026-11-02 no route's own port listens, so the
card of a port reads as one that did not answer.
Key functions: `proxy_model_card`.

## `proxies/ops.rs`

Cross-domain proxy actions sitting above the domain modules. `stop_agent_proxy_route` appends
`stopRequests` entries (by request id, or every active request on a port) to `agent-proxies.json`;
a running request looks there every 0.25 s (`Watch::check_stop`, `rust/crates/proxy/src/watch.rs`) and ends. (Reconciling the stored assignments
with the scouts' live reports went with the reports, 2026-09-24: the stored rows are the truth, and
a port no row claims stays until the operator deletes it.)
Owns: —.
Key functions: `stop_agent_proxy_route`.

## `proxies/service.rs`: the proxy, its child

The proxy is a child process of the controller, wherever the controller runs: there is no unit of its
own. The controller holds the entry's socket (`service/door.rs`, `ProxyDoor`) and starts each proxy with
it under descriptor 3 (`CARAVAN_ENTRY_FD`, `rules::EntrySocket`), so the entry never closes while one
proxy replaces another. A proxy file of before, which does not carry that word, binds the port itself, and
the controller holds no socket for it then. `start_proxy` starts it at the controller's start, with a
watchdog that looks every 500 ms (`proxy_tick`): a dead child is respawned on the same socket; a closed
entry has no child and no socket; an entry that moved kills the old child, so that its port is free now
and not when its last request ends; a new file of the program (`<root>/bin/caravan-proxy`, by its time and
size) starts beside the running one, on the same socket, and the old one is told to leave (SIGTERM): it
takes no new connection and finishes what it has (`rust/crates/proxy/src/drain.rs`). The proxies the
program before handed over (`hand_over.rs`) are told the same once this program's proxy runs, and are
reaped by their ids. The child's output goes to `logs/rust-proxy.log`, and it runs in a session of its
own, so it is told who keeps it (`CARAVAN_PROXY_KEEPER`, this process's id) and leaves when that one is
gone. `proxy_status` is the System modal's word on it.
Owns: the entry's socket, the child process handle + watchdog thread.
Key names: `Services` (`start_proxy`, `proxy_status`, `proxy_brief`, `held_for_hand_over`), `ServiceChildren`, `ProxyDoor`, `Leaving`.

## `fleet/controller_machine.rs`

`ControllerMachine` — which scout's machine is the one this controller runs on: its scout reports
the machine's hostname, and the controller knows its own (short name, any case). Since step 6.8
that machine's cells run through its scout like any other's; it is still the machine to show
first and the one whose panels the controller fills from its own monitor. `name()` is the computer's
short hostname, case kept — `topology.server.hostname`, the name the board gives the controller's
machine when no scout reports from it (a scout reports the same name). It replaced the
controller's own display name (`LLAMA_TOPOLOGY_SERVER_NAME`, no longer read), which Routing
had put over that machine's cells.

## `status.rs`

The composite dashboard state. `state()` is the `/api/state` payload: parsed config + field
metadata, paths, model catalog, the legacy single server's service status and
diagnostics (`legacy_port_props` is the probe of its port, asked only while its unit is active; a config that names no PORT is
answered "unknown", not asked on 8080),
CPU/GPU/memory and the project's own git info. That server's journal tail and
runtime summaries left the payload in 1.3.485: no page showed them, and each page load ran journalctl
and four HTTP probes for them. (Starting and
stopping `llamacpp-current.service` and its start-server.sh backups went with the controller's own
cells in step 6.9.) A llama.cpp build on the controller's machine left with #428: `status/llama_build.rs`
(its reading, `llamaCpp` in the payload, and the background job that rebuilt or restored it with
`scripts/install-llama.sh`) and the five `/api/llamacpp*` routes. The container on the NAS had no such
build, and llama.cpp is the package `engines/llama-server`, which an agent installs on a machine (#714).
`project_git_info` of an image build (no
checkout) has no branch: `branch` is empty, `baked` true, `head` the baked commit — it named the
branch "docker", and the board's chip read "git: docker".
Owns: —.
Key functions: `state`, `legacy_port_props`, `project_git_info`.

## `fleet/cell_ops.rs`

Server-cell lifecycle actions, each through the scout of the cell's machine; sits above `status`
because its handlers return the composite `state()`. `client_server_slot_add` declares a persistent
slot and reserves the next free port if none was given. `CellOps::slot_delete` (`cell_ops/deletion.rs`) deletes a cell, whatever its machine says (#772): a machine
switched off for good would keep the cell, its engine ID and its model file for ever. `CellOps::delete_answered` lets the autostart go, then
drops the record, then writes the answers about the pools, and only then asks the scout to stop the cell: while the record stands, a start of
the cell is let through, and it would reach the machine after the stop. The answer says what came of the stop (`stop`, `fleet/deleted_runs.rs`).
Deleting a model file goes the same way: its assemblies stop first (`models/gc/deletion.rs`, `stopped_for`), the file goes, and
each record after it by `delete_answered`, with one more stop. The same document write records the deleted id in
`topology.deletedCellIds` (#680). Both adoption and the write of a waiting record check this marker under the document lock.
A missing slot without a marker is recovered automatically, including historical deletions or lost markers after a rollback.

A boot query can precede the first heartbeat. A scout sends `X-Caravan-Autostart-Recovery: 1` on both requests.
A plain null keeps the request for the report and blocks offline fallback for that entry even across reboots.
Only an explicit deletion or move discards it, signalled by `forgetAutostart: true` on a null reply
or by `forgetAutostartIds` on a heartbeat, even before the boot query. Local entry revisions prevent an old
answer from deleting a replacement. The watchdog never relaunches a previous command on a null reply, including a
legacy controller's reply. A confirmed deletion or move also revokes the old run's restart, even when a retry
is due or waiting for the controller. The scout keeps `restartRevoked` on that process's record for re-adoption.
Registering a new launch replaces that record. Editing autostart alone never authorizes the old command again.
Without a refusal, an unreachable controller still leaves the previous offline rules in effect.
A legacy scout gets a refusal for an unknown slot.
When a heartbeat acknowledges recovery support and lists the reported cell on this machine with no refusal,
the scout asks once more for the current start request. A legacy controller cannot trigger that retry.
Explicit start, stop or autostart changes cancel queued and pending attempts. An ordinary stop keeps the next boot enabled. A retry never falls back to cached settings. `CellAutostart` (1.3.504) keeps a cell's autostart with its slot: the scout's kept request
makes a slot again where the controller lacks one (`KeptCells`), so a deletion takes the request away
first (`forget`). A request is kept by the cell's id since 2026-11-07 (scout 2.46.0), and there is no port move or swap
to follow any more. A scout out of reach keeps its request, and the answer says so (`autostart: {ok, error?}`). `server_cell_save_config` saves without starting (and refreshes the request the scout keeps
for an autostart cell). A save that says what it was typed over (`read`) is held to what is kept (`OpenedBuild::hold`,
`fleet/server_cells/opened.rs`, #787). Where the assembly was saved otherwise since, the save is refused with 409 `buildChangedMeanwhile` and the
names of what is changed, in the lock the write would be in. That is told before anything else that is wrong with the save: another hand's change may be the very
reason why it is wrong now. What is compared is what the board's row says of the assembly, so its marks and its last
runs are no settings; a number is compared by its worth, for a page writes 24.0 as 24. A save that says what is kept already takes nothing from anybody
and goes through: that is the second press after an answer was lost. A save without `read`, an agent's or an older page's, is not compared.
A cell whose runner serves a page of its own (`PageSpec`, PersonaPlex's `PAGE_URL`) has the
page's address checked for its form first — https, a name, a port and a path or none — and is refused whole otherwise
(1.3.613): the form hears why, and a start never reads the address. An address whose name is the one the save came by — the
board's own (`PageSpec::checked_beside_board`, the save's `Host`) — is refused too: while the cell ran, the board's requests by
that name would go to the cell's page (`fleet/cell_page.rs`). A save taken from a saved set carries its mark (`setProvenance`:
the set's id and name), kept beside the cell's config and stamped with the moment of the save — only the last set is kept, and a
save that names none keeps the mark already there (issue #205, `fleet/set_provenance.rs`). `server_cell_action` forwards start/restart (from the saved slot config;
command cells must have a COMMAND, llama cells a model), stop, and enable/disable (the scout's
autostart) to the scout; the controller's own host id is refused — it runs no cells since step 6.8.
Whatever is asked of an assembly nobody keeps any more — it was deleted in another tab — is 404 with the key `cellGone` (`ServerCells::gone`, #787): the page
says it in words, and `error` keeps the id for a script.
`script_preview` shows a script a command names, from this machine's home.
Owns: —.
Key functions: `client_server_slot_add`, `client_server_slot_delete`, `server_cell_save_config`,
`server_cell_action`, `script_preview`; `CellAutostart` (`CELL_AUTOSTART`: `forget`, `moved`).

## `fleet/deleted_runs.rs`

The model of a deleted cell (#772). It may outlive the record: the machine was silent, or a start was on its way when the record went. No page can
stop a model that has no record, so the controller does. `DeletedRuns::stop` asks the machine as the record goes and says in the words of a page
what it could not confirm: the machine is silent (`cellDeletedSilent`), is not on the board (`cellDeletedOffBoard`), or did not confirm the stop
(`cellDeletedRefused`). `DeletedRuns::heard` reads every report that was kept, a heartbeat's and a pull's (`FleetReads::told`). A cell it stops
is named by the report with a run (`AssemblyRuns::up`), stands in `topology.deletedCellIds` and has no slot (`Topology::deleted_and_gone`): a cell
brought back from a file of settings has its slot again, and a cell nobody deleted here is another caravan's. Ids are never given out twice
(`ServerCells::fresh_id`). The first such report leads to a stop at once, and the next one to another only after a minute (`AGAIN_SEC`). Each stop
runs on a thread of its own, after the document's lock is gone: the machine gets the answer to its report first. A report gathered
before the deletion does no harm: the machine answers that nothing runs. What is kept of a run with a check's passes (`VariantRun`, #778) goes with
the slot: neither its group nor its check knows of that run any more, and it is stopped here as any other.
The board has a row of a deleted cell only while a machine that is heard (`HostRecord::liveness`) names it with a run (`without_a_row`): what holds a card
is shown until it is stopped. The last report of a silent machine is older than the deletion, and a heard machine may go on naming a start that failed:
nothing on a page could take such a row away. Each machine is asked for itself: two may name one cell, by a report of before the deletion or after a
restore of one of them, and what one says takes no row of the other's run away (#787).
The library goes by the same: the file of its model waits for the stop on a machine that is heard, and is free on a silent one (`is_past`, asked by
`models/gc/reported.rs`). A machine switched off for good would hold that file for ever, for no page has the cell to stop.
Owns: when each machine was asked, in memory.
Key names: `DeletedRuns` (`stop`, `heard`, `due`, `without_a_row`, `is_past`).

## `fleet/set_provenance.rs`

The mark of the last set a cell was launched from (issue #205, the owner's variant B of 2026-11-20): `{id, name, takenAt}`,
the cell record's metadata beside its config — never a launch field, for the command, the ENV and the assembly rule read the
config, and a mark among them would be a setting. `asked` reads the mark a save carries and stamps it with the controller's
moment; `kept` reads a slot's mark for the board's row, null when none is kept. Only the last set is kept: a launch from
another set overwrites the mark, a launch not from a set keeps it. The id is the fact — the board names the set by the live
set's own name, so a rename survives; a deleted set leaves the mark unresolved, and the line above the meanings then says
nothing of the set, never «the config does not keep».
Owns: the `setProvenance` key of a cell's slot and of the board's server rows.
Key functions: `SetProvenance::asked`, `SetProvenance::kept`.

## `fleet/ram_plan/gate.rs`, `fleet/ram_plan/start_memory.rs`, `fleet/ram_plan/train/places.rs`, `fleet/ram_plan/train/places/`

`POST /api/cell-places` (#753, `BuildPlaces::asked`) says of every place of a machine — each card, then its memory — what one assembly takes there, what is left
and whether a start there would go. The step «Place» of the machine's page draws a row a place from it. There is one reckoning: a row is the preview the wagons are drawn of (`Train::preview`)
with the assembly laid at that place, so the step, the wagons and the plan of a drag show the same figures.

- **`starts` is the word of the start itself.** `StartMemory` is what a start tells its scout of memory, read once for the request of a start and for this question. `StartGate` makes the
  three checks the scout makes before it leases a port, by the rules both programs share (`rules::PromiseRoom`, `rules::ScopeSizing`), with the running copy of the assembly set aside. What the
  controller refuses by itself is refused here too, in the same words: `now.refusal` for the assembly as it is kept, `refusal` of a row for a place its engine cannot take. A figure the report
  does not say refuses nothing. A peak of past runs refuses nothing either (`byPeak`, #712).
- **One list of what refuses a start.** `CellOps::would_start` makes the request a start would send, with nothing asked of the machine: the group's word, the engine's version, the scout's, the fast
  disk nobody chose, the trust in the model's code, a file of the model nobody has. The on-demand groups look at their starts by the same list (`check_start`). A refusal of it says nothing about a place,
  so the rows keep their figures: it stands in `now` and in the plan.
- **The plan's `start`** (`Train::plan`, the answer of `POST /api/cell-ram-plan`) is that word on the settings the plan proposes and on the machine as it is after the stops the plan names
  (`Train::after_stops`, `ScoutStart::on`). A page stops a running assembly for a plan only after it reads `starts: true` there.
- **`freed`** says that a row counts others as stopped: those `evict` names for its place, or the one its on-demand group stops before it. `now.starts` counts no stop, for a start by hand makes none.
- **Where it stands.** `now` is the place of a kept assembly: the cards its settings name, the cards of its run, or the card its on-demand group puts it on. A group picks the place of its assemblies, so
  every other row of such an assembly is closed (`onDemandPicksPlace`).
- **The best place** (`best`) is the card that takes the whole assembly with the most to spare, else the one that sends the least of it to the machine's memory. Nothing is advised to an assembly that
  runs, to one whose group picks its place, and where it stands on a card that takes it whole.
- **What is written with a move.** A move lays a fresh `FIT_TARGET` and a fresh count of threads (`Train::settle`): the old ones were counted for another place. A model larger than the share of a card its
  engine takes gets its part in the machine's memory raised (`Train`, `rules::ShareRoom`; `contract/card_share.json` holds the page's copy of that rule).
- **Who may ask what.** A viewer asks of kept assemblies alone, by `cellId`; settings in its request are not read. A plan, a new assembly and `evict` are an administrator's. The machine is asked nothing:
  the answer goes by its last report, and a silent machine is a 502.
- **The words of a split on one card** (`Train::check_split`, #794). A split mode, a primary card or shares kept in an assembly that stands on one card, or on none, place nothing there. Its
  wagons are drawn without them, `layout.mode` and `layout.shares` are null, and the words stay in the assembly. Over two cards they are checked as before.

## `fleet/start_refusal.rs`

The last refusal of an assembly's start (issue #346): the refusal's own answer `{error, key, params}` (`AppError::answer`) and `at`,
the controller's moment, kept in the assembly's slot as `startRefusal` — in the admin document, so it outlives a restart, and one per
assembly, never a list. Before it the refusal of an on-demand group's start rule lived in one popup line, and the row of the assembly
had no reason to show. `OnDemandGroups::lets_start` keeps it — every start the controller asks passes there: the board's,
an agent's, the group's own; a new refusal replaces it; a run heard to begin erases it (`AssemblyRuns::follow`); the slot deleted takes
it along. Switching the group off does not erase it: the record says what was refused and when, the page reads the group beside it.
The refusal calls an assembly by the name its group's list shows (`GroupRules::name`) and a group by its cards, as the pages do (#787):
the ids of both stand nowhere in the words or in `params`. A refusal kept by a release before keeps its ids until the next start.
The board's server rows say it as `startRefusal`, null for none.
Owns: the `startRefusal` key of a cell's slot and of the board's server rows.
Key functions: `StartRefusal::keep`, `StartRefusal::erase`, `StartRefusal::kept`.

## `fleet/default_cells_retired.rs`

The default cells of 2026-11-05, retired on 2026-11-07 (Papyrus `caravan-scout-port-lease`, step 1). From 2026-11-05 every
folder of the library got a cell on every machine at each start: a slot with a reserved port and one more fact,
`defaultFor`. On 2026-11-07 that was 51 of the 85 ports of the big machine, none ever started, and one took an `mmproj` file
for its model. The owner chose: a cell holds a port only while it runs, and a default cell becomes a preset — the
maker's numbers, offered by the launch builder as the model's own set (the maker's sets of `GET /api/launch-sets`), with no
slot and no port until a launch of them is started. A step of the start's migrations looks at each marked slot once: one the
preset gives back whole — its config is the numbers of its folder the cells were made of (`MadeOf`: the table as commit
8ce68ebad left it, kept as history since #651 says the table in flags) with at most a file, the names the pass
gave it, no note, no hours of a release before #766, no command history — goes, kept as it was under `topology.defaultCellsRetired` (`at`,
`slots` by key) and its rows dated as in a deletion (`CellOutputs::dropped`); one that holds more is the
operator's cell now and only loses the mark. `cacheModels` is not the operator's here: a start asks it again, and the
record keeps it. No code makes the mark any more, so the step finds nothing after the first start.
Owns: `defaultCellsRetired`.
Key functions: `DefaultCellsRetired::migrate`, `DefaultCellsRetired::given_back`.

## `routes/`, `web/server.rs`, `web/table.rs`, `web/exchange.rs`

HTTP route tables and the request handling. A topic's routes are a `Routes` table in `routes/<topic>.rs`:
`(path, function)` rows for GET, POST and DELETE. `AllRoutes::table` (`routes/mod.rs`) adds them, and a path
twice stops the program at the start. Prefix routes are the only prefix matches — `/api/monitor/` (whose kind is all the rest of the path, so a closed
one has one spelling) and the `/js/`, `/css/` static subdirs (a name of letters, digits, `.`, `_`, `-`, no traversal) — checked before the
exact ones. A POST reads the body before the path lookup (empty → `{}`, anything but a JSON object → 400,
chunked → 411); every verb answers with the status an `AppError` carries. `Exchange` provides `send_json`,
`send_file` (mtime+size ETag with `Cache-Control: no-cache` — a new release shows up immediately, unchanged
files answer 304) and `read_body`. `AdminServer` serves HTTP/1.1 with connections kept, one thread to a
connection; a panic ends the one request it is in. `Admission` (`web/admission.rs`, issue #735) is its intake: 8 places of work for the
reads and a scout's report, a wait of up to 20 s in which the client is looked at every 100 ms (`Exchange::client_left`) — gone, the
request ends with no work; still there after 20 s, 503 — and 256 connections at most, past which a new one is answered 503 on the
listener's thread with no thread of its own. On 2026-12-21 the NAS's controller worked every request the board had given up to its end:
1939 threads waited for the admin document's lock. The pages' files (`RouteTable::add_files`), health, a machine's reads, a cell's
live talk and the operator's writes take no place. No route answers DELETE since #762 (`/api/hf/local-file` was the last one); static pages `/hf`,
`/board` (`/` redirects here), `/machine`, `/routing` (`/router` redirects), `/models` and `/system` come from
`static/`, and `/login` and `/setup` from the program's own files (`web/page_shell.html` and the two forms). These two load no module of `static/`: their words, in
the six languages, stand in the file, and what they say of a caravan that did not answer is held to the other pages' words by `scripts/test_js_i18n.py` (#787).
`Guard` (`web/server.rs`) lets a request through by `RouteAccess`. Before the routes and the `Guard`, a request for a
cell's own page — over https through a reverse proxy, its `Host` a page's name — is the cell's, whole (`fleet/cell_page.rs`).
Through the NAS's reverse proxy every request of the board asks that question, before the intake; it is answered from a copy of
the pages' names (`PageIndex`, in `App`), which the admin document's store tells every change under the document's lock
(`Store::follow`, a `Follower`). The copy is the last finished change's: a request of the board never waits for that lock and marks
nothing changed. A name the copy knows makes a page's request, and which cell takes it is read from the document itself, every cell
of the name and its machine in one look (`CellPages::way`, `RunningCell::in_doc`): a cell that lost the name gets nothing, two
running cells of one name are a 409 and neither gets a byte, whether or not their machines said their scouts' addresses, and a name
no cell holds any more is the board's (issue #735). The copy and the way read a cell's runner by the packages added by link of the
same document (`EngineAdds::linked`, once a walk, `RunnerRegistry::for_fields_by`), never by the registry's last reading of them:
an import that brings a package's `[page]`, or takes it away, holds from its own change. A set of added engines that does not read
gives a cell of a package added by link no page until it reads again. The walk costs 67 µs (median, release, Mac mini) with 94
builds and 5 packages added by link of 17 KB each, at every change. The intake looks at the client before every place, a free one
too.
Owns: the route tables.
Key names: `AllRoutes`, `Routes`, `RouteTable`, `AdminServer`, `Exchange`, `Guard`.

## `web/access.rs`

`RouteAccess` — who may call a route: open (`/health`, `/api/health`, `/healthz`, `/openapi.json`, `/api/packages`,
the login and setup pages and their POSTs, `/api/auth/me`, the favicons, and the two files a new machine
takes, `/scout/install.sh` and `/scout/bundle.tar.gz` — the bundle of the kind of machine `?platform=` names), the machine endpoints on
the fleet token
(`X-Caravan-Token`), `/metrics` on the fleet token as a header or a Bearer token or a session, and a
session for everything else — a viewer account may call every GET but `ADMIN_GET` (the raw routes
file, which holds the clients' keys, the settings file with or without its secrets, the text of a script a command names, a build's log, an adapter's file, a cloud account's sign-in, the models a provider lists, the `btop` snapshot, and a talk with a cell, live or by messages, among them) and log out. The guard that enforces it is
`Guard` (`web/server.rs`): a viewer's `GET` of one is refused with the key `onlyAdminSees`, which every page says in its language, and so is the `POST` that
reads the line of a build, `/api/llama-command-preview` (`RouteAccess::reads`). What the other answers hide from a viewer is `config/shown/`, above. The document that states who may call what is `routes/openapi.json` (`security` and
`x-caravan-roles`), and `rust/crates/admin/tests/contract.rs` holds the file to the routes.
Owns: the open and machine path sets.
Key names: `RouteAccess` (`kind`, `viewer_may`), `Access`.

## `routes/openapi.json`

The admin API as OpenAPI 3.1, served at `GET /openapi.json` (open) — the home rule: every app serves its
API description there. It is a file: it was written out of the Python route tables and their docstrings
while they stood, and is edited by hand now. `rust/crates/admin/tests/contract.rs` holds that every route is
in it and nothing else is. What each handler's code did not show — a query or body passed on whole — is
marked "may read more" (`x-caravan-query-complete` / `x-caravan-fields-complete: false`), never drawn as
"reads nothing"; field types and answer shapes are said to be not described yet (level 1).
`scripts/check_api_spec.py --write` renders the same document into [http-api.md](http-api.md) between two
markers. `info.version` is the commit `/healthz` names — the home network's deploy check compares the two
(Papyrus apps-openapi.md) — the controller's version when none is known, and `info.x-release` the controller's
version.
Owns: nothing mutable.

## `packages.rs`

`GET /api/packages` (open, like `/healthz`): what the running controller is made of, named as osv.dev
names it, for the vulnerability check of the home network (Papyrus apps-packages.md) —
`{version, runtime, os, packages}`, each package `{ecosystem, name, version}`, `version` the commit
`/healthz` names. The list is the crates the programs were built with (`crates.io`, from
`bin/rust-packages.txt`, which the release's build writes with `cargo tree`) and, in the image, Debian's
installed packages (`Debian:<release>`) — by their SOURCE package and the source's version, the names Debian's
advisories use (libc6 is glibc, a rebuilt `+b1` binary is its source's version). A system whose packages it
cannot read (Ubuntu, Debian without a numbered release or without dpkg's status file) is `os.listed: false`;
one it cannot tell is `os: null`. A controller run from a build tree has no such file and lists no crates.
Owns: nothing.
Key names: `InstalledPackages` (`listing`, `system`, `crates`, `debian`).

## `main.rs`, `startup.rs`

Entry point. `Program::run` refuses a container without its two settings and a bad set of port ranges, opens
the board's socket on `LLAMACPP_ADMIN_HOST:PORT` (or takes the one the program before handed over, `hand_over.rs`),
makes `App`, reads the route tables, runs `Startup::run` and serves forever: what comes during the start waits in
the socket's queue. Two flags are their own programs: `--health`, the container's check of itself (the image has no other
tool to ask with), and `StoreProbe::CHILD_FLAG`, a look inside a store as a child process.
`Startup::run`: a data folder this process cannot write stops the start; then the proxy and its watchdog, the
one-shot migrations (a step that fails says so and the rest go on; the last retires the models' default cells,
`fleet/default_cells_retired.rs`), the built-in client, the pools' rows of the machines, and the background threads (`startup/background.rs`): the first walk of the models folder, the board's first read over the
journal, the monitor sampler loop (1s cadence), a one-shot refresh of the clients' cloud fallback marks
(writing `agent-proxies.json` only when something changed), the 6-hour threshold
refresh loop, a minute's giving back of freed memory, the GPU driver's watch and the machines'
power-off schedules (`HostPower::start_thread`); then moves of models left unfinished go on. Last the controller listens to the machines (`Listening::begin`, `fleet/listening.rs`: the
journal of the assemblies' runs is told how long nobody did and is read, and every scout is asked for its report), and only then the release watch starts: a
controller that never listened hands its place to nobody.
The release watch (`release_watch.rs`): when `CARAVAN_ROOT` is a link and comes to name another folder, the process
starts the new release in its own place (`InPlace::restart`, `hand_over.rs`): the children the container's restart used to end
with it are ended (all but the proxies), and `exec` starts the program it was started as, handed the entry's
socket, the board's, the proxies that run and how long the way out took (`CARAVAN_HAND_OVER`). A release whose controller does not carry that
word is started the old way: the process ends once the proxy's state file shows no request running, ten minutes
at the most, and the container's restart starts it.
Owns: thread startup order.
Key names: `Program`, `Startup`.

## Invariants for contributors

- **Layering.** A crate depends only on the crates below it, and the compiler holds it so.
  `scripts/check_rust_contract.py` holds the rest of how the Rust is written: a function outside
  an `impl` needs a written reason, no global mutable state, no `unwrap_or_default` without one.
  The rules and their reasons: [rust-code.md](rust-code.md).
- **Atomic writes.** Config/state files go through `files::AtomicFile` (a temp name beside the
  file + a rename); never write shared JSON files directly.
- **Paths.** Every path and env-driven constant comes from `AdminPaths` (`paths.rs`), read once.
- **File ownership.** The controller writes `agent-proxies.json` — always through
  the file's writer queue. `ProxiesConfig::change` normalizes the document and skips an unchanged write. A
  settings import replaces it in the same turn (`ProxyStore::replace`). It only *reads* `state/agent-proxy-state.json` and `logs/proxy-events/*.jsonl`; the
  proxy owns those. The credential document has one writer in both programs,
  `files::CredentialVault`.
- **Routes.** A route is a row of a `Routes` table; a path twice stops the start. Only
  `/api/monitor/`, `/js/`, `/css/` may be prefix-matched. A new route needs its entry in
  `routes/openapi.json`, with a summary of one line: `scripts/check_api_spec.py`. The same guard holds that a page
  (`static/js`) asks no path the document does not name (#760).
- **Crates.** Every third-party crate has its reason in `scripts/check_rust_contract.py`; a new
  one fails the guard until it does.
