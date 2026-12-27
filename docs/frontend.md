# Frontend module reference

**A note on names.** Since 1.3.575 the UI calls the page of clients, pools and models **Routing**; in code it is
still the *Routing*: `routing.html`, `/routing`, `data-t-page="routing"`, the `routing-*` test names, the `pb-*` classes and
this document's "Routing" all mean that page. Only what a person reads was renamed (strings in every language, the
`<title>`, the `<h1>`, the prose docs); a rename of the identifiers would break the testability contract
(docs/testability.md) for nothing a person sees.

The UI is native ES modules under `static/js/`; those named `hf-*.js` are the `/hf` page's.
There is no bundler, no framework, no npm and no build step: the browser loads `/js/main.js` as a
`type="module"` script and follows real `import` statements from there. The core was split out
of a single 26,720-line `static/app.js`.

The pages, which share the code (`scripts/check_header.py` holds this table to the pages there are):

| page | route(s) | entry | notes |
|---|---|---|---|
| `static/index.html` | `/board` (`/` and `/index.html` redirect) | `/js/main.js` | the topology board (main app) |
| `static/index.html` | `/machine?host=<id>` | `/js/main.js` | one machine's window: the same page, which shows that machine's whole card alone (board-view.js) |
| `static/routing.html` | `/routing` (`/router` redirects) | `/js/main.js` | standalone router workspace; an inline classic script sets `window.ROUTER_STANDALONE = true` — it runs immediately, before the (deferred) module executes, so `main.js` sees the flag. Deep-link a router with `?id=<routerId>` (default `router:default`) |
| `static/hf.html` | `/hf` | `/js/hf-page.js` | HuggingFace model browser: search and filters over the list on the left, the repository on the right, the selection and downloads in a dock along the bottom; it says its words from a table of its own (`hf-text.js`) and shares the rest of its code, the shared dictionary included, with the other pages |
| `static/models.html` | `/models` | `/js/models-page.js` | places (this disk, libraries), filters and the model tree in columns: what a model is for and its trained context, sizes here and in the library, cells, downloads, moves, cleanup |
| `static/system.html` | `/system` | `/js/system-page.js` | seven rows: Caravan, Scouts, Models' disk, Card driver, People and sign-ins, Agents, Settings file; each with a dot, a state and what opens under it (#768) |
| `static/engines.html` | `/engines` | `/js/engines-page.js` | the caravan's incidents, the table of the engine IDs with what each opens, and the endings of one weight file (#760) |
| `static/params.html` | `/params` | `/js/params-page.js` | the aliases of the engines' launch parameters: the list on the left, the editor of the one chosen on the right (#649). An old `?tab=engines` link goes on to `/engines` |
| `static/quants.html` | `/quants` | `/js/quants-page.js` | what a quant's name says: an example of a choice, one list of the quants the caravan knows, the formats beside a model (#274) |
| `static/tokens.html` | `/tokens` | `/js/token-counters-page.js` | what the caravan generated in a period, by client and by model, in one table (#273) |
| `static/benchmarks.html` | `/benchmarks` | `/js/nominations-page.js` | the nominations: models checked by tasks of the operator's, their answers and the judges' marks (#777) |
| `static/hardware.html` | `/hardware?host=<id>` | `/js/hardware-page.js` | what a machine is made of, how fast its parts are linked and the paths a model takes through them (#109) |

Serving: the controller (`rust/crates/admin/src/routes/pages.rs`) serves every static file through
`Exchange::send_file`, which sets an mtime+size `ETag` and `Cache-Control: no-cache` — the browser
revalidates every load and gets a 304 when unchanged, so a new release is picked up immediately and
**no cache-busting `?v=` params are needed** (the favicon's `?v=2` is the one deliberate holdout).
`/js/<name>` and `/css/<name>` are prefix routes; adding a module is just adding a file.

CSS is cascade-ordered files under `static/css/`. The board's page, Routing, `/hf` and `/models` link the slices in this exact order:
`base`, `topology-board`, `board-details`, `modals`, `cards`, `form`, `monitor`, `nodes`, `hf`,
`onboarding` (`/models` skips `hf`) — plus `hf-page.css`,
linked last and only on `/hf`: the page's own layout, written for it rather than sliced. A page written later links the few
slices it needs and a file of its own after them. The slices are
**contiguous slices** of the old `styles.css` — class families interleave heavily, so regrouping
rules across files would reorder equal-specificity rules and change the cascade. Add new rules to
the file whose range they belong to; never move existing rules between files (some slices even
start mid-topic — `form.css` opens with a comment referring to a rule in the previous slice).
Files written later for one subject sit among the slices (`cables`, `columns`, `fold`, `pool-board`, `pool-tiles` — the cards' tiles
and the marks of what a model does, issue #754 —, `river`, `swap-strip` — the strip of a group's swap, which Routing and the machine's page both draw, issue #746), and `machine.css`
(1.3.630, the machine page's head) is linked last on the board's page. `ui.css`
(1.3.627, the parts below) is linked second on every page, right after `base`: its classes are all `ui-*`, so no slice's rule
names them, and a screen moved onto the parts keeps its own layout in its own file, linked after it.

## State model

`static/js/state.js` carries the two central objects:

- `state` — the `/api/state` payload (controller service, runtime, CPU/GPU, config).
- `topology` — the `/api/topology` payload (clients, nodes, servers, proxies, routers, cloud).

Both are exported **live bindings** (`export let`). Importers always see the current value, but
only `state.js` may rebind them — writers go through `setState(value)` / `setTopology(value)`.
Under ES modules, assigning to an imported binding is a runtime `TypeError`:

```js
import { topology, setTopology } from "./state.js";

topology = await api("/api/topology");    // WRONG — TypeError: assignment to imported binding
setTopology(res.topology);  // right — rebinds inside state.js, every importer sees it

ui.usageStatsModalOpen = true;            // fine — property write on an imported object, no setter needed
```

This bug class actually shipped once: after the module split, fourteen sites still rebound imports
(`topology = ...` in topology-dnd/cloud, `state = ...` in llama-edit,
`_topologyRenderPending`) and were fixed in commit `9de2510` by converting them to setters. The
repo audit for this greps for `importedName =` assignments — keep it clean.

Setters that exist for exactly this reason:

- `setState()` / `setTopology()` — `state.js`.
- `markTopologyRenderPending()` — `topology-render.js`; foreign modules (model-meta, remote-cells)
  defer a render during user interaction through it.

The `ui` object in `state.js` holds modal flags (`usageStatsModalOpen`, `topologyCloudModalOpen`), usage-stats
scope/days/edits, `pendingConfirm`, `latestSystemMonitor`, and the per-tick fingerprint cache
(`_lastActivityFingerprint`). Property writes need no setters. **New
flags written from more than one module go here.**

Everything else follows one convention: module-local mutable state lives in the module of its
**only writer** and is exported for readers. Examples: `activeView` / `_lastStructureFingerprint`
in topology-render, the pending-operation Sets in remote-cells, the monitor timers in polling, the
history filters in history, the account window's busy flag in cloud.

## Render & polling pipeline

`topology-render.js` orchestrates everything:

- `renderAll()` — language/theme, the header git chip, the System sections this page has, and
  `renderTopology()`. Runs on load and on a language switch. (The classic single-server view and
  its panels went with the controller's own cells in step 6.9.)
- `renderTopology()` — a **full `innerHTML` rebuild** of the board: the clients column, the router
  stack plus every modal shell, the nodes lane, GPU cards. It then re-binds all delegated handlers
  (`bindTopologyDragAndDrop()`) and per-render buttons. A full rebuild resets CSS animations and
  drops an in-progress drag, so it must not run on every background tick.
- `refreshTopology()` — `GET /api/topology?since=<the version the page holds>` with `If-None-Match` (`TopologyAsk`, topology-ask.js, issue #85): a 304 keeps the copy, a set of changes is laid over it in one place (`TopologyMerge.apply`, topology-merge.js), a whole picture is taken as it is — the rest of the page always gets a whole picture → `TOPOLOGY_READINGS.land()` (a reading older than what the page holds is dropped: `state.js`) → `applyTopologyUpdate()`, which decides:
  1. user mid-interaction (carrying a card or a pool row, using a text field or a select with the
     keyboard, a press still down) → set `_topologyRenderPending` and do nothing; `flushPendingTopologyRender()` runs when the
     interaction ends. Two fields put nothing off: one in a block no drawing replaces (`data-survives-render`), and the
     field of a conversation with a model, which the drawing gives back as it was (`CellChatPage.keeps`, cell-chat-page.js).
     A press puts the drawing off because what it holds, drawn anew, is another element when it is let go, and the browser
     sends no click (`pressHeld`, issue #764: «Save note» pressed over a drawing that waited for its field saved nothing, 0 of
     10). It is read off the browser's own `:active` and nothing is kept of it, so nothing says that it is over: the drawing
     that waits asks again every 60 ms. The reading of the groups, which writes the launch block of a machine's page by a beat of
     its own (`GroupRead`, polling.js), waits for the end of a press with that drawing;
  2. `topologyStructureFingerprint(topology)` differs from the last render → full `renderTopology()`;
  3. otherwise → `syncTopologyLive()` patches only the volatile numbers in place (a silent
     scout's report age on its node, CPU/RAM, t/s, download % and a load's progress, what each
     cell's processes hold — its RAM and GPU badges on the line and the card, the window's two
     tiles and its cards' figures, `CellMemory.patch` — GPU util/VRAM bars, sparklines) and
     redraws cables — DOM, animations and drags survive.

The fingerprint covers graph identity only: which cards/handles/cables exist and how they connect
(clients and their agents, hosts and whether their scouts answer, servers with their **phase**,
GPUs, proxies, the pools with their steps and ports, the order the servers', the clients' and the pools' cards stand in (issue #772: the
last two were only ever sorted here, and an order made in another window was not drawn), the stamp of the models list the page holds,
on a machine's page what the engines' catalogue calls the engines its models are marked for (issue #760),
view mode, open modals), and one thing more: what each cell of the machine whose page is open says of its
failure (`falls`, `CellError.fingerprint` of cell-error.js, issue #764). A scout starts a fallen cell again by
itself, and a start that dies between two readings leaves the phase as it was, `error`, with another reason:
the page kept the first one until it was reloaded. What goes in is every word the pages say of a failure —
the reason, the last lines, the count and the moment of the last fall, why the machine gave up — and no figure
that moves with each reading.
It deliberately **excludes** fast-moving numbers. Any phase transition (`downloading` → `loading`
→ `running`) is structural and forces a full rebuild; the numbers inside a phase are live-patched.
A number in neither is drawn once and then shown frozen as if it were live: until 2026-11-07 a
cell's memory badges were, and a voice cell's badge said "GPU 0.3G" — what its process held in the
first seconds of its start — for minutes while it held 2.4. The patch's old writes of a card's
`[data-live-tps]` and `[data-live-ctx]` went at the same time: no card had drawn those hooks
since the card's redesign (June 2026), so the context used was never patched.
Around rebuilds, `parkLaneStats()` / `mountNodeTelemetry()` (topology-nodes) move the live chart
elements out of and back into the board so their canvases are never destroyed by `innerHTML`.

**The card of a cell is classes (#687).** `nodeServerCardHtml(node, s, options)` of topology-nodes.js is one line over `ServerCard`
(server-card.js), which builds the parts a card is made of, each reading the ones above it and no other: `CellLife` (where the cell stands: its
phase, what is being done to it, its status line), `CellMake` (its settings, runner, jobs and engine), `CellChips`, `CellPlace` (where it
computes, its memory badges), `CellLabel` (its names and library path), `CellBody` (the block of its model), `CellControls` (▶ ⏹ ↥ ✕ and the
lifecycle bar), `CellError` (the words of a start's death and the error blocks) and `ServerLine` (its folded line, its window and its entry
on the machine's page). `CellName`, `CellWay`, `LaidRow` and `LaunchFacts` are in cell-name.js, what «Build details» say of a cell (`ServerDetail.rows`) in
server-detail.js. An assembly at work is stopped before it is deleted, so its ✕ waits. On a machine that says nothing (`node.online` is `false`, its first
report since the controller's start awaited too) ✕ waits for nothing but this page's own press: a deletion asks nothing of the machine (`canDelete`, #772).
`scripts/test_js_board_html.py` holds the whole HTML of the board's functions, byte for byte, to
`tests/golden-board/topology-nodes.json`: a change of the board that is meant is written again with `--write`.

Poll cadences:

| endpoint | cadence | driver |
|---|---|---|
| `/api/state` | once, when the page opens | `polling.js` `loadState()` |
| `/api/project-git` | when the page comes back into view — the tab shown again, the window focused (the header's checkout chip; it comes with `/api/state` on opening, and the beat read it every 1.5 s until issue #84, 17 requests in 40 s, though it changes only with a deploy) | `polling.js` `CHECKOUT_CHIP` (`CheckoutChip`), bound in `main.js` |
| `/api/topology` | 1.5 s — the live beat (self-rescheduling timeout) on the main board and a machine's page; on Routing too (`refreshRoutingState`, 1.3.691: until then nothing read it again once the page was open); also refetched after most POSTs. Each read names the version the page holds (`?since=` and `If-None-Match`, issue #85): nothing changed — 304 and no body; something did — only what changed | `scheduleLiveRefresh()` → `refreshLiveState()` → `refreshTopology()` |
| `/api/models/rows` | only when the topology's `modelsStamp` differs from the page's — a model downloaded, moved or deleted since the page opened | `model-list.js` `MODEL_LIST.follow()` in `refreshTopology()` |
| `/api/topology` (start watch) | every 2 s while a remote server is resolving/downloading/loading; stops itself | `remote-cells.js` `startRemoteStartWatch()` |
| `/api/system-monitor` | 1 s while a monitor runs; feeds `ui.latestSystemMonitor`; on Routing it drives the live stats | `polling.js` `startTopologyMonitor()` / `startSystemMonitor()` |
| `/api/on-demand/groups` | 5 s; on a machine's page beside the monitor, whose answer it does not wait for (#772); on Routing after an answer of the monitor, and beside one that is late or waits after a failure: every mark of a model there is the groups' (#754) | `polling.js` `refreshOnDemand()` |
| `/api/monitor/nvidia-smi` | user-set 1–30 s, only while the drawer tab is hovered/focused | `polling.js` `startMonitor()` |
| `/api/proxy-daily-stats` | once at boot, then 60 s | `main.js` / `model-meta.js` |
| `/api/auth/me` | once, when the page opens; again only while it is not answered (#753) | `who-looks.js` `WhoLooks.answer()` |

Every poll above that can give a reading up (`AbortSignal.timeout`) or ticks by `setInterval` goes through a `PollPace`
(`static/js/poll-pace.js`, issue #735): one reading on its way, and after a failure — given up, refused 503 by a busy controller, cut —
the next waits twice as long as the wait before, 30 s at the most; an answer brings the beat back. One pace to a reading, shared by
every loop that takes it (`polling.js`): `MONITOR_PACE` (the board's drawer and beat, /engines), `TOPOLOGY_PACE` (the live beat,
Routing, a machine's page, the start watch), `ON_DEMAND_PACE`. `WhoLooks` has one of its own. A poll that asks only once its
last answer came keeps one request on its way and has none. A beat of the picture that failed says so (`sayMissed`) only while the page says nothing else: the answer of a press
stays on the screen, and the next failure says it (issue #772).

**A controller that does not answer** (issue #772). Routing reads three things at three paces, and an answer to any of them is the
controller's: how long the others go without theirs counts anew from it (`ControllerSilence`, `PollPace.recount`; `polling.js`
`CONTROLLER_SILENCE`). So a silence is of all of them, `SILENT_MS` (20 s) in a row: a restart of the controller is over sooner, and no
page says a word of it. A question has to say so — one refused, or a whole beat on its way, 20 s after the first one left without its
answer (`unheardUntil`): between two questions the controller may be back, and nobody knows. The panel under the board then says since
when. It is said there alone — a line over the pools would move all of them down, and up again once the controller answers. The page
stands at the moment the controller fell silent (`PoolBoard.controllerNow`): its marks stay as they were said, and a wait counted on
would be a guess. Until #772 the marks and the seconds went on as if somebody answered, and only the browser's own «Failed to fetch»
passed by. The first answer after 10 s of silence (`AWAY_MS`) wakes the other questions, whatever wait their failures brought them to
(`heard`), or what stands beside it would be old for up to half a minute more; while something is answered all along, what is not keeps
its wait (#735). One question left without its answer while the others have theirs gives no word of its own.
That nobody of the caravan answered — no connection, a reading given up, a gateway's page, an answer that broke off — `api` says by `data: null` on the error
and by the words in it (utils.js `NoAnswer`, #787); a refusal carries its answer, and is said in passing as before.

How a config save becomes visible: POST responses may carry fresh state, and callers tolerate
both shapes.

- `/api/config` and `/api/action` return `{state}` → `setState()` + `renderAll()`.
- `/api/topology/assignments` returns a full `topology` → applied immediately.
- The client configuration API accepts a version of the client list (`proxyRevisions.routes`). A stale write returns 409.
- An edit of a pool (`/api/pools/…`) goes the same way by `PoolEdits` (pool-edits.js, issue #762): with the version of the pool
  it was made from, one at a time, and once more on the board a 409 brings. Where it can be made no more, the toast
  `staleCopyNotSaved` says that nothing was saved.

Standalone Routing init (`main.js` `initRouterStandalonePage()`), in order: `refreshTopology()` →
`renderTopology()` → `startTopologyMonitor()` → `scheduleLiveRefresh(LIVE_REFRESH_MS, refreshRoutingState)`.
This page never calls `loadState()`. The beat reads the topology alone, as the page has no git chip, and it is what
moves "Serving now" and a cell's state on a row; the 1 s monitor runs the drops along the cables. Until 1.3.691 there
was no beat here, and the words stayed as they were until the page was reloaded.

**Core**

## constants.js

Launch-form field definitions for the cell editor (the `tr-` form): field lists, tab layouts and
optional-toggle defaults. Pure data plus one mutable Set. (The controller's host-id sentinel and the
Gemma-4 companion defaults of the classic form went in step 6.9.)

- Owns: the field taxonomy; `dirtyOptionalToggles` (cleared by `loadState`).
- Key exports: `numericFields`, `toggleFields`, `advancedGroups`, `advancedTabDefs`, `modelFields`, `memoryEstimateFields`.

## i18n-data.js

The translation payload: `LANGS` (the six languages: the code, the name and `emoji`, the picture of
its row in the list the header opens) and the `messages` dict. At 11.7k lines this is 44% of the old `app.js`, kept as one
module on purpose — it is data, and splitting it buys nothing. Strings missing from a language
fall back to English via `t()`.

- Owns: nothing mutable.
- Key exports: `LANGS`, `messages`, `loadLanguage`, `translate` (the one lookup rule: the word in a
  language, else in English, else the key — `t()` and the brook's switch both ask it),
  `storedLanguage` and `LANG_KEY` (where the chosen language is kept), `Counting` (the one rule of a
  count, issue #135: a string says `{n, plural, one {# token} few {# токена} many {# токенов} other {# tokens}}`,
  and `translate` writes it from the number `n` in the figures of the string's language and the form the
  language gives that number — CLDR through `Intl`, Latin digits in every language; a var that is no
  number leaves the block as written. A word that stands beside names and not beside the figure — «старая версия 0.8.0», «старые версии …» — asks
  «one or several» and takes `{n, plural, =1 {…} other {…}}`: a language's `one` is 21 and 31 too, as in Russian (#760).
  `check_messages_i18n.py` holds every block to the forms of its language or to these two).
  A number a person reads in a sentence goes in such a block, never through `toLocaleString()` before the
  string sees it: that gives the browser's figures, and the word stays in one form.
  Bare figures in a string are a number too, `"160"`: so a refusal of the controller brings one. `"?"` is a count the page does not know, and the word beside it
  is the one of `other` (#787).
  A word that stands by a number and has no block says «1 cores» one day. `LoneForm` of `check_messages_i18n.py` fails on it in English, and in the other languages
  on a word in two forms at once, «file(s)», «раз(а)» (#787); a string whose number is never 1 is listed there with the reason. The table of /hf (hf-text.js) has no
  blocks, its `t` fills placeholders alone: there the word stands before the number, «files: 4», and `check_i18n_calls.py` holds it to that.
  A number and the sign of its unit are written with a no-break space between them, `"{n}\u00a0min"` (#787): with a plain one a narrow place puts «5» at the end
  of a line and «min» at the start of the next. `LooseUnits` of `check_messages_i18n.py` knows the signs of each language and holds the six dictionaries, the
  table of /hf and the tours to it; a unit written out («5 minutes») is a word like any other.
  The context row's hover (`cellRowCtxSet`/`cellRowCtxServed`, card-rows.js) counts this way since 2026-11-25
  (issue #267): before, it passed a figure made before the string saw it, and the noun stood in one form — «1 токенов».

## i18n.js

Language and theme. `lang`/`theme` are module-local lets persisted in localStorage
(`llamacppAdminLang`/`llamacppAdminTheme`) for the shared pages. `applyLanguage()` walks the `data-i18n` attribute family. It sets an element's
text whole (`data-i18n` replaces `textContent`), so a label with a bold part and a note takes one element
and one key per part. Text in the HTML without such an attribute is never translated: for the cell
editor `scripts/check_cell_form_text.py` finds it.

- Owns: `lang`, `theme`, the shared pages' response to a language change.
- `header-preferences.js` supplies the theme preference and the language list to these pages and to /hf.
  The latter reads its own words and reloads on selection. The code and the user name have their own spans,
  so writing them cannot erase their icons. A row of the list is the language's picture and its name (#700): the picture comes from
  `LANGS` (`HF_LANGS` on /hf, held equal by `check_tour_i18n.py`) and is hidden from a screen reader, which hears the name once.
  These six emoji are the owner's first exception to the SVG drawings below, for this list alone: the header's button, the
  tour's language buttons and the sign-in page have none, and `test_interface_icons.py` lets through these six rows and no other.
  The second is of 2026-12-27 (#792): each nomination of /benchmarks has an emoji, and in the list of a machine's builds it stands at the
  model that is first there. Emoji stand in two tables of the sources, and the same test lets through nothing beside them: the ready ones
  of the choice (`NominationEmoji.READY`) and those of the first twelve nominations (`Book::START` of the controller). All the others
  come with the data.
- `caravan-icons.js` holds the Caravan SVG paths by meaning (#693). Use `CaravanIcon.html(name)` for
  controls built by JS. Keep PATHS valid JSON for `scripts/gen_header.py` and rerun that script when a header
  drawing changes. The first paint includes only the drawings each page needs. Engine marks and user text stay separate.
  The local paths come from the owner's choice B in #693. The masks for CSS and static controls use those paths too.
  Register each mask in `CaravanIcon.install` and reference `var(--icon-name)` from CSS or a decorative `.caravan-mark`.
  SVG and masks follow the control's color and ignore pointer events. Give the control its own accessible name.
- Use `CaravanIcon.paint(element, name, text)` when a button changes state. Pass plain words and data.
  Inside a translated sentence, `[[name|plain wording]]` supplies a drawing for `t(key, vars, true)` and words for
  `t(key, vars)`. Only the former returns HTML. It escapes substitutions once and never reads icon names from them.
  Keep native options, titles, inputs and accessible names plain. The separate `[[name]]` form is for local tour markup only.
  Run `python3 scripts/test_interface_icons.py` to check the sources, masks, languages and real renderers. Text-only unit
  probes can use `scripts/_icon_snapshot.mjs` to pin names. The board recording keeps the complete SVG markup.
- Key exports: `t` (a face over `translate` in i18n-data.js), `fieldHelp`, `labelWithTip`, `helpTip`,
  `applyLanguage`, `applyTheme`, `setupLangSelect`.

The words a package says of itself (#447, the format is #443) reach the page through `engine-words.js`: `EngineWords.said(row, part, language)` for
`name`, `about`, `benefits`, `minus` and `needs`, `EngineWords.field` for one field, and `EngineWords.line` for the line a page draws — the
package's words first, then the dictionary word the row names (`benefitsKey`, `minusKey`), else nothing. A package that said no word has
none, and the page makes none up. `fieldHelp(field)` reads the rows the same way: `setState` (state.js) hands the registry rows to
`fieldWords`, and `fieldHelp` asks it before the dictionary. A note of a panel that is about one field carries `data-words-field="FIELD"` beside
its `data-i18n`: the package's words of that field, else the sentence its key names. The runner tab's tip, the panel under the tabs and the
reason of a grey tab (`RunnerNeeds.refused`, `{ok: false, reason}`) are drawn from the same reader (`llama-edit.js`).

## onboarding.js / tour-place.js / onboarding-tours.js / onboarding-strings.js

Onboarding tours behind the Tour header button (marked `data-ob-tour`;
generated for the board, Routing and /hf). A document-level click delegation survives re-renders, with a
floating fallback if no header button exists. `onboarding.js` is the
dependency-free engine (spotlight overlay + card, keyboard nav, skips steps
whose anchor is missing/hidden, auto-start once per page via
`caravanTourSeen:<page>` in localStorage, single active tour) — the /hf page
reuses it without pulling i18n-data.

What a step holds and where its card stands is `tour-place.js` (issue #669: a ring stood on a heading without its fields, or round
the whole page for the two buttons of its foot, and the card was laid over what it told of). `TourTarget` is what the step tells
about: the first element its anchor matches that is on screen, not the first match (1.3.672: a page draws one of several alike, and
a selector list names where each kind of form keeps the same thing). A step whose anchor is one of the headings of a column names
them all in `until`, and its target is the whole block: the heading and what stands under it, as far as the next of them on the
screen or the end of the column. `end: true` says that the step tells of the end of a long block, the buttons under it.
`TourTarget.bring` scrolls it into sight: every room around it, and the page, goes as little as it can (room-scroll.js
`RoomScroll.sight`, the rule of the launch path), and what is longer than its room stands from its heading. The ring holds what the
rooms show of it. `TourSight` keeps it there, from look to look: the engine looks at every scroll and four times a second. A step just
shown is brought smoothly, and the ring goes at once to where it will stand. What the page moved since — an answer that came late, a
window that changed, a layout that puts other rooms around the step (`SettingsFit` does, a moment after the window) — is brought back at
once. A room the person scrolled is theirs until the next step or another window: nothing is moved then, and the ring goes with the step.
`TourPlace` finds the two places: the card under the ring, over it, to its right or to its left, whole in the window and never over the
ring. Where the target is as large as the window, the ring gives up what the card takes: its foot, else its right, so long as half of
it is left; its beginning, with the heading, only when that leaves the most, or when the step tells of the end. A card that would lie on
that beginning itself — a narrow window, and the step in the middle of it — has the page moved instead: the rooms go on until the
beginning stands clear of the card, so far as they go (`lacks`).

The welcome step embeds an interface-language
picker (`setLang` from i18n.js; on /hf the page's own list of all twenty). The card is drawn again once the words of the language
chosen are read, for they are a file of their own: it stood one choice behind the page (#669). `onboarding-tours.js` declares the main board, a
machine's page (`BOARD_VIEW.isMachine`; its own steps since 1.3.672 — it ran the main board's tour, with nothing of its own and a
ring round the whole page), the config editor (the tr- form, picked automatically while its node stands shown in a
cell's Settings tab — issue #195 removed the dialog whose opening used to pick it) and Routing tours, and exports
them by page (`TOURS`) for the tests that hold every anchor to what its page draws: `test_js_onboarding_tours.py` (the machine's
page rendered by `MachineHead`; the board's against index.html, as a browser finds them; the editor's against the second half of the
Settings tab as the browser shows it — `SecondHalfView`: the editor node of index.html in the tab's host, the tab's layers and the
built tabs as the code draws them, the host's rules of fold.css and the tab's hiding style, so a step on a part the half hides fails
the test instead of leaving the tour without a word; and no step on a `select` hidden behind its picker),
`test_js_pool_board.py` (Routing's, with `scripts/_tour_anchors.mjs`). The editor's tour stands on that half's parts in its order
(round 3 of #650): «‹ Alias values» — the engine ID and the alias rows are the first half's —, the service fields with the model, its
place, its memory and the tools, the assembly fields with the model's companions, the own words, «New command (on the machine)», and
Apply. The three headings hold their fields (`until`), «Will it fit?» the memory estimate with its heading, and the last step the whole
Settings step with Discard and Apply under the command, not the page around it. On the main board «Clients» holds the column with the
button that makes a client. `onboarding-strings.js` holds every language's texts (`scripts/check_tour_i18n.py`) and is merged into `messages` as each
language loads.

- Key exports: `createTour`, `initTourButtons`, `autoStartOnce` (engine); `TourTarget`, `TourSight`, `TourPlace` (a step's place); `initOnboarding`, `TOURS` (tours).

## state.js

See "State model" above. It is short; read it whole.

- Owns: `state`, `topology`, `ui`, and which reading of the topology the page holds (`TopologyReadings`, 1.3.691: a reading numbered as it sets out and older than what the page holds is dropped; `setTopology`, the answer to a write, outdates those on their way).
- Key exports: `state`, `topology`, `setState`, `setTopology`, `TOPOLOGY_READINGS`, `ui`.

## hidden-words.js / hidden-fields.js / escape-html.js

What only an administrator reads comes to a viewer's page as the mark `‹hidden›` in the place of the value (`ViewerSight::MARK`,
[backend-admin.md](backend-admin.md), issue #772). `HiddenWords.said(text)` puts the reader's word (`hiddenValue`: «hidden», «скрыто»…) in the place of
every mark, and `HtmlText.escape` — `escapeHtml`, through which every text of a page passes — asks it first, so no place that draws a value
has to know of the mark. The word is taken as the page draws and not as it reads the answer: it follows a change of the language, and a value that
happens to read «hidden» is still itself. A sentence of the dictionary says it too (`t` of `i18n.js`), for a sentence also goes into a hover, a question or a
toast. What is written past both (`textContent`, a `title` set by hand, the name of a build told by its command: `CellName`) asks `HiddenWords.said` itself, and
the form of a build, which writes its fields by their `value`, takes the build's settings through `HiddenWords.fields`.

Behind the word stands a letter nobody sees (`HiddenWords.SIGN`, U+2063): of what a field gives back it says in every language that a hidden value was there. An
administrator's tab turns into a viewer's when another tab of the browser signs in, and turns back: `HiddenFields.watch` (hidden-fields.js), which `i18n.js` puts on every
page, stops an edit of a field with that sign, the row of a setting whose value is hidden has no control (`SettingRow`), and the window of a set keeps
such a value as words whatever its kind. So an untouched field takes the value itself as soon as it comes. A save that has the mark or the sign in it all the same is refused by the
controller with the name of the field (`hiddenSentBack`). An account's address comes to a viewer without its end, and nothing in it says so: the
window of an account sends the address only where the person changed it.

A place that reads a cause out of an engine's words asks `HiddenWords.is` first: `CellError.classify` gives `hidden` and says «Only an administrator
sees this» (`onlyAdminSees`) instead of a cause, and `CellError.lines` says the same in the place of a log's lines. An address closed to a viewer is
refused with that key, so `api()` says it like any other refusal, and `isAdminsOnly(answer)` (utils.js) tells a page not to offer another try. The line a
build starts with is closed to a viewer too: every block that shows one takes the refusal through `refusedLine(error)` (utils.js) and says those words.

An administrator reads a build's settings as they are, and its line with dots in the place of the keys (`savedCommand`). The name of a build of a command
of its own (`CellName.commandText`) is that line, so it has the dots too.

- Owns: the mark, the page's side of it.
- Key exports: `HiddenWords` (`MARK`, `SIGN`, `word`, `is`, `among`, `said`, `fields`), `HiddenFields`, `HtmlText`.
- Pinned in `scripts/test_js_hidden_words.py`, which also holds the mark and the sign equal to the controller's.

## utils.js

DOM/format/HTTP helpers with zero app-state and **zero i18n** dependencies: `$` (getElementById),
`escapeHtml`, `api()` (fetch wrapper that throws `ApiRefusal` on non-OK JSON replies; a 401 sends the page to
`/login` only after `signedOutForSure()` — a plain GET of `/api/auth/me` that says `authenticated:
false` — so one 401 that the server meant as "try again" does not throw the owner out), `toast`,
`pill`, byte/MiB formatters, tooltip positioning. The /hf modules import from it (`escapeHtml`,
`markPageState`) — keep it i18n-free so the HF page never pulls the translations module. The toast
(`#toast`, form.css) stands over every layer of the board and takes no clicks (1.3.625): without a
layer it was drawn under an open dialog and under a cell's window, and a refusal's words were read
dimmed (`scripts/test_toast_css.py`). It stays for as long as its words take to read, 3.2 s at least and 20 s at most
(`heldMs`, #769: a refusal that names the cause and the ways out is some 230 letters), and one that comes after another keeps
its own time; the toast of /hf goes by the same rule. `isStale(error)` reads the controller's refusal of a request made from an older
picture of what it keeps (409 with `stale`); `isStaleCopy` asks for the board of now beside it as well, which the routers' save draws.
When i18n.js loads, it registers `errorWords` through `sayRefusals`. For each known key, `refusalSaid` uses the current language.
Other refusals keep the controller's sentence. `ApiRefusal`, `answerSaid` and `agreed` all use this function, including for
`driverOtherMachine` and `settingsUnread`. The error thrown by `api()` keeps the HTTP status and the original data.
Unread settings have status 409, as a conflict does. A page that answers a conflict in words of its own — another hand changed the data, a check is not over — asks
`isConflict(err)`, never the status alone: the refusal of unread settings says nothing of the data. What `answerSaid` gives back of a refused change is an
answer as well: `agreed(answer)` makes an error of it, so that a page does not take it for a change made.
Where no answer of the caravan's came at all, `asked(path, options)` throws `NoAnswer`, and `api()` asks through it (#787). Its sentence is the page's own, by two
keys: «The caravan did not answer» (`caravanSilent`: no connection, the page's time limit, a gateway's page — with the gateway's code, «(504)») and «The answer
broke off» (`caravanCut`: the body was not read to its end, or JSON without one). The browser's words are English («Failed to fetch», «network error»), so they
stay in the error's `cause`, for the browser's log. `data` is null, which `isUnanswered(err)` reads. A question the page itself gave up ends with the page's own
reason, untouched: `engineMovesLate` keeps its key and its words. A module that asks past `api()` asks through `asked`, never through a bare `fetch`: /hf does.
A page prints an error's `message`, never the error itself: `String(error)` puts the English «Error:» before the words, and `check_i18n_calls.py` refuses it.

- Owns: the function that translates refusals, supplied once by i18n.js.
- Key exports: `$`, `escapeHtml`, `api`, `asked`, `ApiRefusal`, `NoAnswer`, `answerSaid`, `agreed`, `refusalSaid`, `sayRefusals`, `toast`, `heldMs`, `pill`, `isAdminsOnly`, `refusedLine`, `isUnread`, `isConflict`, `isStale`, `isStaleCopy`, `formatMemoryMiB`, `formatSizeGb` (here since 1.3.634, from memory.js,
  which still re-exports it: the start rules that moved to placement.js write their bar's note with it), `bindTooltips`.

## ui-parts.js / ui.css

The parts every screen is built from (1.3.627, step 0 of the screens' redesign; the owner chose variant А with the memory
map of В on 2026-10-25): the button, the switch, the segmented choice, the filter pill, the badge, the status band,
the meter, the lane of a memory map (`Lane`, 1.3.632: a card or the RAM as one wide bar of named blocks, a cell's a button
that chooses it — the meter's shares, `Meter.cut` and `Meter.looks`; an estimate in dashes, its cache in paler ones —
`estimate-cache`, 1.3.635), the tabs, the strip (`Strip`, issue #115: parts in one row that scrolls sideways, an edge fading while more
lies past it; the wheel brought by ui-strips.js), the address, the "⋯" menu (`Menu`, 1.3.630;
brought alive by ui-menus.js) and the window frame —
a window's, or a page's own head (`Frame({kind: "page"})`: the same passport and band without a window's edge, the name the
page's `<h1>`). The screens had grown a look each — a new function came with its own buttons, heights and colours — so a
part now has one home: its markup and accessibility in `ui-parts.js`, its look in `ui.css`. The screens move onto them one by
one: the machine's page first (its head since 1.3.630, machine-head.js; variant В «Карта памяти» since 1.3.632). A band
said in a head's line beside a name is the same part, `inline` (`ui-band--inline`): the dot and the words, no frame. A button that sends
its form (`Button({submit: true})`) is `type="submit"`, so Enter in the form's line sends it too; every other button is `type="button"`.

- A part decides nothing about what it shows. The caller hands it its words, already translated, and the attributes its
  handlers bind by (`attrs`, `open`); the part writes the classes, the roles (`role="switch"`, `aria-pressed`,
  `aria-selected`, `role="status"`) and escapes every word. `ui-parts.js` imports only `escapeHtml` and no i18n, like
  `utils.js`, so any page can take it.
- A kind it does not know is refused (`Button: no kind "hush" (plain, main, …)`), not guessed: the kinds are the code's,
  never the data's. A button that is only an icon needs a label.
- Absence is not drawn as a value: a meter whose total is not known draws no bar (not an empty one), its non-positive parts
  are left out rather than drawn as zero, and an unknown series is refused.
- A part's look is a list, not one choice (`Meter.looks`, `Meter.classes`, issue #185): a piece on a lane wears a kind's look *and* the
  colour of the series it belongs to, so the dashes of a plan are hatched in the colour the block of that assembly will wear once it runs.
  A plain piece of the first series names no colour — that colour is the part's own — while a hatched or dashed one names it even for the
  first, since its own colour is the hatch or the accent. A part that names no series is nobody's: it takes no colour and says so.
- The tokens (`--ui-*` in `ui.css`'s `:root`) build on the theme's own (`--bg`, `--panel`, `--text`, `--good`, … in
  `base.css`), so the `llm` theme recolours the parts with the rest of the page. The series colours of a meter (`--ui-series-1`
  … `6`, one per cell holding memory) are the only colours of their own; a lane's block carries its colour in one variable (`--lane-blk`),
  so its solid piece and a plan of the same cell are hatched in one colour, named in one place.
- `scripts/check_ui_tokens.py`: the rules of `ui.css` take colours, font sizes and radii from the tokens only; a
  `var(--ui-…)` must be declared; every `ui-` class the parts draw — node draws every part in every kind — must be styled;
  no colour in an inline style a part writes. A screen moved onto the parts joins its `UI_CSS` list and takes no colour of
  its own either. Its breakages are in `test_guards_fail.py`; the parts' values in `scripts/test_js_ui_parts.py`.
- An item of `Menu` may be a link (`href`) and wear an icon (`mark`). A menu in a room that scrolls stands over the whole page (`over`, issue
  #748): its list is a `popover`, in the browser's top layer while it is open, so nothing cuts it. ui.css keeps it by its button — under it, or
  over it where there is no room under (CSS anchor positioning); a browser without that shows it in the middle of the window.
- `docs/ui-parts.html` shows every part in every state, on the board's own stylesheets, in both themes. It is a
  developer's page, not served by the controller: open it through a static server started at the repository's root
  (`python3 -m http.server 8768`, then `http://localhost:8768/docs/ui-parts.html`).

- Owns: nothing mutable.
- Key exports: `Icon`, `Button`, `Switch`, `Check`, `Seg`, `Pill`, `Badge`, `Band`, `Meter`, `Tabs`, `Strip`, `Addr`, `Menu`, `Frame`.

## ui-menus.js

The parts' "⋯" menus come alive here, for every screen at once (1.3.630): one listener on the document, bound once by main.js.
A menu opens by its button (`[data-ui-menu-toggle]`, `aria-expanded`) and closes by its button again, by Escape — the focus back
on its button, and that Escape the menu's: `stopImmediatePropagation`, so no listener after it sees it —, by a click outside
it, and when one of its items is chosen (the item's own listener, the board's, runs too: the menu only steps aside). One menu is
open at a time. An open menu is a layer over a cell's window (`FoldPeek.LAYERS`, card-fold.js), so Escape over a window closes
the menu first. A list that stands over the page (`popover`) is taken to the browser's top layer when it opens; an item chosen in it gives the
keyboard back to its button, as Escape does. The arrows up and down walk the items of the open list the keyboard is in, round its ends
and past an item that does nothing now; from the button they go to its first or last item (#772). Pinned by `scripts/test_js_ui_menus.py`.

- Owns: `UI_MENUS` (whether it is bound).
- Key exports: `UiMenus`, `UI_MENUS`.

## ui-strips.js

The parts' strips take the mouse wheel here, for every screen at once (issue #115): one `mouseover` listener on the document, bound once by
main.js. A strip (`Strip`, `[data-ui-strip]`) scrolls only sideways, and a mouse with no tilt wheel could not reach what lies past its edge:
a turn up or down over a strip that holds more than it shows moves it sideways (`slide`: the turn's pixels, its lines at 16 px, its pages at
the strip's width) and is kept from the page. A sideways turn is the browser's own; a strip whose parts all fit, and a strip at its end that
way — within a pixel of it: a strip laid out in fractions stops half a pixel short —, leave the turn to the page, or the list of models' head
coming down under the pointer as the list is scrolled back up would stop it. The wheel listener is each strip's own, given the first time the
pointer comes onto it: one on the document that may cancel a scroll would make the browser wait for the page's script before any scroll.
The look — one row, no scrollbar, the fades that follow the strip's own scroll — is ui.css's `.ui-strip`. The cell editor's tab bar (form.js)
turns the wheel with a handler of its own, older than this module, which keeps the wheel at the bar's ends. Pinned by
`scripts/test_js_ui_strips.py`.

- Owns: `UI_STRIPS` (whether it is bound, and the strips that hold a wheel listener, let go with their drawing).
- Key exports: `UiStrips`, `UI_STRIPS`.

## The length of a module (#677)

A module under `static/js` is no longer than 600 lines (`JS_FILE_LINES` in `scripts/check_oop_contract.py`, rule 4). The 37 modules that were
longer on 2026-12-15 stand in `LONG_MODULES` with a ceiling, their length that day: such a module may fall and never grow. The ceiling does not
shrink by itself: whoever cuts a module writes its new length there, and whoever brings it to 600 lines or less takes it off the list. The
dictionaries (`i18n/`), `vendor/` and `*.min.js` are not measured. Cut a module by what changes for one reason, into classes that stay
together; keep the old import (`export { X } from "./new.js"`) so no reader changes with the cut.

## machine-head.js / machine-models.js / machine-models-sort.js / build-id-grid.js

On the machine page (#699), `RackGauge` owns one clock for the rack. The metric name opens the five choices and the period.
Only automatic advance skips Remaining without an open build. `RackFace` formats measured values, including sub-GiB sizes in MiB.
`RackDisk` projects the two shelves onto their existing physical lanes. The open file comes out of the model total only on an
unambiguous relative path with a known file size. The hatched reserve is part of free space. A group size cannot stand in
for a file size in the detail table. Match `fileFacts` to `files` inside each inventory by exact relative path (#695).
Active files show their status. Only confirmed `lastRun` seconds yield a date. Each shelf falls back independently
when the scout omits its inventory. A lane with no bar has the whole row for the words that say why: a shelf whose disk the scout did not
measure, a card or RAM it does not report, a machine that waits for its first report (#787). Such a shelf has no key either («Free · —» says
nothing), and beside a forecast its warning takes the key's row. Both views read the display rows from `ModelCacheLine.shelves`. A partial inventory
carries a warning. `DiskPlan` checks every raw row before estimating space. The drawer sorts groups by actual use.
`DiskOutcome` (disk-outcome.js, #763) says what a check of the space found: whether the model fits, which copies go for it and in which
order, and which copies do not match the library. The scout orders the copies, the controller says the word on each: the page decides nothing.
A copy that goes by its turn has no reason beside it. A word the page does not know reads as «no certain answer».
The answer stays by the button while it is true (#772). The free space moves with every report of the machine, so the page weighs the answer
against each one (`DiskOutcome.holds`): the figures are of the disk as it is now, and the answer goes when the room that lacks takes other copies,
when a copy of either folder changes (`ShelfGroup.standing`) or when the selection asks for something else. An assembly a copy stays for is said by
its name (`CellName.ofMark`), with its machine for one of another machine. The controller's own launch config, which the controller marks `legacy`
among them, is no assembly and is said in words of its own (`ModelOwners`, model-owners.js).
`ShelfGroup` indexes file facts within one group. A process using any of its files marks that copy as active.
The group's `inUse` protects a requested copy from deletion even when a different shelf serves the process.
Only older reports without per-file facts use the group flag for both roles. Keep the focused copy by shelf and name on reorder.
The eleven standard drawings come from `CaravanIcon`. Only the 28 × 22 train uses a local path.
The train occupies the last row even while empty. Its model wagon opens the existing GPU and split controls.
For an administrator, locking a launch mounts `DraftTrain` (place-preview.js) through `MachineTrain`.
The lock, machine, launch and map selection identify the preview. The builder key stays in the browser.
`POST /api/cell-ram-plan` receives `train: true`, host, engine ID, config and parameter values. An open
saved assembly also sends its cell ID. A suggested card is a preview until the operator chooses a placement.
A changed proposal needs another press. Apply on a draft puts the complete candidate in `MachinePlan`
(machine-placement.js). Moving the whole assembly again projects its new fields over the last applied
candidate and requests a fresh forecast. The map, match and confirmed save use the controller's result,
including for a reused record. A pending edit, failed calculation or stale forecast blocks Start.
When the destination requires eviction, the draft names each cell and process. The controller
estimates the room after those stops. Confirmation triggers a new reading before the first stop.
Only a proven shortage rules out a complete placement. A lower bound or missing measurement leaves
the fit unknown. A reviewed custom line without a registry runner keeps its ordinary launch path.
Builds based on fields omit alias values in both the assembly match and save.
Apply on a saved assembly writes its config directly, after one more reading of the board (`TrainChange.fresh`, #750). When somebody else has saved
the assembly since the last reading, nothing is written: the change is weighed over their record, and Apply wants another press. When the board cannot
be read, nothing is written either, and «Try again» asks for the plan.
The page may hold a newer record than it has drawn: while a text field has the keyboard its drawing waits (`topologyInteractionActive`). The train
does not wait with it. `MachineTrain.mountBuild` takes the record the board holds, not the one of the last drawing, and is mounted again after every
reading that Apply asks for, before the save and after it. Nothing else of the page is drawn, so the field keeps its words and its caret. Until the plan
of the new record comes, the wagons stand as they were. One case ends otherwise: the controller refuses the plan of the record somebody else has
saved. The panel then holds the refusal and no field, so the keyboard goes to the panel itself (`RackPosition.restore`), and a field drawn later does
not take the caret back. After a switch, Apply checks the original assembly against the new board. A refusal names it and keeps its change until it is
opened again. A save that reaches the controller between that reading and the write is met there: the controller writes nothing over a record that is not
the one the change was made over (409 `buildChangedMeanwhile`, #787), the train reads the board, and the change is laid over that record.
`TrainCommit` (train-commit.js, #704) owns the right side of the panel. The side is empty until a person changes something.
A change brings Discard and Apply, and Apply stays disabled with its reason beside it until the controller has weighed the change.
A press begun on an available plan goes through only if its revision and build stay the same. A press begun while a new plan is
being calculated saves nothing. Discard remains available during that calculation. Enter while saving checks the next number after
the answer. A plan without the command that number needs refuses the change (#772).
Enter weighs a typed number in the lane its part lies in. With no lane yet, or on a card that takes no number, the reason asks for a lane.
`TrainSteps` (train-steps.js, #750) owns «−» and «+» beside a number that has a unit. The controller has one unit, «ГиБ»; the page says it in its
own language. A press changes the number by 1 and has the plan weighed at once. At the alias's `min` or `max` the button of that side says so in
its name and its tip; it is off by `aria-disabled`, so the keyboard stays on it. The answer to a press draws the button under the next one
anew: a press begun on the old button and let go on the new one counts, so five quick presses change the number by 5.
While a start or restart request is pending (`pendingCellActions`), or the assembly is starting or running (`SavedRun.launched`), a line above the buttons says that the change waits for a restart.
A request is pending until the first reading of the board that sets out after its answer (`cellServiceAction`, #772). A reading already on its way may have left before the start and say that nothing runs.
A start reads the saved settings before its first phase, so a save made while the model is copied or read waits for the next start too.
A number brought back to what the process runs waits for nothing, and there is no line.
The page never restarts the model. Discard returns what was saved last.
Another hand can save the assembly while a change is not applied: an agent, another tab, the settings under the train. The change stays
(`TrainCommit.again`, #750). The page asks for the plan of what is saved now, lays over it the wagons moved and the numbers typed here, and has them
weighed anew. The first record read after a save of the train is that save's own only where it is the one its answer names (`saved`, #793): another hand may
have saved right after it, and what was typed meanwhile is then laid over their record. A record read before the answer waits for it.
The note at the left says that the plan changed, and Apply writes those changes alone. A wagon dropped before its answer is replayed on the new plan. An unfinished hover goes
back to its lane. The number a person is typing keeps its field, its caret and its figures, unless the plan of their record is refused or has no such
part. The change waits (`MachineTrain.mine`) until it is laid over their record: one more record may come first, or the plan may be refused once, and
«Try again» lays the change again.
`SavedRun` (saved-run.js) remembers a save for every place that saves an assembly: which launch there was then, what it runs, what is
saved now and which place saved it. "Saved. Takes effect after the model restarts." stands at that place until another launch.
A launch begins with its start, before there is a process. A record without a pid after one with a pid is another launch.
A restart reads the saved settings when it is asked for, and the process it ends runs on for a while. What is saved meanwhile waits for the launch after the
next one, so the line outlives the old process and stays where it was saved (`SavedRun.next`, #787). Each press has its number (`pendingCellActions`), so a
second restart is told from the first. A restart that was refused leaves the old process: two records after the mark still name it, and its own line is back.
The line outlives the board's new record, the choice of another assembly and a redrawn page. After a reload the controller’s
comparison restores the warning at Settings if the running build differs from the saved one (#772). `TrainView.launch` words a plan as the start would run it, by the
controller's own command, so a number brought back to what the process runs waits for nothing.
The panel is written by its parts. A part whose words did not change keeps its elements, so the typed field keeps its caret and a
screen reader hears the new line. When the focused button goes, the focus moves to the panel, not to its head, which would open its hint.
Run `python3 scripts/test_js_machine_rack.py` with Chrome to exercise reports, focus, touch and delayed replies.
Run `python3 scripts/test_js_machine_edge_drawers.py` with Chrome: each edge panel opens beside its tab and stays put under the pointer (#702).

A machine's page, `/models` and `/system` have no frame since 1.3.699 (the owner, 2026-11-01: variant Р2, "as on /hf").
On `/machine`, Models, Disk and Assemblies open over the map and builder on the right edge (#491, #671).
`MachineDrawer` (machine-drawer.js) uses the board monitor's label dimensions. Hover and keyboard focus preview a panel.
The drawer is as wide as the window without its scrollbar, and Disk and Assemblies count their room by it. `100vw` counts the scrollbar too: where that
takes place, as on Linux, they stood past the left edge of a narrow window (#772).
Click, tap, Enter or Space pins it. Press again, click outside, use the close button or press Escape to dismiss it.
The panel slides out from behind its label for 150 ms, so the label lies over it (`z-index`). When the browser tells a click of the whole tab,
the press is of the part it began on. A press pins the panel wherever on the label it comes and however early (#750).
`MachinePanes.replace` (machine-head.js) keeps panel scroll positions and restores focus after a redraw, and with it what the
hand holds: the «⋯» lists that stand open and the rows a person unfolded (held-control.js `HeldPress`, issue #764).
`MachineHeadLive` updates the running indicator from the same counts as the band.
A drag scrolls the Models panel or the Assemblies list at its edge (`PaneLean`, machine-plan.js). During a drag the
Assemblies panel starts below the lanes. Drag from the map over its label to open it and reach a group.
The chosen cell's row is brought into view whichever way it was chosen (`MachinePick.bringRow`). At widths up to 1100 px the machine page itself scrolls.

The head of a machine's page — variant В «Карта памяти» of the screens' redesign (1.3.632; the owner's choice of 2026-10-25, after
1.3.630 drew variant А «Пульт» with the memory map of В). It replaces the machine card's header and its compute column on that page
— the main board's glance keeps its own (`nodeComputeHtml`). Its parts:

- `MachineHead` — the passport (`Frame({kind: "page"})`), one row (the owner's choice Б of 2026-11-08): the name as the page's heading, what it is
  (role, platform, address, the scout's version), the old-scout chip and the hottest sensor's chip (`heatHtml` — the board's chip, drawn by
  `MachineHeat`, in the board's order of chips; issue #359), then how to read the map with all the cards' totals (`MachineMap.keyHtml`:
  the dashes of the weights, the dots of the cache and buffers — a row too short loses their words first, then puts the facts under the name;
  under 1100 px the legend has a line of its own) and, at the right (`.machine-tools`), what the machine does now (`MachineBand`),
  the "⋯" `Menu` of what is rare and what cannot be undone — reboot, the power-off schedule, power off, letting the scout go (a
  host only). The items carry the attributes the board's listeners already bind by (`data-reboot-host`,
  `data-power-schedule-host`, `data-poweroff-host`, `data-scout-disconnect`) and the hooks they had (`node-reboot`, …), so they do
  what the card's buttons did and ask the same typed confirmation. The «＋ Add model» button that used to stand here is gone (issue #11). Under the line, the map.
- `MachineBand` — what the machine does now, said in the head's line (`Band({inline: true})`): bad (the scout is silent, how
  long, in `data-live-hostage`), busy ("Starting n · running m of k": a cell copies its model, starts or loads its weights),
  good (cells running: n of m, a port with no model not counted), idle (none runs, or no cells yet). The use of the cards and
  the RAM is the lanes' to say.
- `MachineMap` — «What lies where» (its name for a screen reader: it has no title row since 2026-11-08): a lane per card and one for the RAM (the `Lane` part), each the cells that hold it by their
  measured share, named inside while the block is wide enough ("Qwen3-Embedding-0.6B", 3.0 GB; a cell nothing names by its id) —
  one colour per cell on every lane, in the order the cells were made, six colours in turn —; what else holds it hatched: a card's outside owners by name (`gpuOutsideOwners`,
  passed in by topology-nodes.js — the head importing it back would be a cycle) and the rest of its use as "other processes";
  beside the label the card's name, size and temperature, at the right how much the machine says is free; only while a plan is in hand
  does the lane say, in a word of its own, what that plan will leave (`MachineMap.claimsRoom` → `LaneRoom`: «≈4.0 left», «≈4.0 ост.»;
  «≈23.7 free» under a plan of 25.1 GB in RAM was read as the RAM free before it and the plan as one above it, issue #153). The dashes of
  a chosen cell that only stands are a look at where it would go, not a hold: they never take from the free figure — a stopped assembly
  kept ≈28 GB of an empty card and a new one had nowhere to lie (issue #163). The words are short — the room is
  76 px on one line and the bars keep the rest — and the room's hover says them whole («≈4.0 GB will be left after the start», «24.0 GB
  free now»). The cells that hold memory are the
  ones whose phase holds it (`CellMemory.holds`: running, warming, broken — one list with the card's badges). The RAM's lane
  draws what a cell lies there with by one rule (machine-plan.js `CellRam.lane`, read by the lane and by a row's size): a cell
  that holds no card, or one whose runner keeps its weights in RAM (`keepsRam`: Strata, Basalt, vLLM's offload, InferSSD's expert
  cache), lies here solid, by its RSS, and its row says both its cards and that piece ("31.1 GB on the cards + 50.6 GB in RAM",
  issue #138). A cell whose weights are on a card lies here too, hatched in its own colour: the RAM its processes hold is not
  those weights — its files, its cache, its buffers (issue #175, the owner: «модель какими то служебными что ли держит и в RAM,
  хотя все веса на видеокарте… можно часть заштрихованной памяти на RAM помечать»); before, it was drawn as the system's, while
  the same cell's own window said «RAM 2.9G держит сейчас». The hatch is `kind: "service"` (ui-parts.js `Meter.KINDS`), and a piece
  on its way wears the hatch and a start's stripes at once (ui.css `--ui-hatch-service`, `--ui-stripes-loading`). Hatched or not,
  a piece is clipped by what the machine says it uses: the RSS of a cell on a card counts the pages of its mapped model file,
  which the machine's "used" (MemTotal − MemAvailable) does not count — so pieces are laid in the order they hold memory, and the
  system keeps what is left, while a block's hover always says its own RSS whole. `CellRam.of` stays the rule a start counts on (a
  stop's record, a plan's room, `MachineRoom.without`): of a cell on a card the kernel can take those pages back without it
  stopping, so a plan does not promise itself that RAM — the lane says whose memory it is, the room a plan lays on is not, and that
  difference is this sentence. A piece whose RSS nobody said is no 0 and no part of the system's: the lane's foot and the system
  block's hover name it («RAM not measured: …»), and so does the row's size; its status column does not, because that column is the
  state of the assembly and the absence would be said twice (#175). A cell that holds memory and has no piece on any lane — nobody measured it — is still a row of the list beside the
  lanes: its figure is not said, and the words say that nothing was measured and that there is no place yet, so none that runs is
  missing from the map. A lane whose size the scout does not report draws no bar
  and says why.
  `RamLaneLimits` (ram-lane-limits.js) reads the assembly's Linux scope through `CellMemory.scopeOf`. The RAM block and the assembly row explain the scope
  charge, each reported limit and the space to it or the amount above it. The bar draws a dashed upper mark for `MemoryHigh` and a solid
  lower mark for a distinct `MemoryMax`. It uses the block's start as the origin for both the charge and limits on the machine scale.
  A limit beyond the lane has no end mark. The overlay leaves the filled blocks, system hatching, free RAM and cell connectors in place.
  The marks are drawn for one assembly at a time: the one under the pointer, on a block of any lane or on its row of the list, or the one the
  keyboard stands on (`LaneLight`, below). Three running assemblies drew six marks in two places, and nobody could tell whose each was (#653).
  Under the bar the same assembly's limits are said in words, each ending where its mark ends: «slows down past 44.0», «at most 48.4» (`Lane`
  `under`, ui.css `.ui-lane-limit-words`). The words stand in the room between two bars, take no height and are hidden from a screen reader,
  which hears the limits in the block's name. While «Assemblies» is open over the end of the lanes, the words end where it begins (machine.css, by
  `--machine-builds-width`): the list is where the limits are looked at, and it covered both numbers.
  Other processes can use the available RAM. The scheduler checks its own promises when planning a start. The existing live patch
  updates the overlay and tooltips as the scout reports changes (#219).
- The lanes stand as a rack (`MachineRack`, the owner's choice К1 of 2026-10-31: "which part of the cards is taken by which model, and by which
  part of it"; thin rows Д1 and the list П3 of 2026-11-02: 429 px of lanes for two cards, and the names beside them read as a heap). A lane is one row of
  26 px: its name, how much is free, its bar. The cards share one scale (`RackScale`, rack-scale.js, #701): the largest card on the page takes
  the whole row, another one the share of it its size says (24.0 of 31.8 is 75.4%). The RAM and the disks take the whole row, each on a scale of
  its own; a card whose size nobody reported has no bar and takes no part. What lies on a bar goes to that bar's end: the blocks, the lines, the
  handles, the drops and the strip of a part's new place. The warning of a row whose bar is shorter (`ui-lane--short`) stands after the bar, in
  two lines, over no word of it; where they hold less than it says, as on a phone, the row opened by a press says the rest. A card carried is
  taken by the whole row. A lane that stays on the page takes its new length with the reading (`Lane.resize`). The Assemblies drawer (#733, `MachineBuildsList`) lists the machine's saved assemblies once each by `cellId`, including stopped
  assemblies of other models. The model chosen in the builder does not filter the drawer. On-demand groups come first in controller order.
  Outside groups lists the remaining assemblies, running first, then those starting or stopping, then the rest in machine order.
  If membership is missing or inconsistent, the drawer says so and disables moves. Reservations have no pick button. Other processes
  using at least 1 GiB on a card have a separate section with no actions and do not count as assemblies.
- `MachineBuildsPanel` shows one detailed list (#738). `MachineBuildsRow` separates the name, quantization,
  author and status. The pick button’s accessible name and tooltip include the full status and number. Running rows show a green dot
  and memory. Lookalikes carry their numbers. A measured figure, a lower bound (≥) and an estimate (≈) mean different things.
  At the right end under the memory stand the emoji of the nominations the build is first in (`BuildEmoji`, build-emoji.js, #792).
  A build that takes all the memory its card has free (`fit.how` "free": Basalt, a Strata pack) says the most its runs held, the cards and
  the RAM together (`BuildUsage`, build-usage.js, out of the row's `peak`), chosen or not; with no measurement it says no figure (#653). The
  free room of its card is the forecast of a start this minute, and its places are the dashes on the lanes and the step «4 · Place». The hover of the
  row names each place, the moment of the measurement and that the settings changed since, or says the figure will be known after the first
  run. The hover of every build that stands ends with its RAM limit, the soft one (`BuildLimit`, build-limit.js): its own `MEMORY_CEILING_GB`, or the
  controller's answer, asked when the pointer or the focus comes to the row. The controller is not asked for a viewer, who reads a build's own figure alone. No answer or macOS — no word of a limit. Search matches the name, author, quantization or number locally. Group headings stay
  available with counts of matches and totals. Updating the list keeps the query, folds, selection and scroll anchor.
  Picking a row by number opens that assembly in the builder, including a stopped copy of another model.
  A second press closes it. Escape dismisses an open drawer before it reaches `MachinePick.escaped`. A chosen cell that stands stays chosen while the page shows it somewhere besides its
  dashes — its match with the picked model (`MachineMap.pickedReady`) or the launch block
  (`MachineBuild.inspected`); once neither does, the head lets it go and a plan of it that is not starting (`MachinePick.unseen`,
  `machineHeadOf`), so a stopped assembly's dashes and room never stand through another model's steps (issue #130). A cell in error chosen
  from the count beside the band (issue #95) is shown in the launch block, its model picked in the list (issue #152), and stays; a cell that
  works stays chosen at a drawing. That is the drawing's rule; a press is another thing: a row of the list of models pressed lets go of the
  assembly the launch block showed and of its choice, of any phase, as a second press on its row does (`MachinePick.release`, issue #152); the block
  chose a draft under its own key, and it is the block that gives that choice back — with the lock taken off (`MachineBuild.fix`) or when the
  drawing leaves it with no model picked (`MachineBuild.reset`, `unchoose`, issue #171). The open parts are drawn with every row at the board's drawing and shown in place, since
  the board binds Start, Stop and ✎ only then; the live patch keeps the list's elements (`MachineHeadLive.relist`). A piece's own words — which part of the cell it is,
  which layers, the price of RAM — are in the hovers of its block and its row. A block says what share of its lane it is (issue #522, `Meter.cut` gives each part its `share`, the words of `CardFigures.share`, the page's one rounding): after its figure («42.0 GB · 34%») where it has `Lane.ROOM.share` of the row, and in its hover, on a line under its words, wide or narrow (`Lane.hover`). A lane whose whole is not said has no bar, so no block and no share — never «0%» or a dash. A line sews one cell's pieces together, passing a lane it has nothing on; only
  the lines of what is to come, of the chosen cell and of the holder under the pointer are drawn. `LaneLight` (lane-light.js) keeps whose light is on, in the page, with no drawing of the board: the pointer and the
  keyboard's focus (`:focus-visible`) both light a holder, and the one that moved last wins (rows that slide under a pointer that stands still are no move of it); a touch lights the holder it came to, and a touch elsewhere lets go. A
  reading and a drawing write blocks, rows and marks anew, so each puts the light back in the same turn, and nothing blinks under a pointer that stands still (#653).
  Before a lane's name stands the picture of its device (`LanePicture`, the owner's choice «заливка» of 2026-11-02: a graphics card, a memory stick, filled, in the page's colours,
  `aria-hidden`, one box lower than the lane, so a rack of six cards is as thin as it was; where the row is short the words after it are cut, and whole in their hover).
  At the end of a lane's row are the device's own figures (the owner's choice Ш1 of 2026-11-02): load, memory and power, each a value and a little chart, written by the
  monitor's tick (`drawNodeTelemetry`, keys `gpu:<index>`, `mem:<index>`, `power:<index>`, `cpu`, `ram`) through one rule of words (`CardFigures`; the memory column reads as the share used, `68%`, `<1%` under one percent, `—` when the whole or the used is not said — the whole and the used stand in the lane's name and its free room, issue #521); all the cards together in the
  page's head; a press opens the machine's chart. The processor's load is one series and its last point (`CpuLoad`, cpu-load.js, #653): the scout's samples a second
  apart (`cpuPct`) are the little chart, and where that chart ends is the number in the column, beside the lane's name («CPU 8,4%»), in that word's hover and in the
  lane's opened details. A report draws them and the tick writes them (`write`, by the marks `data-cpu-name` and `data-cpu-note`), so the places never say two numbers.
  A sample that read no load does not move the number; no sample at all is `—`; a silent machine keeps the last one heard, as its RAM's figure does. The load average
  of the last minute (`cpu.loadPct`) is not on this lane: it is the Compute panel's of the main board (machine-cpu.js). The figures are a size under the lane's words and their little charts 44×12, each column as wide as its
  longest figure (2026-11-08). The list says how fast a model generates while it answers. Its frame
  (`.machine-rack-list`) fills the Assemblies panel. Rows scroll inside it and keep their place across drawings (`MachinePanes`).
  The map and launch builder share one full-width column, with no empty row below them on narrow screens.
- A plan on the rack (`machine-plan.js`, 1.3.695). A block or a row of the Assemblies list dragged onto a lane lays a plan: the fields of
  its config that would change. `CellMove` knows them per family of runners: llama.cpp by `DEVICE` and `--fit-target` (`ComputeFields`,
  the form's own rule, and `PlacementPlan.fields`), a one-card server by its ENV's pin (`CardPin`), vLLM by its pin and what it then
  asks; where a cell cannot lie it is refused by name. `MachineMap` draws the machine as the plan would leave it (`MachineRoom.without`:
  what the cells that give way hold is free) through the same `CellFit` that draws a chosen stopped cell. A handle (`machine-map-grip`)
  sets a card's share by pointer or arrow keys (`RackShares`): the whole is kept, more here comes from RAM first and from the last
  card next, less here goes to the cards in use first, RAM next and an unused card last. A model that fits leaves the block under the
  pointer alone; one that does not takes its place. A running cell dropped on the list of models gets its own Stop. Nothing changes on the
  machine before the plan's Start (`MachinePlanStart`): it stops those that give way, waits until they have let go, saves the config
  and starts the cell; a step that fails says so and the plan stays, as a plan for a cell that stands once those that gave way are
  gone (`act` answers whether the cell was asked: `cellServiceAction` says its own reason and returns false, 1.3.696). Of a saved
  assembly it saves the record the board holds, with the plan's fields over it (launch-target.js `SavedTarget`, #750): the board is read
  after the operator's word, and once more when others had to let go. After reading aliases, both a direct start and reuse of a
  matched assembly check the board and the displayed name against the file being confirmed. For a table of models the saved
  identifier is the table word for that folder, by the same rule as the save (`LaunchModel.word`). If the controller no longer
  finds the confirmed copy, the page explains why it cancelled the start. A stale or missing name
  cancels the question before any stop. Both paths check again after confirmation and after a stop (#772). For a draft, both a new save and reuse
  check the locked launch again after the wait. A changed draft or a file known to be missing releases the lock and cancels the save.
  Without a plan, Power and the card's Start share the same question. Its button carries the saved model word with the
  display name (`data-node-cell-word`, #772). `CellButton` keeps both from the press. After each confirmation, including
  “Start anyway”, the page reads the board again. A missing record, a changed runner or model, an engine refusal or an
  unconfirmed reading cancels the start. The check ends before the action request reaches the controller.
  A previous peak alone can warn that the placement will not fit, but both Start and Power remain available (#712).
  A current engine refusal disables both. Direct starts and reuse check the record again after confirmation
  before stopping neighbours and again before saving if a stop was needed (#772).
  A board that cannot be read right after that word lets nothing stop or start; where the
  second reading does not come, those that gave way have stopped already, and only this assembly does not start. While a start
  carries a plan out, the plan is drawn on the machine the operator was shown (`MachinePlan.begin`): a stop reaches the topology before
  the cards' next reading does. It goes when the topology shows the start, at most after `SEEN_MS`. The right column of the page is as
  it was. All of this is checked end to end on the stand (`docs/stand.md`). While a cell is carried, every lane says whether it may lie
  there (`MachineDrag.targetsOf`, lit or dim from the moment it is taken), by the rule the ring of the lane under the pointer says
  (`MachineDrag.lies`); the ring itself is drawn with a plan laid or not. Beside the lanes the same drag carries a row of the list into an
  on-demand group or out of it (issue #456, `MachineDrag` `aside`, on-demand-drop.js `OnDemandDrop`): the places beside the lanes say whether
  they carry a cell the lanes would not take (one on its way up or down — every lane then steps back and none lays a plan), which place the
  element under the pointer is, whether it refuses the cell (the tag under the pointer turns red, `.machine-drag-tag.is-refused`), and what a
  drop there does; the drop is told before the drag lets the carry go, and a cancel tells none. The pointer is one for a mouse and a finger: a
  finger takes a row by its grip `⠿` (`RackLegend` `grip`, `touch-action: none`) in any direction, the rest of a row lets a finger scroll the list.
- The launch block (`machine-build.js`, the owner, 2026-11-06), under the map, drawn since issue #104 as the owner's form 2 «Путь сбоку»
  (2026-11-14): a path at the left (`launch-path.js` `LaunchPath`) and a stage at the right (`launch-stage.js` `LaunchStage`), one height
  in every state (launch-path.css `--stage-height`, a floor of 274 px since issue #276; above it the block reaches the window's bottom,
  issue #492; the ⤢ that raised the floor to 600 px is gone, issue #497), so the page under it never jumps. A saved assembly's Engine ID and Place
  steps and the Power step have floors of their own (launch-path.css says how each was measured): in a low window a press on a step moves the
  block's end, and the step pressed is brought back into the page's sight (`MachineBuild.show`, issue #676). So is the whole path of what a person opens — an
  assembly by its row, its block on the lanes, a link or the board's card, a model of the list (`MachineBuild.bringPath`), after the drawing that shows it. And a
  path that stood whole in the window stands whole after every drawing, a live patch among them (`MachineBuild.keepPath`, room-scroll.js `PathSight`): the words over
  its nodes take two or three lines more when a model is stopped, loads, copies its file or fell, and in a laptop's window the «Power» those words ask for went
  under the edge. The page moves once for one change, and not for a report that says the same. A page the person scrolled some of the path out of is
  theirs, whatever comes, until they scroll all of it back, open something or give the window a size that shows it whole. The empty path of nothing opened moves no
  page: a map that grew over it would take its own lanes out of the window. What they write goes before the path: where
  the window holds not both, the field with «Send» stays (cell-chat-page.js `through`). The page does not move where the path is seen already, where its window is
  lower than the path, on a phone (there the document scrolls), under a card or an assembly in hand, nor to show the path of an assembly a drag laid or a start
  made: the eyes are on the lanes then, or on the step pressed. The path's nodes scroll in a room of their own (`data-build-nodes`) between its
  state line, which stays at its top, and its foot, which stays at its bottom. The room reads top-down (the owner, 2026-11-15, note 2636 on
  #104: «список — давай сверху вниз делать»): another path — another saved assembly, or a new draft (`MachineBuild.pathKey`: a draft's round
  begins at every `reset`, another model picked among them) — stands at its top, its old room put there before the page reads where it stood
  (`leaveRoom`, as `leave` does for the stage); the node the stage shows and what waits for the operator — the switch the state line asks to
  turn (`PathPhase.waits`, drawn as `data-build-waits`: the lock on «Assembled», the power on «Ready», issue #133), else the next step — are
  brought into sight only when they are out of it, and as low as the room holds them, so as many nodes before them as fit stay above; what
  waits only so far as the node shown stays in sight beside it; a node the keyboard reaches too (`MachineBuild.reveal`, room-scroll.js `RoomScroll.bringBoth`: the
  room alone scrolls, never the page). The same path keeps where the operator scrolled it across every drawing, carried by the
  page as the other panes are: a full one (`MachinePanes.PANES`), and the live patch's path written again or block written whole
  (`patchBuild`). So is the keyboard (launch-path.js `LaunchKeys`, issue #703): on a node of the path it stays by the node's step; on a
  switch of the path by the switch's own name, so the toggle that stopped a model is the one that starts it (issue #676) — while the model is on its way out it is shut
  with `aria-disabled`, for a disabled button throws the keyboard to the page —; on the
  press that trusts a model's code it stays while the press is offered, and once the press is made, and gone, it stands on the node shown; on a
   press or a link of the facts and the card (the Model step, the Engine ID step) it stays on it, or, where that one is gone or shut, on the first
   one of the same part (issue #747), and with none left on the node shown, never at the top of the page; on the bar of a model's file it stays by the
   file, whose key is another once it is fetched (issue #749); in the settings of a saved assembly and on the bar under them it stays on its control
   (`HeldControl`, issue #750); in the conversation it stays on what held it, the caret and the
   selection with it (cell-chat-page.js, issue #746). The «⋯» of the stage whose list stands open is open again after a
   drawing (`LaunchKeys.MENU`, issue #748), and so are the build's own «⋯», the machine's, and every row a person unfolded; a press that none
   of these names keeps the keyboard by its name in the markup (`HeldPress`, issue #764). A drawing that gives the keyboard back scrolls no room. On the live page a new draft's first step had stood hidden above a room left scrolled to its end by the draft before it,
  whose first step had the same name, so it was taken for the node already brought there. There is ONE
  navigation, the path: its state line (a lamp, a phase word, an optional sentence — `PathPhase`), then the nodes on a rail — Model → 1 Engine →
  2 Quant → 3 Settings → the «Lock assembly» switch → 4 Place → the «Power» switch, the last of them (issue #676) — each with its value, a dot of its
  category's colour (filled once done), ✓ done, → and a frame for the next step (issue #88), ✕ for a place too small; then the foot.
  `MachineBuild.step` is the node the stage shows (`LaunchPath.STEPS`); a node pressed shows it (`show`), a card put moves the stage on to the
  next step not done (`nextStep`), the lock moves it to the place. The power's node is pressed by its words, with the ▸ at their end
  (`machine-build-show-power`); its toggle stands outside of that press and changes the power alone, so a miss beside it stops no model. The stage draws a node a method (`LaunchStage.DRAW`; a node nobody named
  draws the how-to): with no model the three steps of a launch (`LaunchWorkspace.howHtml`, issue #86) and every step shut; the Model node the
  model's facts in a row over the three texts kept on it, the parts of one card (issue #747, «The Model step» below); the Engine node the facts of the ID
  picked over a line and the tiles of the engines (issue #748, «The Engine ID step» below); the Quant node the facts of the file
  picked over a line and every file of the model as a bar (issue #749, «The Quant step» below); the Settings node the sets as
  tiles over one table of all the settings, with the launch command under it (issue #752, «The Settings step» below); the Place node the
  places of the machine, a row each (issue #753, «The Place step» below); the Power node of an assembly not started what a start still waits for (`PowerChecks`, a line a condition with its reason). The state
  line, the list and the estimate are decided in `launch-path-state.js` from the facts the
  switches are decided from (`MachineBuild.draftFacts`, read once a drawing). The estimate (`PlaceEstimate`, issue #100) says in the state line what a placed
  assembly takes on the cards and in RAM: a share of RAM nobody weighs as such, a share laid by its launcher's rule with the rule, a start its launcher would refuse
  for want of RAM with what is free and what it needs (issue #144), and an engine's share of its cards — vLLM's GPU_MEMORY_UTILIZATION, machine-head.js
  `AsksFit.shared` — as that share (issue #147). The list is ready exactly when the power switch is
  (scripts/test_js_launch_path.py runs both against one table of every case); what is no line of the list — the model's code to be trusted
  (#703), the kept copy's group — stands under it and keeps it from being ready. The switches keep `SwitchState` and are drawn in one form
  (`LaunchSafety.html`: the tile, and at its right the label over the line of what is happening now; the column form of the old strip went
  with it, issue #104). A mouse carries a card, or an engine ID's button, onto the path (`gesture`); a finger is
  the stage's own scroll. The block is drawn three parts apart (`parts`: its own tag, the path, the
  stage) and the live patch writes again only the part that changed (`MachineModels.patchBuild`), the stage keeping its scroll; a full drawing
  keeps a scrolled stage of the same node (`MachinePanes.PANES`), and another node starts at the top (`leave`). The scroll is put back last, once
  the settings' fields are in their place and the filter has put rows away: a list is as long as it was only then (issue #750). What scrolls in the
  Settings node is its table, over the launch command and the bar of what is not applied (`LaunchStage.scroller`, `data-setting-list`, issues #652, #752), or, where the block is too low or too narrow for that, the step whole;
  in the Power node of a saved assembly it is the list under its facts (`data-stage-list`, issue #676).
  A link may name an assembly this machine does not have: deleted, or never its own. The state line then says «No such assembly here» and
  names both (`PathPhase` `absent`, issue #652); the steps are those of an empty draft. Only a machine on the line is said to lack it. The
  link waits on, and the assembly opens if it comes to the board. The first pick of a model or of an assembly ends that
  (`MachineBuild.everPicked`): the words do not come back, and nothing opens over what was picked (`CellDetailsControl.arrive`).
  A saved assembly shown — its row pressed, a link `?cell=…&tab=…` (`CellDetailsControl.nodeOf` and `tabOf` map the old tabs to the nodes and to the
  Power step's tabs), the start that
  made it — has the same block (issue #104, stage 2; `MachineBuild.cellView`): no window stands under the block and no tab strip any more. Its
  path says what it stands on — its model, its engine, its quant, its settings (`SettingsLine.of`, settings-line.js), where it lies (`MachineMap.whereOf`, the
  lanes its row names, else the map's verdict) — its state line is read off its power switch (`PathPhase.ofCell`,
  one table for every state `SwitchState.powerOfCell` gives). Running shows only the green lamp and heading above the steps (#738), and beside them
  whose run it is while a check of the nominations has it (`CheckRun.words`, issue #778).
  The settings it names are those it starts with — batch, temp, top_p, top_k, min_p (#737): the alias values where its engine ID starts from
  alias commands, else its fields; only what that engine ID has a command for, the alias found by its role or by the flag its command writes,
  never by its ID or name; the parallel requests are not named (the owner, 2026-12-22). With nothing to name the Settings step is its label
  and tick, and the Place card's line of what the assembly stands on has no settings part.
  A model the library lacks (issue #149: `MachineModels.lack`, the Quant step's
  verdict of issue #136 — a file no row of the library is, or a split build of parts missing; nothing for a runner that takes no library
  file by name, a path outside the library or rows not read yet) is asked once a cell by the board's builder (topology-nodes.js, `lack` in
  the cell's facts): its ▶ is withheld with the reason, its Quant node says what is lacking with ✕ and its power stands with the reason
  (`lacks`), a plan's start withheld too, a failed one red. A file the library has never heard of is that verdict too, and since issue #170
  the verdict may say where the model is instead of refusing: when the machine the cell lives on holds a copy of the file itself, the start
  stays and the words say «copy on the machine» (dim, with no ✕) — `MachineModels.cachedOn` reads the node's `modelCache` (the names a
  scout 2.49 or newer reads off its cache, and `more` when its cache holds more names than one report carries) and the cell's own `cacheModels`, the setting
  that decides whether its start touches that copy at all. Nothing is promised on an absence: a machine whose scout says nothing of its cache,
  a machine with the cache turned off, a cell that reads its models over the network, and a list the scout could not carry whole all keep the
  refusal the library alone gives. Its foot has its one number, the record's (issue #110), and its ⋯ (`CellDetails.moreHtml`:
  autostart, address, command, note, delete with the reason it is shut). Its stage (`CellStage`, launch-cell-stage.js) opens on the Power node
  (issue #676, «The Power step» below) and keeps the node pressed, and that step's open tab, for that assembly
  (`MachineBuild.nodes`, `tabs`); the Engine node says what it runs on, the engine's other versions on the machine, the note on the engine and how it is
  changed (issue #748, «The Engine ID step» below), the Quant node the same of its quant among the files of the model (issue #749, «The Quant step» below), the Settings node the table of its settings with its command and what is not applied (issue #752, «The Settings step» below)
  (`CellDetails.panel`, the board's builder makes the panels from what the cell's card has), the Place node the places of the machine, a row each, with
  the plan and its Start or Restart at the foot — the way a working one is moved (issue #753, «The Place step» below). Its shell carries its live figures
  (`data-cell-details-live`, the board's tick writes the speed and the memory in place). The launch builder reads `GET /api/launch-sets` for the maker's set, the maker's current numbers (`makerNow`:
  values by alias ID on the first llama.cpp engine ID, `makerEngineId`, with the flags no alias there takes in `makerSkipped`, #651)
  and owner sets shared by the fleet. It also offers settings from cells of the model on the selected engine, excluding their
  names, files, engines and placement. The quants are the model's files of kind `model`, read as the list reads them
  (`MachineModels.build`): a build the library holds only some parts of is looked at and never picked, with how many parts lie there under its name and
  the press that fetches the rest — the build's own `partsMissing`, the one the list's size hover reads (issue #136); so is a file
  its header shows cut short (`ggufMeta.fits` false, issue #155), the build's `lack` worded by library-lack.js; a file nobody checked is
  offered, and never called whole. No file is refused for the engine ID picked any more (issue #720, the owner's variant Б of 2026-12-19):
  the builder used to dim a file the picked engine would not read (`runnerAvailability`, `runners.takes`, issue #168), and the owner dropped
  that refusal — the marks of the engine IDs a model is marked for order the cards instead (model-fits.js), and the engine finds out at its
  start, its log saying why. A card is refused only for what the controller refuses as well: an engine the registry lacks, the owner's block
  of the engine for the model, the machine's gate of the engine (#223, #760); a launch whose engine card is refused is not whole — the state
  line sends the operator back to the engine, the lock says «choose engine ID and quant», the map gets no launch to lay: «there is nothing to
  start» is said before the start, not by it. What the shelf offers is what the server lists, by the one rule of the models disk: a Hugging Face
  cache is ONE card, named by the repository it holds (`LibraryPath.cacheRepo`), and none of its housekeeping is a card — the `snapshots` and
  `.no_exist` of the server's old walk of its own are no rows at all (`models/checkpoints.rs`, `docs/backend-admin.md`).
  A file that did not load on this machine with the engine picked, the last time (issue #155, part 2: the
  machine's `loadFailures` of the topology, read with the machine's line of each engine by `LibraryLack.failures` and handed to the
  builds as `failures`; `LibraryLack.of(build, runner)`, given the engine's row of the registry, picks the verdict — the library's first,
  then that engine's failed load, none with no engine picked) has a striped bar, `data-t-state` «failed», with «!» under it, the cause in the first line of
  the card, and the engine, the version it runs as on the machine, the day and the log's line in the hover — and is taken: the operator may try it
  on purpose.
  The launch carries its quant's verdict (`launch().lack`), and every start of such a file asks once, naming the error before its question:
  the board's ▶ and a saved assembly's power by `data-node-cell-warn` (remote-cells.js `CellButton.warning`), a plan's Start by
  `MachineMap.warnedOf` (the cell's or the launch's facts, `lack`). A saved assembly of the file says it on its Quant node, dim, and keeps
  its start. Nothing is said of a file never tried: not checked, never «it loads». The engine is named by its row (`EngineWords`); the
  version is the one the machine's chip of llama.cpp says (#429, `EngineStanding.runsAs`: the version of its package in use, else its
  build of before by its number, `LlamaBuild.tag`, the one reading the chip has too), trusted over the version the controller kept the
  failure by, which is said where the machine's line says none. The registry comes from the board's builder (`machineHeadOf`, `runners`): with
  nothing told no block is drawn. An engine and a quant make the launch whole — when that engine reads that file, the one `whole()` answer the lock, the state line, the start list and the switch read
  (issue #168); locked, it is a cell not made yet, with no name and no port (it stands on the map and in the plan under
  `MachineBuild.KEY`, "new"), carried as a cell is; while it is carried the page leans at the window's edge as the list's pane does
  (`MachineDrag.pageOf`). The board's builder tells its facts as a stopped cell's (`LaunchFacts`, the way `CellWay` lays a cell of the list
  too), so the map's ghost, places, drag, plan and Start lay it as any cell; no list counts it. Start assembles the config of the cell to be
  from the launch's data (`launch-config.js LaunchConfig.of`, issue #198: no form is filled), keeps a set taken from an assembly as that assembly's settings
  whole (`MachineBuild.kept`: a setting it does not carry is no value, whatever the form put there; issue #122), checks it as the form's Apply
  does (`cellConfigChecked`), and asks the controller which kept cell of the machine is that config's assembly on the engine ID the build window put it on
  (`POST /api/topology/server-cell/same-assembly`, launch-target.js `LaunchTarget`; issue #724: another engine ID of the same engine is
  another assembly): the page holds no rule of its own. None: it saves the
  config with no cell's id — the controller makes the cell and answers its name. A kept one that stands: that one starts instead, the
  question naming it by its record number and why (issue #110, #122); one that works is said, and nothing starts; no answer is said too, and
  no copy is made on a guess. The plan then moves to that cell (`plan.becomes`) and it starts by its name; its scout leases the port at the
  start (2026-11-08). A copy saved twice is marked by the controller's word on its row (`sameAs`).
  A start refused leaves the plan on the cell made, so a second Start makes no second cell. The steps are empty as soon as the cell is made.
  Pinned by `scripts/test_js_machine_build.py` and `scripts/test_js_launch_path.py`.
  A model that loads with its own Python code (issue #154: openbmb/MiniCPM-o-4_5-awq on vLLM, whose start failed in the log with «contains
  custom code which must be executed») is known before its start: the classes of that code stand under `auto_map`, and the controller asks every
  file transformers reads it from — `config.json`, `tokenizer_config.json` and the processor's two (`models/model_code.rs`, issue #172). The
  library's rows carry the answer as `customCode` — true, false, or left out when one of those files gave no answer —
  and the build and the quant card picked keep it (`MachineModels.build`, `MachineBuild.quants`). The Settings node says it above the settings
  (`SettingsHead.codeHtml`, `LaunchTrust.code`, `model-code.js` `ModelCode`): a warning while the start would be refused, with
  «Trust model code» offered beside it — the dictionary's meaning `trust-model-code` written into the draft by that press alone, then standing
  among the settings, where it is turned off or taken out; a quiet line once it is trusted; «not known» for a model whose files did not all
  answer, never drawn as one that needs no code; nothing for a model that names none or an engine that carries no trust. Nothing turns the
  trust on by itself: neither the caravan's defaults nor a seed. A launch laid on its place that needs the code and does not trust it has one
  warning beside its card, with the same «Trust model code» in it (issue #703: `LaunchTrust.wanted`, `LaunchStage.trustHtml`; where no
  alias holds the trust on its engine ID the warning says that in place of the press, `aliasRoleNoHolder`). The state line and the Power say
  the same few words, `launchTrustFirst`, and the Power is shut; the page knows by itself that the start would be refused, so the controller
  is not asked which kept copy the launch is. The press (`LaunchTrust.press`) is the one change a locked launch takes: the value goes
  into the draft as the Settings node's press writes it, the lock closes on the launch with it, and the card stays where it lies. The start
  saves the values of the parts applied or of the forecast, so the first take the trust and the second is asked for again
  (`MachinePlan.takes`). `MachineBuild.refusal` (launch-target.js `refused`) still refuses such a start before anything is saved: the last
  gate, which the page leads nobody to; the controller refuses the same start, of any page, before the scout is asked (`domain::own_code`
  `OwnCode`), and the two copies of the rule run one table of cases (`contract/model_code.json`; `scripts/test_js_model_code.py`,
  `rust/crates/admin/tests/contract.rs`).
  A **saved** assembly reads the same rule of the model its config names (`ModelCode.ofConfig`, issue #167): its ▶ on the board and on the
  machine's row is withheld and its hover says the reason (`topology-nodes.js`), and so is the Power of the assembly shown in the block
  (`inspection().facts.code`, `SwitchState.powerOfCell`'s `code`, which withholds a start exactly as `lacks` does and keeps the model's own
  lack of a file as the first word). The words are one key with the refusal of a start asked anyway — `startCodeRefused`, the model and the
  field of the trust in its params — and it is the same key the controller's answer carries, so the operator the page stopped and the operator
  whose ▶ reached the controller see the same sentence in their language (static/js/i18n.js `errorWords`; a key the tables do not hold still
  shows the English it was said with). The cell's form says it too, above the box of the trust and in words of its own
  (`launchCodeNeeds`, llama-edit.js `renderOwnCodeNote`, pinned by `scripts/test_js_llama_edit.py`): a note under the box tells what it is for
  (`vllmTrustNote`), and the line names this model — the form asks the same verdict while the fields are being edited, on every edit and on
  every redraw of the panel, and says nothing it does not know (an empty note is hidden). No page turns the trust on.
- vLLM's weights in RAM (`CPU_OFFLOAD_GB`, 1.3.697). `CardShare` counts them: what a card holds (`weightsOnCardGb`), what stays in RAM
  (`ridesGb`), what must stay for the rest to fit (`offloadNeededGb`). `CellMove`'s move of the share family (`ShareMove`) lays that much
  on a drop, never less than the operator left, and its one handle, on the RAM, sets it (`canSet`): a card's share is its
  `GPU_MEMORY_UTILIZATION`. Since #417 both read the fields by meaning, as the engine's registry row carries them (`cpu-offload`,
  `gpu-memory`); an engine whose row carries no `cpu-offload` field has no handle, and its drop writes only the pin. `AsksFit` answers
  the verdict `rides`, a fit whose price the panel names; the hover of the piece says it comes to the card (`machineNoteRides`), the
  opposite of llama.cpp's "the processor computes it". The KV cache is not in this count, as it is not in `weightsOver`.
  What the trips cost (2026-11-03, the owner: «a rough counter when we lay the weights out»): `CardShare.speed` asks `DecodeSpeed`
  (decode-speed.js) and the line under the bar (`shareRidesSpeed`) and the rack's words (`machineFitRidesSpeed`, carried by `CellFit.facts`,
  `asksFor`, `ShareMove.laid` and `MachinePlan`) say "≈ 4.8 tokens/s, 40× slower". The rule: a token reads a card's share once from its
  memory (a table of the makers' figures by the card's model) and what stays in RAM once over its bus (scout 2.45.0's `pcieGen` ×
  `pcieWidth`), the slowest card setting the pace. Checked on the 3090 at PCIe 4.0 x8 against the owner's two measurements of
  Cosmos-Reason2-2B: 192 by the rule and 182–184 measured, 4.8 and 5.2–5.3 with 3 GiB in RAM. It says nothing — the old words stand —
  for a card the table does not know, a bus a scout before 2.45.0 does not say, and a model of experts or one whose `expertCount`
  (its config.json, read by the controller) is not known: such a model reads part of its weights for a token, and which part the
  rule does not know. llama.cpp's layers on the processor and Strata's experts from the disk wait for a measurement of their own.
- The cells on their way (1.3.634) are rows of that one list, the owner's choice of 2026-11-05: the cells that work and the cells on
  their way stand in one list, and the two pill lines under the lanes (`machine-map-coming` and `machine-map-unplaced`) are gone with
  their names — a cell is named once. What each row says is what the cell's own line says: a copy with its file and its figures
  (`ModelCopy`, the card's own line), a cell that starts, loads or stops says what it does. 1.3.657 — the one line said "On their way:",
  and the band "Starting 1" named no cell; one cell on its way is named in the band now (`MachineBand.nameOf`, the head's own name of a cell).
  `MachineMap.groupOf(phase)` is the rule of where a cell lies — on the lanes while it holds memory, in the Assemblies list when it is on its
  way, else only in the list of models (`bench`) —
  and the board's builder hands each cell's group to the head with the rest. The second question, "is its start over", is one fact too:
  `CellMemory.onItsWay(phase)`, read from the same list of phases the cell window's words come from (`ON_ITS_WAY`, cell-memory.js).
- A cell that holds memory and is not up yet is a row of the Coming group, not of the Running one (issue #174, the owner, 2026-11-18: «"в
  запущенных" уже та модель что слева видна как запускающаяся» — the card on the left said «Запускается · модель загружается», its power said
  «запуск… 67%», and the Assemblies list still said Running, green, «unsloth/flint-GGUF · Q4_K_XL 23.2 GB»). The rack asked the wrong
  question: `groupOf`, "does it hold memory", and a `warming` cell — its process up, its health still saying "loading" — answers yes. It holds,
  so the fix is not to move it off the lanes: its pieces are measured and stay there, in their colour, and its row keeps that measured figure
  with no `≈`. What changed is the row's group and its look: `MachineRack.note` marks a note of a cell `CellMemory.onItsWay` as `loading`, the
  list puts it under «Starting» in the estimate's look (amber, `RackLegend.lookOf`), and its `doing` says «loading its weights» as before. A
  cell the operator reads off this list is a cell he can already talk to; the same fact decides the machine's band ("Starting 1 · running 3
  of 5") and the power switch's «starting…», which had each written the five phases out again — they read `CellMemory.onItsWay` now. `broken`
  stays among the running ones: its process is up and its start is over, and what is wrong with it the row says in its own words.
- `CellFit` (cell-fit.js since #677, with its six ways and the table `FITS`; machine-head.js exports it on) — where a cell that stands would go if it started now (part 2 of В, 1.3.634, by size; the exact plan, 1.3.635). A
  llama.cpp cell whose model the library knows (its header gives its layers) is weighed whole — its files, its KV cache and its
  buffers under its stored fields (cell-plan.js) — and laid by the cell window's own plan, `PlacementPlan.from`, against the
  cards' free room now: way "plan". Its weights and its cache and buffers are told apart on every card and in RAM, and the
  dashes on the lanes draw them so — the weights in the estimate's dashes, the cache paler (`estimate-cache`), and both in the colour the
  pieces of that assembly will wear once it runs (`MachineMap.seriesFor`, issue #185: the lane says whose memory a plan is before the cell
  holds any; its lines between the lanes and its row in the list keep the accent, so the plan stays the chosen one at a glance); its size says
  "≈64.0 GB with the cache", a cache sent to RAM by KV_OFFLOAD says so ("kvRam"), and a plan that does not fit — a card given
  more than its room, more in RAM than the machine has free — says "won't fit now" and draws nothing. Any other cell is weighed
  by what its runner takes — the figure measured for it, vLLM's share of its cards (its weights cut evenly over them, the rest
  of the share its cache) — or by its files, and then the page says "without the cache". Where it lays it is its runner's, a
  way per kind, each a class of its own over the rules the cell form follows: "ram"
  (a CPU cell); "spread" (llama.cpp, over its DEVICE cards by the room past its `--fit-target` margin — `PlacementPlan.devices`,
  `PlacementPlan.limitsFrom`, the window's own — the rest to RAM when it is left to fit itself; a split set by hand on the cards or
  nowhere; a hand-set layer count or experts sent to the CPU not guessed); "card" (a one-card runner on the card its ENV pins,
  else card 0 — `CardPin`, the server's rule — whole or not at all, to RAM when it picks its device itself, the registry's
  `autoDevice`; a size nobody said is "unsized" for a server that runs on one card, the registry's `oneCard`, not "unknown": its
  card is known before its size — "goes to GPU 0" —, the lane says the cell starts on it in words and draws no block, 1.3.668;
  any other runner's card would be a guess until it has a size; a runner whose launcher takes the machine's free RAM at its start, the
  registry's `ramPlan` — InferSSD, issue #144 — lays that too, on top of its card: the free RAM less its reserve, `FreeRamStart`, "none"
  when that leaves its launcher no more than its floor, and its share "not known" — never 0 — where the machine does not say its RAM,
  `CellFit.withRam`); "free" (a Strata Flash-Next pack: its card's free room less its reserve, while it has its floor — `FreeVramStart`; Strata · DeepSeek, whose registry plan says `everyCard`: the free room of every card, whatever a pin says — `FreeVramEvery`, "fits on the cards", since 2026-11-03; before, it read "fits on GPU 0" for a cell that filled both; the row of such a cell in the drawer says what its runs held, `BuildUsage`, #653); "asks" (an engine
  whose registry row says a share of each card, `vramPlan.share` — vLLM, and any engine linked so, issue #417: the share of each card it
  takes, worked out by the builder with the form's `CardShare.from`; `CellWay` gives that way and the family `share` by the row's rule,
  never by the id). A size, a card or a RAM
  nobody said is "unknown", never a guess that it fits; a machine that cannot hold the cell now says "none".
  Strata's registry row says "free" for two kinds of start, and a Qwen4 build is not of it (#574): its start reserves a fixed figure, its
  window's and its Loop's. `LaidRow` (topology-nodes.js) tells it by the cell form's own rule, `Qwen4Build.of`, and gives the page that row
  with the figure as a fixed one (the "card" way, `vram.reserveMiB` on the pinned card), for a cell of the list and for the launch being
  built. The figure is `vram` of `POST /api/cell-ram-plan` — the page's data holds none — asked through `OnDemandCeilings.reserve`. While
  nobody has said it (not answered yet, the question failed or was refused, a window the table does not weigh, a viewer, who may not ask) the
  row has no rule at all: "size not known", "goes to GPU N" ("unsized"), the badge a dash — no "fits", no free-memory figure, no file size.
  The answer's `vram` alone cannot tell the two kinds apart: the plan answers a Flash-Next pack too, with the least card it takes.
  The same answer says the RAM the build's start reserves, `ram.reserveMiB` (#578), the figure its scout refuses a start by; `LaidRow` gives
  it as a fixed `ramPlan`. Every line that spoke of the share says it: the size ("its start reserves 11.7 GB of RAM"), the launch's estimate
  (`PlaceEstimate`, "≈11.7 GiB in RAM"), the dashes on the RAM lane, the Assemblies list (card and RAM summed, as for any start that takes both). It is
  laid on top of its card and makes no verdict: whether the machine has it free is the scout's to say at the start. With no `ram` in the
  answer, and wherever the page has no answer, the share stays "not known before it runs"; a Flash-Next pack's is said so as before.
  `CellFit.facts` is what the builder reads off a cell's stored config (through `CellFields.ofConfig`, with the controller's
  config behind an empty field), its runner's registry row and the library's rows by path (form.js `modelsByPath`) for it.
- The list of models (`MachineModels`, machine-models.js, the pane under the map; the block of the picked model it drew inside the map, the owner's variant
  А of the mockups of 2026-11-06, went with the owner's choice Б of 2026-11-08; the owner's choices М1 and Н1 of 2026-11-02: "we still have that block
  of cells for some reason. Move all that is useful into Models, and the cell rows there, and take nothing from them"; the bench of cards that stood
  there, 1.3.634, is gone, and "bench" is left only as the code's word for the cells of the machine and those that stand): a row per model's folder,
  by name whatever the case (`MachineModelsSort.byName`; issue #121, the owner: «Всех в одну сортировку по умолчанию, по имени модели» — until
  then those with a cell here stood first). Neither a mark nor a pick sorts: a row never moves under a press. Every row wears one look: no
  stripe or tint for a model with stopped assemblies and no quieter name for a model with no cell here, as until issue #121; the model picked is the one row that stands
  out — a ring in the theme's accent with round corners and a light tint of it (machine.css, read off its press's `aria-pressed`), the
  keyboard's focus the press's own ring apart from it. A row says the model's name;
  under it, in small print, the repository on Hugging Face its files answer by (`author/repo`, 1.3.677; the owner, 2026-10-27: "on the
  cells themselves, in small print, ISTA-DASLab and Qwen3.8-Flash-Next-GSQ-RCO-Coder-GGUF"), or — of a folder whose files come from several authors —
  that it has several and who they are («2 sources: unsloth, Qwen», `machineModelsSources`, issue #165): `ModelSources` reads the set off the model's own
  files by `LibraryPath.hfRepo`, the same read as the cell window's /hf link, and until it did, a folder with two authors' builds named whichever
  running cell came first, so the header of a build of one author carried the other's name; a model that names no repository has one line, no author
  invented; its work, each with its mark (`jobWords`: `JOB_MARKS`,
  one source); its sizes, or that it is not in the library; no 📦 column — it is gone (issue #260, the owner: «удаляем столбец с коробками»), as the
  per-cell boxes of old (`cellMarks`) are; and the like and the dislike of the model, counted (1.3.688; the owner,
  2026-10-31: "likes or dislikes on the models, so that where we choose them and in the store these marks are seen"; 2026-11-23, issue #180:
  «можно ставить несколько лайков и дизлайков и чтобы было бы видно «×2»... нажал 2 раза лайк = 👍2, нажал после этого 1 дизлайк = 👍1»):
  👍 and 👎, buttons of their own beside the row's, and after them `×8` — how many times they were pressed. The mark is the model's, one for all
  its quants, kept by its folder as ONE number (`ModelRating`, `POST /api/model-rating`, `topology.modelRatings`): how many more times its like
  was pressed than its dislike, its sign the kind and its size the depth — two presses of the like then one of the dislike are `×1`, ten of the
  dislike then two of the like are 8 dislikes, and presses that balance to nothing leave no mark at all. A press shows at once
  (`MachinePick.rate`) and is sent by its KIND, because the controller is what counts them (`ModelRatings::press`), and refused the number goes
  back and the reason is said. A mark of one press draws no number: the bare glyph already says one. A file with no folder has none. The mark also stands in the model picker, on the model's row at /models, and
  on a repository's row at /hf, by the folder its files land in (`HfDownloads.modelOf`).

  Since issue #92 (the owner's variant В of 2026-11-14) the list is a table: a head over each column — Model, Work, Engines, Context, Size, Rating (the 📦's
  column with no head is gone, issue #260) — and the rows on the same grid (`MachineModels.COLUMNS`, one table for the heads and the cells, so they cannot stand in
  two orders; machine.css `--machine-models-cols`; a narrow list puts the work under the name). Its Engines column holds the engine IDs the
  model is marked for (issue #720; the engine toggles of #23 stood there before): the chips as a folded row draws them — the engine's icon, the
  ID, the sign of its source, the engine's name in the hover; no × (the owner's mockup «#final-machine-models») — and for an administrator «＋»
  beside them («＋ Engine ID» where there are none), which opens the picker over the rows below (model-fits.js `ModelFits.editHtml`, `compact`). A head pressed sorts by its column (`MachineModelsSort`) the way it
  is read first — names from A, the longest context, the smallest build, the liked first — again turns the order round, a third time gives the
  usual order — by name — back; a row that says nothing of its column (no context stated, no size measured, no mark) stays at the end either way,
  and ties of a column stand by name. The list's order has one home, `MachineModelsSort.order`: `MachineModels.lines` sorts nothing. A press on the
  rest of a row — its work, context or size — picks its model as its name's press does (`MachineModelsChoice.pressed`); one on its engines or marks
  is theirs. A mark press in the picker draws the page again once the controller answers (`FitHands`, its `redraw` the page's), the list's
  sort, filters and pick kept, so the mark is seen at once under any filter — the fault of issue #187, a mark kept by the controller while the
  row still showed the toggles it was drawn with, has no row-local writer left to come back by. Sorted by Engines, a row stands by the places
  of its marked IDs in the table of engine IDs.

  A pick draws the page again: the launch builder and the Assemblies list are drawn for one model. The pick is one for the whole page
  (issue #152, the owner: a press on an assembly among the running «чтобы он выделял модель внизу именно нужную»): an assembly shown in the
  launch block — its row pressed in Assemblies, a block on a lane, the band's count of cells in error, a link, a drag that laid it — picks its
  model in the list (`MachineBuild.inspect` → `pickModelOf`, the one funnel: the cell's `listed`; nothing picked, `drop`, when the list has no row
  for it; a cell the board has not told of yet moves no pick, and neither does one while the launch's own start is being made). The builder
  follows the pick at once, so the draft of the model picked before goes as it goes when another row is pressed; until then a choice on the rack
  moved no pick, to keep that draft, and the page spoke of two models at once. The operator's filters, work and words stay; the row picked stands
  among the rows they leave (`keeps`). After the drawing the row comes into the list's sight once a pick (`MachineModelsChoice.mounted`): the
  list's pane alone (`MachineDrag.PANE`), never the page, below the list's head where it stands over the rows; a row in sight, hidden or not
  drawn is not moved to. The other way round, a row of the list pressed lets go of the assembly shown and of its choice on the rack, with a plan
  of it not carried out — on purpose: a plan belongs to its cell, and nothing would say it any more — while a plan whose start is under way stays
  (`leave`, main.js; `MachinePick.release`): the path, the lanes and the list never speak of two models, and the two presses that show and choose
  an assembly never go opposite ways.

  A row is a switch (issue #151, the owner: «повторный клик на эту модель должен снять выделение»): the row picked pressed again lets the pick
  go (`MachineModelsChoice.press`) — no row stands framed, the path goes back to «No model picked», and the draft of that model and its preview
  on the lanes go with the pick (`MachineBuild.follow`); the row picked says so in its hover (`machineModelsHintPicked`). Until then a second
  press did nothing, and only another model or a reload of the page took the pick away. A row framed because an assembly of its model is shown
  is the row picked too: its press lets go of all of it — the pick, the assembly in the path and its choice on the rack — as a switch pressed
  again does, and the page speaks of no model; the band's count of cells in error opens its assembly after it as before, its model picked.
  What lets go of a choice lets go of all of it (issue #171): a draft is chosen on the rack under the builder's key, so the press that takes the
  lock off and the drawing that leaves the block with no model picked give that choice back too — until then `MACHINE_PICK.cellId` stayed `"new"`
  on a page showing no model: nothing read it today, and the next rule that does would draw a choice nobody made.

  The Model step (issue #747, the owner's choice of 2026-12-22, «2 · Одна карточка» and «Многоточие») is drawn of three parts that the steps after
  it are to take as they are (#748, #749). The name at the left keeps to one line (launch-path-line.js `PathLine`; a step asks for it by `line` in
  `LaunchPath.NODES`, every other step keeps its two lines): one that does not fit ends with «…», and while the mouse is over the step, or Tab on
  it, the words travel to their last letter, stand there 0.8 s and come back, at 50 px a second whatever the name's length — measured when the
  hand comes, not at every drawing; written again under the hand they go on from where they were. Nothing hovers after a finger: the step it
  tapped is the one pointed at until it taps somewhere else (`PathLine.tap`). With less motion asked for the words stand still and the hover says
  the name whole. The row of facts (stage-parts.js `StageParts.factsHtml`, `MachineModels.factsOf`): the author
  (`ModelSources.said`: of the build the block shows, `MachineBuild.shownRepo`, or every author of the model's builds; none known — no such fact),
  the work, the trained window, the size, each a caption with its value under it in the words the model's row of the list has; then the mark of the
  list with its two presses, where the row has one — a press here moves the row and a press there moves this —, and the two links. The card
  (`StageParts.cardHtml`, `LaunchWorkspace.rows`): the three texts one under another, a thin line between them; one with nothing written is a single
  quiet line, its absence and its press by its name. No text scrolls by itself: the block does, whole, and its height is one whatever it holds.

  What is written of a model is shown by model-text.js `ModelText`; the text kept and the field that writes it are not touched. In a line «name
  (explanation): value» of the parameters the name is bold and the explanation quiet, the colon and the brackets are not drawn; a number stands
  with its name on a plate where the text has it («temperature 0.7»), and so does a word of a program. The command a value begins with
  (launch-command.js `LaunchCommand`) stands on the page's dark plate with a press that copies it letter for letter: it is known by how it begins —
  a program and the word, the flag or the file it is run with, `… serve MODEL`, a name of several parts with a flag — and it ends at a bracket, at a
  sign between sentences or at a word of another alphabet, never inside quotes. A command named inside a phrase stays a part of it, and a line no
  rule knows stays plain words. More than four lines are the first three, a command cut to one line, and «Show N more lines»; which models are
  shown whole is kept by the page (`MODEL_TEXT.whole`), so a drawing folds nothing. An address in any of the three texts is a link in a tab of its
  own (`http` and `https` alone), short on the page and whole in its hover. A text is escaped piece by piece: nothing in it is markup. Pinned by
  `test_js_model_text.py` (the rules, by value), `test_js_stage_parts.py`, `test_model_texts_css.py`, `test_model_links_css.py`, and in a real
  Chrome by `test_js_model_card_chrome.py`.

  The model's three texts are written where they are looked at (issue #186 asked for the comment, issue #276 for all three: «Все три текста
  пишутся здесь, тем же полем, которое Comment уже открывает»). An empty place is its absence in words and the press `＋ Add` — one word for all
  three parts, the part's head naming the text; a text that has words carries a ✎ by its name; either press opens a box in the text's place — the
  words the controller keeps, a word of what to write there (each field's own hint, as /models writes it with), «Save» and «Cancel» — and a box
  stands only where a press opened one, for one model and one of its texts (`LaunchWorkspace.boxOpen`; the same states and the same words as /models). Which map of the choice keeps
  which text is one table (`MachineModelsChoice.TEXT_MAP`), so the box that opens and the answer that is kept read the same map. A text the page
  has not read offers nothing to write: a box over a text it never read would save over it (`hf-comments.js` states that rule for /hf). What is
  typed waits in `MachineModelsChoice.editing` and every drawing writes it out of there, so a beat of the board that rewrites the stage loses no
  word. One box is open at a time; the one left for another text, model or engine keeps what was typed in it (text-boxes.js `TextBoxes`, issue #772:
  the text opened next threw it away and asked nothing) and gives it back when it is opened again, until a Save or a Cancel of its own. The caret is asked for before the block or the stage is written again and given back after (`LaunchWorkspace.typedIn` / `resume`, read by
  both `MachinePanes.replace` and `MachineModels.patchBuild`) — before it, typing in that field stopped at the first beat. «Save» sends what was
  typed once (a save on its way is drawn as itself, `data-t-state="saving"`, its press shut) and the page keeps what the controller answers, not
  what was typed (`POST /api/model-notes`, the one endpoint /models and /hf write the same texts with; one text of each kind for the model,
  whatever its quants); empty words take the text away, and the place is its words and its press again, never a field. A refusal leaves the box
  with its words and says the controller's reason, and what was typed after «Save» was pressed stays there too; Escape or «Cancel» lets the words
  go. Saved or let go, the keyboard is back on the press that
  opened the box. Pinned by `test_js_machine_models.py` and, in a real Chrome, by `test_js_model_card_chrome.py`.

  The Engine ID step (issue #748, the owner's choice of 2026-12-22: «Б · И другие версии» for a saved assembly, «2 · Движок и его версии» for a new
  one) is drawn of the same three parts (launch-engine-stage.js `EngineStage`). What a build stands on is one answer for the path at the left and
  the stage at the right (engine-step.js `EngineStep.of`), so they never name one engine two ways: the ID's number, the engine's mark, name and type,
  the ID's version. A saved assembly is told by the board and by its own record; one that starts by its ID's own line (`OwnLine`) has the number
  alone until the table of the aliases is read, and the engine, the version and the name come from the ID's row then. The row of facts: the ID, the
  version, the type, that the machine lacks the version, and how the ID did with this model — «ran on 21.12», marked by hand, not marked —, in words of
  this row (`engineFactRan`; `/models` and `/hf` keep `fitAutoOn`). A mark, a version, a block that nobody read yet is said to be read or not to be
  known, never to be absent. An engine that picks its model itself says that in the mark's place. At the row's end «On /params» — its press keeps the
  launch being built, as the engine's old window did (`rememberReturn`) — and, in a new launch, «Clear the pick» and the engine's «⋯». On a narrow
  stage the row keeps one line: the version and the type give up their room first, then the two facts after them, the ID last
  (stage-parts.css, `cut`); each is whole in its hover.

  A saved assembly's card (`EngineStage.savedHtml`) has up to three parts: the versions of its engine on its machine, its own said so — only where
  there are two or more, and seen, not picked —; the note on the engine (`LaunchWorkspace.enginePart`: the owner's, or the engine's own description
  under its own name, or that none was added), written in the box the model's texts use, by an administrator — it is kept with the engine's entry of the
  catalog, which an engine the registry lacks is read from (`EngineNote.rows`), and a save sends the note alone (`EngineStep.writeNote`): the
  caravan keeps the name the entry has by then, and the word the page calls an engine nobody named by is never sent as one (#787). A catalog not read is
  no «not added» (`EngineNote.unread`, issue #772): the note of such an engine then says that it is being read or could not be, and offers nothing to
  write, for a box opened empty was saved over the owner's note. A page come back into view asks again for what it could not read —; and how the engine
  is changed
  (stage-change.js `StageChange`, the Quant step's too: the step hands in the heading, the two switches say the rest). Its words are
  the state's: stopped — release the lock, the assembly opens as a draft; running, starting, stopping, not answering, waiting for a retry, state
  unknown — what has to end first; failed, or a place kept for one — that it is changed in «Settings», or, where the engine beside it keeps its
  settings (Ollama, LM Studio: `SwitchState.kept`), that they cannot be changed here (#772). «Stop» stands only where the power switch's
  press stops (`power.stops`): the same press starts an assembly that failed or is ready.

  A new launch's card (`EngineStage.draftHtml`) is a line and the tiles. The line is one line high whatever it says, the first of these that is so:
  the launch is locked and how to unlock it; nobody read which engines are blocked for the model, with «Try again» where the asking failed; the note of
  the engine picked, cut there, with «Show all» that opens it in place (`BuildIdGrid.opened`); how to choose (`BuildIdGrid.hint`). So on a wide screen a pick moves no
  tile: only «Show all» does. On a phone the row of facts over the card takes more lines once an engine is picked, and the tiles go 15–100 px down: that
  is as meant. The tiles are the grid of engine-id-grid.js, an engine a tile (engine-tile.js, `BuildTile`), one of two versions or more two
  columns wide. A small tile fills the place large ones leave in a row above it (`grid-auto-flow: row dense`), and the keyboard goes by the rows as they
  are seen (`reading-flow: grid-rows`; Chrome 137 and later, another browser's Tab comes to such a tile later). A press on an ID's button
  picks it and goes on to the Quant step, a mouse carries it to the path, the ID picked pressed again is let go; the star beside it is a button of its
  own and picks nothing. «⋯» of a tile (`BuildIdGrid.menuHtml`) has «On /params» and, for an administrator and an engine of the registry, the owner's
  block of the engine for the model (`LaunchSettingsPanel.blockEngine`, one pending write per pair, shut while a launch starts); a blocked engine's
  tile says so, and the ID picked of it is let go while the page stays on the step. Marked or not, an ID may be
  picked: only the reasons of `LaunchEngineVerdict` shut a button, and each is said on the tile. The styles are launch-engine.css; a saved
  assembly's node is 225 px high (launch-path.css says how that was measured). Pinned by `scripts/test_js_engine_step.py`,
  `scripts/test_js_version_order.py`, `scripts/test_js_machine_build.py` and, by hand in a real Chrome, by `scripts/test_js_engine_step_chrome.py`.

  The Quant step (issue #749, the owner's choice of 2026-12-22, «3 · Столбики») is the same parts again (launch-quant-stage.js `QuantStage`): the row of
  facts, the line, every file of the model as a bar, and for a saved assembly how its quant is changed. It took the place of a ribbon of cards under an
  axis of dots (issue #268), of which a window showed six and none said its size. Which files there are is quant-row.js's (`QuantRow.merge`): the model's
  files in the library and those of its Hugging Face repositories (`/api/hf/files`, read once a page and kept five minutes by the controller). One file is
  one bar, known by its own name without its ending and its part's number, whatever case it is written in (quant-file.js `QuantFile`): the machine calls it by
  its folder («Q4_K_XL») and the hub by the word in its name («UD-Q4_K_XL»). A file that is here keeps the machine's caption. Two files of one quant's
  name are two bars, told apart over the name by the words their file names differ in, and by the author where the names are one. The order is the average
  bits of the one table (`HfQuant`), worst at the left; a name the table does not weigh stands among its own by nominal bits, grey, with «no grade».

  The bars (quant-bars.js `QuantBars`) are as high as the files are large, and the number under a bar is its size in GiB. In the same scale lie dashed lines,
  the memory of the machine's cards: one a card that says its memory, equal cards one line, and all the cards together (quant-scale.js `QuantScale`: which
  lines are drawn, and when the file of full precision is cut to the top with a slanted mark over it). A line is drawn where it says something of the bars; where every
  bar is under every line, words say so in place of a line. Bars of one grade stand over one coloured line with its words. Filled with «✓» — the file is here; a
  dashed frame with «download» — it is not; a red frame — cut short; striped with «!» — its last load failed; a number of parts and no bar — not whole. Two
  or more things the step says of one file are never two readings: its bar, its hover, its facts and the line are worded by one object (quant-said.js `QuantSaid`).

  In a new launch a press on a bar picks a file that is whole and goes on to the Settings step; one that is not here, or not whole, is only looked at
  (`MachineBuild.focusQuant`, kept apart from the pick), and the line has the press that opens /hf with that quant ticked — nothing is downloaded by itself
  (issue #268). The file looked at is that file wherever it lies: fetched on /hf meanwhile, or deleted, it is found by its own name (`QuantRow.find`), and the facts,
  the line and the mark in the row say where it is now. One that has come whole is still only looked at: the line says that it is here, and a press on its bar picks
  it. A file of a format the engine ID says it does not read (`weightFormats`), and any file while its engine is blocked for the model, is dim and no
  press. The line says the first of these that is so: the launch is locked; the engines blocked for the model are not read; the engine is blocked; what the file
  picked or looked at is; the engine ID reads none of the files; how to choose. At its right, on a phone under it, stand what the signs mean, or that Hugging Face has not answered: a count that depends on its answer is «reading» or «not read» until then, never
  a number. A pick changes the words, never their height, so no bar moves. A saved assembly's bars are seen, not pressed. Its own is marked, found by the
  file its record names (`QuantStage.own`), never by the quant's name alone; not in the library, it is red, and so is the fact over it. A file the library lacks and the
  machine keeps a copy of is a file that is here (`QuantRow.copied`, issue #170): Hugging Face, or an assembly that runs it, says that the name in the machine's cache is the
  model's. A model with one quant has no bars there, and «Change the quant» says that it has only this one.

  Where the row stands is quant-place.js's (`QuantPlace`). It opens on the file picked, else on the first one from the left that is here, once more when Hugging Face has
  answered; from the person's first move it is theirs, and what stays in its place across a drawing is a bar — the one under the mouse or with the keyboard, else the
  one in the middle —, not a number of pixels: the hub's files come between those already drawn. The place is a point of the window, for the arrows that come with
  those files move the row's own edge. Only its scroll holds a bar, so where the row is whole in the block, or at its end, the hub's answer puts the bars in order and
  another file comes under the hand: for half a second (`SETTLE`) a press by mouse or finger is taken only where that very bar, or arrow, stood before, and is
  dropped anywhere else in the row, with the carry and the link it would begin. The keyboard's press is always taken: it stays on its file. The arrows, the wheel, a
  swipe and the keys ← and → turn it; over
  a row that is whole, and at its end, the wheel is the page's. The words of the lines stand at the right where no bar is under them, else at the left, those of
  close lines side by side, and are left to the hover where there is no room. They have no ground, only an edge in the row's colour: behind one, the top of a bar a
  little over the line was not seen, and the file looked as if it went into the card. The bars take the height the rest of the step leaves them, from 84 to 186 px
  (`--quant-beside`, measured as drawn: the words of a grade take one line in one language and two in another). The styles are launch-quant.css. Pinned by
  `scripts/test_js_quant_row.py`, `scripts/test_js_quant_scale.py`, `scripts/test_js_quant_bars.py`, `scripts/test_js_quant_step.py`,
  `scripts/test_quant_scale_css.py` and, by hand in a real Chrome, by `scripts/test_js_quant_step_chrome.py`.

  The Settings step (issue #752, the owner's choice of 2026-12-22, «5 · Пульт в строках») is one table for a saved assembly and for a new one. One setting is
  one row: its star, its name, its field, its explanation and its words in the launch command, a line each; what does not fit ends with «…» and is whole
  in the hover. Until then a setting took a block of three lines, and a window of the page showed three of them. Over the card stand the facts, the search, the two tabs and what may
  be done with the settings as a whole. The card is a line about the whole step where there is something to say, the table, and the launch command. The
  table alone scrolls, so the command is in sight wherever the table stands, and so is the bar with «Discard» under the card. In a block to 360 px high, to 560 px
  wide, or to 860 × 487 px the whole step scrolls and only that bar stays (settings-fit.js; the borders are of the block, not of the window).

  «Main» stands first, on a ground of its own: the context window, the parallel requests, the type of the KV cache, the temperature, Top-p, Top-k and
  Min-p, in this order for every engine, then the settings the person starred. One the engine ID has no command for has no row. A number there has a
  hand beside its box: a slider for the window (4096 and on by twice, up to the window the model was trained with) and for a number
  bounded by no more than 2, «−» and «+» for the requests. A finger that scrolls the table from a slider, or stops it there, changes no number.
  The variants of a list stand there as buttons where the column has room for them, else as a list. Under
  «Main» stand the other settings by the groups of /params: on the first tab, «Set», those with a value, a change or an advice not taken, and those whose
  number comes by itself (the model's window, the place's threads); on «All N» every setting with a command on the engine ID. The switches that are off and that nobody touched stand
  at the end of the first tab as names; a name pressed unfolds them and brings its row under the hand. The search reads the name, the comment and the flags; while there are
  words in it, the rows stand in their groups.

  One place of the row says the first of these that is so: why the value is not taken; what somebody else saved meanwhile (#750); the value before the change,
  with the model's advice beside it where it is not taken; that advice, «take» by one press; else what the setting is, after where its value came from. A
  row changed stands on a yellow ground and stays where it is, also when its value was taken away, until the keyboard leaves it. The words of the command in a row are those of the
  controller's answer (its `aliases`), so the row and the command never differ. Where the answer does not say which setting a word is of, or nobody could build the command, the row
  shows the command's pattern, dim, and its hover says that it is no word of the command.

  A saved assembly: the facts are its engine ID — pressed, it opens the list of engine IDs of #748 as the card's first part —, how many settings are set and how
  much of the model's advice is not taken. The step looks one way whatever opened it: the node, a link, the board, a reload of the page; it takes the form by
  itself. It is only read in two cases, and says which: the assembly is on its way, or the form holds another assembly with edits not applied («Edit here»). The service fields stand in the
  place of the table, by their own press, and the way back brings the same tab. «Build details» are at the end of the table; their state says of an assembly
  that fell why, in the reader's words (`CellError.classify`) and in the machine's own (`ServerDetail.fellHtml`), and says the next reason by itself (#764). An engine without a single setting says so, with
  «Add alias» at the end of that line.

  A new assembly: the facts are the set it is taken from, with how many values it starts and whose they are (`LaunchRows.counts`), and the memory ceiling. The sets stand over
  «Main» as tiles of one height, the draft last. A tile pressed puts its values into the table and moves no row of «Main»; pressed again it is let go. «⋯» of a tile
  holds what a window of the set held before. On the first tab, «In the launch», the settings stand by where their value came from: changed by the person, of the set, added by the
  caravan. A value changed makes a draft: the set itself is never changed, and the launch takes the change without saving it — the bar under the card says so.
  A value of the set the launch does not take stands in a group of its own after «Main», with why.

  The styles are settings-step.css. The modules are described below: the table («settings-table.js …»), the step of a saved assembly («cell-settings.js …») and of a new one
  («launch-settings.js …»). Pinned by hand in a real Chrome by `scripts/test_js_settings_step_chrome.py`, `scripts/test_js_settings_bar_chrome.py` and `scripts/test_js_build_focus.py`.

  The Place step (issue #753, the owner's choice of 2026-12-27, «места строками») is the same parts again (launch-place-stage.js `PlaceStage`), one step for a saved
  assembly and for a new one: the row of facts — where it stands, what it takes with the model's own size, how much of it goes to the RAM, the all-time peak with a press
  that forgets it — and one card under it, a row a place of the machine: the cards by their numbers, then the RAM. A row (place-rows.js `PlaceRow`) is the
  place's name, its memory as a bar, all bars in one scale, how this assembly stands there in a few words, and one press, «Put it here». The best place wears a mark. On a phone
  a row is three lines, one under another. The step was a card to be dragged and a paragraph of figures: it told of one place at a time, and only after a drag.

  Every figure and every word of a row is the controller's: `POST /api/cell-places` weighs each place by the rules a start goes by (docs/http-api.md), the same reckoning that draws
  the wagons, so the step and the wagons show one number. The page works out nothing and says «Counting…» until it is told. One word of the answer, `starts`, tells a closed
  row from a warned one. A start the machine or its engine would refuse is said flatly, «2.1 GiB of RAM short», and neither «Put it here» nor the start can be pressed. Where only a peak of past
  runs says it may be tight, or nobody knows the size, the row says «May be 2.1 GiB short» and stays open (the owner, 2026-12-19, #712: a peak warns and forbids nothing).
  `PlacesAsk` (places-ask.js) asks while the step is open, one question at a time: again when another assembly or plan is shown, when its record changed, and when the
  machine reported a figure the step shows as another one. An answer goes with its question, so one about another assembly is never laid. The last answer stays on the screen while the next one is on its
  way. A question that failed leaves «Not counted» and the press «Count again».

  «Put it here» only lays a plan (place-choice.js `PlaceChoice`), the plan a drag onto the lanes lays, and nothing starts. The foot of the card (place-plan.js `PlacePlan`) says where the
  assembly goes, whether it fits, what has to stop first and, unfolded, which words of the start command change (place-command.js `PlaceCommand`: two answers of the
  controller's own preview, compared). «Undo» takes the plan back. A saved assembly starts by the foot's own press, through the question «Power» asks (machine-plan.js `MachinePlanStart`).
  Just before anything is stopped for it the controller is asked once more: its «no» is said with its reason and leaves all as it was. No answer is no leave: nobody is stopped, and the plan stays
  (`PlacePlan.heldBack`). All that keeps «Power» from a start keeps the foot's press too (`MachineBuild.withheld`): a file nobody has, the model's code not trusted, a start line not
  reviewed. A new assembly is started by «Power», and the foot says so. It lies on the
  place chosen from the first press, however large it is: the part that does not fit goes to the RAM, and the row says how much.

  One note at most stands over the rows (`NOTES` of place-now.js, the first that is so): the last start failed and why, the file is not here with a press that opens the Quant step, the
  engine's version has no confirmed start over two cards, the model's own code is not trusted, the RAM is held by others. An assembly of an on-demand group stands
  where its group puts it: the rows of other places are closed, and the note says which cards the group has. Under the rows are the parts of the assembly — the model, the
  projector, the draft (place-parts.js `PlaceParts`), folded into one line when there are more than four. A part is moved by a drag, as before.

  While the step is open, «Power» of a saved assembly and the state line follow the controller's word (`SavedPlaces.shut`): «no room», the words of a refusal, or whose turn it is on the card of an
  on-demand group. That other assembly is named only where this one fits once it leaves. With the step folded, and before an answer, «Power» is what it was.

  A viewer sees the rows, the figures and the notes of a saved assembly and is offered no press that writes or starts (`builder.admin`, the rule of the power switch). The controller weighs
  a new assembly for administrators only, and the step tells a viewer so. When the page learns late who looks, the step is drawn anew.

  What one drawing knows is place-now.js (`PlaceNow`, `SavedPlaces`, `DraftPlaces`), what outlives a drawing is place-step.js (`PlaceStep`, one a builder). The styles are launch-place.css. Pinned by
  `scripts/test_js_place_step.py` — the twenty-two states of the accepted picture and the rare ones, by their words and figures —, `scripts/test_js_places_ask.py` and, by hand in a real
  Chrome, by `scripts/test_js_place_step_chrome.py`.

  The Power step (issue #676, the owner's choice of 2026-12-22: «Слить, вкладки «Разговор» и «Журнал»») holds what two steps held, «Power» and
  «Summary and talk», and is drawn of the same parts (launch-cell-stage.js `CellStage.powerHtml`): the row of facts, what is to be known of the
  assembly, and one card with two tabs, one under another — the owner wants no columns here. A saved assembly opens on it.

  The row says its state in a word, in its lamp's colour (`SwitchState.short`, `CellStage.stateFact`), and while it runs how fast it wrote and how
  fast it read, the context of one request out of what its model was trained for, what it holds of the cards and of the RAM — out of its ceiling
  where it has one —, and its slots. Each class says its own facts (`CellSpeed.facts`, `CellContext.fact`, `CellMemory.facts`, `CellSlots.fact`;
  server-line.js puts them together), and the board's tick writes those that move where they stand (`StageParts.write`, topology-render.js), so
  the field under them keeps the keyboard. A value is short; what it means — that the speed is the last answer's, that the memory is held now,
  whose the ceiling is, why nothing was measured — is the first line of its hover, and is said after it to a reader of the screen (`said`). What a
  kind of assembly does not have is not there, its caption neither: an embedder has no speed, a speech model has the length of its sound for the
  context, one inside an engine the memory its engine tells. An assembly that stands has its state alone; one whose server does not answer still
  holds its memory, and says so.

  Under the facts, whichever tab is open (`CellStage.saysHtml`): what went wrong, why its last start was refused with «Enable group»
  (on-demand-cell.js), its note, its warnings, who has its slots, the requests it answers. What is not there takes no room.

  The tabs (`StageParts.tabsHtml`, ui-parts.js `Tabs`; `CellStage.TABS`): «Talk» first, the conversation (cell-chat.js) or in words why there is
  none — with «Start» for an assembly that stands outside of a switched-on group, which is the path's own press and stands only where that press
  starts it: on its way up the same switch stops it; one of a switched-on group is written to as it stands (`view.writes`, issue #746) —, and
  «Log», what the assembly reported went wrong over its server's own log (cell-log.js). Which one is open is kept for each assembly over a
  drawing, another step and another assembly, as long as the page stands (`MachineBuild.tabs`, `tabOf`, `showTab`). The one that is not open is
  not in the page: nothing is asked of a machine for it. One thing scrolls, the list under the facts (`data-stage-list`), with the tabs staying at
  its top; the log's lines scroll in a box of their own, which takes the room that is left. The step's floor is 436 px, so the whole path is
  seen beside it in a window of 1120 × 713 — the page is scrolled to it when the assembly is opened (`MachineBuild.bringPath`) and keeps it there (`keepPath`) —, and 600 px on a
  phone, where the answer just read, the field and «Send» are whole. Pinned by
  `scripts/test_js_power_step.py` (every state, by what is seen and what a reader is told), `test_js_stage_parts.py`, `test_js_launch_path.py`,
  `test_js_cell_log.py` and, by hand in a real Chrome, by `test_js_page_chat_chrome.py`.

  What is shown is one rule, `MachineModelsChoice.keeps`: the filters (all, with a cell here, 👍), the work and the words typed, all at once, in place,
  with no drawing; the word says when none is left. The head is one row in every language (issue #115, the owner: «это давай в одну строку, а не
  в 3. Пусть прокрутка будет»; `MachineModels.headHtml`): the title, a strip that scrolls sideways (ui-parts.js `Strip`, ui.css `.ui-strip`) with the
  filters, the pills of work and the hint, and the box of words at its end, outside the strip, so it never scrolls away; nothing in it wraps, and an
  edge of the strip fades while more lies past it. A drawing of the page puts the strip back where it was scrolled (`MachinePanes.readStrips`), and
  the mouse wheel turns it sideways (ui-strips.js). Until then the pills of work were rows of their own under the head — three rows at 1600 px.
  The work (`job`, `narrowJob`) is chosen by those pills: the works the
  list's models do (`MachineModels.works`), each with how many models do it — models, as «All», «With a cell here» and 👍 beside them count (issue
  #103: they counted the machine's cells, and the LLM pill went 36 → 35 → 36 around one rebuilt cell while no model changed); a row stays when its
  model does the work. A model's work is its own — what its files say, by the rule /models reads (`ModelFacts`); its cells' words only for a model
  the library does not list, and one nothing says anything of is said «not known», never a guessed chat. A work no model of the list does (chosen
  on another machine) narrows nothing — no pill would be left to let it go (`MachineModels.workShown` at a drawing, `jobOn` in place). The
  row that is picked stays whatever the list is narrowed to (`keeps`): it is the row the builder and the Assemblies list are drawn for. A click
  on a block in the rack or on a row of the Assemblies list chooses a cell and opens its row there, brought into sight (`MachinePick.bringRow`);
  where the page has the launch block it shows the assembly there, and its model is picked here (issue #152).
  The list beside the lanes is narrowed by none of the list's filters.

  A cell's row opened beside the lanes (`MachineMap.rowMoreHtml`, on a page with no launch block) says its id, its runner, its build, the window it
  is set to and the most its model was trained for (the line's own chip, `CellContext`, 1.3.648), what a working cell holds (`benchSize`, kept current
  by the live patch, `data-machine-bench-size`), its Stop with the attributes of the card's own button, and the map's last line for it
  (`choiceHtml`). On the machine page the launch block says the rest, in its nodes: what it sets, where a standing one would go (`benchVerdict`,
  `data-machine-bench-fit`), its note (`CellNote`), its Start. A cell whose model has no row in the list names itself and its work as the board
  names them.

  Description is read once and again when a model is picked. It is kept separately from the maker's recommendation text; the latter still
  belongs to the settings card, and is never substituted for missing description. The automatic maker/temperature/top-p/top-k banner is
  not drawn in the shared area. Rows keep only their parts and marks. The button that makes a new cell from the model picked stands at the end of the launch
  builder's rail while the launch is not whole.
- The panel of the chosen cell, under the lanes: a click on a block, a chip or a cell's row in the list chooses the cell, and its panel
  (`Band`) says what it does and holds — in the lanes' own figures: on the cards, else its RSS, else "memory not measured" — or,
  standing, what it weighs and where it would go, or what it is doing on its way. "Cell window" (`data-cell-window-open`, opened by
  card-fold.js `openFrom`, Escape giving the focus back to it); Stop (`halt`, the line switch's own `data-node-cell-stop`
  attributes) for a cell that runs or is on its way, Start (`main`, the card's own `data-node-cell-launch` attributes) for one
  that stands — the same question, the same start or stop; closed and saying why when the cell cannot act. A panel per cell the
  page shows, drawn with the board and hidden but the chosen one; with nothing chosen stands "Choose a cell". What the panel and
  the list act with comes from the board's builder: `nodeServerCardHtml(…, {picks})` hands each cell's window key, name, group,
  start and stop, work, runner, repository, model and its mark, and `CellFit.facts`. The machine's page shows every cell on its map and in its list of models, so the board's list of cells
  hides none (no eye, no launcher chips) and draws no line (machine.css): the lines stay in the page, hidden, and the windows open
  from there. Every cell folds there whatever the board's density — a cell in trouble (crashed, being deleted) too,
  since 1.3.653: as a full card it had no window, and a Strata cell the scout's watchdog brought back after a crash ran with no
  way to its Talk tab (2026-10-26). Its Power step says the trouble (its state, its log, its alerts), and so does its panel
  on the page, so that trouble does not read as calm: a cell that crashed since it was last started by hand is amber and says how
  many times ("💥 crashed 2× since it was last started by hand"). (A cell the controller did not reach on its port was red until
  2026-11-08: the controller reaches every cell through its machine's scout now.)
- `MachineSide` — the column in the Disk panel (#491). Two parts with their titles: the disk, by the tab's own word (the model cache's line, model-cache.js,
  or the words that the scout does not report it) and the activity (charts.js `nodeTelemetryRowsHtml`, a metric a line by the main
  board's glance rules, topology-board.css); the driver's warnings over them, the controller machine's server stats under the charts.
  The engines and the incidents that stood here moved to /engines (the owner, 2026-11-17): machine-engines.js `MachineEngines` draws
  the servers of Ollama and LM Studio there (since issue #760 in the opened row of their engine ID), engines-incidents.js `EnginesIncidents` the caravan's
  incidents — the count on the monitor's beat
  (polling.js `MONITOR_BEAT_MS`), a dash until the monitor has answered, and "Open" opens the board's own card in its modal
  (topology-nodes.js `openIncidentsModal`, whose ways out `bindIncidentsModal` binds on the board and on /engines alike). The board's
  builder draws the parts (topology-nodes.js `machineSideHtml`) and hands the column to the head (`side`); the live patch keeps it
  as drawn — its figures move by the board's own data-live places. The old column of the machine's servers is gone from the page.
- `MachinePick` / `MACHINE_PICK` — the choice and what the builder said of the cells (`know`),
  held here and not on the page, as the open window's key is (card-fold.js): the board draws the page anew with every change. A
  click shows the choice in place (`show`: blocks, chips and rows ringed, `aria-pressed` on those that are buttons, one panel, and the list hears,
  `listed`, to open the chosen cell's model) without a drawing. The board is drawn again when the choice puts a stopped cell's dashes on the
  lanes or takes them off (`standing`), or when the chosen cell's window is not in the page; the keyboard goes back to the same
  block, chip or port. Choosing the chosen cell again lets it go. Bound once by main.js.

`machineHeadOf(n)` (topology-nodes.js) builds the head with what only that module knows; the page and the live patch draw it
alike. Between two drawings of the board `MACHINE_HEAD_LIVE.patch` (syncTopologyLive, topology-render.js) keeps the head current.
The lanes' blocks are buttons, and the RAM's use moves with every reading: lanes written whole with every tick took the focus and
the hover off the block under the pointer (1.3.633). So while the lanes hold the same blocks — `shapeOf` the page against `shape`
of the figures: a cell by its id, another holder by its kind, the chips under them by their hook and id — their widths, words,
hovers, the chosen one and the chips' words move in place (`fill`, by the part's own `Meter.cut`, `Lane.inner` and `Lane.hover`); they are
written whole only when the blocks change — the column of lanes alone: the Assemblies list keeps its elements, moved into the rows' order with their
summaries written anew (`relist`), because its rows' open parts hold Start, Stop and ✎ bound at the board's drawing. The rows' sizes and verdicts change in place too (a failed cell's and a
port's with no model left as drawn), the band drawn whole only when its tone changes. The layout is machine.css (on the tokens, in check_ui_tokens.py's `UI_CSS`). Pinned by
`scripts/test_js_machine_head.py`, `scripts/test_js_machine_models.py` and, as drawn on the page, by `test_js_topology_nodes.py` (`machinepage_*`).

- Owns: `MACHINE_HEAD_LIVE` (the lanes it last wrote, by element), `MACHINE_PICK` (the chosen cell, by its id, the builder's
  word on the cells); machine-models.js `MACHINE_MODELS` (the filters, the work, the words typed, the
  rows pressed, the makers' texts); machine-build.js `MACHINE_BUILD` (what is picked and held for the launch, the saved sets as read,
  the node the stage shows, whether the block is made taller, what the last drawing showed and its three parts).
- Key exports: `MachineHead`, `MachineBand`, `MachineMap`, `LanePicture`, `LaneRoom`, `CellFit` (re-exported from cell-fit.js), `MachineSide`, `MachinePick`,
  `MACHINE_PICK`, `MachineHeadLive`, `MACHINE_HEAD_LIVE`; machine-models.js `MachineModels`, `MachineModelsChoice`, `MACHINE_MODELS`;
  machine-models-sort.js `MachineModelsSort` (its own module since #720: the list's file stays under its ceiling, #677; the choice makes it
  on its first use, `sort`); machine-build.js `MachineBuild`, `MACHINE_BUILD`; room-scroll.js `RoomScroll`, `PathSight`; build-id-grid.js `BuildIdGrid`; launch-target.js `LaunchTarget`; launch-path.js `LaunchPath`, `LaunchKeys`; launch-path-line.js `PathLine`, `PATH_LINE`; launch-stage.js `LaunchStage`; stage-parts.js `StageParts`;
  engine-step.js `EngineStep`; launch-engine-stage.js `EngineStage`; stage-change.js `StageChange`; version-order.js `VersionOrder`;
  launch-quant-stage.js `QuantStage`; quant-row.js `QuantRow`; quant-file.js `QuantFile`; quant-said.js `QuantSaid`; quant-bars.js `QuantBars`;
  quant-scale.js `QuantScale`; quant-place.js `QuantPlace`, `QUANT_PLACE`;
  launch-place-stage.js `PlaceStage`; place-step.js `PlaceStep`; place-now.js `PlaceNow`, `SavedPlaces`, `DraftPlaces`; place-rows.js `PlaceRow`, `PlaceRows`; place-parts.js `PlaceParts`; place-plan.js `PlacePlan`;
  place-choice.js `PlaceChoice`; place-command.js `PlaceCommand`; places-ask.js `PlacesAsk`, `PlaceQuestion`;
  launch-workspace.js `LaunchWorkspace`; text-boxes.js `TextBox`, `TextBoxes`; model-text.js `ModelText`, `MODEL_TEXT`; launch-command.js `LaunchCommand`; launch-trust.js `LaunchTrust`; launch-cell-stage.js `CellStage`;
  cell-details.js `CellDetails`; cell-details-control.js `CellDetailsControl`, `CELL_DETAILS`; launch-path-state.js `PathPhase`,
  `PowerChecks`, `PlaceEstimate`; runner-offer.js `RunnerOffer`.

## dialogs.js

Styled in-app replacements for `window.confirm()`/`window.prompt()`: Promise wrappers over the
shared `#confirmOverlay` dialog. Native dialogs block the renderer (they froze CDP evaluation
during a live audit once) and look foreign — nothing in the app should call them directly.

(`appChoose`, the same dialog with more than two answers, served one question — where a
controller cell's start reads its model from — and went with it in step 6.9.)

`appConfirmChoice` is a confirm that also asks one of several choices (`opts.choices`, pressed
first `opts.choice`, `opts.list` for a long list shown as a scrolling column) and resolves the
pressed value as a string, or null on cancel — where a new cell runs, an engine cell's model, and
the "new model" window. The confirm button says what it will do: a choice that does something else than
`opts.confirmLabel` says names it itself (`confirmLabel` of that choice), and the button says that while the choice is
pressed. `opts.cancelLabel` names what not answering means ("Not now"); every
settle puts "Cancel" back, because legacy openers write the other fields but not that one.

`appConfirmChecks` is a confirm that asks which of several things are meant, any number ticked —
the pools a consumer of the entry may call. `opts.allLabel` puts a first box that stands for all
of them, the ones added later too; ticked, it greys the others out. `opts.checked` is `"all"` or
the values ticked first, `opts.emptyLabel` says what an empty list means. It resolves `"all"`,
the ticked values in the dialog's order (not the order of the clicks), or null on cancel.

`appConfirmTyped(message, phrase, opts)` is a confirm that a click cannot answer (1.3.545; the owner, 2026-10-14: "just
pressing the button is not enough — the machine's name must be typed"): the box is shown, the confirm button stays off
until what is typed is `phrase` (trimmed, exactly: a part of it, another case or a gap inside keep it off), Enter does
nothing before that, Tab fills nothing in, and neither `settleAppConfirm(true)` nor `ui.pendingConfirm` gets past the
gate — the settle itself holds it, so the dialog stays open. `opts.detail` puts the phrase above the box; the box's own
words (`confirmTypeName`) are the placeholder. It resolves true or false. A machine let go of (`disconnectScout`,
also the "forget" of a silent scout), rebooted and powered off asks it, with the machine's name as the phrase.

`appPrompt` takes a gate (`PromptGate`, issue #119: an empty box went on, and the placeholder read as the path chosen):
`opts.needed` keeps the confirm button off while the box is empty and says why in `#confirmInputWhy` beside it;
`opts.check(value)` is asked before the dialog settles — the button off and the box read-only meanwhile, `opts.checking`
beside it — and its `{ok: false, words}` keeps the dialog open with the words (in the colour of what is wrong) until the
box changes; a late answer about a dialog that is gone settles nothing. `opts.example` says the placeholder is only an
example: Tab does not take it. The settle holds the gate as it holds the typed words, so no key or call gets past it.
The window of a page that opens such a prompt carries the line `#confirmInputWhy` (the board, /routing, /models): without it a refusal is not seen (#758).

`appCopies(message, opts)` is a window that gives words away and is shut by its own button alone (`copy-out.js`, below).

A dialog takes the keyboard and gives it back with the answer, by itself: no caller names its press (`question-keys.js`, below).

`appConfirm` with `opts.notice` has nothing to answer: «Cancel» is hidden and one button stands (#762: which files of a deletion stayed, and why).
The settle shows «Cancel» again.

- Owns: the pending-dialog resolver, the pressed choice, the ticks, the typed words and the prompt's gate.
- Key exports: `appConfirm`, `appConfirmChoice`, `appConfirmChecks`, `appConfirmTyped`, `appPrompt`, `appCopies`.

## copy-out.js

`CopyOut`: the part of the question window that gives words away and leaves the window open (`appCopies`, #786). The window that shows
a client's key is one: the key is shown nowhere again, so a window shut by the first copy would take it away, and the second thing to copy
with it.

- `opts.copies` lists what is given: `{label, text, said}`. The first one is behind the window's main button, the others get buttons
  before it. A press copies the text (`opts.copy`, `copyText` of utils.js when none is given) and writes `said` over the buttons. When the browser gave no
  clipboard the window says that, and shows the text itself, to be selected by hand. The keyboard stays on the button pressed.
- `opts.note` is one line under the buttons.
- Only «Cancel», under a name of its own (`opts.cancelLabel`: "Done"), and Esc shut the window; a press beside it does not. Shut, or taken
  by another question, it leaves nothing of itself, not even its words, and a copy that ends later writes nowhere.
- Owns: the parts it put into the shared window, until it is shut.
- Key exports: `CopyOut`.

## question-keys.js

`QuestionKeys`: the keyboard of the question window, one object for the page (issue #772; before it 7 questions of 64 gave the keyboard back, each by the press its
caller named).

- The answer, yes or no, puts the keyboard where it was when the question opened: on the same element; where the page was drawn meanwhile, on the one of the same
  `data-t` and `data-t-id`; for an item of a «⋯» menu that closed since, on the menu's button (`UiMenus.buttonOver`). The page scrolls nowhere for it. A question over a
  question gives it back to where the first one took it from. Where nothing had the keyboard, or its element is gone, the window gives it to nobody.
- Tab and Shift+Tab go round in the window: its controls that can be pressed, and a text or a list of files longer than its place, which the arrows scroll. The page
  under the window is covered, and nothing of it can be pressed unseen.
- A key held down through the opening of a question or its answer is one press. The browser repeats a held key (`event.repeat`), so Enter held on «Start» for half a
  second opened the question and answered it. Now what a held key repeats presses nothing, in the window or on the page, till the key goes down anew. A key that
  went down in the window repeats as usual: Backspace in a prompt.
- The same holds for every window of the page, the `<dialog>` ones too, which know nothing of this object (`QuestionKeys.stays`, #787): a held key goes on only where it went
  down, in the same `<dialog>` or in none, and Enter only on the control it went down on; drawn anew, that is the one of the same `data-t` and `data-t-id`. A browser
  gives a `<dialog>` that opens to its first control, the ✕: Enter held on a button of `/engines` opened its window, shut it, and so four times in half a second. A window
  that goes on from step to step inside itself is led one step by one press. A held Tab and a held arrow go on from control to control, as they did. The `<dialog>` is noted
  at the first press and not looked for at the next one: «Install an engine» and «＋ Engine ID» draw their body anew on every letter, so by then the field the key went down on is
  off the page and stands in no window. Held Backspace erases there as anywhere.
- `/hf` writes a window of its own (hf-dialog.js). `HfDialogKeys` is this class over that window: another `window`, other `STOPS`, the same keys (#787: Tab left it for the page under it).

The openers that write the window's fields by themselves (restore-build-window.js, topology-dnd.js, canvas.js) do not move the keyboard into the window: Tab brings it there,
and the answer gives it back. Pinned by `scripts/test_js_question_keys.py`; with the keys of a real browser, by `scripts/test_js_engine_rows_chrome.py` and, for `/hf`,
`scripts/test_js_hf_page_chrome.py`.

## dialog-llamas.js

Animated pixel llamas for the shared confirm dialog: scene kinds match the action being confirmed
("delete" stomps a crate flat, "change" nose-flips a toggle, "start" launches a rocket, "stop" lies
down to sleep, "create" stacks crates, "move" — a pack llama carries a kraft parcel to a library
cabinet, tips it into the hatch over its own bowed head, a spark says it is checked, the hatch shuts
and the next parcel comes down). Frames are pure data (`sceneFrames`, `sceneSky`), so a snapshot
holds a scene to its story without a browser: the move scene's arc never passes through the llama,
its loop is seamless, and its pack is never the colour of the llama carrying it.

- Owns: the scene timers.
- Key exports: `initDialogLlamas` (scene selection is internal — it keys off the confirm text).
- Kept as functions by decision (OOP rewrite, decision 19, 2026-09-05): pixel lists and stateless
  timelines, no caller that depends on a result, no defect history — classes would add nothing,
  and a value snapshot would only pin the drawing's coordinates. `check_oop_contract.py` reads
  this line as the module's reason to stay off the class rule.

## main.js

The entry point for both board pages. On `DOMContentLoaded` it applies language/theme, then either
runs `initRouterStandalonePage()` (when `window.ROUTER_STANDALONE` is set — Routing page: it reads
the topology, draws the pools' board, pool-board.js, and starts the monitor) or wires the full
board: modal buttons, Escape to dismiss a confirmation, resize/scroll/ResizeObserver cable
redraws, then `loadState()` and the 60 s / 24 h stats intervals. The cell editor's own form
listeners are bound by remote-cells.js when the form is first filled; the classic form's and the controller cell
editor's went with the controller's own cells in step 6.9, and the «Assembly settings» dialog's buttons and keys
with the dialog in issue #195.

The board marks which board it is first (`BOARD_VIEW.mark()`, board-view.js), binds the click on a
machine's glance once on the static machines lane — the card itself opens the machine's window, no
"↗ Open" since 2026-10-12, a window a machine; a history chart and a button on it keep their own
click, a click with a modifier and a window the browser refuses follow the machine's name, which is
the card's link: its text under the pointer — only the card's border answers the pointer, the name is
underlined on keyboard focus alone (1.3.650; the owner: a name lighting up on its own read as a
second way somewhere else) — and hides the loader when the page says it is ready
or why it is not (`body[data-t-state]`, set by refreshTopology's first render). It waited for a
cell's card, and a board without cells — a first run, and the main board since the machines' windows
(2026-10-11) — kept the loader up for the whole 15 s.

The boot says what it is waiting for (1.3.542, `BootStep.waitsFor` of boot-step.js, its first import): "the language
files", "the page's own setup", "/api/state", "/api/topology". The inline guard at the top of each page's body reads it
(`window.__bootWaiting`) when the page is still `loading` after 20 s, and its red banner says where the boot stood — with the
first words of a script that threw or a module that could not be linked, which fail the page at once while the boot has said
nothing. A page that was only slow takes the banner away when it says `ready` (docs/testability.md, "Page readiness").
The board draws nothing before `/api/state` returns: that request runs several local commands, so on a busy machine it
is the one that keeps the board empty; the banner names it.

Who looks is one more question (`/api/auth/me`, `bindUserChip`), asked until it is answered (`WhoLooks`, who-looks.js; launch-safety.js below says how often),
and its answer may come after the board is drawn. `ui.accountRole` is null until then, and nobody known has none of an administrator's buttons on the main
board. So the page is drawn once more with the answer: an administrator used to stay without them until a reload (issue #787). The role is a part of the
page's structure (`who` in `topologyStructureParts`), and `applyTopologyUpdate` draws it: not under a press, nor under the caret of a field (issue #764).

- Owns: the DOMContentLoaded wiring only.
- Key exports: none (side-effect module; both pages load it as the module entry).

## boot-step.js

`BootStep.waitsFor(what)` writes `window.__bootWaiting`, the word the inline boot guard shows in its banner. It is the first
import of main.js, so it runs before the rest of the module graph — a graph that never finishes loading leaves "the other
scripts to load" as the last word instead of nothing. One name, written here and read by the guard; check_boot_guard.py
holds them to it, and main.js to its steps.

- Owns: the name of the boot's current step.
- Key exports: `BootStep`.

## board-heads.js

A column of the main board can hold more than one section — the machines, and the cloud providers under them — and its
title stands over the body that scrolls. `ColumnHeads` makes the title name the section the body shows at its top (issue
#83): `current(heads, first)` is the pure decision — the column's first section until the next section's own head reaches
the body's top (within `REACHED_PX`, 1 px), then the last one reached; `follow(body)` reads the markup and shows that
section's word in the title, hiding the others. The markup carries everything: the title `data-board-col-heads` (its first
section) and a word per section `data-board-head-of` (the machines' tip with their word), a head inside the body
`data-board-section-head`. `main.js` calls `COLUMN_HEADS.follow` from the one listener a column's scroll has; scroll
anchoring keeps the answer when the cards above change height. It calls it for every column when the board changes its size
too: under one another the columns do not scroll, and a title went on naming the section its body had been scrolled to
(issue #787). Pinned by `test_js_board_heads.py`, the markup and the hiding rule by `test_columns_scroll_css.py`.

- Key exports: `ColumnHeads` (`current`, `follow`), `COLUMN_HEADS`.

## board-view.js

Which board a page is (the owner, 2026-10-11): the main board — clients, pools, and each machine at
a glance — or one machine on a page of its own, opened by a click on that glance: its servers,
engines, models and cells, the card the main board used to show whole. The page opens in the SAME tab
(2026-10-17, the owner: "new screens open in a new tab, remove that"; it was a popup window, one a
machine, and `BoardView.open` and `windowName` went with it): the machine's name is a plain link
(`url`), a click on the card's body follows it (main.js), and the way back is the header's "← Main
board". Both are index.html, at `/board` and at `/machine?host=<id>` (the admin server sends the same
file): the page needs every dialog, form and listener the card had. `BoardView` reads the path and the
machine (`""` when the page names none — a page for nothing, said so, not the main board in disguise),
gives a machine's page its address (`url`), and marks `<html data-board-view="main|machine">` for the
styles (topology-board.css). On a machine's page the page shows the card alone: the clients, the
Routing's node, the pools, Add scout and the monitor stay in the page, hidden; no cable is drawn
(cables.js); the tab and the page's head take the machine's name.

Everything of the caravan opens in this tab (2026-10-17, the owner: first "new screens open in a new tab,
remove that", then, told which seven places had a reason to stay: "in the same tab it must be"): the
board's Models and Hugging Face buttons, the machine strip's two links, Routing's card, a machine's
page, and the places that once had a reason of their own — an account's sign-in page, a model's page and
the leaderboard on the hub, the page of a gated repository's terms, a raw answer that is not a screen
(`/v1/models`, a port's address), the cell form's "HF" link. The way back is the header's "← Main board"
or the browser's Back, and a click with a modifier is the browser's own (a new tab, as for any link).
What the places pay is named where they are: the sign-in link copies the code first and waits for the
copy, then goes (topology-dnd.js), and the login finishes on the controller by itself, so the account is
there when the operator comes back; the page of a gated repository's terms opens by the row's button
only, never by itself (`HfDownloads.openAccessPage`, `go`), and the job stays on the server; the cell
form's "HF" link leaves a form with settings not saved yet, and they go with it. `scripts/check_same_tab_links.py`
holds it: a `target=`, a `.target =` or a `window.open(` anywhere in `static/` or `caravan/` fails. Its
list `ALLOWED` is empty, and only the owner's word puts a line in it, with the reason. A line that no
longer matches the code fails too.

- Owns: `BOARD_VIEW` (the page's own reading).
- Key exports: `BoardView`, `BOARD_VIEW`.

## model-facts.js

What a model on `/models` does and how long a context its weights were trained with (1.3.637) — the owner's "on the models
page I want to see at once what context a model supports and what it is for". Read, never guessed: a GGUF's job and window
from its own header through the cell editor's rows (`/api/models/rows`: `detectedFamily`, `ggufMeta.sttVariant`,
`ggufMeta.contextLength`), a checkpoint folder's from its `config.json` through the page's listing (`/api/models/unused`
rows of kind `safetensors` carry `arch` and `contextLength`, `rust/crates/admin/src/models/checkpoints.rs`), the job by the picker's rule
(`model-jobs.js jobsForArtifact`). What a folder does is the word of the package that claims its architecture (`stArchs`, `jobs` of
the runner rows `/api/model-notes` carries with the marks, #363); with those rows not read, a folder's job is not known. A branch
says the jobs of its models in the vocabulary's order and one window or a range;
"not known" is a model that takes a window in tokens and states none, a dash a job with no window in tokens (a recognizer,
a voice), nothing a row with no model (a projector, a draft). Which jobs take a window in tokens (`TOKEN_JOBS`) is read off
the vocabulary's window of each job (`JOB_WINDOWS` in model-jobs.js), the one the board tells a speech cell by (#450).
A later part of a split GGUF says what its first part says
(`ModelCopy.part`): its own header names nothing, and fifteen of them read "LLM · not known" on the live page (2026-10-26);
a later part whose first part is not listed is a fragment and says nothing. A folder a package's table of models names (#437) — a
Whisper size, an NLLB checkpoint, a Moonshine language, a Qwen4 build of Strata's (#529) — does what the runner its row names does
(the listing's `runner`, `model-jobs.js jobsOfRunner`, issue #441: the folder's `kind` is `table` since #438 and names no runner),
with the window its `config.json` states where the listing read one, and "not known" for a
job that takes one where it did not; a GGUF that is no model of its own (an importance matrix, a vocoder) is in no row
(`rust/crates/admin/src/models/listing.rs`), and says nothing either.

- Owns: nothing between drawings — one is made for every drawing from the last answers.
- Key exports: `ModelFacts` (`of(rows, files)`, `take(branch, path)`, `keeps(path, {job, window})`, the two cells and
  the side column's two groups).

## model-heads.js

The heads over the list of `/models`, and the room each of them asks (issue #725). Every row of the list is a grid of its own, so a column
cannot size itself to its head: «БИБЛИОТЕКА» asked 112 px of a column of 84, «ВОЗРАСТ» 62 px of 44, and one word was printed on the other. The
page measures what each head asks in the language and the font it is read in and writes it on the list as `--head-<column>`; every row takes its
columns from the one line `--cols` in `models.html`, where a column is as wide as its numbers or as its head, whichever asks more. `watch(tree)`
is called after every drawing: a `ResizeObserver` reads the heads before the browser paints, and once more when their row changes — up to 720 px
it is not there and asks nothing.

What gives way where the list is short of room: from 1201 px «Status», and then the name, by what the heads ask and no more; from 721 to 1200 px,
where the status stands under the row, the columns stand closer and «What for» gives way, so with two columns of sizes the name keeps all it had.
From 901 to 1120 px, where the places and the filters stand beside the list, there is no «What for» at all: it gave way to the last pixel, and a name kept one letter
or two of its own; where a scrollbar takes room, the head stood on two lines as well. Its room is the name's (the owner, 2026-12-25, issue #772); the filter of
jobs beside the list stays.
A job longer than its column ends in «…».
Up to 560 px a name has the first line of its row to itself and goes on under it, and the sizes stand below in their columns (issue #787): beside them a file of
«model / author / quant» kept two letters at 390 px and none at 340, and on a phone there is no mouse to ask for the rest.

What does not fit in «Status» goes under and stays whole (issue #772): the marks of the engine IDs (`.model-fits`) and what stands beside them, the button for a
newer build and the one for the kept one. Only such a row grows, and only as the window asks; a row of a move, and one with what a move or a rename says of
itself, keeps to one line, so its words never part from their button. An engine ID's name wider than the column goes on inside its mark, on as many lines as it
asks, and the mark's sign stays whole. Until 2026-12-25 the column cut what was wider than it: at 1440 px in Russian the third mark
showed 39 of its 66 px and «Откатить · 13.0 GB» 43 of 108.

- Owns: the one observer of the page's list.
- Key exports: `ModelHeads` (`html({two, library})`, `watch(tree)`).
- Measured in a real Chrome by `scripts/test_js_models_heads_chrome.py`: six languages, one size column and two, both
  sides of every width the page changes at; every mark, word and button of «Status», in eleven windows from 320 to 1880 px; and every name
  of the list with the buttons beside it, in eight windows from 320 to 720 px.

## model-owners.js

`ModelOwners`: who needs a model's file, by the marks the controller says them with, «machine:cell» (issue #772). A mark goes back to the controller as it came; a
person is told a name. One rule for every page: `names(name)` says each assembly as `name` does, two of one name once; `line(name)` is the same in one line for a
sentence, kept apart from Arabic words; and `ownConfig` is the controller's own launch config, `legacy` among the marks, which is no assembly and is said in words of its own. `ModelOwners.by(answer)` says a mark in the words the answer has for
it, `assemblies` of `GET /api/models/unused` and `GET /api/hf/local-check`: so do the ✓ of a file on `/models`, the question before a deletion and the window after it,
the question before a rename, its refusal and what followed it. A mark the answer has no words for is said as it came. The disk tab of a machine names them by the
board's picture instead (`CellName.ofMark`).

## models-page.js

`/models` page entry: every model this controller can serve, wherever it lies — the tree of model
files (model → author → quant → files) with which cells use each file, downloads, moves and
deletion of the unreferenced ones. Data: `/api/models/unused` (this disk), `/api/model-stores/files`
(the libraries), `/api/models/freshness`, `/api/hf/download/jobs`, `/api/model-notes` (the comments on the
models, below), `/api/models/rows` (the cell editor's rows: what each GGUF does and its trained window, model-facts.js);
what is picked goes
through the one deletion of the three pages (model-deletion.js, below). A model branch and an author
branch carry 🤗 to `/hf`: an author branch is a repository (`/hf?q=<author>/<model>` opens it), a
model branch searches its name; folders not laid out as `<model>/<author>/<quant>` have none.

A model a live download is fetching but no place holds yet takes a grey, inactive row at its
destination (`models-incoming-row`, issue #47): no checkbox and no move/update buttons, a "not here
yet" word and the download's own bar, its branches opened so the progress is visible at once. The
row leaves when the job ends — a finished file is picked up by the disk listing as a normal row
(never doubled), a cancelled or failed one leaves nothing behind.

The page is a side column and a main column. The side steers the list: the PLACES (drawn by
`model-stores.js` — "All models", this disk, each library, with what it holds and its room), the
FILTERS (on their way, unused, used by cells, newer on Hugging Face — each with the count of what it
would keep in the chosen place), WHAT FOR and CONTEXT UP TO (model-facts.js: the jobs of the place's models and the
windows they reach, each with its count), and the Hugging Face check with its settings in one box: "Check Hugging
Face" looks now, and "Look once a day, when the main board is opened" lets the board's first opening of a day start the
day's look in the background (1.3.678, model_watch.DailyCheck; until then it was an hour of the day, in a field of its
own). Without the check on, nothing compares the files with Hugging Face, and the tree has no ⇪ at all: the box's stamp
says "never checked". The main
column is the chosen place's summary (also `model-stores.js`), a line with how much lies unused
beside the button that picks exactly those, everything on its way and the name filter, then the tree
in columns — name, what for, context up to, status, size here and in the library (one size column once a single place is
chosen), age, ⇢. Nesting is indentation inside the name cell, so every size stays under its header.
The selection bar floats over the list only while something is picked.

- Owns: the last answers (so another place, filter or name redraws the list without asking the
  server), the filter and the name (`view`), and the branches that were open before a filter or a
  name narrowed the list — narrowed, the list opens every branch it keeps, and clearing it gives back
  what was open.
- Key exports: none (page entry).
- `refresh()` fetches and `draw()` renders; markup is replaced only when it changed (`paint`), because
  markup replaced under a pressed mouse button swallows the click, and the page draws itself after
  every answer.
- Mounts the places panel (`model-stores.js`) into `#mdlStores` with `#mdlSummary`, and the move
  tracker (`model-moves.js`) on the tree, the line `#mdlMovesSum` and the button, and connects them:
  the button and every ⇢ read the libraries off the panel (a changed set of libraries redraws the
  tree), a file that arrived redraws the tree and re-measures the stores, a chosen place redraws the
  list (`onScope`), and the line "⇢ N files on their way" first shows exactly those — every place,
  the "On their way" filter, no name (`onReveal`). What a move says sits on the rows: a travelling
  file shows its bar instead of a checkbox and the download buttons, a note from a finished move sits
  in its status, ⇢ sits in the last column of every file and branch that can move, and a folded
  branch carries its progress. The selection survives a redraw.
- Everything that moves, deletes or writes over a model asks first: Delete selected, every move
  (the button, ⇢ on a file, a branch or a library row, the list of libraries, Stop), a rename (✎ on
  a file, a library row or a branch: the window that asks is the one that sends it, model-rename.js),
  "fetch new" (it says whether the current build is kept) and "revert" (the newer file is deleted).
  A declined question sends nothing and draws nothing: the keyboard stays on the button. The last two are the buttons of `ModelsStaged` (models-staged.js). While
  the caravan is asked they are drawn from its `StagedPosts` (staged-fetch.js), shut and saying so: the mark used to stand on the pressed button, and a
  name typed into the filter meanwhile put a free one in its place (#787).
- Hands the panel what this disk holds and the model families of every place (`holds`): the tree
  already counted them, and a second measurement would be a second number that can disagree.
- Carries three texts on each model and a mark, one of each for all its quants (the owner, 2026-10-19: "a comment on every model of the list,
  one for all the quants, seen when it is opened"; 2026-10-31: that comment is its description, and beside it "recommended launch parameters from the
  developer" and "my own comment"; `NOTE_FIELDS`). A model is the first level of the tree, the top folder of
  `<model>/<author>/<quant>/<file>`; the texts are kept by the controller (`/api/model-notes`, `rust/crates/admin/src/models/notes.rs`, up to
  the `limits` that GET answers — 1000 characters, 4000 for the parameters, which the box reads from the answer and does not repeat). A folded model with a
  description has a 💬 (the words in its tooltip) and its 👍 or 👎, with `×8` once the presses count more than one (issue #180); an opened one
  reads each text above its authors, under its name, with a pencil, and
  offers the ones it lacks (`＋ Description`, `＋ Recommended parameters`, `＋ My comment`) in one line with its like and dislike.
  The box keeps what is typed in the page (`writing`) and not in the markup, because the tree is drawn anew after every answer; a
  redraw puts the words and the cursor back. One box is open at a time; the one left for another text or another model waits with its
  words, as on a machine's page (text-boxes.js `TextBoxes`, issue #772), until a Save or a Cancel of its own. Save sends the model and
  the words in one POST, its button shut until the answer, and draws what the server says it kept
  (an empty box removes the comment); a refusal is said in the toast and the box stays open; Cancel and Escape let it go. The
  row of the files lying straight in the models folder ("(root)") is many models and has none. A page that could not read the
  comments offers no box at all — a box that opened empty over a comment it did not read would save over it — and says so under
  the list; a refresh that fails keeps the comments read before it. Pinned by `test_js_models_page.py`.
  The owner's comment is written on /hf too, where the model is looked at and where it downloads (2026-11-08, `hf-comments.js`): the
  same text by the same folder, so a comment written there before a download waits under the folder's name and stands here the
  moment the folder appears.
- Draws the libraries' files in the same tree: a file only a library holds takes its place marked
  "📚 <library>" and has no checkbox (it is not here to delete); a file here that a library holds too
  gets a 📚 and its bytes in both size columns. It carries ⇢ like any other row, with its library as
  the source — back to this disk, or on to another library. Such a file whose tensors nobody has
  checked says so by its name, a grey ✱ with the reason in its hover (issue #173): `unread` — nobody
  has read its header, and the controller is reading it behind this very list (`models/library_headers.rs`);
  `noheader` — it was read and says nothing about the tensors. A checked file carries no mark, and
  neither does a `.basalt` (not a GGUF) nor a model folder (not a file). It is no refusal: the file
  starts as any other, and #155 pinned that a file nobody checked is not drawn like one cut short —
  which is why the Quant step's bars show no such word. Pinned by `test_js_models_page.py`.

## model-stores.js

The places panel on `/models`: every place models live — this controller's own directory and the
libraries the operator added (a NAS share mounted over NFS, for instance) — in two drawings. The
list in the side column: "All models" with every place's bytes together (once this disk is counted),
then each place with its state (a dot when available, a word otherwise: low on space, read-only,
another library here, not mounted, folder not found, not answering), what it holds, how full it is
and its free space, and "Add library". The summary over the tree: under "All models" one bar with a
segment per place, a legend with each place's bytes and files, and a card per place with its room and
"Open"; for one place, its state, path (✎ for this disk's models directory, "remove" for a library),
files, bytes and model families, what is inside a library, and its room. Data: `/api/model-stores`;
adding and removing: `/api/model-stores/add` and `/api/model-stores/remove`. A library that is not
mounted draws no numbers: they would be the local disk's, under the bare mount point. The page never
looks inside a store itself — the server does, from a child process with a deadline
(`rust/crates/admin/src/models/stores.rs`).

- Owns: the panel's copy of the last answer (`null` until the first one arrives), the chosen place
  (`scope`: `all` or a store id; a place that disappears hands the list back to `all`), the open
  editors, and the markup it last drew (unchanged markup is left in place, and what is typed survives
  a redraw).
- Key exports: `StoresPanel` (class), `mountStores(root, opts)` (the page's face; `opts.summary` is
  the summary's element, `opts.onChange` hears every answer — the move button needs the libraries —
  `opts.onScope` hears a chosen place, `opts.onSavePath` saves a new models directory).

`MountHint` (same module) turns the `mount` facts into the line a place shows when it does not
answer — what it is mounted from, whether that machine replies — and the one command that takes the
next step (`sudo mount …` when fstab names it, `umount -l && mount` when the machine went silent,
nothing at all when there is nothing to run). No facts means no line: the server sends them only for
a store that is not ok, so the page holds no second rule about which states deserve an explanation.
✎ beside a library's path edits it in place and posts `/api/model-stores/repath`; a refusal is shown
as it came and the box stays open.

## model-moves.js

Moves into a library on `/models`, drawn where the files are — there is no panel of jobs. A file on
its way carries its bar on its own row of the tree: where to, the pass (first the copy, then the
check — the copy is read back from the library and compared before the local file is deleted), the
speed and the time left (from the work done between two answers, smoothed; worded by `pace.js`), and Stop. A checked
copy counts down the wait before the copy here is deleted (`removeIn`, counted by the server, so
another clock does not matter). A pass the library holds up turns red and says why. A folded branch says how many of its files travel and how
far; one line over the list counts everything on its way and, asked, lets the page show exactly those
files (`opts.onReveal`) before it opens their branches and brings the first bar into view. A
finished move shows in the tree itself — the file becomes a 📚 row; a move that left a file here says
why on that row until the note is hidden (per browser, in `localStorage`). ⇢ on a row or a branch
moves just those files — straight to the one place they can go, or through a short list with free
space when there are several; a library's row carries its store, so its ⇢ sends the file back to
this disk or on to another library. The "Move to <library>" button in the selection bar, next to
"Delete selected", moves the picked ones, and only this disk's files carry a checkbox.
A model that is a whole folder — a whisper HF cache, a safetensors checkpoint — is one row like any
other, marked 📁, and travels as one item: the server walks it, copies every file inside, plants the
links back as links and deletes the folder only once all of it is proven. The confirm says how many
of the picked items are folders, since one row can be thousands of files on the wire.
Data: `/api/model-stores/moves`, polled every 1.2 s while something moves; starting:
`/api/model-stores/move`; stopping: `/api/model-stores/moves/cancel`. Starting and stopping ask
first, and Stop says so when the move carries more than its own file. A move that is not begun because a running assembly reads the file (`in-use`) is said in
the page's words too, with those assemblies as the list names them (`RenameWords.ofMove`, #787). So is one refused with `by-link`: an assembly finds the model
through a link in the library it would leave (#793). A job that kept the source for that reason says it in the row of the file (`moveNoteByLink`). The job runs on the server
(`rust/crates/admin/src/models/moves/runner.rs`), so its progress survives a reload and shows in a second tab.

- Owns: the last answer (`null` until the first one), each open job's speed, the hidden notes, and
  the shape it last drew — bytes move the bars in place; a file arriving or staying redraws the tree.
- Key exports: `MoveTracker` (class), `mountMoves(opts)` (the page's face).

A model a cell NAMES and one a cell READS are different things on this page: the checkbox (delete)
goes by named, since removing a stopped cell's model breaks it silently, while ⇢ only needs that
nobody has the file open — a stopped cell's model travels and its start brings it back. Such a row
keeps its ✓, muted, and says so in its tooltip.

A rename inside one store (issue #238) comes back in the same list of jobs: its row says where the
path goes (`to`). It carries no bytes, so it is no file on its way — no bar, no count by the button;
what it says on a row is `RenameJobs`'s (model-rename.js), and the tracker indexes, polls and redraws
for it. When one ends, it tells the page to list the libraries again (`onChange({libraries: true})`):
their last look would still show the old name.

## model-rename.js

Renaming a model's folder or file inside the place it lies in (issue #238; the server's half:
#216, #237, #238). A row offers ✎ beside its name when what lies at its path is inside a model's
folder (the model's own folder keeps its name: the notes on a model hang on it), is no folder whose
name the server keeps and holds none — a hub's cache (`hub-cache`) and a folder a package's table of
models names (`table-path`, issue #441): every folder kind of the listings but a checkpoint's
(`RenameRule.keeps`; a table's folder is of the kind `table` since #438, whatever runner's table names it),
and every branch above one (`RenamePlaces`, `kept`) — is no part of a split model, and ONE place holds it — a machine keeps its copy by the path alone,
and the server will not guess whose copy it is (`other-store`). Nothing else may have a hand in it:
no move or rename on its way there, no running assembly reading it as far as this disk's listing says.

The question is the shared confirm window (dialogs.js, a prompt with a gate): what was (the place,
a file or a folder, how much), the model's folder the new path stays in, a file's ending, and what
follows the new path — the assemblies that name it in a field (the listings' `referencedBy`; this disk's and,
since #238, the libraries'; an assembly that names it in its own words or its command, or whose engine's start line
names it for an empty field (#762), is not rewritten: the
server refuses the rename with `own-words`, and the window names those assemblies by the answer's `cells`, issue
#758; so it does with `by-link`, for an assembly that finds the model through a link of the library, and `whole-folder`, for one that takes whole the folder
it lies in, #768), and the machines that report a copy (`GET /api/model-stores/copies?path=`
reads the record the reports fill: which machines keep a cache and how many of their copies lie at or
under the path, or `null` where a machine keeps a cache and does not say all it holds), each "not
known" where it is not. The question is not asked of the board's picture: a read of `/api/topology`
says a board is watched, and while one is the tick pulls every scout every five seconds (`BoardWatch`)
— measured on the live board, 673 KB of body and 55 KB on the wire for a dialog three lines tall
(issue #240). The box holds the path with its last name
chosen; the window's button sends the rename (`POST /api/model-stores/move` with `as`), so a refusal
stays in the window — in words by its code (`RenameWords`), with the assemblies it is refused for as the list names them. The server's own English sentence
stands there for a code the page has no words for, and nowhere else: until #787 the line's hover held it too, and it called an assembly «machine:cell».
A file that would lose its ending is refused before any request, by the rule the server refuses it by
(`other-ending`). Afterwards a row says the rename (`RenameJobs`): on its way, with Stop; renamed, on
the new path — a button that shows what followed, machine by machine (`followed`: the assemblies that
name the new path, each machine's copies renamed or kept under the old path — the outcome named by
the `code` the server gives it, which the page says in the operator's own words (`RenameWords.copyLine`)
and the server's English only where the page has no words for the code yet; not renamed,
on the old path, and why. A note hides like a move's note.

The page's copy of one of the program's rules — a file's ending (`keepsEnding`) — is held to the
program's table, `contract/store_rename.json`, which `rules::StorePath` is run against too. Where a
path lies (`StorePath::lies_in`) the page no longer keeps as its own copy: the server counts the
machines' copies by it, and the page only asks the question (issue #240).

- Owns: nothing between drawings — `RenamePlaces` is made from the page's last answers, and
  `RenameJobs` from the tracker's last list of jobs. The names of the assemblies come of the page's
  answer (`ModelOwners.by`), which `mountMoves` is given as `list()`.
- Key exports: `RenameRule`, `RenamePlaces`, `RenameCopies`, `RenameWords`, `RenameQuestion`,
  `RenameJobs` (classes).

## model-deletion.js

One deletion of model files for `/models`, the window «Free up space» of `/system` and `/hf` (issue #762). `/hf` asked a question of its own until
then, which knew nothing of the assemblies that name a file, and its door on the controller took every file of that name in every quant.

`ModelDeletion.run()` is the whole of it: one question, one request (`POST /api/models/gc`), and what came of it. A page gives it `rows()` — what is
picked, as its list has it now —, `list()` — the answer that list is of, which has the assemblies' names (`ModelOwners.by`, model-owners.js) and its `files`, every
file it knows by its path, one without a row on the page too —, `refresh()`, its window (`ask`, `tell`), its toast and `hold(on)` to keep the control busy. Each page restores focus to its own control. What came of a deletion says the
assemblies by the names the question said, for by then the list is read again.

- The question says how many files and how much, every assembly that names one, once each, whether a running one will be stopped, and the files
  the controller's own launch config names: those stay, and are left out of the request. Where nothing of what was picked can go, it is a notice.
- A folder is called a folder, by its path where nothing else goes, and the question says how many files lie in it: it said «1 model file» of one that holds
  dozens (`DeletionPlan.what`, issue #787). A row with a `kind` is a folder; its `files` is the number, and a row without it leaves the question without one, for
  what is not known is not nought. Several folders are counted, and folders beside files, with the number of all the files in a line of its own; one folder whose
  number is not known leaves out the sum.
- A folder takes along every file that lies in it, and one of them may be a model of its own: a checkpoint and a GGUF of one precision land in one folder.
  The question names those files, 12 of them at most and their number (`gcConfirmInside`, issue #772). They come of `list().files`: `/hf` gives every copy on the disk
  (`HfRepoFacts.onDisk`), one that Hugging Face does not show too, for that one cannot be downloaded again. The size is the folder's whole, and a file picked beside its
  folder is not counted in it twice.
- For files with assemblies, `PoolQuestion.read` checks which models would lose their last copy. The file list supplies the assembly names
  through `ModelOwners`. If a pool uses one of those models, the dialog collects the choices and sends them as `poolChoices` with the deletion.
  Enter on a radio button leaves the dialog open. Cancel and Escape send no deletion.
- The request names the files and the assemblies of the question (`withCells`, a list). An assembly that came to name one of them after the page read
  its list refuses it whole (409, `stale`). The page then reads its list again and asks again under «The list has changed…», until the answer is yes or no.
- A window that has read its list again while its question stood, and sees what the question named become another, answers `ModelDeletion.ANOTHER`: it is asked again the same
  way, and nothing was requested.
- Everything went: one toast in one line — the space, the assemblies, the copies of Strata on the machines. Something stayed: a window that waits
  for its reader: what went, each path that stayed with the reason under it, and the assemblies stopped for nothing, a paragraph each. A folder that went in
  part names the files left in it (`left` of the answer), 12 of them at most and their number (issue #772). An assembly may be
  stopped and stay with every file gone too, where its words mean another file as well (#768): the window says it, for its server is to be started.
- No answer came (`isUnanswered`, utils.js; #768): the connection ended, or a gateway answered in the caravan's place, for a large folder takes longer to delete
  than a gateway waits. The deletion goes on to its end all the same, so this is no failure: a window says that it is not known, and the list is read again when
  it is closed.

`DialogDeletion` is the same in the shared window and toast (`/models`). `/system` gives it its own window (`FreeSpaceWindow`, free-space-window.js), `/hf` gives it `HfDialog`
(hf-dialog.js) and its own toast. The words come from the shared dictionary on all three. What `/hf` knows may be as old as the page, so before the first question it reads two things: the disk, and that dictionary in the
language it speaks by then (`initLanguage(code)`, i18n.js), for its tour changes the language without a reload.

- Owns: nothing between two presses.
- Key exports: `ModelDeletion`, `DialogDeletion`.
- Pinned by `scripts/test_js_model_deletion.py`; how each page hands its rows over, by `test_js_models_page.py`, `test_js_free_space.py` and
  `test_js_hf_page.py`. How the controller deletes: `docs/backend-admin.md`, «How a model's file goes».

## system-page.js

The page `/system`: how Caravan itself is (issue #768, the owner's choice «1 · Строки» of 2026-12-25). Rows one under another, each a dot, a name, a state in one
line and the one thing to do with it; a press on the line opens the row where it stands. The six tabs of before, the figures over them and the version under them
are gone.

- `SystemPage` reads what the rows stand on, draws them and hears every press. One painter: whatever moved, the rows are written over themselves (`InPlace`), so an
  opened row, the keyboard and a field being typed in outlive the drawing. `RowsKeyboard` sees to what a browser does not: a control that is barred while its change is saved has
  the keyboard back afterwards, and one that went with its press leaves it on the control its row names in its place (`SystemRow.HEIRS`), else on the name of the row. The page
  does not move for either. A question over the page (`SystemPage.ask`) takes the keyboard, and with the answer gives it back to the control it was asked from.
- What the controller says is asked on loading, when the page is looked at again and every 30 s while it is looked at. A question that still waits for its answer is not asked
  over at a beat (`Reading.due`): an answer slower than the beat would never be heard. A change does ask over it, for what was asked before the change knows nothing of it. Who
  looks is asked first, every time: a person whose role was changed elsewhere has the controls of the new one from the next beat. The version in the header is drawn with the
  rows, from the controller's state (`VersionChip`): after a release it says the number the row «Caravan» does. Each answer is a `Reading` (system-reading.js) with four states
  of its own: not asked, being asked, read, refused. A refusal is said in the row, in the reader's language, and asked again at the next beat; an answer from before it is not
  shown as today's. That only an administrator reads a thing the controller says itself, by the key every page has the words of (`onlyAdminSees`); to a press of such an account it says
  it in English alone, and the page has its own words for that (`Reading.why`).
- The same change asked for again before it is answered is one change (`SystemPage.call`): a button pressed twice does its work once, and either press hears how it went.
- A row opened again says what holds in it: the words of a search stand in its field, a password is asked for anew, a token that was shown is out of sight. Nothing that was
  typed acts from a field that stands empty.
- `SystemAddress`: the row an address opens. `#security` — the link of the main board — opens «People and sign-ins», `#controller` and `#diag` open «Caravan»; `#vllm`
  opens nothing: vLLM is installed on `/engines`.
- Who may only look sees every row and no control that changes anything.

- Owns: which rows are open, who looks, the readings.
- Key exports: `SystemPage`, `SystemAddress`.
- Pinned by `scripts/test_js_system_page.py`; the rows by the test of each, named beside it below. A made-up caravan answers them all: `scripts/_js_system.mjs`. The same caravan
  answers a page in a real Chrome: `scripts/_js_system_serve.mjs` serves it, `scripts/_system_in_chrome.py` opens it and presses. On it `scripts/test_js_system_page_chrome.py`
  looks at every row and window at four widths, in six languages and both themes, and goes through them with the mouse, the keys and a finger (AGENTS.md: when to run it).

### The dots

`SystemDots` (system-dots.js) holds the one table by which a row takes its dot and its words. The first case of a row that holds is its verdict. `scripts/test_js_system_dots.py`
holds this table to the code's, line by line.

| row | case | dot | when |
|---|---|---|---|
| `caravan` | `unread` | grey | the controller did not answer |
| `caravan` | `proxy-down` | red | the agents' proxy is not running |
| `caravan` | `data-shut` | red | the data folder cannot be written |
| `caravan` | `settings-unread` | red | a file of the settings was not read: `admin.json` (`ownersUnknown` of the models' files), or one of the board's lists (`unreadLists`). While neither answer came the rule is silent |
| `caravan` | `works` | green | otherwise; how many times the proxy was started again is said in words and moves no dot, for the count holds its replacements at a release too |
| `scouts` | `unread` | grey | the machines were not read |
| `scouts` | `settings-unread` | grey | the main file of the settings was not read, and the machines are in it: that there are none is not known |
| `scouts` | `no-machines` | grey | no machine has a scout |
| `scouts` | `silent` | red | a machine stopped answering |
| `scouts` | `old` | yellow | a machine that answers runs a scout older than the controller carries |
| `scouts` | `waiting` | grey | no report from a machine since the controller started |
| `scouts` | `connected` | green | otherwise |
| `disk` | `unread` | grey | the controller did not answer |
| `disk` | `unmeasured` | grey | the disk of the models' folder could not be measured |
| `disk` | `low` | red | less than 50 GB is free: the figure the page has always turned at |
| `disk` | `room` | green | otherwise |
| `driver` | `unread` | grey | the machines were not read |
| `driver` | `settings-unread` | grey | the same: which machines there are is not known |
| `driver` | `no-cards` | grey | no machine has an NVIDIA card |
| `driver` | `silent` | grey | the machine does not answer: its driver cannot be read |
| `driver` | `installing` | green | an install is under way: there is nothing for a person to do |
| `driver` | `refused` | grey | the machine was asked and the controller refused: an old scout, another machine at its address |
| `driver` | `asking` | grey | the machine is being asked |
| `driver` | `failed` | red | the last install did not go through |
| `driver` | `broken` | red | a card and no driver that runs, and a reboot would not help: Secure Boot refused it, or there is none and none is offered |
| `driver` | `loses-cards` | yellow | the kernel the loader is set to start has no module of the driver, or one Secure Boot refuses: after a reboot the machine has no card. Said only where the scout reads the loader's choice (`nextBoot.loader`) |
| `driver` | `reboot` | yellow | an installed driver waits for a reboot; one the system asks for by itself is said in words and moves no dot |
| `driver` | `newer` | yellow | a newer driver is offered |
| `driver` | `current` | green | otherwise |
| `people` | `unread` | grey | the accounts were not read |
| `people` | `no-accounts` | grey | the caravan has no accounts: it is open without a password |
| `people` | `known` | green | otherwise; how many sign-ins are old is said in words and moves no dot |
| `agents` | `viewer` | grey | who looks is no administrator: the controller shows the agents to nobody else |
| `agents` | `unread` | grey | the agents, or who looks, were not read |
| `agents` | `nobody` | grey | there are no agents |
| `agents` | `expired` | yellow | an agent's token has expired |
| `agents` | `known` | green | otherwise; a token that was taken back is said in words and moves no dot |
| `settings` | `settings-unread` | red | the same rule: the controller makes no file of settings it has not read |
| `settings` | `ready` | green | otherwise: the file is made when it is asked for |

The row of several machines speaks of the one that needs a person most: red before yellow, yellow before grey, grey before green (`SystemDots.WORST`).

## system-row.js

What every row of `/system` is: `SystemRow`, a class the rows extend — `id`, `name`, `readings`, `facts()` for its dot, `line`, `action` and `body` as markup, `pressed` for
what is pressed in it, `changed` for a field of it that was left, `typed` for one while it is typed in, `sent` for a form of it, `opened` for a row a person has just opened,
`read` for what it asks by itself, `refuse` for a press the controller refused: the reason stands in the row until the next press, `HEIRS` for who takes the keyboard over from a
control that went with its press. The row draws itself from those, says why there is nothing to show while one of its readings is not known, and ties its name, its button and
what it opens for a screen reader. `SystemParts`: the dot with its words, the list of facts, a piece of code, a quiet line.

A refused reading takes nothing of what a person has begun (`begun`: a form that is open, a right being chosen for, words in a search): the opened row stays as the last answer has
it, with the fields, the keyboard and the caret in them, and the refusal is said over it. The dot is grey all the same. A row where nothing is begun shows the refusal alone.

- Owns: nothing.
- Key exports: `SystemRow`, `SystemParts`.

## system-disk.js, disk-share.js, free-space.js, free-space-window.js

`SystemDisk`: how much of the models' disk is free, and what the rest of it holds. `DiskShare` is that split in four parts — the files the assemblies need, those none needs,
what is no model, what is free —, drawn as the row's bar, the opened row's legend and the window's bar. `SystemDisk.unknown` is the one place that asks whether the controller
could tell whose the files are: a list whose owners are not known names no file as one that may go, and the row offers no window.

`FreeSpace` (no screen) reads `GET /api/models/unused` as models — a name and an author, whatever variants and files of it are here — in three groups: no assembly, an assembly
of another variant, needed. A file stands in exactly one of them, so the groups add up to the files. `DiskOwners` says who needs a model by the board's picture: so many
assemblies on such machines, or the model of another name whose draft or projector it is.

`FreeSpaceWindow`: the list with its search and its two orders, what is ticked and how much room that gives, the question, and what came of it where something stayed. The
third group is closed until it is opened or something is looked for, and holds no boxes. What goes is asked and sent by `ModelDeletion` (model-deletion.js), the one door of
the caravan's deletions.

A tick is of the files a model had at the press, each with its size (`FreeTicks`), for the list moves while the window stands: a variant is downloaded, a folder grows. A file
that came later was never ticked: the model's box is half ticked, as a group's is, and one more press takes everything there is by then. A file or a folder that is another by
now, that went, or that an assembly has come to need is ticked no more, and its tick never comes back by itself. What is counted, asked about and sent is what is ticked. What the
question named and the page has since seen change is not deleted by the answer: it is asked about again (`ModelDeletion.ANOTHER`).
While a reading of the page is refused the window keeps its list, its search and its ticks as the last answer has them (`SystemDisk.listed`) and says the refusal over them.

Closed while a deletion is under way, the window comes back with what there is to read: a file that stayed, a refusal, that no answer came, or the question again where the
list changed meanwhile and nothing went. What it says stands until its reader presses «OK» or closes it: after no answer the list is read once more then, and not before.
Opened while a deletion is under way, it says so. Of a double click it hears one press (`AliasWindow.single`): in a low window the
question's button stands where the list had «Delete…», and a second press there would answer what nobody has read.

- Owns: `FreeSpaceWindow` — what is ticked, looked for and opened while the window stands.
- Key exports: `SystemDisk`; `DiskShare`; `FreeSpace`, `FreeTicks`, `DiskOwners`; `FreeSpaceWindow`.
- Pinned by `scripts/test_js_system_disk.py` and `scripts/test_js_free_space.py`.

## system-driver.js and driver-progress.js

`SystemDriver`: the NVIDIA driver of every machine with a card (`GET /api/gpu-driver/machines`), each asked by its own id. The row's line speaks of the machine that needs a person
most; opened, it shows that one or the one a person chose: what runs, what may be installed and of which series, an install as it goes, the two switches. The page asks for a look
at every beat, so a machine that was rebooted says what came of it by itself. The controller keeps a look for two minutes, and the machine, which takes about a second over it, is
asked no more often. Nothing waits for a look, one that is on its way is not asked for again, and none is asked for while an install is followed. What a press installs is exactly
the version that was offered. The version that waits for a reboot is said apart from the one that runs. The system's own wish for a reboot is said in words and moves no dot.

What a reboot does to the cards stands in a fact of its own, «If rebooted»: the kernel the loader is set to start, whose signature its module of the driver has, and what Secure
Boot will do with it. It is drawn only where the scout read the loader's choice (`nextBoot.loader`, GRUB): the newest kernel on the disk is not always the one that starts. The
words of a kernel that comes up without the driver are `DriverWarning` (driver-warning.js), one class for this row and for the machine's card on the board.

`DriverProgress` (no screen) follows an install until it ends. A question the machine did not answer does not end the following: the page keeps what it heard last, says that the
machine does not answer, and asks again, each time a little later. Another machine at that address (`driverOtherMachine`, #771) is an end: it knows nothing of the install.

- Owns: `SystemDriver` — the looks, the machine and the offer chosen, the installs asked for here; `DriverProgress` — the installs under way.
- Key exports: `SystemDriver`; `DriverProgress`; `DriverWarning`.
- Pinned by `scripts/test_js_system_driver.py`.

## system-caravan.js and system-scouts.js

`SystemCaravan`: the controller, the agents' proxy and the data folder. It took what the tabs «Controller» and «Diagnostics» said, but for the disk; what to do about a
part that does not work stands beside it. The single-server mode of before is said only while it is on, with the button that repairs its service.

`SystemScouts`: the machines as the controller hears them, how long a silent one has been silent, which scouts are older than the release the controller carries
(`ScoutRelease.offer`), and the one token the scouts are known by. The token is asked for by a press and put out of sight by the next.

- Owns: `SystemScouts` — the token while it is shown.
- Key exports: `SystemCaravan`; `SystemScouts`.
- Pinned by `scripts/test_js_system_caravan.py` and `scripts/test_js_system_scouts.py`.

## unread-settings.js

`UnreadSettings` (no screen): the files of the settings the controller has not read, each in words that name the file, the cause and the way out. The pages that meet such a refusal
send a person to `/system`, so its rows «Caravan» and «Settings file» are red and say it. «Scouts» and «Card driver» do not say that there are no machines then: the machines are
in the main file, and the row names it (`machines`). Two answers name the files: `ownersUnknown` of `GET /api/models/unused` the main one,
`unreadLists` of `GET /api/topology` the three of the board's lists (`UnreadLists`: the controller reads those again by itself, and their words ask for no restart). The page takes
them from the last answer of each (`SystemPage.unreadSettings`): a question that was refused makes nothing red, and nothing green that was red. `saves(secrets)` — whether the
controller would give the settings as a file: with one of them unread it gives none, and the file of the keys counts only for one that holds the keys. While it would not, the row
«Settings file» has no «Save», says nothing of what the file would hold, and its button inside is shut with the reason on it; loading a file stays, for it is the way out.

- Owns: nothing.
- Key exports: `UnreadSettings`.
- Pinned by `scripts/test_js_system_caravan.py`, `scripts/test_js_system_settings_file.py`, `scripts/test_js_system_scouts.py` and `scripts/test_js_system_driver.py`.

## system-people.js, account-rules.js, password-window.js

`SystemPeople`: who may open the caravan, and where each of them is signed in. A sign-in says its device, its address, when it was made and last used, and which one is this very
browser. The ones nobody came by for a week stand apart, with one button for them all; how long is old and what a device is called, the controller says (`old`, `device` of
`GET /api/auth/overview`). Before an account goes, the question says that its sign-ins close at once. A person changes neither the role of their own account nor deletes it.

`AccountRules` says what the controller asks of a name and a password before anything is sent, in the page's language. `PasswordWindow` is the window of a new password: a field of
dots with a button that shows them, and what is wrong under it. Shut while the change is on its way, it comes back with a refusal: nothing else says that the password is the old one.

- Owns: `SystemPeople` — the form that adds a person, while it is open.
- Key exports: `SystemPeople`; `AccountRules`; `PasswordWindow`.
- Pinned by `scripts/test_js_system_people.py`.

## system-agents.js and agent-*.js

`SystemAgents`: the programs that work with the caravan by a token of their own (`GET /api/auth/agents`): until when each token holds, a switch for each right, and the journal of
what the agent did, what it was refused and what a person changed of it. Every change goes with the `revision` of the account as it was shown: of a switch, the one that is drawn; of
an open choice, a token's window or a question, the one it was opened over, whatever was read since. Where the account was changed elsewhere the page says so and sends nothing by
itself: an open choice begins anew from the rights of now, the token's window says what stands by then, and the next press is about that. What the page itself changed while a choice
stood open is no such change. One change of an account at a time: what would make another waits, barred, for the answer. The agent that stands open stays so whatever comes into the
list. One deleted elsewhere closes with what was being chosen for it: a right is never given to the agent that stands open in its place.

- `AgentRights` (agent-rights.js, no screen): the rights in words and in groups. Which rights there are and what limits each is the controller's own table (`actions[].fields`), so
  a right it names and this page has no word for still has its switch, under its ID. A switch makes a whole new list of records, and every other right stays in it as it was.
  `named` is a right as who gives it reads it: two of them open the text of an adapter to an agent, whole, and their names say so (`READS`; the test holds them equal to the
  controller's two). `words` is the short form, which the journal tells an agent's own action by.
- `AgentPlaces` (agent-places.js, no screen): what a right is limited to, by its names — machines, their cards, groups of parameters, engines, stores, models, assemblies. A thing
  the caravan has no more keeps its ID and is said to be gone. While the main file of the settings does not read, the controller has no machine and no assembly to name: then
  each thing stands by its ID alone, and an open choice says that its list was not read (#768). So it is with what the lists
  have not while `GET /api/models/unused`, which says whether that file reads, is not answered.
- `AgentPicker` (agent-picker.js): the choice of those, a press each, saved in one go; models and assemblies have a search. The target of a right to start a kept assembly comes from
  the controller as it is (`resources.assemblies`): which cards an assembly lands on is worked out there, and nowhere else. An assembly with no model, or whose cards the controller
  cannot name, is shown and cannot be chosen, with the reason. The names are as they were read last: models read after the form was opened are in it with the next
  drawing, and until they are read the form says why, and not that nothing was found. A refusal since takes nothing out of the form: it is said beside the list.
- `AgentJournal` (agent-journal.js, no screen): the events of `GET /api/auth/agent-audit` as lines. A change of rights says what was given and what was taken; the same event over
  again is one line with its number; a refusal is a cause in words, and where a right was missing it has the button that gives exactly that right.
- `AgentTokenWindow` (agent-token-window.js): for how long a token is given — a year unless said otherwise — and the token itself, once. Shut while the token is being made, it comes
  back with it: the token of before has stopped by then. It has steps too, and hears one press of a double click.

- Owns: `SystemAgents` — which agent is shown, the choice that is open, the journal that was read; `AgentPicker` — what is chosen until it is saved; `AgentTokenWindow` — the token
  while its window stands.
- Key exports: `SystemAgents`; `AgentRights`; `AgentPlaces`; `AgentPicker`; `AgentJournal`; `AgentTokenWindow`.
- Pinned by `scripts/test_js_system_agents.py`.

## system-settings-file.js, settings-file.js, settings-load.js

`SystemSettingsFile`: everything the caravan is set to in one file, and back from it. The row reads the file (`GET /api/settings/export`) when it is opened and at every beat
while it stands open, so what goes into it is counted from the file itself, as it is now, before it is saved; a switch adds the credentials, with a passphrase or without. A file
chosen for loading is first asked of the controller with `dryRun`, and the row says section by section what will be replaced; nothing is written before the press that names how
many. After a refusal the page reads everything anew. Only an administrator reads the file (403 for anybody else, with the keys in it or without): who may only look has both
buttons shut, with the reason on them.

`SettingsFile` (no screen): a bundle goes in, lines in words come out. A section the page has no word for is said by its name.

`SettingsLoad` (settings-load.js): two warnings the controller gives of a load, said before the press and, the first of them, after it (#769). A file that lacks a group the
caravan does not read — its main settings, the clients, the pools, the keys — does not end the refusals of that group: `stillUnread` names each of them, and after such a load
that is said instead of "loaded", which reads as "over". A secret the file has a placeholder for and the caravan no value of is empty after the load (`emptied`): each is named.

- Owns: `SystemSettingsFile` — the file that was chosen and what the controller said of it.
- Key exports: `SystemSettingsFile`; `SettingsFile`; `SettingsLoad`.
- Pinned by `scripts/test_js_system_settings_file.py`.

## system-reading.js, system-ages.js, system-sizes.js

`Reading`: one thing the page asks, and how that went. `SystemAges`: how long ago, in whole words of the language. `SystemSizes`: a size in whole gigabytes, a tenth under ten,
never a naught for a file that is there. No screen and no state between two calls, but for what a `Reading` holds of its own question.

A moment the controller gave is counted by the controller's clock (`BOARD_CLOCK`, board-clock.js), as on the board: how long a machine is silent, whether a sign-in is open now,
how long an install goes, until when a new token holds. The computer the page is looked at from may be minutes off.

- Key exports: `Reading`; `SystemAges`; `SystemSizes`.

**Launch form**

## form.js

The launch-config form: renders field groups from the constants definitions, model comboboxes
(`makeModelCombobox` + `mc*` helpers), model insight with family
recommendations. `readConfigForm(pfx)` reads the DOM back into a config
object — the read path of the cell editor (`tr-`). The prefix stays a parameter, so tests drive the
same code with any prefix; the classic form's Gemma modes, raw view and static fields went in 6.9.
A model combobox hides its `<select>` and follows it: whoever writes the select sends `change`, and the
button and the marked row say the new word (#750).

The file of a chat template (`CHAT_TEMPLATE_FILE`) is typed by hand: a path on the disk of the machine where the model runs, and the field says so (`chatTemplateNote`). It
offers no files. Its list and its hint named those of the controller's disk until issue #772, a machine does not have them, and the start died of the one that was picked.

`ModelChoices.items(pfx)` (1.3.638) is the list the model picker offers — the library's GGUF files, the safetensors folders and
the rows of every package's table of models (whisper's sizes, Moonshine's languages, NLLB's checkpoints) — each with its `window`
where the model states the one its weights were trained with; the picker draws it ("up to N"). A table is the `table` of its
runner's registry row (#437), read by one class, `ModelTable` (library-path.js; issue #440: each of the three had code of its own,
and Moonshine's was a copy of its languages, every one «on the disk»): a row each, `<name> · <label>`, standing for its library
folder, sized by the library's row of that folder and dimmed while the controller's library does not hold its folders whole
(`onDisk`). A runner that ignores the picker (`sharedPicker: "ignored"`: the voice clone) offers its table nowhere, and a folder a
table names is no safetensors row besides. A pick sets the runner and its field to the row's word (llama-edit.js
`wireModelRunnerFollow`), a saved field opens on its row's folder (`CellConfig.pickerModel`), and `ModelTable.choose` reads the field
as the runner does — a repository no row lists in the folder of the table's `unlistedVariant`, a directory of the operator's own as
it is —, held to the program's line by `contract/runner_lines.json`.

- Owns: no cross-module state (form state lives in the DOM).
- Key exports: `readConfigForm`, `renderFields`, `renderModelSelects`, `makeModelCombobox`, `modelsByPath`, `syncToggleLabel`, `ModelAlias`.
- `ModelAlias.of(path, artifact)` is the alias a model gets while the operator gives none — what its server answers
  with and, unless the operator names the model (`MODEL_NAME`), what the machine's entry lists it by: a GGUF file
  without `.gguf` and the part a split adds, a safetensors artifact and a folder of a package's table of models by its model folder
  (`medium-streaming-en/moonshine-ai/quantized_26_11_02` is `medium-streaming-en`, #440), a folder of HF's cache
  (`whisper/models--mobiuslabsgmbh--faster-whisper-large-v3-turbo`) by its repository's name (1.3.629: it was the whole
  cache folder's name), all in lower case. A saved alias is not rewritten when the form opens.
- A file only a library holds is offered like any other picker row, in its place among the files
  of this disk, marked `📚 <library>` (`model-in-library`).
- A word that only the repository's name has — the first folder of the path — is a chip on the name's line:
  `💻 Coder`, its tip the repository (`repoOnlyWords`, model-meta.js; 1.3.581). ISTA-DASLab's Coder repository names
  its package after the base model (`…-GSQ-RCO-IQ1_M-00001-of-00002.gguf`), and the word was in the grey folder
  line only (the owner, 2026-10-18: "I do not see the Coder model for Strata"). The Filter box has always found it:
  it searches the whole path. Only the words listed (`REPO_WORDS`) become chips, and only when the file's own name
  lacks them.
- A model pick writes more than `MODEL_FILE`: the runner follows the artifact (a listener of
  llama-edit.js), then `maybeAutofillModelHelpersPfx` writes `ALIAS`, the projector and the draft. A form opened on a saved cell writes
  none of them: it shows what the record says, an empty name as an empty field (issue #750).
  A split model is one choice, its first part: the later parts are not listed (`laterPart`, by model-copy.js
  `ModelCopy.part` — the rule /models reads too), and the row says
  the size of the WHOLE model and how many parts it has ("68 GB ×2"; a part the list did not find — "×1/3" — is
  said, since that model cannot start and must not look whole). The estimate reads the same size.
  The pickers offer a model's companions as the SERVER lists them (`ModelCompanions`: `compatibleMmprojs`,
  `compatibleDrafts` — its own quant folder, `default/`, the repository's other quant folders, then the drafts made
  for its architecture wherever the library keeps them); a model the
  server does not list keeps the one rule left, its own folder. A runner that names companions itself (its registry
  row's `ownCompanions`, filled by `Runner::complete` at a save: Strata's DeepSeek sets) keeps the files the cell names
  in those fields — of another repository, paired by no list — offered by their names, and no suggestion of the list is
  written over them (2026-11-03: the DSpark drafter of a DeepSeek cell was drawn as none). The values are written only after the pickers'
  options are drawn for THIS model (`drawModelPickers`), and the speculative type follows what the draft field
  HOLDS: a `<select>` drops a value it has no option for, and a type set from the wish alone left a cell asking
  llama.cpp for MTP layers its model does not have (gemma-4-12B Q5_K_M, 2026-10-17). The empty draft option says
  "No draft model" (`noDraftOption`), not the projector's "Text only".
  The same function runs on a form opening, and it ends with
  `renderCellPreviews` (llama-edit.js), after every write — so a command preview is never drawn
  from the values the pick replaces. It was: on the live board (v1.3.515) GR00T's "New command" named
  the alias of the model the list showed first until another field was edited.

## model-list.js

The models the cell editor offers (`state.models`), kept current on an open board.
`/api/state` brings them once, when the page opens, and the live beat reads only the
topology: until 2026-09-26 the caravan's shelf on a machine's card never showed a model
downloaded after the page opened. The topology carries the list's stamp (`modelsStamp`,
`ModelList` in `rust/crates/admin/src/models/model_list.rs`); `ModelListFollower.follow(stamp)` fetches
`/api/models/rows` when the page's stamp differs — once, however many beats ask while the rows
are on their way — and puts the rows and the reply's stamp on the page. Nothing is fetched while
the page has no state yet (the router page never loads `/api/state`) or when the topology has no
stamp. A failed fetch leaves the page's list as it was; the next beat asks again.
`refreshTopology()` awaits it before deciding the render, and the stamp is in the structure
fingerprint, so the new list rebuilds the cards.

- Owns: the fetch in flight.
- Key exports: `ModelListFollower`, `MODEL_LIST` (over `state.js`'s state and `api()`).

## memory.js

VRAM/RAM estimation for the launch form: KV-cache size per cache type, batch buffers, total
runtime estimate, and fit checks. Sizing is done against **free** VRAM (`gpuFreeMiB` prefers
nvidia-smi's `memory.free`, falls back to total−used — `CardRoom.freeMiB`, placement.js; a card that says
neither gives nothing here), not total. Also resolves the compute target
(which GPUs, or CPU cores/RAM) for a form prefix. Pure functions over `state`/`topology`.

The rules the machine page reads too live in placement.js since 1.3.634, and stay importable from
here: `CardPin` (the card a one-card start lands on), `CardRoom` (what a card has free) and `FreeVramStart`
(what a Strata start takes; `FreeVramStart.of` gives a `FreeVramEvery` for a plan of `everyCard`, Strata's DeepSeek engine on
every card), `FreeRamStart` (the RAM a start takes whose launcher sizes it from the machine's free RAM: InferSSD's, by the registry's
`ramPlan`, issue #144), and the DEVICE reading (`PlacementPlan.devices`, which
`computeSelectedGpuIdx` calls). Since 1.3.635 the KV cache, the compute buffers and the reading of a cell's
fields are cell-plan.js's (`KvCache`, `BatchBuffers`, `CellFields`): `estimateKvCacheGb`,
`estimateBatchBuffersGb`, `kvLayout`, `kvCells`, `cacheBytesPerElement` and the rest keep their names here and
read the form through `formFields(pfx)`, and the placement map's plan is `PlacementPlan.from` over that reading.
The machine page weighs a stopped cell by the same rules as the form, from its stored config, and a copy that drifted
would say "fits" on one page and "does not" in the cell's own window.

**One figure of what the cell takes** (2026-11-07). `cellModelOf(pfx)` is the form's cell as cell-plan.js `CellModel` weighs it —
the model and its projector, the speculative draft the start loads (`CellDraft`), the KV cache and the buffers under the form's
fields — and the estimate (`estimateRuntimeMemoryGb`), the placement map (`placementFacts`) and the line above the tabs
(`offloadSplit`) all read it, as the machine page reads `CellModel` of a stored config. The draft was in none of them: a 27B with
its 1.28 GB MTP head on a 31.8 GB card read "Model 16.4 GB + MMProj 0.87 GB = Files 17.2 GB | KV≈8.50 GB Batch≈1.63 GB |
Runtime ≈ 27.3 GB" (2026-10-27), and every "fits" built on that figure was short by the draft. Now the line says
"+ Draft 1.28 GB" between the projector and the files (`cell-remote-draft`, its `data-t-state` where its weights live), and a line
under it says what is not counted — its own KV cache, whose size llama.cpp's server decides (a context per slot or not,
`--ctx-size-draft`) and nothing here reads — and where its weights go when that is not the cards: in RAM for
`SPEC_DRAFT_N_GPU_LAYERS` 0, its experts in RAM for `CPU_MOE_DRAFT`, not known (and counted on the cards) for a number of layers
between or an MoE draft whose experts nobody weighed. A draft file the library has not is "Draft —" and in no sum: its size is said
not known, not drawn as 0. The draft file is the form's word on what is chosen (`modelChoiceOf`); a draft that is off — `SPEC_TYPE`
none, ngram-*, an embeddings cell, `draft-mtp` with no file (the model's own MTP head) — adds nothing.

The KV cache of a layer is `key_length × head_count_kv` per token (and the same for the value):
`attention.key_length` is the width of ONE head, and the estimate once used it alone — 0.08 GB
shown for a 70B at 4k where 0.66 GB is held. Without `key_length` in the header the width comes from
`embedding / head_count × head_count_kv`, and the two roads give one number.

**Layers of different kinds.** `kvLayout(ggufMeta)` adds the layers up by kind, as llama.cpp does
(`llama-hparams.cpp`, `llama-kv-cache-iswa.cpp`): the KV heads of each layer when the header lists them
(`headCountKvLayers`), the layers that attend through a window (`slidingWindowLayers`, `slidingWindow`)
with their own head width (`keyLengthSwa`, `valueLengthSwa`), and the last `sharedKvLayers` layers, which
keep no cache of their own. `kvCells(ctx, window, …)` gives the cells of the two caches: the whole-context
one has `ctx` cells (in slots of their own unless the cache is unified), the windowed one a window for each
slot and the physical batch on top, or the whole context where that is less, or where `--swa-full` asks;
both are rounded up to 256. An empty PARALLEL is 4 slots in one cache (`AUTO_SLOTS`, server.cpp). Cell :22007
(Gemma 4 12B, 180000 tokens, 3 slots, f16) was "277 GB" in the form, 264 GB of it cache, because the file keeps
its KV heads as a list of 48 (8 or 1) and its flags as another, and the form took the 16 query heads for every
layer; it is 5.6 GB with the cell's physical batch of 2048 (4.2 GB with the engine's own 512), and the whole estimate 19.3 GB
instead of 277.4. A header that lists no windowed layers (Gemma 2 and 3 keep theirs in the engine's code)
leaves every layer over the whole context: more than the engine takes, never less. A hybrid's recurrent layers
keep no cache at all (1.3.620): most hybrids give such a layer no KV heads, which the heads of each layer say;
the Qwen3-Next family names its attention layers instead — `attention.recurrent_layers` flags, else one layer
in `full_attention_interval`, 4 when the file names none (`RECURRENT_BY_INTERVAL`, as llama.cpp's
src/models/qwen3next.cpp, qwen35.cpp and qwen35moe.cpp read it). Qwen3-Coder-Next attends in 12 of its 48
layers: its 262144 tokens of q8_0 were 12.75 GB counted over all 48, and are 3.19 GB as llama.cpp keeps them.
The recurrent state those layers keep instead (some 2 MB a layer for each slot) is not counted.

**A running cell's own memory is free for it.** Changing a cell's settings is applied by a restart,
which gives its memory back before it asks again; `cellHolds(pfx)` reads what the edited cell holds
on each card (its slot's `gpuMem`, only while it runs or warms up) and `cellFreeMiB` adds it to the
card's free memory. The "Over VRAM" pill (`vramFitForPfx`), the placement map below and the line
above the tabs (`offloadSplit`) all use it; the estimate bar on the right reads the same `cellHolds` to
draw "this cell".

**Where the model lives** (`placement.js`, 1.3.616; the owner, 2026-10-24, after two cells died four
times each on "failed to allocate CUDA buffer": "fill the 5090, all or part of the 3090, keep something
in RAM"). Under the GPU tile of a llama.cpp cell a map: the model as one bar cut by the device each
part lands on, then a lane per card and one for RAM, each as long as its device — other processes
hatched, the weights, the KV cache, the buffers, the free rest. A lane's colour is its device's — the colour of that device's
share in the model's bar — so the weights on two cards are two colours, and each part says in words what it is and how much
(1.3.657, the owner: "if it fits, label it — the model or the KV cache"; `PlacementPanel.wordsHtml`): the stylesheet lays the
words on the part's one line and hides what wraps below it, so a narrow part says only what it is and a narrower one nothing —
the browser measures each word in its own language, no width is guessed (form.css; the model's bar wrote its words past 14%
of its width until then). A card's handle is the most of it the
model may take; it becomes the card's `--fit-target` margin, and the map follows the drag at once.
Under the lanes: where the KV cache lives (`--no-kv-offload`), the verdict in the house's colours
(fits, a part in RAM, does not fit, not known) and the flags the map writes. A "does not fit" is worded by which of its three
causes it is (issue #176, the owner: "the verdict says 'Fit by the handles', but there is no button"; `verdictHtml` picks
`placeOver` / `placeOverHeld` / `placeOverDraft`): a tensor split fits nothing and moves nothing to RAM, so its words name no
control; a plan held by its own fields names the button the panel draws beside these words; a plan the handles already fit has
filled the cards to their handles, and what stands past one is the draft — its words say so, give the figure the lane's red hatch
carries, and point at the handle on this very panel (`placeUpTo`) or at keeping the draft's layers in RAM. **A verdict never sends
the operator to a control the panel does not draw.** `PlacementPlan` places
the model as llama.cpp's fitting does (common/fit.cpp, b1141): every layer dealt by the cards' free
memory when that keeps each card within its handle, otherwise the cards filled from the LAST one back
and the first layers left over in RAM. An MoE model's experts go before whole layers (1.3.620,
`fittedExperts`): the rest of every layer and its cache stay on the cards, the cards before the ones
holding them take layers back whole from the first on, and RAM keeps the experts of the layers still
without theirs — or, when not even the rest of every layer fits, the first layers whole and every expert.
What the experts weigh comes from the file's tensor list (`rust/crates/admin/src/models/gguf_header.rs`, the tensors llama.cpp's
fitting moves; summed over a split model's parts); an MoE model whose header did not give it is drawn as
a dense one, whole layers in RAM. Qwen3-Coder-Next on the 3090 and the 5090: the map used to put about
five whole layers in RAM, the start held everything on the cards; now the map says so. llama.cpp fits only
what is not set: `FIT` off, `N_GPU_LAYERS` a number or "all", a `TENSOR_SPLIT` in a layer split, or
`N_CPU_MOE`/`CPU_MOE` stop it ("… already set by user, abort") and the cell loads as written. The map
then says which one holds it, draws the load as written (every layer for -ngl auto), and offers "Fit
by the handles"; a hand-set expert override it cannot count, and says so. A tensor split has no fitting
and nothing in RAM. RAM the machine has not reported is not known, and no shortage is claimed of it.
A speculative draft (cell-plan.js `CellDraft`, 2026-11-07) is no part of the fitting: llama-server loads the model first, fitted,
and the draft after it with its own `--gpu-layers-draft`. So its part on the cards comes on top of what the model takes, dealt by
the room each card has left then (`PlacementPlan.draftDealt`), and a card it overfills is over; its part in RAM is in RAM, and the
lanes name it ("draft 1.3 GB"). A model fitted up to its handles leaves the draft llama.cpp's margin, 1 GiB by default — short of a
1.28 GB MTP head, so the map says it does not fit until a handle leaves room, which the `--fit-target` it writes then keeps. A plan
the handles fit cannot be overfilled by the model at all — `limits` keep every card at or under its ceiling — so an "over" of a
fitted plan is the draft's, and its verdict says so (`placeOverDraft`) rather than offering a fitting the plan already has.
`offloadSplit` reads the panel's own plan: the map and the line above the tabs are one estimate. No map
for a CPU cell, another runner, or the row split. `mountPlacementMap(pfx, box)` draws it in any box —
the editor's (`refreshPlacementMap`) or the cell block's Memory tab (cell-settings.js) — by that one
rule; false, and the box emptied, for a cell that has none.

**What a cell will take of its machine's memory is the controller's answer, and every form with the pools asks for it** (1.3.574; the
owner, 2026-10-18: "for Strata I do not see the planned amount of RAM on the scale on the right"; issue #181, 2026-11-18: "the form
must tell how much llama.cpp will take from the machine's RAM"). The estimate bar draws two pools; the cell's cost lands on one of them
— VRAM for a GPU cell, RAM for a CPU one — and the other showed only what was in use. `refreshAsidePanels` asks the controller what a
cell of the config in the form promises (`POST /api/cell-ram-plan`, `CellRamPlan`: the runner's own `ram_reservation`, the figure a
start sends the scout), and with it the machine the form plans on (`formMachine(pfx)`: the cell form's `held.hostId`; "" where the form
names none) — what of the model stays off the cards, and what the machine will let the assembly hold, are that machine's answers. The
cell form names its cell too (`cellId`: the form's `held.cellId`, "" for a cell not made yet): the running copy of that cell is no
neighbour of its own plan, whatever setting the form has changed (issue #376: an edited window made another assembly, and the
controller, looking for the running copy by its assembly, weighed the cell against itself).

**The asking is not fenced by who has a promise.** It used to be: the registry row's `keepsRam` flag (Strata, Basalt, vLLM with
CPU_OFFLOAD_GB, InferSSD's expert cache) decided, and `llama.cpp` — the commonest cell there is, and one that has kept part of its model
in memory since #166 — was never asked of, so its form never said how much. Now every form with the bars asks, and the answer says:
a runner that promises nothing is answered with `ram: null` and is drawn exactly as before. That the row still says `keepsRam` is the
cell-stop line's business (whose RAM on a machine is this cell's), not the form's.

The asking is `RamPlanAsk` (ram-plan.js, one per form prefix: a moment after the last change, the config, the machine **and the cell** as one key,
an answer for a config the form has left dropped, a failed request not repeated) and the answer a `RamPlan`; `renderAsideVramBar` draws it on the
RAM pool by the scout's rule — the promise may be no more than what is free **less the 2 GiB the scout leaves the system**
(`rules::PromiseRoom::HEADROOM_MIB`, sent as `headroomMiB`), so "✗ won't fit" is exactly where the scout would refuse. A cell that runs already
holds it, in the used figure, and nothing is added.

**Under the promise stands the ceiling its machine will hold it to** (issue #183 step 3): `ceiling: {highMiB, maxMiB, totalMiB, raised,
needMiB, reserveMiB, measured}` of the answer, `rules::ScopeCeiling` — the same rule the scout of that machine sizes the scope of a
running assembly by (`MemoryScope::limits`, `MemoryHigh`), so the form cannot promise a ceiling the machine will not give — with one
honest gap open since scout 2.52 (issue #203 step A1): the scout of a crowded machine now stops a *lifted* ceiling at the machine's own
bound (its memory, less what stood resident in it, less its other cells' promises, less a named 2 GiB), while the form still sizes by
the machine alone. On such a machine a lifted scope may come out under the number shown here until the same issue hands the bound to the
form too (steps A2/A3).
`RamPlan.ceilingWords()` says it as one line under the pool — «предел памяти 44.8 GB» — and its tip says how it was made: the need and
the room above it where the need lifted the ceiling, the share of the machine where it did not. No ceiling is drawn where the answer says
none: no machine named, a machine that never reported its memory, or no promise to size by. The figure is the scope's soft ceiling, the
one that squeezes a working assembly — the Basalt cell of #183 held 42.4 GiB under a 42.3 GiB ceiling and answered twenty times slower
for an evening, its form silent about the ceiling existing. The hard one (`maxMiB`) travels with the answer and is not drawn here: a cell
that reaches it stops growing, and the board's memory badge of a running cell is where either one is read as held.

**A promise is only the weights, and the form says the whole of what the cell will hold** (issue #189, the same Basalt cell a year on):
`need: {weightsMiB, kvMiB, buffersMiB, draftMiB, totalMiB}` of the answer, `rules::MemoryNeed` — the cache of the window the cell asks
for, `llama.cpp`'s buffers of its batches, a draft of its own, the same figures the estimate's chips are drawn from
(`contract/llama_memory.json` holds the two copies to one table). `RamPlan.holdsWords()` draws them as a line of its own, brighter than
the plan's, **only where the sum is bigger than the promise** — where there is nothing to add to the figure above it, the line is absent
rather than a repeat of it — and its tip names the parts, «веса 46.0 GB, кэш 10.0 GB, буферы 1.69 GB, черновик нет». A part the
controller could not weigh is named «не известно» and never a nought: a cache drawn as nothing is exactly the ceiling that squeezed this
cell. The ceiling's tip says which figure it was sized from, since the room above differs — a GiB over a sum of weighed parts, two over
a promise that may still be missing whole parts — and the scout sizes `MemoryHigh` by the same sum, so the line, the ceiling and the
scope of the running cell are one reading of one answer.

`llama.cpp`'s promise, now that the form asks for it, is what the START has carried since #166: the part of the model its plan leaves
off the cards (`LlamaRam`) — the layers `N_GPU_LAYERS` does not place, the experts `--cpu-moe` and `--n-cpu-moe` keep on the host, and
whatever the cards it sees cannot hold. Its own piece of the machine's RAM stays what it was: a cell that maps its model onto a card has
none, since those pages are the kernel's to reclaim (#138) — the promise is what counts, not the RSS.

Since #502 the promise weighs the model whole and leaves out what lies only on the disk. A model in parts is every part of it
(`ModelHeader::of_whole`: the parts found beside the first, as llama.cpp finds them, their sizes and their expert tensors summed) —
before, the rule weighed the first part alone, and a model of 20 + 12 GiB at `-ngl 0` promised 20. What llama.cpp reads from the disk
row by row and keeps out of memory is no part of it (`LazyTable`): the table of n-grams (`per_layer_token_embd`) of `qwen4exp`,
`deepseek41`, `gemma4` and `hy-v4-flash`, over 4 GiB (`--lazy-mode auto`, the server's default) or of any size where the start says
`--lazy-mode on`, and only where the start maps the model — `--load-mode` empty, `auto` or `mmap`, and a model not read over the network
(`LlamaArgs::load_mode_of`, the word the start line carries). The word of `--lazy-mode` is the line's too (#503): the field `LAZY_MODE`
(the alias «Таблица n-грамм с диска»), then a word of the cell's own arguments after it, which leads; `off` keeps the table in memory and
in the promise. The second part of the GPU machine's Qwen4 is such a table,
10.7 GiB, and its cell held none of it in memory (2026-12-06). A running cell says beside its `readBytes` what it maps of each of its
model files and how much of that is in memory (`mappedFiles`, scout 2.74: `[{path, mappedBytes, residentBytes}]`, a file it does not
map is not in the list, null where nobody could look): the difference lives on the disk. Scouts 2.72 and 2.73 said one sum for the whole
cell, which the controller no longer keeps (#516); the page reads neither yet.

**How many of the experts lie on the disk (#661): the source of the figure is the engine's, and only one engine has it.** The page says a
share of a build's experts that are read from the disk only where its engine says that figure itself, and each engine has its own source.
Basalt (scout 2.76) says how many cells its experts map has and how many of them lie in the model file (`expertCells`: `{total, onDisk}`
in the cell's row of `/api/topology`, from `experts_map.tier` of the engine, code 3 is the file; one cell is one sampled expert, so it is a
sample's share, and it moves with the length of the request: it is «now», never a fact of the build). llama.cpp has only `mappedFiles`, the
measure by file (above): it does not tell the experts inside one file from the rest, so it gives no share. Strata and InferSSD say no
such figure yet (the live answers of the two were not read); vLLM has no disk side to show. **No bar is drawn for the engines together**:
the bar of the other lane, the SSD cache, stays what it is, the size of the file, and is no share. The words of a build whose package keeps
a RAM budget of experts (the role `experts-in-ram-gib`, `fit.fileSide` of `CellFit.facts`) are the package's, not the engine's name: the
RAM piece (`free-words.js`) says the experts that do not fit in RAM are read from the file (`machineNoteExpertsFile`), and then, of a cell that runs, either
how many of the sampled experts lie on the disk now (`machineNoteExpertsOnDisk`) or that the share is not measured (`machineNoteExpertsUnmeasured`): a
figure that is no count, or none, reads «not measured», never 0 — the nought is said only as the engine said it, «0 of 640», which means
the map was read and none lay there. A build without that role (Strata's) keeps the words «all its weights»
(`machineNoteAllRam`). A next engine with a source for the figure takes the same path: its scout says the pair, the controller keeps it as
`expertCells`, and its package keeps the role.

The GPU tile also offers, under the card chips and **only while two cards or more are actually
picked**, how the model is divided between them (`split-mode.js`). With one card there is nothing
to divide, so the row is absent rather than inert. Choosing a mode that cuts equal parts without a
split ("Tensor + KV") also writes `TENSOR_SPLIT` from the cards' sizes (`24,32` for a 3090 and a
5090), and the next mode takes it back — a split the operator typed is theirs and is left alone.
Under the tile three lines say what the chosen mode does, what it gives and what it costs, with the
fleet's own measurements; a fold beside them sets all three modes side by side (`SplitMode.details`).

**An engine that takes a share of each card, on a machine with several cards** (`CardShare`, issue #417; vLLM's, and any engine whose
registry row says `vramPlan.share`). The class reads the build by role (`AliasRoles`, #650): a build on fields in the fields its row names
for each role (`roleFields`), a build on values in the role words laid on it — `gpu-memory` (vLLM's `GPU_MEMORY_UTILIZATION`, else the row's
own share), `tensor-parallel` (`TENSOR_PARALLEL`), `cpu-offload` (`CPU_OFFLOAD_GB`), `context` (`MAX_MODEL_LEN`) and `kv-cache`
(`KV_CACHE_DTYPE`); a role the build does not hold is absent — one card, nothing in RAM, the row's share.
vLLM, its fields named here, has no chips: `TENSOR_PARALLEL` says how many
cards it takes — the first N, numbered from 0 — and with 1 it takes the one the ENV's `CUDA_VISIBLE_DEVICES`
pins, else card 0 (the server's rule, `rust/crates/admin/src/domain/runner/mod.rs` `vram_reservation`). Each card is asked `GPU_MEMORY_UTILIZATION`
(0.9) × its memory; under tensor parallel every card takes what the SMALLEST asks, because the workers size one
KV cache (measured: 22.8 and 23.2 GB held on a 24.6 and a 32.6 GB card). The tile, the estimate bar (only those
cards, by the exact rule) and `computeFitRuntimeGb` read it; the form drew util × EVERY card for any value, so a
25.7 GB checkpoint on the default of 1 showed "50.3 of 55.8 GB" for a start that cannot hold its weights on one 24 GB
card. `CardShare.from(row, config, gpus, weightsGb, model, number)` is that rule over a stored config (the machine page, 1.3.634; `number`
the engine ID the build is kept on, "" for its engine's first);
`of(pfx)` reads the form's fields into it; both answer null for a row that says no share. When the picker names a checkpoint, its size is
cut over the cards and held against what a card may give less 1 GB for activations and graphs: if it does not fit, a line under the bar
says so (`shareWeightsOver`, naming the engine and its field of cards; `shareWeightsOverCard` where the row carries no such field; the KV
line `shareKvOver` names the fields of the window, the share and the cache only where the row carries all three, and the cache's 8-bit
value the alias holding `kv-cache` lists on the build's engine ID — vLLM's `fp8`, another engine's `fp8_e5m2` (`CardShare.eightBitOf`, #651
step 5.4c: the role is the one link of a field and an alias, and the page reads no meaning of the dictionary); else `shareKvOverBare`: a
list without one, such as `f16`, `q8_0`, a value of free text, or aliases not read yet get no value the engine may refuse). A
hand-typed repo id has no size here, so nothing is claimed. A `TENSOR_PARALLEL` larger than the machine's cards, and
a pin read under tensor parallel (vLLM sees only the pinned card then), are not checked — vLLM refuses those by
itself.

**An engine with no figure of its own: what its model weighs in the library** (`computeFitRuntimeGb`, `ServedModel`, issue #418). An
engine whose row gives the bar no figure — no fixed plan, not llama.cpp's sum, no share, no free VRAM to take — is weighed by the model
its cell serves, as the library holds it. Its row's model field names that model (`modelField`): a word of its package's table of models
(`table`, #437: whisper's size, moonshine's language, NLLB's repository) names the folder the table's rule gives it (`ModelTable.choose`,
#440) — the table's `default` for an empty field, a repository no row lists in the folder of the table's `unlistedVariant` (NLLB's), a
directory of the operator's own as it is; any other field names the file or the folder by its place among the models. One rule for every engine, and no id in it: an engine
added by link and its file are weighed as transcribe.cpp and its GGUF, and `CardShare` reads a share engine's weights by the same
`ServedModel.of`. What the library does not hold, or holds with no size, and an engine that names none of it — a command of the
operator's own, an engine of its own models (`sharedPicker: "ignored"`, whose hidden picker holds no model of its) — is not known:
`computeFitRuntimeGb` answers null, and `renderAsideVramBar` says so above the pools (`estimateUnknown`,
`data-t="cell-remote-estimate-unknown"`), where a 0 drew a cell that takes nothing. A Qwen4 build of Strata (#547) is not known
either until the controller says it: its card is Strata's table figure for its window and its Loop. The bar reads it from the answer
the form's RAM plan comes in (`vram` of `POST /api/cell-ram-plan`, #555; `CardReserve`, ram-plan.js) and draws `reserveMiB` on card
`device` alone, exactly, with `who` and `why` under the bar (#565); a running cell is drawn by what it holds, without those words.
While there is no answer, where `vram` is null or names a card the form does not hold, the bar says so in the build's own words
(`estimateBuildAtStart`, the `unknown` option of `renderAsideVramBar`) beside the RAM the controller promised; the free-VRAM rule of
the packs would draw another model's figure. The page's own figures are gone — whisper's table of
sizes and moonshine's 250 MB (`whisperModelGb`, `moonshineModelGb`), which stood for models the library may not hold at all; a
moonshine language has no row of a folder in the library (the list of folders holds no folder of a table of listed files,
docs/backend-admin.md), so its estimate is not known. The measure of the assembly's last run would come first; the controller says none (#415 was closed so).

A server that runs on ONE card (`oneCard` in the registry: Strata, GR00T, the five voice runners, whisper and seamless) has no card
chips of llama.cpp's kind. On a machine with two cards or more it gets one chip a card under the tile
(`data-t="cell-remote-card"`), and the one lit is the card the cell is pinned to. The chip writes
`CUDA_VISIBLE_DEVICES=<n>` into the ENV box — the box these runners do not show — through `CardPin`, the one place
that reads and writes the pin (`FreeVramStart.device` and the tile read it from there too). `CardPin.write` keeps the
operator's other rows and drops the old pin; a row without `=` that is not a comment is dropped. The estimate bar
then measures the model against THAT card's memory, as the scout will when it checks the start. `machineGpuLabel`
names the machine's cards for the form's title ("RTX 3090 + RTX 5090", "2 × RTX 3090").

- Owns: `_computeGpuDdOpen` (the multi-GPU dropdown's open state across re-renders).
- Key exports: `cellModelOf`, `estimateKvCacheGb`, `estimateRuntimeMemoryGb`, `gpuFreeMiB`, `cellHolds`, `cellFreeMiB`, `computeSelectedGpus`, `CardShare`, `ServedModel`, `computeFitRuntimeGb`, `vramFit`, `ramFit`, `applyComputeTarget`, `refreshComputeTarget`, `refreshPlacementMap`, `mountPlacementMap`, `CardPin`, `machineGpuLabel`.

## cell-plan.js

What a llama.cpp cell takes, out of its fields and its model's header (1.3.635): the KV cache as llama.cpp keeps it
(`KvCache`: the header's layout of full and windowed layers, the recurrent layers that keep none, the cells of each
cache by context, slots and batch, the bytes of each cache type), the compute buffers (`BatchBuffers`) and the model's
weight (`CellModel`: its file and its projector, its layers, its experts and what they weigh). The fields come through a
reader, `CellFields` — `text` as a field holds it (a box as "1"/"0"), `value` with the controller's default behind an
empty one, `checked` for a box — which the form builds over its inputs (memory.js `formFields`) and the machine page's
machine page over a cell's stored config (`CellFields.ofConfig`: a box by what it says, unsaid on for the optional toggles that
are on unless turned off — form.js `toggleChecked` is its face). One rule for both: the owner asked for "the
exact size, and in colour where the model is and where the cache", and the cell window already counted them; two copies
would drift as the form's and the server's once did. Pinned by `scripts/test_js_cell_plan.py`, and the agreement of the two
readers on one cell by `scripts/test_js_memory.py`.

The speculative draft (`CellDraft`, 2026-11-07): whether a start loads a draft file is the builder's rule
(`rust/crates/admin/src/config/args/switches.rs`), and `CellDraft.start` is its copy, held to one table with it
(`contract/draft_load.json`, run through the builder by `rust/crates/admin/tests/contract.rs`): a file is loaded when the cell
computes no embeddings, its `SPEC_TYPE` is no ngram-*, it names a file, and the type — `SPEC_TYPE`, or the file's own when it says
none (`DraftFile.launchType`) — is not "none". The cell's own fields, with no controller default behind them. Where its weights
live (`place`) is `--gpu-layers-draft` and `--spec-draft-cpu-moe`; what cannot be said is said (`state` `unknown`, `why` the field)
and counted on the cards; a file the library has not weighs null, not 0 (`unsized`). Its own KV cache is not counted, and `said` is
the estimate's sentence that says so. `CellModel.of` takes the draft beside the model: `draftCardsGb` and `draftRamGb` for the
placement plan, `filesGb` and `totalGb` — the one whole the form's estimate and the machine page's verdicts read.

`CellDraft.start` says the rest of the builder's speculation on the same table (2026-11-07): its `--spec-type` (`spec`: a draft file
loaded, the model's own MTP head — `draft-mtp` with no file — or ngram-*; null with none), the depth of its draft (`nMax`, `nMin`;
the head's default depth `HEAD_MAX`, 2). Every place that tells speculation reads it: the switch of the cell form
is on while the start speculates (llama-edit.js, filling the form) and writes `OFF`, "none", when it is turned off —
the draft file stays in its field, so turned on again the cell drafts with the same file by its own type (remote-cells.js; the
switch writes the form through `CellForm.set`, which fires the same handler); the board's ⚡ mtp chip lights while the
start drafts (`CellDraft.drafts`, over the type and the file the cell started with); the board's command preview says the
builder's flags (topology-nodes.js). The switch wrote an empty type for off until then, and a file named with no type is launched
by the file's own type: "off" still loaded the draft. The preview drew `--model-draft` for "none", and the chip lit for any draft
file named and for a model whose name says -mtp that runs no head. A switched-off draft is still the file the scout brings to the
machine with the cell's other files: llama-server does not load it.

- Owns: nothing mutable.
- Key exports: `CellFields`, `KvCache`, `BatchBuffers`, `CellDraft`, `CellModel`.

## card-fold.js

Which cards on the board fold into a line, and how a folded one opens. The two long
lanes — model cells and client agents — drew every card at full height: on 2026-09-23 the
controller had 24 cells of which 6 ran, and 14 client routes of which one had a fallback.
`CardFold` holds the operator's per-lane choice (`compact` or `full`, the lane-header switch
`board-density`), the cards pinned open, and the one rule for what is quiet enough to fold:
`cellQuiet` (running with nothing to report, or parked) and `agentQuiet` (has a route, not
stale, no incident). A card in motion or in trouble never folds quietly: a cell that FAILED (`cellFailed`: its
start ended in an error, or its process lives around a dead engine) folds into a RED line — the same thin line,
`failed` class and word, `--cell-accent` red, its switch still starts or stops — and its machine's page opens on the
reason, under the facts of its Power step (`CellDetails` `overview.notice`), with the Log tab below. The owner, 2026-10-17,
shown the big card of a cell that could not load its projector: "red, but thin, like the usual one — and the
description of the error when the window opens". A cell that crashed and runs or is out of reach keeps its full
card. A cell being STARTED — its model copied, loaded or warmed up — stays a line too (`cellFoldable` with
`progress`, 1.3.572; the owner, 2026-10-18: "when I start a cell, do not widen it by itself — only in the same thin
line, the same as the card says, without the name of the model"): the card tells it can say the start in the line
(`settle.progress`), and a thin strip stands under the line's name (`StartStrip`, start-strip.js). A start just
asked for (the switch locked and spinning) has no strip. A card the operator is setting
up stays open for the visit (`hold` — a client just added, by the prefix `agentKey(hostId)`; an
agent just given a port, by its key `agentKey(hostId, agentId)`): it is drawn as if pinned, the
first ▴ folds it, and nothing is stored (2026-10-08 — a new card folded the moment its first
port came, taking the fallback "+" with it). The lane switches hide over a lane with no cards
(`syncSwitches(doc, counts)`, counted by the board's paint). Automation
(`navigator.webdriver`) sees full cards by default. How a folded card opens is one table,
`CardFold.OPENS`: a cell opens as a window over the dimmed board on a click on its line
(since 2026-09-25, the operator's choice — no float, no pin), an agent floats. `FoldPeek` is
the pointer and keyboard side: an agent's full card floats over the lane after the pointer
rests 300 ms on its line (at once on keyboard focus), a click on the line or 📌 pins it, ▴
folds it back; a cell's line opens its window on a click (Enter, Space), and ✕, a click on the
dimmed board or Escape closes it, giving the keyboard back to the line. Inside the window the
same delegate switches its tabs, opens and shuts its ⋯ menu (Escape shuts the menu before the
window) and copies the address. A dialog over the window — a confirm (the window's Apply asks one),
the launch command, the cell editor, a talk window (`FoldPeek.LAYERS`) — takes its own Escape, and
the window under it stays (1.3.626: the window closed under it, and the launch command, which had no
Escape of its own, was left over the bare board). The tab chosen is kept per cell (`windowTab`, `chooseWindowTab`),
so a repaint while the window is open draws it on the same tab. Nothing floats or
opens while a cable is dragged. Delegated on the document once — the lanes are repainted
wholesale.

The machine's eye over its list of cells lives here too: `hidesIdle(hostId)` is a choice
per machine, and `cellIdle` the one rule for what it may hide — quiet and not running (parked,
or reserved with no model). What moves or is in trouble never hides — a failed cell's red line included —
for the reason it never folds quietly. `nodeServerCardHtml` leaves a hidden mark in place of a hidden cell (`data-cell-hidden`, the
cell's id, and `data-cell-hidden-by` — which rule hid it), and `drawTopologyCables`
puts that cell's cable away without reporting it lost; the eye (`CellEye`) says how many it hid.
A machine's chips (`CellFilter`, 2026-09-25) narrow its cells to one launcher — the caravan or an
engine — and `launcherOf(hostId)` / `setLauncher(hostId, launcher)` keep that choice per machine;
their marks say `launcher`, the eye's `idle`, and the eye counts only its own. `reveal(hostId,
launcher)` lets a new cell of `launcher` be seen as it comes: the «+» of an engine's model stands
over the chips, under any of them, and a chip that would hide the new cell gives way to that
engine's; «all» shows it already and stays.

- Owns: `CARD_FOLD` (densities, pinned set, `peekKey` so a float survives a repaint,
  `openKey` so an open window does, `windowTabs` so its chosen tab does — not stored, the
  machines whose eye is shut, each machine's chosen
  launcher); densities, pins, eyes and chips persisted in `localStorage` (`boardCardDensity`,
  `boardCardPinned`, `boardCellsHideIdle`, `boardCellsLauncher`)
  as a per-browser convenience — a cell's pin saved before the window came is ignored.
- Key exports: `CardFold` (`OPENS`, `density`, `toggleDensity`, `togglePin`, `hidesIdle`,
  `toggleHideIdle`, `launcherOf`, `setLauncher`, `reveal`, `opensInWindow`, `mode`, `syncSwitches`, `cellQuiet`, `cellFoldable`, `cellIdle`,
  `agentQuiet`, `windowTab`, `chooseWindowTab`), `FoldPeek` (`bind`, `openWindow`,
  `closeWindow`), `CARD_FOLD`.

## cell-memory.js

`CellMemory` — what a cell holds in the machine's memory, said as two badges, RAM and GPU, on its line and on its card (1.3.583; the owner,
2026-10-18: "for each model show two badges, how much it holds in RAM and how much on the GPU, as separate badges, even if one of them is not
occupied"). The card builds them once (`CellMemory.of({...}).html()`, topology-nodes.js) and hands the string to both the card's chips row and
`CellRow` (`chip`), so the two cannot disagree. A badge says one of four things, and each looks different: what the cell **holds** now (`held`,
solid: green for the GPU, blue for RAM), what it is **expected** to hold when it runs (`expected`, dashed, "≈"), that it holds **nothing**
(`none`, a measured zero, or a CPU cell's GPU: plain "0"), and that the caravan is **not told** (`unknown` for a running cell, `idle` for a
parked one with nothing to expect: a dash). A zero and a dash are never the same: "0" says the cell holds none, "—" says nobody measured.
Since #183 a running cell wears a third chip beside the two, `cell-mem-limit` (`⇈ 38.0G/46.0G`): what its own memory scope holds — its charge —
against the ceilings that scope was given. A squeeze of that kind is not a crash and not a slow model the caravan can blame: above the soft
ceiling the kernel takes the cell's pages back while it works, and the GPU machine's Basalt cell, 42.4 GiB under a 42.3 GiB ceiling, ran twenty to fifty
times slower for an evening while the board said nothing at all.

The RAM is the scout's (2.35: `ramBytes` on each cell of `llamaNodes`, the RSS of its processes; `EngineReport.size` cleans it into the host
record, `rust/crates/admin/src/topology/server/live.rs` carries it to the card): a scout older than 2.35 does not say it, and a running cell shows "RAM —". RSS counts memory-mapped
model files the process has touched — a CPU cell's weights are in it, and a file two cells map is in both — and the badge's tip says so. The GPU
is the controller's own sum of the compute apps by pid (`gpuMem`); a machine whose cards were not read (no NVIDIA driver, macOS) gives a running
cell "GPU —", not 0. A parked cell shows the estimate where the card knows one: the runner's own measured figure, else the model file's size (a
CPU cell's file is RAM, and its GPU is 0), else a dash. A Qwen4 build of Strata wears the figure of its start, as the controller says it, with
the controller's words in the tip, and a dash until it does — never its file's size (#574, `LaidRow`). A start that takes its card's free memory (a
Strata Flash-Next pack: `vramPlan.takesFree`) is expected to
hold what the machine page lays it at — its card's free room less its reserve (`CellFit` "free", machine-head.js) — and a dash where its
card or the card's room is not known; its files are no measure of it (it keeps its weights in RAM: an 87 GB pack read "GPU ≈87.2G" on a 32 GB
card, 2026-10-26). Which card the tip names is one rule, `CellMemory.freeWords`: its own card, or every card of the
machine for a runner the registry marks `everyCard` (Strata's DeepSeek engine) — the same rule the row's size line reads, so the
two cannot name the same fact differently (the owner, 2026-11-04: the row said «every card» while the tip still said «its card»).
The Video memory and RAM facts of its Power step read the same parts (`facts`, issue #676). An engine cell (Ollama, LM Studio) says what its engine reports: the card's share, and
the rest of the total in RAM; parked, both are dashes. A port with no model yet has no badges. Hooks `cell-ram` and `cell-gpu`
(`data-t-state`: held, expected, none, unknown, idle); styles `.mbadge-ram`, `.mbadge-ram-est`, `.mbadge-mem-zero`, `.mbadge-mem-unknown` in
modals.css, and fold.css greys a parked line's estimates. Pinned by `test_js_cell_memory.py`.

What a cell holds moves while it runs — a model can load after its server answers — and the board draws a card again only when its
structure changes, so the figures are written again on every tick (2026-11-07: a voice cell's badge said "GPU 0.3G", what its process
held in the first seconds of its start, for minutes while it held 2.4; only a tab opened later said so). The builder and the live patch
read the report through one door, `CellMemory.measured(server, node)` — the RSS, the cards the processes are on and what each holds
(`CellMemory.cards`: `gpuIndexes`, `gpuMem`), their sum and split, whether the machine's cards were read — and `syncTopologyLive`
(topology-render.js) makes `CellMemory.of({ live: CellMemory.holds(phase), ...measured })` and calls `patch` on the line and on the card or
the launch block. `patch` writes the two badges (class, state, tip, words) and the Power step's two facts (`facts`, by `StageParts.write`), each
only where it says otherwise: a tick that moves nothing writes nothing. Only
a process that holds memory now is written (running, warming, broken): a parked, failed or copying cell keeps the estimate it was drawn
with, which its phase redraws. A cell in an engine keeps its engine's figures — told when the engine loads the model (Ollama's `size` and
`size_vram`), and a load is in the fingerprint. Which cards a cell is on is drawn with the card: the device chip, and the list of cards in
its window, change at the next drawing, while the badge's sum and tip follow every report. `check_board_live_patch.py` keeps the reading of
`gpuMem` in cell-memory.js alone among the board's files; the patch over the real board is pinned by `test_js_cell_memory_live.py`
(drawn by the builder, ticked, compared with the builder's drawing of the next report).

The charge against the ceilings (#183). The scout (2.50: `memory` on each cell of `llamaNodes`, read from the cell's own cgroup) tells only
measured numbers — `chargeBytes`, `highBytes`, `maxBytes`, `highEvents`, `stallMicros` — and no verdict: what a squeeze is is decided once, in
`scopeOf`, and every place that shows it reads that one answer. `scopeOf` weighs the charge against the soft ceiling and, where the scope has
none, against the hard one; without a charge there is no weighing at all — a scout older than 2.50 and a cell that runs in no scope of its own
are `unknown`, drawn "⇈ —/—", never a silent absence and never a made-up figure. The chip's tip and the Power step's RAM fact say why in one sentence
of the machine's (`limitWhy`, #653): macOS gives a build no limit of its own; a scout before 2.50 does not say it, its version compared by
numbers (2.8 is before 2.50); of any other machine the limit is only not known. The ceilings are shown while there is still room (`room`): an
approach the operator can see before the slowdown, not only the trouble after it. Over the ceiling the chip is `squeezed` — amber and filled,
like the other chips that say «look here now» — and it is the squeeze that goes to the places where only a problem belongs: the warnings under the
facts of its Power step (`squeezeChip`), the machine's warning lines, one per squeezed cell with its name and figures
(`nodeMemorySqueezeHtml`, `node-memory-squeeze`, beside the driver warnings), and the row of «Running», which says the ceiling before the speed —
the speed is the symptom, the ceiling is what the operator can change (`MachineRack.doingOf` reads `CellMemory.squeezeWords`). The squeeze also
says in words what it means and what the operator can do (`squeezeMeans`, `squeezeFix`, glued by `squeezeLine` to the figures): the machine's
line carries the three together, and the chip's tip and the «Running» row's hover say the same two sentences — a person who sees the sign first
learns from it what it is, not from the manual (issue #204); the folded running line says it under the ⚠ (`warnHint` in card-rows.js). The Power
step has no fact of the charge: its RAM fact says what the cell holds out of the ceiling («23.4 of 44 GiB»), and whose the ceiling is, or that there
is none, in the words said after it (`scopeWords`, issue #676). Where the cell has no process yet to hold a charge there is no such fact and no
chip: nothing to squeeze. The counters — how
many times the charge crossed the ceiling, how long the kernel held the cell back — live in the chip's tip only: `highEvents` is a number that
only grows and says nothing read alone. A squeeze is not a phase, so the live patch writes the chip and the fact as it comes and goes while the
card stands; a report that stops telling the scope turns them back to the dash, so the room it was drawn with does not outlive the scope that
said it. Styles `.mbadge-mem-limit`, `.mbadge-mem-squeezed` in modals.css. Pinned by `test_js_cell_memory.py`, `test_js_topology_nodes.py`,
`test_js_machine_head.py`.

- Owns: nothing mutable.
- Key exports: `CellMemory`.

## cell-speed.js

`CellSpeed` — whether a cell's line is working, and which speed it shows (1.3.588; the owner, 2026-10-18, shown a Strata cell: the ring round the switch
pulsed with both video cards at 0 %, and the line said "211.3 t/s"). A cell is **working** while it answers a request: its scout says how many
(`requestsProcessing` — llama.cpp's own count, vLLM's `num_requests_running`, Strata's; `rust/crates/admin/src/topology/server.rs` carries it into the entry of every cell, `None`
when the scout does not say), and the switch of the line breathes (`.cell-row.busy`, fold.css) on a number above 0, even before there is a speed (a
request reads its prompt). The speed is another fact: the scout holds the last request's rate while the cell is idle, so a speed above 0 is no sign of
work. A held speed stays on the line, quiet (`.fr-tps.held`, the muted colour) and with `last` before it (`tpsLastLabel`; hovering it says
`tpsLastHelp`). A count that is not told — a scout older than the number, a server without it; text, a float or a negative is no count — leaves the line
unable to tell work from a held speed, so it claims no work: "not told" is neither 0 nor 1. The card builder (`nodeServerCardHtml`, topology-nodes.js)
and the live patch (`syncTopologyLive`, topology-render.js) both ask the class — the rule was written in each of them before — and `CellRow` only draws
what it is handed (`tps`, `held`, `tpsHint`, `busy`). The number is written by the board's `formatTps`, handed to `words()` (the class imports no
polling.js). A request shorter than the board's beat (1.5 s) and the scout's cache of the cell's metrics (about 2 s) can pass between two reads and never
show. The machine's token speed panel (`NodeTokenTelemetry.held()`, charts.js) asks the class too, so a machine says `last` exactly when no line breathes.
Pinned by `test_js_cell_speed.py` (the class), `test_js_topology_nodes.py` and `test_js_cell_speed_live.py` (the builder and the patch, both
from one table of cases, `scripts/cell_speed_cases.py`) and `test_cell_speed_css.py`; `check_board_live_patch.py` keeps the count read in cell-speed.js
alone.

A cell whose server keeps no metrics (1.3.658: the scout 2.41 heard 404 or 501 on its `/metrics`, `noMetrics`) is `unmeasured`: no speed and no count can
come, and the Power step's speed fact says so (`cwSpeedNoMetrics`) — with the words that a restart brings them (`cwSpeedNoMetricsNext`) when the controller
says the cell's next start has them (`metricsNext`, by the builder's own `metrics_on`). It said "no request measured yet" on Hermes while Hermes answered.

The same class names **the stage an answer is in** (issue #45, and since issue #182 the whole rack reads it from here): `CellSpeed.stageOf(server)` is prefill while
the server reads the prompt (`promptTps`), decode while it writes the answer (`genTps`), and nothing while neither figure moves — reading wins while both move,
since the prompt rate is the figure that moved last. The scout names both rates for every engine (llama.cpp's and Prism's gauges, vLLM's counters, Strata's
live speeds). `stage` is the same fact per cell, and `stageTps` is the rate of that stage: the reading rate while the cell reads, the writing rate while it
writes, 0 for a cell that does not run (a held rate is no rate of now, whichever rate it is). The blocks' drops were coloured by the stage before the line
under a row ever said it in words (`MachineMap.stageOf` delegates to this one; `data-stage`, cables.css).

## cell-output.js

`CellOutput` — the way a cell's requests come to it: the router output of its machine's model, of which the cell is a copy (the model's
`copies` in the machine's `entryModels`), read off one topology at a time and kept with it (`index`), its queue's name (`group`, the output's
`slotGroup`) and the copies standing in one queue (`cellsIn`). It lived in topology-activity.js until 2026-11-08; a module of its own so that a
machine's page reads it (`machineHeadOf`, topology-nodes.js, for the queue of a cell's model) without the activity module and all it imports.

## cell-call.js

`CellCall` — what a cell answers now, for the rack of its machine's page (Papyrus `caravan-machine-page-call`; the owner's pick of 2026-11-08:
the board's drops along the blocks of a cell that answers a request, and on its dot in the list beside the rack the ring of a cable's dot with the
line «1 request · 1 waiting · 42 t/s»). It answers while its server says a count above 0 — `CellSpeed`'s rule, the one the list's "what it is doing"
goes by; a count not told is no call. `requests` are its server's; `stage` and `tps` are `CellSpeed`'s (`stageOf`, `stageTps`) — the stage its answer is
in and the rate of that stage (issue #182: the line knew only the writing rate and stood silent, «в работе 1» with no figure, while the model read a
prompt its journal was counting); `unmeasured` is why no rate can come. `waiting` are the requests in the queue of its model (the queue is the
model's, the owner, 2026-10-26: every copy says the same number), `null` while the monitor has not said — not 0. `slots`, `batch`, `ubatch` are the
sizes it reads its prompts in, from its own `slotConfig` (`PARALLEL`, `BATCH_SIZE`, `UBATCH_SIZE`) — `CellCall.size` keeps a whole number above 0 and
calls the rest not said: `null`, which is neither 0 nor the engine's default. `CellCalls.of(servers, { agents,
pools, outputOf, now })` gives the cells that answer, each once, by cellId: the monitor's rows of requests read into the models' queues by
`ModelQueue.of`, a request put on a model by `ModelQueue.keyOf` (the rule Routing reads by, `PoolBoard.queueKey`), a cell's model by `outputOf`
(`CellOutput.of`). `machineHeadOf` (topology-nodes.js) reads them at every drawing and live patch of the page, and `MachineMap.callOf` hands each
cell's block the number of its requests, which the block says as `data-calls` (`Lane.calls`, ui-parts.js; written in place by
`MachineHeadLive.fill`). The numbers come with the board's beat (1.5 s) and the scout's cache of the cell's metrics (about 2 s), so a request
shorter than that can pass unseen, as on the cell's line. Pinned by `test_js_cell_call.py` and `test_js_machine_head.py`.

The row of such a cell in the list beside the rack (variant B of the same pick) wears the ring of a cable's dot that carries a request round its
dot (`.is-calling`, ui.css: cables.css `.flowing`'s 4 px, in the cell's colour) and has a line under it, «1 request · reading the prompt 8 t/s ·
×4 2048/512» (`CellCall.words`: `machineCallOne` / `machineCallMany` — "in work {n}" in Russian and Arabic, whose plurals one form would not fit —,
`machineCallWaiting` while someone waits, the stage signed with the rate of that stage (`cwPromptSpeed` / `cwGenSpeed`, the figure whole as the list's
column has it) and, while the cell reads, the sizes it reads in. A rate that cannot be had is said as its reason, not as silence: `cwSpeedNoMetrics`
when its server keeps no metrics, `cwSpeedNone` while no request has been measured — the same words the cell's own window says of the same absence
(`CellDetails.speedSub`). The sizes are a notation, so hovering the line spells them out (`CellCall.batchHint`: `cwRowSlots`, `cwRowBatch`), and they
ride the reading stage alone, since that is the stage they chop up. `RackLegend` draws the line for every row of a cell that
works (`call`: `{on, words, hint}`, `callAttrs`: `data-legend-call`, `data-t="machine-map-call"`) and shows it while the cell answers (`.ui-legend-call.is-on`), so
the live patch only flips the classes and the ring and the line come up over 600 ms and go down over 900 ms in place, the line keeping its last
words while it goes; the row says `data-t-state="calling"` meanwhile. The list's "what it is doing" is as before.

## rack-flow.js

`RackFlow` — the drops along the blocks of a cell that answers a request, on the rack of a machine's page (Papyrus `caravan-machine-page-call`,
variant A; the owner's pick of 2026-11-08 from the mockup). They are the board's own (`CableFlow`, cables.css `.cable-flow`), light on the block's
colour (`--ui-flow-ink`, ui.css), in a layer as large as the column of lanes (`.machine-rack-flow`, machine.css): a block whose cell answers says
how many requests (`data-calls`, cell-call.js), and a track runs along it for each, up to four, around its middle (`TRACKS`), from end to end of it.
A track that a drop on it would cross the block's figure with (`DROP`, the stroke of `.cable-flow`) runs up to the figure and on after it, each
run clear at its own ends; a run shorter than 16 px is not drawn. A cell split over a card and the RAM has drops on both. Its keys are its own
scope (`rack:<cell>|<lane>|<track>|<run>`), so its drawing ends no cable's drops; its tracks are shifted in the lap. `draw(lanes)` makes the layer
when it is missing (a drawing of the page writes the column anew) and writes it only when its drops change: a rack where nobody answers and
nothing goes down is left alone. It is drawn at every live patch of the page (`MachineHeadLive.patch`) and every second of the monitor
(`RackFlow.redraw`, called by `refreshTopologyActivityState` with the charts), so a block that stops answering has its drops go down where they
were. Under prefers-reduced-motion the drops stand, as on the cables. Pinned by `test_js_rack_flow.py`.

## model-copy.js: ModelLoad

`ModelLoad` — how far a loading cell has read its model, as its scout measures it (1.3.662, scout 2.43; the owner, 2026-10-26:
"at what speed it loads into memory — do it, I want it to work"). The scout says what the cell's processes have read
(`readBytes`: for each process the larger of rchar and read_bytes in /proc/<pid>/io, summed — a model read into memory counts
in the first, the pages of a mapped one, llama.cpp's default, only in the second), how fast over the run's last seconds
(`readBytesPerSec`) and what its files weigh (`modelBytes`, measured by its start). `ModelLoad.now(s)` is `{done, total, pct,
rate}` in the copy's own shape — done capped at the whole — or null while nothing is to be said: no reading told, or less than
`SHOWN` (1 %) of the model that does not move (a mapped model already in memory costs no read and loads in seconds).
`ModelLoad.words(s, phase)` is the label of a cell on its way (`label`: into VRAM, into RAM for a CPU cell — `ModelLoad.onProcessor`:
no layer on a card, or the registry row's `cpuOnly`, whatever the runner is called —, loading, starting with its log's note) and the figures in `ModelCopy.line`'s words. The card's status rows of a warming and a starting cell carry
them with `data-live-load` and a bar at the share (looping while there is none); `_liveLoad` (topology-render.js) patches the
words and the bar of the card and of the folded line between paints, for the phases `ModelLoad.ON_ITS_WAY`; the machine page's
chips and verdicts say them too (`comingWords`, `benchVerdict`). Pinned by `test_js_start_strip.py`, `test_js_topology_nodes.py`,
`test_js_cell_speed_live.py`, `test_js_machine_head.py`.

## library-path.js

`LibraryPath` — where a model of the library is shown in the caravan's own pages (1.3.660; the owner, 2026-10-26: "a link to the model in our
storage, and to our page on HF"). The library lays a download out as `<model>/<author>/<quant>/<file>`, as /hf names the folders; `links()` gives
the models page asked for the quant's folder (`/models?q=…/`, every file of it — a GGUF of several parts and a model that is a folder alike) and
/hf asked for the repository the first two folders name (`/hf?q=<author>/<model>`). A path not laid out so asks the models page for itself and
gives no /hf; a path of the machine's own disk, one that climbs out (`..`) and none give nothing. `LibraryPath.hfQuery` is the rule of the 🤗 on
the models page's branches too. The cell window draws the two under what is said of the model (`CellWindow.modelLinksHtml`), in this tab as
everything of the caravan (`check_same_tab_links.py`); the models page reads `?q=` when it opens. `cacheRepo(name)` reads a Hugging Face cache
folder's name back into the repository it holds (`models--facebook--nllb-200-distilled-600M` is `facebook/nllb-200-distilled-600M`; the server
read the ids out of the same names until a cache of before stopped counting, #436): the launch shelf's card and the list's size
hover name such a build by what it holds, not by the markup of its folder (issue #168). Pinned by `test_js_library_path.py`, `test_js_cell_window.py`, `test_js_topology_nodes.py`
and `test_js_models_page.py`.

- Owns: nothing mutable.
- Key exports: `CellSpeed`.

## model-sources.js

`ModelSources` — the repositories a model of the library answers by (issue #165; the owner, over a screenshot of the
machine page: «почему справа одно имя, а слева другое»). The library keeps a model as a folder and its builds under it, `<model>/<author>/<quant>/<file>`, so each file
names the repository of its own author (`LibraryPath.hfRepo`) — and one folder may hold builds of two authors: `Qwen3-Coder-Next-GGUF` kept
unsloth's `Q4_K_XL` beside Qwen's `Q4_K_M`, while a cell of a third. The page still had to write one repository under the model's name, and wrote
whichever running cell came first: the header of the build running from Qwen's file read «unsloth/…», its 🤗 opened unsloth's page, and
«Запущенные», naming each cell by its own file, said Qwen. One model, two sources, and the one word was a guess.

So the question is asked of the model's own files and answered three ways, the third said out loud: `of(paths)` gives the set — every file's
repository, repeats dropped, in the order their first build lies in the library; `named(repos)` is the same set named outright, for a model the
library does not list. `words(sources)` is what stands under the model's name: one repository whole; of several, how many they are and who
(`machineModelsSources`, a counting string, authors rather than whole ids — the small print has no room for more, and the hover, `full`, has);
and "" where the model names no repository at all, so there is no line rather than a guessed author. `hf(sources, name)` is what the 🤗 opens:
the repository where there is one; the model's name where there are several — the same question the models page's model branch asks /hf
(`LibraryPath.hfQuery(name)`), which lists every author's build instead of choosing one of them and calling it the model's; and "" where neither
is a name /hf can be asked by. `author(repo)` is the one part two builds of one model differ by, and `said(sources)` is the authors as the Model step of
the launch block says them (issue #747): their names, whole ids in the hover, or null where nobody is known. A build is the narrower question and has one
answer: the repository of its file, which is why the Model node names the build it shows (`MachineModels.shownLine`, `MachineBuild.shownRepo`)
and a saved assembly names the file it runs (`MachineModels.inspection`). Pinned by `test_js_model_sources.py` and, on the row and the header,
by `test_js_machine_models.py`.

- Owns: nothing mutable.
- Key exports: `ModelSources`.

## model-fits.js

`ModelFits` — the engine IDs a model is marked for, and their one rule for every page that shows them (issue #720; they replaced the engine
marks of #23 by engine name, which no page draws or sends any more). A mark is the owner's word «this model runs on such an engine ID»
(`manual`, ★) or the caravan's own «it got ready there» (`auto`, ✓, with its day), kept by the controller by the model's folder and the
engine ID's number (`rust/crates/admin/src/models/fits/mod.rs`, `GET`/`POST /api/model-fits`). A mark is a hint the build window sorts by,
never a refusal. A page hands in what it reads — the engine IDs (`engineIds` of `/api/engine-ids` or `/api/aliases`), the rows the engines'
names, icons and notes come from, its words (/hf keeps its own dictionary) and how it writes a day — and keeps no rule of its own:
`chipsHtml` is the folded row (/models' row, /hf's list row), `editHtml` the box that changes them (/models' foot, /hf's head, the
machine's Models list with `compact`: no engine's name and no ×, the owner's mockup «#final-machine-models»), `popHtml` the picker under
«＋ Engine ID», whose row draws its mark's sign only where its lit star does not say it already (`rowSignHtml`: a said mark's sign is
that star, and the mockup's row «E34 · PolyStrata ★» has one). A chip's hover says the engine, the ID and how the mark came, and under them the
note on the engine (`EngineNote`, #52): on /models and /hf an engine is shown by its chips alone. A mark of an ID with no engine, or of a number
the table does not name, draws nothing. The rows are the registry's, and after them the engines' catalogue's of an engine the registry has no row of
(`EngineNote.rows`, issue #760): an engine an agent put on a machine by its ID's own line has its name, its icon and its note there alone, and until
then these chips called it by its id with nothing under it. The name the owner gave an engine in the catalogue stands before its own words, here as
in the grid below. A build of no model file
(`LibraryPath.model()` of an empty `MODEL_FILE` is "") has no marks, and that is no fault.

`FitPicker` keeps which model's picker is open and the words typed into its search, so a drawing does not shut it. `FitHands` is a page's
hands on the box — «＋» opens or shuts the picker, a × or a row sends one word, a word typed filters the rows in place with the caret kept,
Escape shuts the picker; a refusal is said by `refused(words)`, the shared toast of `utils.js`, which /hf has not: it hands in a toast of
its own. On /models and /hf it reads the engines' catalogue too (`read`, `GET /api/engine-catalog`, beside the marks) and lays it on the page's
registry rows (`rows`). The page waits for the marks alone and is drawn again only by a catalogue that says something new, so a reading that changes
nothing leaves the hover under the mouse. A catalogue that does not come leaves what was read before, and the page says nothing of it. A machine's
page has the catalogue from its launch builder: what it says of the engines is in the board's structure fingerprint (`models`), since with an assembly
shown its answer writes the launch block alone. `ModelFitsReading` is a page's reading of the marks (`fits` null until an answer came: not known is
not «no marks») and its words on them; the controller's answer replaces the model's marks, so no second trip. `ModelFitsReading.PAGE` is the machine
page's one reading — its Models list, its build window and a saved build's settings read it, so a star pressed in one is the mark the others draw. Pinned by
`test_js_model_fits.py` and, on the pages, by `test_js_models_page.py`, `test_js_hf_page.py`, `test_js_hf_repo_view.py` and
`test_js_machine_models.py`.

- Owns: `ModelFitsReading.PAGE` (the machine page's marks); a page's `FitPicker`.
- Key exports: `ModelFits`, `FitPicker`, `FitHands`, `ModelFitsReading`.

## engine-id-grid.js / engine-tile.js / version-order.js

`EngineIdGrid` — the one grid of every engine ID a build can run by (issue #720, the owner's variant Б of 2026-12-19): the build window's
Engine step on a machine's page (`machine-build.js` through build-id-grid.js `BuildIdGrid`, box `build`) and the «Engine ID» field of a saved
build's settings (`cell-settings.js` through settings-id-grid.js `SettingsIdGrid`, box `settings:<key>`) draw their choice by it. No engine ID
with an engine is refused for the model's file: the marks only order the IDs — seen working, said, the rest, the ones whose version is on the
machine before the others (`ModelFits.ordered`) — and a star on each ID (`starHtml`, an administrator's press with the chips' own
`data-fit-set`) sets the mark or takes it off where it stands. A search and three filters — all, marked, on this machine — say how many IDs each
shows; a filter that shows nothing says so and how to get back (`emptyHtml`: `none`, `host`, `filter`).

An engine is one tile with all its IDs in it (`tiles`, issue #748; a card an ID until then). They are put together by the engine's id, never by its
name. A tile's place is its first ID's in the whole list, so no filter and no word of the search moves one; in it the newest version stands first
(version-order.js `VersionOrder`: the numbers of the version, one after another, a commit's hash not one of them; equal ones, or none — the ID made
later first). A name the page takes from the registry, else from the engines' catalog (`EngineWords.called`); an engine that neither names — a note on
it is a row of the catalog, and no name (#787) — is called as its ID's own name calls it, without the version at its end (`EngineIdLabel.engineOf`), and
its ID by the number alone — as is any ID whose own name says no more than its engine and its version.

`EngineTile` (engine-tile.js) draws a tile: the mark and the name, at the right what the engine does, or why its IDs cannot be taken, and a button an
ID — the number, the version, «✓» and the day of one that started with the model, a dashed frame where the machine lacks the version — with its star
beside it. A button is called by all of it, its mark or that it has none among the words (`called`: the accessible name and the hover), so what is not
written on every tile any more is still said. What a page refuses on its own — the owner's block of an engine for a model, the machine's gate
(#760), an engine the registry lacks — is the page's, a method each (`blocked`, `why`, `ownModel`; `BuildTile`, `SettingsTile`, in the module of the
class they extend, or the ring of the page's imports would not start: `test_js_boot.py`); the grid decides nothing of it. A search typed into the grid (`typed`) hides the IDs it does not find in place (`wordsAttr`), by the rule the drawing hides them by;
a tile left with one takes one column, a tile left with none is not there, by the styles alone (launch-engine.css). A star (`star`) is shut while
its word is on its way, and a shut button lets go of the keyboard: the same star has it back in the drawing after the answer, unless the person has
gone on. The tiles stand in the order of
the markup, a small one never pulled up into a hole before it: Tab goes over them as the eye does. An ID with no resolved version is not «on this
machine». The machine is handed in by its id (`host`), which its versions are found by; the sign's words, the filter and the empty box name it as the
board does (`HostWords.nameOf`, issue #736). Pinned by `test_js_engine_id_grid.py` and `test_js_version_order.py`, and on its pages by
`test_js_machine_build.py` and `test_js_cell_settings.py`.

- Owns: its filter and its search, per box.
- Key exports: `EngineIdGrid`; engine-tile.js `EngineTile`, `BuildTile`, `SettingsTile`; version-order.js `VersionOrder`.

## engines-page.js / engine-id-detail.js / engine-id-versions.js / engine-id-launch-view.js / machine-engines.js / engine-tip.js / engine-id-find.js / engine-edit-window.js / engine-version-window.js / engine-adding.js / engine-installed.js / engine-standing.js / engine-gate.js

`/engines` since issue #760: three blocks from the top — the caravan's incidents (engines-incidents.js), the table «Engine IDs» (engine-ids.js,
below) and the endings of weights (weight-endings.js, below). The list of engines and the card under the table are gone: what they said of an
engine is in the row of its engine ID, opened.

- `EnginesPage` — reads what the table stands on: who looks (`/api/auth/me`), the catalogue (`/api/engine-catalog`) and the controller's state
  (`/api/state`: its runners tell an engine that has a server of its own from the rest), then the list of IDs with the strip over it and what the
  machines have installed. It has one painter, `paint()`: whatever moved, the block is written over itself where it stands (`InPlace`,
  in-place.js), so an opened row, the keyboard, the words in the search and a press under the mouse outlive it. A control drawn shut or anew gets
  the keyboard back (`PageFocus`); one that is gone leaves it to the arrow of its row. The address `?engine=<id>` opens one row of that engine,
  once: the one most of its builds are on, or else the newest version's (`EngineIds.rowOf`, #772); the name of an engine with no row goes to the
  search, which says that it found nothing. Another language of the page draws it anew.
- `EngineIdDetail` — what a row holds opened: the note on the engine whole, its server, the row's own launch, the versions, and one line of the
  rest — the jobs, the licence, the source, the way to `/params?engine=<id>`. Each is an `EngineRowPart` (engine-row-part.js); one with nothing to
  say is not there. A person who may not write sees the same with no button that writes.
- `EngineIdVersions` — the versions of the engine: its IDs, the builds on each, the size of its folder, and «Delete version…» where a machine
  keeps the folder and nobody needs it (`EngineVersionNeed`, engine-version-need.js, which the strip's window asks too). A folder an install left
  half done stands there and in the windows with how it stands — installing, failed, interrupted, its mark does not read (`EngineVersionNeed.FOLDERS`) —,
  and one no engine ID names; a machine whose scout is silent is named.
- `EngineVersionWindow` — the question before one version goes: what goes and what stays. It is an `EngineTicksWindow` like the strip's two and
  sends the same write, `POST /api/engine-moves/remove`. The strip offers old versions alone; this window deletes any, the only one of an engine too.
  That the note stays is said only of an engine a person left a note on.
- `EngineIdLaunchView` — how an ID with its own launch line starts (#719): the command, the address that says it is ready, the endings of its
  weights, the files of its adapter. «Edit launch…» opens `EngineIdLaunchWindow` (engine-id-launch-window.js). `goes(rows)` says what is lost for
  good with such IDs — the command, and the adapter of those that have one —, in the same words in every window that deletes them: «Delete version…»,
  the strip's «Delete old versions of…» and «Delete» of an ID.
- `MachineEngines` — the servers of Ollama and LM Studio, a part for each machine: the board's own drawing (`nodeEngineGroupsHtml`, given that
  engine alone) with the board's handlers. It reads the board's picture on the board's beat and has the page drawn only while such a row is open.
- `EngineSource` (engine-source.js) — where a version came from, as a link: the repository, an archive's repository on GitHub, a package's page
  on PyPI. No link where the scout says nothing of it.
- `EngineTip` — the note under the mouse on an engine's name, or beside the arrow that has the keyboard: one element in the browser's top layer
  (`popover`), so it moves nothing and no edge cuts it. Escape, a press and a scroll put it away. A finger has no hover: there the note is read in
  the opened row.
- `EngineIdFind` — the one search: a number typed whole, a name, a version, a job, a word of the note. A row found by the note alone shows the
  piece of the note it was found by: every word of the search is marked, and where they stand in several lines of the note, each of those lines (#772). While a search picks
  the rows none can be dragged. The page keeps the room of its scrollbar (`scrollbar-gutter`): a search that makes it short moves nothing under the hand.
- `EngineEditWindow` — the engine's name, its icon (`EngineIconField`) and the owner's note, one entry of the catalogue for all its versions. A save sends
  what the person changed and nothing else (`POST /api/engine-catalog/put`): the rest may have been changed in another window while this one stood open (#772), and
  the name an engine nobody named stands under is this page's word in this page's language, which the caravan is not told (#787).
- `EngineAdding` — the consent to a licence (`POST /api/engines/add`), asked in the same words by the opened row of an engine that is not added
  and by the window «＋ Engine ID», which offers such engines last.
- `EngineInstalled` — what every machine says it has installed from the engines' packages (`GET /api/engines/installed`): `machines`, and
  `folders(id)` — the versions of an engine, each with its machine, state, error and source. A reading that failed keeps the machines read before it and is asked
  again by itself every 15 s while the page is looked at (#772). Its reason stands in the line where the page has words for it; a sentence in English is for the hover.
- `EngineStanding` — `runsAs(node, id)`: what a start of an engine runs as on a machine, for the words of a load that failed (library-lack.js).
- `EngineGate` (engine-gate.js, issues #223 and #760) — which engines a new assembly is not offered, read off the controller's `engineGate` of
  the board's host (rust `EngineGate`, the one rule, the same on every machine): a package added by link that no engine ID names. No other engine
  and no version is held back. The form's runner tabs (`renderRunnerTabs`) and the machine's launch builder (`topology-nodes.js` →
  `MachineBuild`) ask it, the tab the form is on kept its own. In the builder every tile stands on an engine ID, so it shuts one only while the
  page still shows an ID the caravan no longer has. Where the engine IDs do not read, the form says so and offers everything.

Pinned by `scripts/test_js_engine_ids_table.py` (the table, the search, the tip, the keyboard) and `scripts/test_js_engine_row.py` (the opened row
and its windows), both over the made-up caravan of the strip's tests, and `scripts/test_js_engine_gate.py`; what an eye and a hand meet is
`scripts/test_js_engine_rows_chrome.py`, run by hand.

- Owns: `EnginesPage` (the catalogue, who looks); what a person did with the table — the rows they opened, the words of the search — is `EngineIds`'.
- Key exports: `EnginesPage`, `EngineIdDetail`, `EngineIdVersions`, `EngineIdLaunchView`, `MachineEngines`, `EngineTip`, `EngineIdFind`,
  `EngineEditWindow`, `EngineVersionWindow`, `EngineAdding`, `EngineInstalled`, `EngineStanding`, `EngineGate`.

## library-folder.js

`LibraryFolder` — where the library lies on a machine, asked of the operator and looked at by the machine's scout before anything
turns off (issue #119; not `LibraryPath`, which is where a model lies inside the library). `example(platform)` is the box's
placeholder by the system the scout says: `/Volumes/…` on a Mac, `/mnt/…` on Linux, none for another. `verdict(host, answer,
error)` turns the scout's look (`GET /api/topology/client-llama/cache-library`) into `{state, lets, words}`, four answers and not
two: there (the library's mark and its name, how many models, «at least» when the count stopped at its bounds, empty), not there
or nothing a library can be (a file, a relative path, silent for 5 s — the box stays open), and not checked (a scout of before,
`look: null`, or one that could not be asked — said, and the operator goes on, for the scout's refusal stays the last word). `ask(line,
confirmLabel)` is the prompt of Turn off… and of the library's Change… (model-cache.js): the library the machine knows as the box's
value, the example placeholder, `needed` and `check` of the dialog's gate; it resolves `{path, seen}` or null. Pinned by
`test_js_library_folder.py` and `test_js_model_cache.py`.

- Owns: nothing mutable.
- Key exports: `LibraryFolder`.

## last-copy.js

`LastCopy` — what a page says of the last copy of a model, before copies are deleted on a machine and after. The windows used to promise that the
library keeps the models; it was said over copies no library had. A scout of 2.82 deletes by itself only what the library has and says so in its
report, `modelCache.keepsLastCopies` (docs/backend-admin.md, «What a scout deletes by itself»). `before(facts, key)` is the one sentence of a window:
`key` where the scout says that word, else that this scout is an old one and does not check — a page promises nothing a scout did not. The four
sentences differ, for what happens differs: a clearing and the cache turned off leave such copies on the disk (`modelLastCopiesStay`), a folder is
refused whole (`modelLastCopiesKeepFolder`, and `modelLastCopiesKeepOld` where the files may go along).

After the press the names come in the answer. `stayed(result, size)` lists `kept` by its reason (copy-reasons.js), eight names at the most for each,
each with its size as the caller writes sizes; `after` puts them after the line of the clearing, `say` in the toast. A refusal needs nothing of its own:
`api()` says it by its key (utils.js `refusalSaid`), and the page shows that message. Three keys belong here: the folder that keeps such copies
(`modelFolderKeepsCopies`), a folder that is the library's own (`modelFolderIsLibrary`), and one nobody could tell this of (`modelFolderUnasked`).

A person may delete the last copy of a model, for they name it, and the window says what it is before the press. `look(hostId, name)` asks the machine what the
library has of it (`GET /api/topology/client-llama/cache-work-pair`): `there`, one of the reasons a copy stays for, or null when nothing of the copy came whole. A scout of before and
a machine that does not answer are `unknown`, never `there`. The page's own list of the library is not asked: it leaves out tables, notes and a library that is off, and
would call a copy the last one that is not. `elsewhere(nodes, hostId, row)` names another machine only when its SSD cache reports a complete model of the same name
with exactly the same files and both reports give the same size for each file in `fileFacts`. The ordinary model cache lists paths without sizes, even on this
machine. A matching name or path without a confirmed copy gives `null`, so `ofOne(pair, places)` warns that this may be the last copy. It says this is the last
known copy only when the library lacks it (`none`, `itself`, `other`) and no other place reported a matching name or path.

Pinned by `test_js_last_copy.py`; the windows by `test_js_model_cache.py`, `test_js_model_disk.py` and `test_js_remote_cells.py`.

- Owns: nothing mutable.
- Key exports: `LastCopy`.

## copy-reasons.js

`CopyReasons` — why a copy of a model stays on a machine, in the reader's language: a sentence for each word a machine says it by (`rules/src/kept_copies.rs`),
the worst first: `none` (the library has no such file), `itself` (it is the library's own file), `other` (another file has its name there, or a part of it),
`written` (the file there was written less than ten minutes ago), `unknown` (the caravan could not find out). `KEYS` gives the key of each, `word(pair)` the word
as this page knows it — one it does not know is `unknown` — and `said(names, t)` the sentences for the words that have names.

Two places read them: the line after a clearing (last-copy.js), and the refusal to leave a folder. Its params are those words with their names, and i18n.js
`errorWords` puts the sentences into `{why}` of `modelFolderKeepsCopies`; a refusal whose words are all new to this page is shown in the machine's own. So the
module imports nothing: i18n.js reads it, and hands it `t`. The words are held to the rules by `test_js_last_copy.py`, which reads them out of the Rust source.

- Owns: nothing mutable.
- Key exports: `CopyReasons`.

## voice-talk.js

The voice window (1.3.606): talk to a running cell by voice or by text from its card. `TalkCell` is
the cell as the window sees it — its machine and port, the card's name for it, its runner, and
whether its running server said it hears (`modalities.audio` from `/props`; not said is not yes).
What it can do is its runner's to say (`state.runners[].talk`: the modes, the voices of each mode,
the system prompt, how many messages a request carries) and its modes' (`state.talkModes`, the
controller's table in `rust/crates/admin/src/fleet/cell_talk/mode.rs`): the module keeps no list of runners and no
paths. The window takes only the modes with a voice in them (`TalkCell.voiced`: a recording asked
or a voice answered); a typed question answered in words (text-chat, 1.3.624) is the cell window's
Talk tab (cell-chat.js) — offered here, it would put 🎙 on every chat cell, an embedding server's
included. `TalkCell.buttonHtml(running)` is the card's 🎙 (`cell-talk`): open on a running cell that
can talk, shut with its reason on a stopped one whose runner always talks, none otherwise (a
stopped llama.cpp cell says nothing of hearing). `WavRecorder` records the microphone into a wav in
the page — an AudioContext's samples, brought down to 16 kHz mono by `WavFile` — so no cell ever
gets the browser's own format; it names why there is no microphone before asking (a page of
plain http gets none) and lets the microphone go on every way out. `TalkWindow` is its own element
on the page, not a card's: the board repaints its cards every few seconds and the talk must
outlive a repaint. One exchange is one `POST /api/cell-talk`: the recording or the text, the talk
so far of the same mode (the runner's `turns - 1` messages; a failed answer carries nothing), the
system prompt and the voice; the answer's words and voice become the next message, with the time
until the cell's answer began, in all, and until its voice was heard. A refusal of the cell and a
failure of the controller are messages too; one the controller gave a key — the assembly of an on-demand
group is not on its card, `cellTalkNotOnCard` (issue #746) — is said in the page's language (`errorWords`).
During an engine restart, `cellTalkRestarting` is displayed the same way. The voice window keeps the recording and its player with the question.
An answer for a window closed meanwhile lands nowhere.
A cell that keeps voices (`talk.asksVoices`, `talk.clone`: Qwen3-TTS, 1.3.608; Voice clone, 1.3.611) is asked its voices
when the window opens (`GET /api/cell-talk/voices`; the list is said while asked, failed or empty,
never drawn empty) and gets a part of its own: a sample of a voice recorded in the window, its
words, the operator's tick that the voice is theirs or its owner agreed, and a name to keep it
under on the cell (`POST /api/cell-talk/voice`, the name checked by the runner row's
`talk.voiceName`). With a sample and the tick a text is read in the sample's voice; without the
tick it is not sent — the window says what is missing rather than read it in another voice. The
microphone records one thing at a time (`recordingFor`: the talk or the sample).
Styles: `static/css/modals.css`.

- Owns: `TalkWindow.current` — the open window; cleared by its close.

## voice-live.js

The live window (1.3.612): talk with a running cell both ways at once over the cell's own WebSocket, from its card's 📞
(`LiveCell.buttonHtml`, `cell-live`: open on a running cell whose runner says `live`, shut with its reason on a stopped
one, none otherwise). The page opens `wss://<board>/api/cell-live?cell=<the cell's id>` and the controller passes the
WebSocket on (`rust/crates/admin/src/fleet/cell_live.rs`): a secure page may not open a plain cell's `ws://`, and a microphone needs a
secure page. Before dialling, the window asks the same path as a plain GET whether the cell answers its health; a cell
that does not is said, and a talk that then fails to open is said as a door that drops WebSocket (the reverse proxy in
front of the board must pass it) — never as a silent hang. What a cell speaks there is its runner's `live.protocol`;
`LIVE_PROTOCOLS` holds the window's protocols, one so far: `MiniCpmOmniTalk`, MiniCPM-o's on llama.cpp-omni's `/backend`
— `session.init` with the mode first (the models load then, 30–90 s the first time, and the window says so), the voice
in as base64 float32 at 16 kHz and back at 24 kHz. Full duplex (`full_duplex`, the default): `MicStream` hands on a
second of the microphone at a time, and while muted a second of silence in its place — the model decides once a second
to listen or speak, and speaks on only while seconds come; its words grow into one line until it listens again, its
voice plays in the order it comes (`VoiceQueue`, back to back on one AudioContext woken in the operator's click).
Turn by turn (`turn_based`): Speak records, Send sends the utterance whole and the answer's first sound is timed. Each
end is said by why: the cell's `session.closed` reason, a cell busy with another talk (it closes without a word),
a talk broken off, the operator hanging up. `PcmCodec` writes the samples with `btoa` — the server's base64 reader dies
on any other character. Styles: `static/css/modals.css` (the voice window's frame, and `live-*`).

- Owns: `LiveWindow.current` — the open window; cleared by its close.

## cell-page.js

The page a running cell serves itself (1.3.613, PersonaPlex's), from its card's 🌐 (`PageCell.buttonHtml`, `cell-page`):
a link, in the same tab, to the https address the cell's config names in its runner's field (`state.runners[].page.field`,
`PAGE_URL`) — never to the cell's own plain http, where a page gets no microphone. The link is drawn only to an address
of the form the registry row carries (`page.pattern`, `rust/crates/admin/src/domain/runner/specs.rs` `PageSpec`, matched whole and ignoring case), the form the
save checks; otherwise, and on a stopped cell, the 🌐 is shut and says why — no address yet, an address that is not a
page's, a cell to start. A runner without `page` gets no 🌐. The cell form's page panel (`tr-pageFields`, `tr-PAGE_URL`)
shows for such a runner alone, and opens on the cell's own address or none. Styles: `static/css/nodes.css`
(`a.node-action-btn`).

- Owns: nothing mutable.

## card-rows.js

The folded line of a board card and the slot that holds the line and the card. `CellRow` and
`AgentRow` only lay out facts the card computed — the name, the memory chip, the ▶ start and
⏹ stop attributes with the words saying why, the route values — so the line and the card
cannot disagree. A cell's line carries a switch in place of ▶ and a dot: on while the cell
runs, off while it is parked, disabled with its reason when neither is possible; it breathes only while the cell answers a request, and its speed is drawn as
`cell-speed.js` decides (a held one quiet, with its hint as the title). The line owns the
cable's handle while folded: cables and drops find handles by `querySelector` and read their
rectangle, and a copy inside a hidden card would hand them zeros. `FoldSlot` holds the line
(which never moves) and the full card — an agent's floats over the lane, and pinned it stands
in place with ▴; a cell's opens a `CellWindow` (cell-window.js) over a dimmed board, shown
only while the slot is open. An agent's line shows
only what is set — no dash placeholders, no empty fallback. The dot before an agent's name
(`AgentRow.dot`, on the line and on the full card alike) is lit with the time of the last request
through its ports, hollow while none has come — it was lit for every agent (2026-10-08). In an
agent's lane card the float covers the whole card, its padding and frame too (fold.css). Values are still changed on the
full card, where they always were. A cell whose model runs inside an engine gives its line and
its window the class `engine-<runner>` (`CellRow.launcher` admits only a lowercase word), so
they wear the launcher's colour; its window adds where the requests go — the engine's
`127.0.0.1:<port>` (`cell-window-via`).

`CellContext` is a token cell's context as a chip: 🪟 the window it is set to / 🎓 the most its model was trained for, the whole
numbers in its title, a window past the training warned as such, not as stretched (the caravan stretches no window by itself since
#651: YaRN is only where the build holds it), a number nobody knows left out. The window is one of two
facts and its words say which (issue #134): a request's, as the running server says it (`served`, its /props n_ctx — llama.cpp
shares its whole window among its parallel requests), titled «Context per request»; else the one its settings ask for, «Context set». One rule for
the line (`cell-row-ctx`), a cell's row on a machine's page (`machine-model-ctx`, 1.3.648) and the Context fact of its Power step (`fact()`, «262k of
1049k», the same title in its hover, issue #676): the owner asked for them all, and two drawings of one fact drift apart — a gemma of 5000 for 3 read «5k», then «1.8k», under one «set».

`nodeServerCardHtml(node, s, { fold })` and `topologyAgentCard(…, { fold })` take the lane's
request; without it the card is drawn byte for byte as before. Styles: `static/css/fold.css`.

- Owns: nothing mutable.
`CellFilter` draws a machine's chips over its cells: each says how many cells it holds, an
engine's wears its colour and a dot while its server answers (none when the machine did not
report it), and the pressed one is the list shown; with nothing to choose it draws nothing. The
row starts with the anchors of the engine models made router outputs.

`EngineStrip` is an engine's server over the machine's chips, one per engine, always
(2026-09-26, the operator's choice B) — and the caravan's own strip, the same strip with its own
hook (`hook`), no switch, the machine's llama.cpp build as a chip with its buttons (`build`) and
the caravan's pages on its second line (`links`, 2026-09-27) — the switch that starts or
stops it, its name and version,
↟ when it starts with the machine, what it holds, ⤓; under them where it listens and what it has
to say. Right under its strip, whichever chip is pressed, each model it holds that no cell serves
is a `ShelfLine`: the cells' line, dashed, with «+» where a cell's switch stands. «+»
makes a cell with that model; it is `disabled` with its reason when no cell can be made now, and
keeps its test hook. Both only lay out what topology-nodes.js computed.

- Key exports: `CellRow`, `AgentRow`, `CellEye`, `CellFilter`, `EngineStrip`, `ShelfLine`, `FoldSlot`.

## cell-window.js

The window is gone: since issue #104 its parts are the nodes of the assembly's path on its machine's page (cell-details.js `CellDetails`), and since
issue #676 its Overview, Log and Talk are one step, «The Power step» above. What follows is the window as it was, for the reasons it gives.

A cell's window, variant Г (1.3.621). The owner chose it on 2026-10-24 from four mockups:
"variant A seems the most beautiful and functional so far" — A's passport and tabs, with the
status band of C. `CellWindow` only lays out what topology-nodes.js computed for the card, so
the window, the line and the full card cannot disagree.

- **The head**: the line's own name (`CellRow.shownName`), :port, what the model is (its jobs,
  runner, quantization, parameters, file size), the machine's address that copies itself, where
  the model is placed (split mode, cards, autostart), ⋯ and ✕.
- **The band**: the state in a few words, coloured by its tone (`CellWindow.STATES`: good, busy,
  idle, bad), its second line — a running cell says whether it answers and its speed — and ONE
  main button: Stop while the
  process is up or on its way, Start for a parked or failed cell, «Pick a model» for a port with
  none, shut and spinning while it stops or is deleted. A Start or Stop that may not be pressed now
  stays, shut, with the line's reason as its tip — Stop of a cell whose start was only just asked
  for says it starts, not a spinning «Stopping…». The button carries the card's own ▶/⏹
  attributes, so `bindServerSlotControls` binds it as it binds the card's. A band in trouble leads
  to the Log tab. The speed's figure, its line (`CellWindow.speedSub`: the prompt's speed, or that
  no request was measured — only while there is no speed at all) and the band's words are patched
  in place by `syncTopologyLive`, by the same rules the builder uses. It finds them under the
  window's own mark, `data-cell-window-live`: `data-cell-live` is the 📞 button's, and the lane
  binds a live call to every element that wears it (remote-cells.js) — on the window's wrapper it
  would turn every click on a tab into a call.
- **The tabs**: Overview — the figures (speed — only for a cell that generates tokens, not an
  embedding server or a transcriber, or once a speed came; context or a speech model's audio
  window; video memory and RAM: the same figures as
  the badges, `CellMemory.tile`, written again on every tick as the badges are), the error or
  broken-engine notice, the chips worth knowing, the
  model's notes, the slots — and for a port with no model, words that there are no figures yet,
  not a row of dashes; Memory — what it holds, per card (`CellMemory.cardFigure`, written again on
  every tick),
  and the placement the settings name; Settings — the main fields of a llama.cpp cell, the full
  form, the launch command; Log — what the cell reported went wrong (a failed start with
  its reason and, on a line of its own, the advice; a broken engine, the previous attempt, crashes),
  and an empty log says so in words; Talk — only for
  a cell that talks: voice, live, its own page.
- **The ⋯ menu**: autostart (a switch), copy the address, the launch command, delete. A cell holds a port only while it runs
  (2026-11-08): there is no port to change. An item that cannot act now is disabled, with the reason as its tip.

Phase 2 (1.3.623 on): the Log tab shows the server's own log (cell-log.js, below), the Talk tab
of a chat cell a text chat (cell-chat.js, 1.3.624), and a llama.cpp cell with a model that may be
configured now has its settings edited inside its block (cell-settings.js, 1.3.625; since issue #195 every
editable cell has the tab, and a cell with no model picks one in the same editor): the Settings tab's `editor`
stands where the summary of the main fields stood, the Memory tab's `place` where the summary of the
saved placement stood — beside the map it would tell another story while edits are not applied —
and the window's `foot`, after the panels where no scrolling hides it, says what is not applied.
A window's key is its cell's id (2026-11-08): the log, the chat and the settings ask by it, and the live patch finds the
window by `data-cell-id`; `title` names the cell (its name, else its id) and `CellWindow.titleIn(doc, key)` reads it from a
window that is drawn. No port is said in the window: a cell holds one only while it runs, and the ⋯ menu has no port item.

- Owns: nothing mutable. The chosen tab lives in `CardFold.windowTabs` (card-fold.js): the board
  repaints the lane wholesale, and a choice kept only in the DOM would be gone on the next report.
- Key exports: `CellWindow` (`TABS`, `STATES`, `STOPPABLE`, `HOOKS`, `speedWords`, `speedSub`, `tabs`, `html`).

## cell-log.js

The server's own log in the Log tab of a cell's Power step (1.3.623, issue #676), under what the cell reported going
wrong: the last lines of a run and the runs there are to read, as the machine's scout reads them
(2.36, `GET /api/llama-node/log`) and the controller passes them on (`GET /api/cell-log`) — the
board is https and the scout plain http, so the page never asks the scout itself. The scout
scrubs keys out of the lines and reads no file but the cell's own logs.

`CellLog` keeps what was read by cell, outside the page: the board repaints the lane wholesale,
and a log read into the page would go with the next repaint. The builder (server-line.js)
draws the section from it (`html(key, {live, fell})`; none for a port with no model or a cell in an
engine, whose model's log is the engine's). The step is open nearly always, so a log is read only
while its tab is (`follow`, after every drawing of the launch block and on the poll's tick): when it
comes onto the page — its tab is opened, its step or its assembly come back to, or the assembly
started, stopped or fell under it, so its last words are there —, and every five seconds while the cell
runs and its present run is chosen; an earlier run does not change. A start that falls again and again never
ran, so the section carries the moment of the last fall besides (`fell`, `data-cell-log-fell`, issue #764):
the new reason stood over the lines of the fall before. With the talk open nothing is asked
about it. Its buttons and the choice of a run read it too (`bind`, once, on the document). A read under
way is not doubled; another run picked meanwhile is read at once, and the late answer of the one before
is let go. A refusal keeps its own words. A viewer's section stays as well and says that only an administrator sees the log (`closed`, issue #772),
with nothing to press.

The section is written over itself where it stands (`paint`, in-place.js), and nothing of it is shut while it is
read: the keyboard and the list of runs stay in the hand. While the person's own read is under way the
section says it is busy (`aria-busy`, its lines dim); the page's own reading of a log that grows says nothing.
Where the lines are read — at their end, or at the line the person scrolled to — is kept by cell
(`places`, log-scroll.js) over a drawing of the page and over the other tab.

- Owns: `CELL_LOG` — the reads by cell (`cells`), where each is read (`places`), the log on the page at the last look (`on`), and whether it is bound.
- Key exports: `CellLog` (`HOOKS`, `EVERY_MS`, `of`, `present`, `html`, `load`, `paint`, `follow`, `bind`), `CELL_LOG`.

## cell-chat.js

A text chat with a cell in the Talk tab of its Power step (1.3.624, issue #676): a typed question, the model's words
back, and under them what they cost — the tokens written, how fast it wrote and read, how long it
took — as far as the server and the controller said it; a part nobody said is not drawn. It is
offered to a chat cell: its runner answers `text-chat` (llama.cpp, PrismML, vLLM, Strata, and since
1.3.643 a model in Ollama or LM Studio) and its job is a chat — an embedding server of the same
runner is not (`CellChat.offered`). A cell in an engine says its job itself (the engine's type of
the model, learned at load): a stopped one, or one that has not said, has no chat, and its Talk tab says so. The page asks
the controller (`POST /api/cell-talk`, mode `text-chat`) and the controller the cell's one chat path
(`TextChat`, `rust/crates/admin/src/fleet/cell_talk/mode.rs`), by the cell's id (`{cellId}`): the board is https and the cell
plain http. An engine cell's request names the cell's model, so the engine's answer is the cell's model's;
the engines count tokens (`usage`) and say no speeds, so none are drawn.

`CellChat` keeps the talk by cell, outside the window — the board repaints the lane wholesale, and
the typed draft is kept on every keystroke for the same reason. What goes with a question is the
last question-and-answer pairs that fit in the runner's `turns - 1` messages: whole pairs only (an
answer without its question reads as the model's words out of nowhere), and a question whose
answer failed goes with its failure. Enter sends, Shift+Enter is a new line, and a word an input
method is still composing is not sent. While an answer is awaited nothing else is sent and the
talk is not cleared. The talk is held with the cell's model (`heldWith`): a new cell, a name of its own, starts a talk of its
own. The model is named by the settings' own word of it (`CellLabel.modelWord`: the runner's model field, `ENGINE_MODEL` for a cell in an
engine), one in every state of the cell. Until issue #746 it was the record's `modelPath`, which is another word once the model runs: the talk
and the typed draft were forgotten at every start and every stop. A stopped cell shows
its talk and says how to start it, unless it is an assembly of a switched-on on-demand group (below). Since step 7 of the owner's plan (Papyrus `caravan-scout-port-lease`,
2026-11-08) a cell listens on its machine's loopback alone, and the controller reaches it through the scout's
door (`rules::CellDoor`, the scout's `cells/door.rs`): no card links llama.cpp's own page, which no browser
reaches; no card or detail says who the machine's firewall lets reach the cell's port (the 🔒/⛔ badge stays an
engine's, whose port is on the network); and no line under a cell names a ufw rule for the controller. Until then
the page stood beside a running llama.cpp cell where the firewall let everyone in (`CellReach.everyone`), and a
cell the controller could not reach on its port said so with the rule to run (`CellReach.controllerRule`).

An assembly of a switched-on on-demand group is written to whether it runs or stands (issue #746). Its field is open, and over the field
stand the words of `OnDemandTalk` (below): the model stands, who is on the card, what its last start took. They open a talk that has not begun,
and stand under the history of one that has, next to the field: over a long history nobody would see them. Its message goes into the group's
queue, waits its turn there as a program's request does, and the caravan changes the model by the rule it has. While the message waits the
field is shut, and under the question stands its row (`waitHtml`): what it waits for (`PHASES`: its turn, or its model on the way to the
card) and how long, «Cancel», and the strip Routing draws — or the reason in words where the card changes hands by no swap. The answer comes
into the same talk and says how long it waited (`meta`).

What is not answered was never said: the question leaves the history, its words and files go back into the field, before anything typed there
meanwhile (`finish`), and `MessageEnd` says over the field why — a cancel, the queue's limit, a start that failed, the group switched off, its
machine silent, the assembly taken out or deleted, a caravan started again, the model's own refusal. What is kept of an end is the controller's
code, figures and
key; the sentence is made at every drawing, so another language says it anew (the lesson of #703). A cancelled message whose model loads
already says that the model comes all the same, and gives the card up by the rule (`comes`; the groups are read again after every end,
`reread`, for the page knows of the card some seconds late). It is said of a process on its way and of nothing before it: a start that still
waits for the card's memory goes with its last message, and one of a model of two cards does until it answers (`revoked`, `pairs.rs`). What
goes on at the card then is said by the words over the field. The process is seen some seconds after its start began, 3.5 s on the stand, so
every drawing asks the end what is known by then (`by`, #772); a start begun after the «Cancel», by the controller's clock, is somebody
else's (`startedBy`).

Two ends say how things are now, not what was: nobody puts the model on a card, and the machine does not answer (`STANDS`). Such a line goes
once the groups read after the end, or the machine, say otherwise, or it would contradict the words over the field. One reason is said once:
the words over the field leave out what the line under them says already (`told`), and a failure both know is said by the message's own line.
A message of pictures alone comes back as files, not as «the text and the files».

The browser's window to choose a file may stand open while the page draws the conversation anew. The choice comes to the input the window was
opened from, and the document hears nothing of one that has left the page, so the input tells of it itself (`picking`, #772).

Nobody can be written to — the assembly was stopped, or its group switched off — and what is the person's stays with them: the field stands
while it holds a message that came back, words or files, or while their cursor is in it, under the words that the assembly is not running
(`cwChatOff`, which describe the field to a reader). Only «Send» is shut, and Enter with it (`onKey`). Otherwise such an assembly has no field.
A cursor is known from the document at the moment of the drawing; once the field is written again nothing has it, so the drawing leaves its
word on the section (`data-cell-chat-typing`) for the writings in place that follow (`again`).

`ask` picks the door by what the page knows: an assembly of a switched-on group goes through the queue even while it runs — it may leave its
card this very second —, any other is asked straight (`POST /api/cell-talk`), its refusal a red bubble in the history as before. The page knows
a membership some seconds late. During an engine restart, `cellTalkRestarting` takes the same message from the direct request to the queue
without a group. Waiting holds no HTTP request open. Cancellation and the limit of the queue apply. For group changes,
a door that says the assembly is the other one's leads there once, with `cellTalkNotOnCard` from the straight
door to the queue, a 409 with no key from the queue's to the straight one. Turned away by both, the message has nobody to take it: the model
stands, and its group was switched off or lost it those seconds ago. The page says this itself (`nobody`), for neither refusal has a key: one names
the cause, the other only what comes of it, both in English.

- Owns: `CELL_CHAT` — the talk by cell (`cells`: messages, draft, whether an answer is awaited, how the last message ended),
  and whether it is bound.
- Key exports: `CellChat` (`HOOKS`, `MODE`, `PHASES`, `offered`, `of`, `history`, `meta`, `html`, `again`, `phase`, `waitHtml`, `draft`, `send`,
  `clear`, `bind`), `CELL_CHAT`.

## cell-message.js

`CellMessages` — a message to an assembly of an on-demand group on the wire, from «Send» to its end (issue #746). It may wait for its card for
the queue's whole limit, and the proxy before the controller cuts a request after a minute, so the controller keeps the message and the page
holds its number: `POST /api/cell-talk/message`, then `GET …?id=` once a second until the end, `POST …/cancel` for «Cancel»
(docs/backend-admin.md has the controller's half).

The page draws the number itself and sends it with the message (`number`, issue #772), so it knows it whatever becomes of the answer. An answer lost on
its way is no «not taken»: the page asks after the message (`post`, `ask`). A controller that knows nothing of it is told to take it back first
(`look`), for the message may still be on its way, and only then is it said that it was not taken. «Cancel» and a page closed take back a message
whose answer has not come. Nothing is sent a second time by itself. A controller of before draws a number of its own, and the page takes that one.

The questions keep the rule of every poll (`PollPace`, #735): one on its way at a time
whatever the number of messages, given up after 4 s, asked less often of a controller that is silent or busy. A tab shown again asks at once
(`wake`). A page that is left takes its waiting messages back by a beacon (`leave`), or the caravan would change the model for nobody; one the
browser gives back («Back») asks at once and learns that its message is gone — the end says `left`. A number the controller does not know, or
an answer of no known state, is `unknown`. An assembly has one message at a time; another assembly
opened on the same page leaves the message where it is, in the queue.

- Owns: `kept` — an assembly's message under way: its number, its state, how long it has waited by the controller's word.
- Key exports: `CellMessages` (`send`, `cancel`, `of`, `bind`; `changed` and `ticked` are its owner's).

## cell-chat-page.js

`CellChatPage` — the conversation where it stands on its machine's page (issue #746): what keeps a person's place in it while it changes. Two
hands change it: a message that waits counts its seconds, and the page writes the whole block anew with the words of its last drawing. So the
conversation of the moment is laid over what stands there, in place (`bring`, in-place.js) after every drawing (`mounted`), and a second that
passes writes the waiting row alone (`tick`). The caret, a selection and the pictures are never written again; the scroll of the one part of the
step that scrolls (`ROOM`, the list under the facts, issue #676) and the keyboard are remembered over a drawing and given back (`scrolled`,
`giveBack`, `held`, `resume`). A list scrolled down to the field stays there (`atField`): the words that come over the field when the model leaves
its card do not push it out of sight; and «Send» of a person who writes stays on the screen when the assembly's head takes another line (`held`,
`resume`), and when the answer takes its place over the field (`ended`). The conversation takes turns with the log on one card: gone off the page
and come back to, it stands where it was, a picture and a half typed text in it, and a message that ended meanwhile is shown and said then, once.

The waiting row is brought into sight when the message begins to wait, and holds on to the block's edge after that (launch-path.css,
`position: sticky`), so «Cancel» is in sight wherever the history is scrolled, in a window 300 px high too. It stays on the screen when the page
grows over it — the machine's head takes another line as its model starts to load, and on a phone that put the row under the screen's edge —, after a
drawing and after every second (`keepSeen`). A model that runs answers with no waiting row: «Send» is what is kept on the screen then, from the
sending on (`endOf`). A person who scrolled the page away from it is not pulled back (`looked`), neither meanwhile nor by the answer.

A message that ended brings its end into sight inside the block (`toNewest`). The page scrolls for it only when the keyboard goes back to the field,
and then as far as «Send» is seen, or the reason why the message came back, which is read from its first word: in a window under 900 px the answer had
put the field, with the cursor in it, under the edge (issue #676).

The page is drawn while the cursor stands in the field (`keeps`, asked by `topologyInteractionActive`), and the field comes back with its words,
its caret, its own scroll and the height it was pulled to (`held`, `resume`). Any other field of the page puts the drawing off until the
keyboard leaves it. This one may not: the page itself puts the cursor there after every answer, so a drawing put off by it never came, and an
assembly stopped on another screen stood as one that runs, its «Start» shut, until the person pressed somewhere (issue #746). Only a word an
input method is still making (`compositionstart`, `compositionend`) puts it off, and the drawing of the block alone with it (`halfMade`, asked
by `patchBuild` of machine-models.js, #772): the next reading after the word draws what waited.

A screen reader is told three things, once each, through one live region that stands outside the block (`cell-chat-status`): that the message
waits, that its model comes onto the card, how it ended. The seconds are in no live region. The keyboard goes from the shut field to the waiting
row — `role="group"`, named without its seconds — and back to the field at the end, unless the person has it elsewhere by then.

- Owns: the live region, the places by assembly (`places`), what was said last (`heard`), whether the waiting row is before the person's eyes
  (`sight`), the ends nobody saw yet (`unseen`).
- Key exports: `CellChatPage`.

## in-place.js

`InPlace.write(el, html)` writes the markup of one element over the element that stands on the page (issue #746): attributes where they differ, a
text where it differs, a child the old one has not is put in and one the new one has not goes. What is the same in both is the very same element
after it. Two are the same by their tag, their `data-t` and their first class (`key`). Nothing is moved — children keep their order. A field's
value is not its markup and is its owner's to say, and the height a person pulled a field to stays. The words in the markup of a text area
(`defaultValue`) are what the last drawing said: a drawing that says others writes them into the field, and one that says the same knows
nothing of what was typed since and leaves it (issue #764). A browser drops a line's end that stands right after `<textarea …>`, so the markup of such a
field begins its words with one of its own (`cell-chat.js`, `server-detail.js`): without it a text that begins with an empty line would be another one at every
drawing, and the caret would go to its end.

- Owns: nothing.
- Key exports: `InPlace`.

## check-run.js

`CheckRun` reads `check`, the controller's word on a build a check of the nominations has (issue #778): `{passes}`, in the board's row of the build and in the
group's. `CheckRun.apart(check)` says whether the run is the check's own: a number of passes that is not the build's, a run that answers nobody but the check.
Null is a run by the saved settings, which serves everybody. `{passes: null, unsure: true}` is one of which nobody can say the number: its machine rebooted, or
named another process in the place of the check's (#787). It serves nobody either and leaves its card, so `apart` is true of it. `CheckRun.words(check)` is what a
page says of it: «a check is running: loop × 3», «a check is running, without loop», and «a check is running» where there is no number to say.

- The machine's page says it in the state line of the path, beside «Running», and beside «Starting» in the place of the scout's words. The row of the
  Assemblies drawer says it in its hint and in its accessible name; a row shows no word of a state (#737). It reads «Running» there, not «not confirmed ready»:
  the controller says no `ready` of a run that answers the check alone.
- A person who writes to such a build reads that a check has it and gives way to the message (`OnDemandTalk`, state `checked`).
- To Routing a build with a run of a check's own is a parked one (`ModelState`): a request brings it up.
- The saved settings are not changed by a check, so no page says «settings changed, restart needed» of one.

- Owns: nothing.
- Key exports: `CheckRun`.

## on-demand-talk.js

`OnDemandTalk.of(group, cell, machine)` — what the page says to a person who writes to an assembly of a switched-on on-demand group (issue
#746); null where it is written to as any other. One table of states, `SAYS`, gives the words over the field, the first of them in bold:

| `state` | the group's answer | words |
|---|---|---|
| `on` | on its card, and its machine says it runs | none |
| `starting`, `loading` | the caravan brings it, or a hand did | it comes onto the card, and how long a start takes |
| `leaving` | the card is taken from it this minute | it gives the card up, and who comes next |
| `free`, `busy` | it stands | write to it, and the caravan puts it on its card itself; who is on the card and what becomes of them (below); its last start |
| `checked` | a check of the nominations has it on its card with a number of passes of the check's own (`check`, issue #778) | the check gives way to the message and goes on later; its last start |
| `stuck` | it stands, and the memory of the card or of the machine is too little even with everybody off the card (`place.why` `no-room`) | it stands; who is on the card, and that the caravan takes nobody off; stop another model — under a message that waits, or cancel it; its last start |
| `held` | an assembly outside the group holds the card | who, and that the caravan does not take it off |
| `none` | no card of the group takes it | why, card by card, in figures |
| `failed` | its last start failed | why, in the engine's words; and where no model leaves a card for it any more with these settings (`place.why` `failed`), that, and what to do about it. Where a person stopped it as it loaded (`waits.stopped`, issue #755), that in the page's own words. Where the refusal stands for more than a minute yet (`waits.retryAt`): after which time a message starts it again (`OnDemandGroup.retryTime`) |
| `quiet` | the entry does not answer | no model changes now |
| `silent` | the machine does not answer | no model changes now; once the controller refuses its requests (`waits.reason` `silent`, #761): which machine, since when, and that a message is refused at once |
| `unsaid` | a state this page does not know | none |

The controller names the failure of the last start in `waits` before anything else, for as long as it keeps it, so `waits` says `failed` while the card
is already cleared for the assembly or the assembly starts on it. The card's own lane says it then (`lanes`: `next`, `state`), and
`OnDemandTalk.now` puts it in the words `waits` has with no failure: the words, the strip and `comes` are the same as without one, and why the last
start failed stands beside them — among the words over the field, and under the strip of a message that waits.

Who is on the card is said by what the controller does with them: `place` of the assembly's row (issue #751, `OnDemandPlace`, on-demand.js). The page
works out nothing of its own. The first row that holds is said:

| `place` | words |
|---|---|
| `why` is `no-room`: nobody leaves (state `stuck`) | one is there: the caravan does not take it off; several: it takes none of them off. Why, in figures: this model needs so much of the RAM or of the card, and without those there it would be so much (`lacks`, issue #755). A controller of before #755 names no memory, and the words name both |
| `why` is `unmeasured`: nobody leaves | each of `cells` is named and stays on the card, for nobody measured what it holds; stop it |
| `alone`, and somebody `leaves` | nobody measured what the one written to needs, and why (its settings were changed, or it never started well): the caravan first takes everybody off, by name, and then starts it |
| `leaves` is empty | who is on the card, and that there is room for this one too |
| some of those on the card leave | who is on the card, and which of them the caravan takes off |
| all of them leave, or a model of two cards is there or comes (`release_for_pair` asks for no figure) | they finish their answers and give the card up |
| null | who is on the card, and no promise: the controller's figures are not of now, or the card is in a swap for another |

So the words over the field, those under a message and the strip never disagree: all of them are the controller's one answer, the same before a message
comes and while it waits. Which memory is short — the card's or the machine's — is its word too (issue #755): `OnDemandWaits.lacks` puts `lacks` and
`without` in words, the same for `stuck`, for the queue on Routing and for the hover of the group's list («waits: needs 36 GiB of RAM, without A there would be
34»). The need is rounded up to a tenth and the rest down, so that two near figures never read alike. Where the controller names a memory with no figures — those on the
card may still leave, or its machine is silent — the words have none: «the machine is short of RAM». Of two cards that take the model it names the one that frees first (`place.card`); while it says none the words name both and promise
no single one.

The words advise a stop and no restart: one started again keeps its card, and the one that waits waits on (`StartsByHand`, rust/crates/admin/src/fleet/on_demand/by_hand.rs).

A start never measured is «not measured», no figure. `waitHtml` is what stands under a message that waits: `OnDemandSwap`'s strip, the same as
Routing's, with the last start's failure under it where there was one, or the reason in words (`why`): the queue's own, but the words above where nobody measured one of the two (`alone`, `unmeasured`) — «no
room left on GPU 1» does not say why everybody leaves, nor whom a person has to stop. `comes` says the card is promised to the assembly whatever becomes of the message. The field stands
open in every one of these states; it is shut only while a message waits. Pinned row by row, by the words seen, in `test_js_on_demand_talk.py`.

- Owns: nothing.
- Key exports: `OnDemandTalk`.

## launch-config.js

The launch builder's headless form fill. The new-cell wizard that used to live here — «＋ Add model» / «New cell» on a machine's
card and page and its three-step window (add-model.js, 1.3.638, the owner's variant А/А2 of 2026-10-25) — was removed whole on the
owner's word of 2026-11-12 (issue #11): "давай эту 'New cell' полностью уберем и окно это тоже уберем". A stopped ready configuration
with a Start is now the way to run a model again (#5/#6), and the cell editor's own form (remote-cells.js `CellForm`, the runner tabs
of llama-edit.js) is where a runner is added and started (docs/adding-a-runner.md). Nothing of the window remains: no `AddModel`,
no `ADD_MODEL`, no `WindowPick`, no `#addModelOverlay`.

What the launch builder (machine-build.js) still needs is not a window, and since issue #198 it is not a form either.
`LaunchConfig.of(launch, deps)` assembles the config of the cell to be from the launch's own data — its machine, engine, file and
the settings it runs with (`MachineBuild.launch`, `MachineBuild.settings`) — by the rules the cell form writes its Save with:
the defaults a new cell of that machine opens with (cell-defaults.js), what the model pick writes beside the model (cell-config.js
`ModelPick.writes`: the alias, the projector, the draft and the speculation it asks for), the set's fields over them (written as
`CellForm.set` writes them, `CellConfig.write`: a box written no value says nothing of itself — an optional toggle is left
unstated, a box the form states keeps what the cell was opened with, issue #122), the same reading of every field the form's Save
reads (`CellConfig.of`, with the launch's model already in its field: what a cell keeps may hang on its model, as the Loop of a
Qwen4 build does, #547), and `LaunchModel.config` last, the runner's own answer of where its model stands. The Start's own save
makes the cell; nothing is saved here, and a port handed along is no part of a cell to be (a cell has none until its scout leases
one at the start). It returns null when no machine, file or engine is named, or the engine is none the caravan knows — save an engine
whose engine ID starts by its own line (`deps.ownRow`: the line's stand-in row, own-line.js `OwnLine`, #721). Its parts
come in through `deps` (the real modules by default, read at call time — the board's modules import one another in a ring); a test
gives its own (scripts/test_js_launch_config.py, which also reads the built config back through the real `readConfigForm`: the cell
the form would save, field for field). main.js wraps it as `launchConfig`: a set of exact settings — one taken from an assembly —
is kept as it is (machine-build.js `MachineBuild.kept`, issue #122), and the config is checked as the form checks its own
(remote-cells.js `cellConfigChecked`; the rules are cell-config-check.js `CellConfigCheck.of`).

Before issue #198 this module filled the cell editor's form for the cell to be (`CellForm.fill(key, { pickModel: true, hidden: true })`)
and read the config back out of its inputs. The rules were the form's, so the builder had to borrow the form to ask them: a Start was
refused when the cell window held unsaved edits of another cell (the fill asked `mayFill` of it), and the config of a cell nobody had
opened depended on what the page's DOM happened to hold.

- Owns: the assembly order of one cell's config, and nothing else — every rule in it is shared with the form.
- Key exports: `LaunchConfig` (`deps`, `of`).

## own-line.js / launch-engine-verdict.js

The preview of an engine ID’s own command associates each expanded setting with its alias (#772). The settings row shows those words, including repeated arguments.

`OwnLine` — an engine ID that starts by its own line (issue #719), as the controller tells the build window (#721): `ownLine` of the ID's
row of `GET /api/aliases`, `{refusal, modelField, roleFields}`. `refusal` is the start's own answer (`LineRefusal` of the controller):
`noAdapter`, `unreviewed`, null while a start on the line goes; a word the page has no words of, and a row that says nothing of
`refusal`, are a refusal all the same (`engineIdLineRefused`), never a start. `row()` is the stand-in of the registry's row for a build
on the line of an engine the registry has no row of: the engine's id, the field the model file goes in (`modelFiles` that field alone)
and the fields of each alias role (`roleFields`, which the controller works out by the rule of the engine's runner row,
`RunnerRow::role_fields`) — the line is the start. `MachineBuild.engineRow` and `LaunchConfig.parts` (`deps.ownRow`) read it, so the
window goes the whole way on such an ID: quant, settings, place, save, power. `PlannedBuild.made` (build-values.js) is the one rule
that places a build's values: the registry's row where it says the fields of its roles, else the stand-in — a new build (the window's
Start) and a kept one (`PlannedBuild.of` calls it: `MachineBuild.keptBuild`, `PlannedBuild.read`) alike; an `ownLine` without
`roleFields` (a controller of before) leaves the build unplaced (`machinePlanNoRow`), never placed by a guess. The settings step's command asks `/api/llama-command-preview` with the build's
`engineId` and `hostId` (`LaunchLine.ask`): the ID picks the line where two IDs keep two versions of one engine, the
machine the folder of its version. The Quant step judges the picked file again on a switch of the ID (`MachineBuild.whole()` asks
the file's card): a file the new ID does not read keeps the build unfinished and stays picked, a file it reads keeps the build
whole. The board reads the refusal of now on a cell's row of `GET /api/topology` (`ownLine`, the same block): `CellControls`
withholds ▶ and says `why()` before any start is asked, and gives it back once the adapter is marked as read; the history of
refusals stays `startRefusal`. The row carries the weight formats the ID declares its engine reads
(`weightFormats`, #719 step 4), and `formatWhy(row, build)` is why the Quant step does not offer a build for it: the controller's word for
the build's file (`format` of its library row, `MachineModels.build`) is none of them. An ID that declares none is offered every file the
library counts as a model, as any engine since #720; a registry row is never refused by them. An agent's draft says the same
(`engine_id_format`, `DraftLine::format_reason`).

`LaunchEngineVerdict` — what the build window says of one engine ID (`MachineBuild.engines`): `ok`, whether it may be picked; `refusal`, why the ID
or its engine cannot be by itself; `unwanted`, that the owner blocked its engine for the model; `blockable`; and `ownModel`, that its engine picks
its model itself — which is said, and refuses nothing. An ID is refused only by what the controller refuses as well: an engine the registry lacks
and no line of its ID starts («Launch is not connected»), a line the controller refuses (`OwnLine.why`), the owner's block of the engine for the
model, the machine's gate (#223, #760). While nobody read which engines are blocked no ID may be picked (`unread`): it is no engine's own reason, so
it is said once, over the search. The owner's block is kept by the registry's engines (`domain/runner_presets.rs`): an engine without a row of it
is never blocked, and its tile's «⋯» offers no block. Pinned by `test_js_machine_build.py` (`section_own_line`; its negative: an ID judged by the
registry's row alone fails it).

- Owns: the reading of a line's word; the verdict of an engine card.
- Key exports: `OwnLine`, `LaunchEngineVerdict`.

## engine-boxes.js

The box of the build form that its engine answers for while the build says nothing: «the projector on the card» (#758). Engines differ: the
caravan tells llama.cpp and PrismML to keep it on the processor, and tells a fork added by link nothing, so its engine puts it on the card. The
engine's registry row says it as `optionalOn` (rust/crates/admin/src/domain/runner/row_json.rs), and the page reads every box by
`CellFields.toggle` (cell-plan.js).

- `EngineBoxes.draw(pfx, row)` draws the box again for another engine, called by llama-edit.js `applyCellKindUI`; a box the build states is left.
- Owns: how an unstated box of the form looks under a given engine. Key exports: `EngineBoxes`. Test: scripts/test_js_remote_cells.py.

## field-slots.js

The fields of the llama.cpp tabs that a build of another engine keeps as well (issue #730; the cache field before it). The tabs sit in a block
that every engine but llama.cpp and PrismML puts away, so such a field is ONE input moved between its home in a tab and a slot of the build's own
block («Поля сборки» in the window of the build, `#tr-ceilingSlot`, `#tr-conversationSlot`). One table, `FieldSlots.TABLE`, a row a field.

- `FieldSlots.place(pfx, row, nonLlama)` is the move, called by llama-edit.js `applyCellKindUI`; `clear` lets the slots go before the tabs are
  drawn again (form.js `renderFields`); `homeFor(field, pfx)` is the marker a tab keeps where the input comes back to.
- The memory ceiling (`MEMORY_CEILING_GB`) is kept by a build of every engine, so its row is `nonLlama`: the controller reads it from any
  build (rust/crates/rules/src/scope_ceiling.rs). A package whose start line stands alone saves it too: `readConfigForm` and
  `CellConfig.of` read `MEMORY_CEILING_FIELD` on that path (constants.js).
- Owns: where an input of a tab stands for a given engine. Key exports: `FieldSlots`. Test: scripts/test_js_llama_edit.py, test_js_form.py.

## form-fields.js

Which fields of a build its form shows, by the build's engine (issue #760). A build keeps words in fields its form has no input for: the variables of a
llama.cpp build, the own words of a build put on an engine whose start line takes none. The window «Удалить старые версии…» of /engines names the field a
folder's path is typed in and asks a person to take it out, so it says where the form has no such field.

- `FormFields.of(runner)` reads the registry row; `command`, `tabs`, `variables` and `line` say which panels the form shows, and llama-edit.js
  `applyCellKindUI` puts them away by the same words: the rule is in one place.
- `shows(field)` tells only the fields a path can be typed in: a typed command with its folder, the variables, the model with the files beside it, the tabs, the
  fields of a package's own start line. The numbers and the choices of an engine's own panel are not told.
- Whether a build on the values of its aliases still keeps a field is the controller's to say (`kept` of a place in `GET /api/engine-moves`): it knows the start
  line of the engine ID. engine-version-need.js `unshown` asks both, and claims nothing of a field where a controller of the release before says neither.
- Owns: which fields a form shows. Key exports: `FormFields`. Test: scripts/test_js_llama_edit.py (against the markup of static/index.html, for every
  engine of the catalog), test_js_package_fields.py, test_js_engine_move_windows.py.

## cell-config.js

A cell's config as data, with no form open (issue #198). The form and the launch builder write the same config, and each had its own
way of saying so until the rules were moved here, out of the DOM:

- `CellConfig.FIELDS` is the vocabulary — every field a cell's config keeps, one list from the field lists of constants.js (the form's
  Save writes them all, empty included). `CellConfig.of(values, runners)` is the reading of them: words trimmed where the form trims
  them, a box as "1" or "0", an optional box its config does not state as nothing at all (issue #122), `RUNNER` named by the cell kind
  when the cell names none, `PAGE_URL` kept only by a runner that serves a page, and no llama.cpp model, projector or drafter carried
  into a cell of a runner that reads its model elsewhere. `readConfigForm` (form.js) is this over the form's inputs; `LaunchConfig.of`
  (launch-config.js) is this over the fields a launch set wrote.
- `CellConfig.write(values, field, value)` is how a write lands on a field — `CellForm.set`'s rule, so the builder's fields and an
  operator's typing are written the same way.
- `Qwen4Build.of(row, model)` (#547) is a Qwen4-35B-A3B build of Strata's table: a runner whose row keeps the role `loop` in a field
  (`roleFields.loop`) and a model whose name ends with `.strata`, trimmed and in any case. It is the program's rule
  `Qwen4Builds::named` with `StrataRunner::BUILD_ENDING`; the page copies the ending because no answer names a build's files (the
  table rides with Strata's runner, in no registry row), and scripts/test_js_llama_edit.py holds the copy to the program's constant.
  The Loop switch is drawn by it (llama-edit.js `syncLoopSwitch`), and `CellConfig.of` keeps the Loop field «1» by it alone: a box
  left ticked under a hidden switch keeps no Loop, so the controller never refuses a start for a setting the operator cannot see.
- `Qwen4Build.takes(id, row, model)` (#556) is whether a launch of that model takes the meaning `id`. By it the table of a new build gives such a setting no control (#752),
  and the launch builder applies a set's values by it (`MachineBuild.applySet`, #561): a set is picked by engine, so a set with Loop
  reached a Flash-Next pack, and one with a reserve reached a Qwen4 build, whose start refused it. Such a value is written into no field
  of the launch, the step names it among those that do not go and the hover of the set's tile says why, and the set keeps it.
- `ModelPick.writes({model, row, runner, rowOf, artifact, current, follow, places})` is what a model pick writes beside the model: the
  alias (`ModelAlias`), the projector and its offload, and the draft. `ModelPick.speculation({held, row, runner, rowOf, current,
  draftChanged, places})` is what the fields of the speculation say about the draft the field HOLDS — the type it asks llama.cpp for
  (`DraftFile.cellType`), written into the field of the role `draft-type` of the runner (none on an engine without it, #651), the
  draft's layers on the cards (a pick of a draft file writes every layer, 999, into the field of the role `draft-layers`, as the line of
  fields said it for every draft file — llama.cpp's own default is `auto`; a pick that takes the file away takes the number), the depth
  (`DraftDepth`: the drafter's own block, else the model's own advice for `--spec-draft-n-max`) and whether the start speculates at all;
  the form asks it again with what its picker kept, since a `<select>` drops a value it has no option for. The depth's alias is no role,
  so `places` puts it by the one rule of advice (build-values.js `AdviceWrites`) into the fields of the alias of the build's engine ID
  whose command writes the flag; a depth no alias takes is named (`unplaced`), and the form's insight says it (`cell-remote-draft-depth`).
- `YarnAdvice.of(window, trained)` (#651) is YaRN for a window past the training as llama.cpp's flags: `--rope-scaling yarn`,
  `--rope-scale` of the window over the trained one (rounded up to hundredths) and `--yarn-orig-ctx` of the trained window. The caravan
  stretches no window by itself: the window field's chip (form.js `YarnChip`) writes it by the same rule of advice when pressed, reads
  whether it is set by that rule, and takes its three values away when pressed again. The form's pick applies these to its inputs
  (`maybeAutofillModelHelpersPfx`, form.js); the builder writes them into the config it assembles. `current` carries what the fields
  hold and what the last pick wrote there, so a value the operator typed survives.
- `ModelCompanions` is one rule for what the server pairs with a model, for what the pickers offer, for which saved companion is
  stale, and for what a pick writes — so nothing can offer a file it then drops. A runner that names its companions itself
  (`ownCompanions`) keeps the files the cell names. A runner that takes no companion at all (`CompanionTaking.takes`: its registry row lists the
  files the engine reads, `modelFiles`, and neither names the field nor says it by `ownCompanions`, `start.fields` or `llamaConfig` — Basalt's)
  has none put right, and a pick writes none for it: the file its saved build holds there is the build's own, and a form that changed it by
  itself made the build another build to the controller (its peak read `stale`, issue #712). A row with no list of files (vLLM's folder, a
  command) is put right as before.
- `CellConfig.modelsDir(config)` is where a config's files are read from (command-preview.js `effectiveModelsDir` asks it).

- Owns: the rules of a cell's config; the fields themselves are constants.js's, and the defaults a new cell opens with are cell-defaults.js's.
- Key exports: `CellConfig` (`FIELDS`, `TICKED`, `write`, `modelsDir`, `of`), `ModelPick` (`writes`, `speculation`), `ModelCompanions`, `ModelAlias`,
  `YarnAdvice`, `ToldWindow`, `YarnHeld`.

## settings-table.js / settings-row.js / settings-field.js / settings-note.js / settings-model.js / settings-main.js / settings-meaning.js / settings-scale.js / settings-view.js / settings-hands.js / settings-paint.js / settings-fit.js / settings-head.js / settings-command.js

The parts of the Settings step (issue #752; what it looks like is said in the machine page's section, «The Settings step»), the same for a saved assembly and for a new one. The two hosts read
their own records and bring a `SettingRow` per setting; nothing under them knows whose table it is. What a host hears of its table are its own hooks
(`hooks`: the attributes of a row, a group, a control, a tab …), so one setting is `data-cell-settings-value` in one and `data-launch-value` in the other.

`SettingRow` is all that is known of one setting: its alias and its command on the engine ID, the value, why it is refused, the number that comes by itself
(`auto`), the value before the change, the advice, what somebody else saved, where the value came from, its words in the command. `SettingsTable` says which rows stand
in which groups; `SettingsRow`, `SettingField` and `SettingNote` draw one. `SettingsMain` is the group «Main», `SettingsMeaning` finds its seven: by the role an alias
holds or by the flag its command writes, never by its ID or its name. The words under «3 · Settings» of the path read the same table (settings-line.js).
`SettingNumber` writes a number with its thousands apart from five digits on, and reads one so written; `WindowScale` and `ShareScale` are the two sliders.

`SettingsHands` has one listener of each kind for the page. A slider, «−», «+» and «×» write the box of their row and say `input` of it, so a host hears one thing: a word
typed into a field. It also has the tabs, the search, what is unfolded, and the words of the row under the hand, lit in the command. A row stays in its group
while the keyboard is in it (`SettingsView.stays`), and goes where its value has it once the press that took the keyboard is over.

A finger, or a pen, may be on a slider only to scroll the table by it. The browser moves the slider at the very touch, takes the gesture for its scrolling later
(`pointercancel`) and puts nothing back. So the word of the touch is held (`SlideTouch`) and said once the finger goes along the slider or is lifted from it: a gesture that scrolled
changed nothing — no edit, no draft made or lost, no question to the controller, the keyboard where it was. Where the browser takes a slider that is already being drawn, the word before
the touch is put back. The page is not drawn anew under a finger on a slider (`busy`, read by `topologyInteractionActive`): the keyboard, which holds the drawing back for a mouse, comes
to the slider only when the finger draws it. A mouse says its word at the press.

A table thrown by a finger flies on by itself, and the next finger is put on it to stop it, wherever it comes. The browser tells of no gesture taken then. So a finger that came while the
table flew says nothing when it is lifted from a slider: the gesture before it was taken to scroll (`thrown`), and something scrolled less than 200 ms before it came (`rolled`, `STILL`) or
what the slider stands in scrolled while it was there. Gone along the slider, it draws it. A scroll of the page's own, with no gesture before, is no flight. The mouse some browsers make
up after a finger moves no slider (`echo`).

`SettingsPaint` writes a drawing over the old one in place (in-place.js): the field under the hand is the very same element before and after, a box is told its value only
where it says another one (`HeldControl.holds`: «0.» is the number 0 being typed), and the row under the hand, or the first one seen, is held at its height. The board's own drawing of the
stage goes the same way (`over`, machine-models.js `patchBuild`); one that writes the whole block (a change of the assembly's state) gives the scroll back. `SettingsFit` measures whether the
buttons of a list fit their column, and whether the block is so low or so narrow that the step scrolls whole (`is-whole`), in the same task the table was drawn in, and keeps the
answers for the next drawing. The stylesheet asks for no height of the block: the page weighs it by its floor first, and a rule of a low block would hold for that moment of every
layout, its boxes made anew and a slider taken from the hand that draws it.

`SettingsView` is how a person has one build's table open: the tab, the search, what is unfolded. It lives as long as the page. The tab is chosen once, at the first drawing: «All N» where under «Main» there is nothing
to show. `SettingsHead` draws the facts with the search and the acts, and the lines about the whole step; `SettingsCommand` the launch command, folded to the words of the
settings and the build's own ones, unfolded whole, each word in the colour of its source.

Pinned by `scripts/test_js_settings_step.py` (the table by itself), `scripts/test_cell_settings_css.py` and the tests of the two hosts.

- Owns: `SETTINGS_HANDS` — the hosts joined, the row lit, whether the mouse is down, the fingers on the sliders; `SETTINGS_FIT` — the settings whose variants stood as a list, and whether the step scrolled whole. A `SettingsView` belongs to its host.
- Key exports: `SettingsTable`, `SettingsRow`, `SettingField`, `SettingNote`, `SettingRow`, `SettingsMain`, `SettingsMeaning`, `SettingNumber`, `WindowScale`, `ShareScale`, `SettingScale`, `SettingsView`,
  `SettingsHands`, `SETTINGS_HANDS` (`join`, `bind`, `drawn`), `SettingsPaint` (`write`, `over`, `drawn`, `scroller`, `seek`), `SETTINGS_FIT`, `SettingsHead`, `SettingsCommand`; isolated-words.js `IsolatedWords`, `IsolatedPhrase`.

## cell-settings.js / cell-settings-step.js / cell-lines.js / settings-id-grid.js

The settings of a saved assembly, edited in the Settings node of its block (1.3.625). Since issue #195 this is the whole way to them: the cell's dialog is removed. Since #650
step 4 the step says a build by alias, and since #752 it is the table above. `CellSettingsStep` draws it (cell-settings-step.js); `CELL_SETTINGS` holds the form, the edits, the
presses and the asking.

`reading(key)` makes the rows of a build. Its values are what the form holds, or, for another build, what the board says of it. A build that keeps no values shows none: one still on its fields of an engine ID whose
builds start from values says the values the controller's move makes of its fields (`BuildDraft`), and «Put the assembly onto these values» takes them, for «Apply». An engine whose
builds start from their fields says so, and its settings are the service fields. The page reads no `aliasFields` of `GET /api/aliases` (R0,
`scripts/check_front_dictionary_reads.py`): on a build on fields a field is an alias's only as the field of a role the alias holds.

The step takes the form as soon as it stands on the page (`mounted`, `take`), whatever opened it. It does not when nothing may be changed now, and when the form holds another build
with edits not applied: those are never let go without a question (`open`, `leave`).

The engine ID in the facts opens the picker: the grid of engine-id-grid.js (`settings:<key>` its box), drawn by `SettingsIdGrid`. Any ID but the current one is tried first, and the trial says
what taking it changes: the settings that have no command there, the values its commands do not take, the advice that cannot be placed, and whether the build stays on its values — asked of the controller for the
config «Take» would leave (`POST /api/aliases/basis`, `BuildLineSources.basis`: the save's own decision, the code `LaunchLines::tried` runs without writing). A pick is not applied until «Apply», and the bar
names it. No ID is refused for the model's file (#720); one whose engine the registry lacks is shut, with why.

`CellLines` is the launch command of a build as it stands, asked of the controller (`/api/llama-command-preview`): for the build in the form with what is not applied, for any other as it is saved. A question goes
250 ms after the last change, one a burst; until its answer comes the former words stand dim, and an answer to an older question is let go. A refusal is said in the controller's words. The page builds no
command of its own: its copy of the builder drew, after #651 step 1, a line no start runs. The key of the engine's API is said by dots, `--api-key ••••` (`ShownLine`); the key itself stays in the config, which
the form saves back. The launch command is asked with the machine's own folder of models where the record names none (`NewCellDefaults.housed`).

The service fields, the build's own fields and its own words stand in the place of the table: the one form node (the `hostId` seam of #196, remote-cells.js) moves into a host inside
the step, which no drawing writes over (`data-in-place-kept`), and goes home (`#cellEditorHome`) when the table is asked back. The fields the settings above already show are put away there, and the empty ones
are counted with «Show all». A build of no engine ID keeps the form's tabs, its only way to an engine.

What the person changed is named in the bar under the card, three names and «and N more», with «Discard» (the form filled again, from the record saved now) and «Apply» (the form's own save, its question and
its answer). What the change is, what «Apply» writes and what somebody else's change does to the open step is build-edit.js; the bar is settings-bar.js; both below. A build may trust the model's own code from here (`trust`: the alias of the role
`trust-model-code`, or, on fields, the field): an edit as any other.

The map is a second `PlacementPanel` drawn from the form (memory.js `mountPlacementMap`). The form's filling and saving are heard through `CellForm.on`, and the
form moving between hosts — `moved` — redraws the step. `CELL_SETTINGS.followBoard` is told every reading of the board.

Pinned in `scripts/test_js_cell_settings.py`, `scripts/test_js_settings_merge.py` and, by hand in a real Chrome, by the tests «The Settings step» names.

- Owns: `CELL_SETTINGS` — the build the form holds (`key`), what the person changed of it (`edit`, a `BuildEdit`), how each build's table is open (`views`), what the board said of each (`cells`), the commands as last answered (`lines`, a `CellLines`), the picker and its trial, the
  reading of the aliases, whether a save is under way.
- Key exports: `CellSettings` (`HOOKS`, `provenance`, `engineName`, `engineWords`, `codeOf`, `trustOf`), `CELL_SETTINGS` (`tell`, `html`, `footHtml`, `reading`, `holds`, `open`, `take`, `leave`, `setValue`, `takeAdvice`, `trust`, `apply`, `discard`,
  `pending`, `followBoard`, `mounted`, `paint`, `bind`), `CellSettingsStep`, `CellLines` (`follow`, `said`, `of`, `gap`, `forget`), `SettingsIdGrid`.

## launch-settings.js / launch-settings-step.js / launch-rows.js / launch-line.js / launch-flags.js / launch-draft.js / settings-set-tiles.js / launch-set-names.js / maker-text.js

The settings of a new assembly (issue #752). `LaunchSettingsStep` draws the step off the build window (machine-build.js); `LaunchSettingsPanel` has its presses and what is not of a drawing: the questions to the controller, the windows of
the sets, how the table is open (`view`, one for each model and engine).

`LaunchRows` says of every setting whose value the launch starts with: the person's change (`edit`), the set's, or the caravan's — what the caravan adds under a set (`MachineBuild.caravanValues`), the model's window among them.
The fact «Starts with», the groups of the table, the bar and the refusal of a start (`MachineBuild.refusal`) read it here, so their numbers are one. A value of the set that does not go is named with why (`lost`): the set keeps it, for where it does. A
word the person typed that its template refuses stops the start until it is put right (`wrong`). A setting the launch's model takes none of has a row with no control and says so (`barred`).

`LaunchLine` asks two things of the very config a start would keep: the launch command, by `CellLines`, and the memory ceiling, by `RamPlanAsk`. One question for a burst of changes; the former ceiling does not stand while a new one is counted («counting…»), the former
command's words stand dim. With another engine ID, file or machine they do not stand at all: they would be another launch's. `LaunchFlags` holds the flags of the launch against the help of the engine on that machine, or of the build the caravan was checked
with, and says which.

`LaunchDraft` is what a person changed over a set. The set is never changed. There is one draft for a model and an engine, in the browser (launch-preferences.js), and it waits on its tile while another set stands. It holds all its values and its base: the
key of the set it grew from, with the values that set had then. By these a change is told from a value that was there, whatever was saved into the set since. «Discard» and «Delete the draft» put the base back. A draft with no change left ends by itself.
One made over a build's own set says so (`whole`): the caravan adds nothing under it. A draft kept by an earlier version has no base, or only the id of a person's own set, and is read as before.

`SetTiles` draws the sets in their order: the maker's, the caravan's defaults, the person's own, those of the model's saved builds, the draft. A tile (`SetTile`) is two lines: the name (`LaunchSetNames.of`, the one place a set is called by, wherever it is named) and the main of the values the launch
would take of it — all up to three, else two and how many more —, or why it cannot be taken. The hover names them all. `MakerText` is the maker's own words, whole, in a small window.

Pinned in `scripts/test_js_launch_settings_step.py` (the step and its presses), `scripts/test_js_launch_settings.py` (the build window and the rules), `scripts/test_js_launch_sets.py`, and by hand in a real Chrome by the tests «The Settings step» names.

- Owns: `LaunchSettingsPanel` of `MACHINE_BUILD` — the views, the last question of the launch (`line`), the editor of sets. The draft and the names are the browser's (launch-preferences.js).
- Key exports: `LaunchSettingsPanel` (`bind`, `html`, `mounted`, `paint`, `blocks`, `blockEngine`), `LaunchSettingsStep` (`HOOKS`), `LaunchRows` (`rows`, `counts`, `changed`, `lost`, `wrong`), `LaunchLine` (`follow`, `said`, `ceiling`, `unsent`), `LaunchFlags`, `LaunchDraft`, `SetTile`,
  `SetTiles`, `LaunchSetNames`, `MakerText`.

## build-edit.js / train-places.js / saved-now.js / held-control.js

What a person changed in the settings of a saved assembly, and what «Apply» writes of it (issue #750). The controller replaces a record with what it
is sent: the config, the values by alias ID, the engine ID and the cache switch. Until #750 the page sent what the form reads. The form has no
field for the train's cards (`trainLayout`), so every «Apply» wiped the projector's card, and a draft with its own card was refused with 409. The
form also writes its defaults over what the record leaves unsaid, more than 120 fields for a short record made through the API. And it was filled
once: what somebody else saved since then was put back.

`BuildEdit` keeps three things: the record the form stands on (`record`), what the form read of it (`base`), and what the form says now (`now`).

1. The person's change is the difference of the last two (`mine`). What the form fills by itself is in both, so it is no change.
2. A save writes the record saved now with that change over it (`over`). A field the form does not know stays. A field that is gone with
   another model or another engine goes from the record too.
3. The person's word on a part of the train is a number: the part keeps the place it is saved in.
4. `TrainPlaces.kept` lets a place of `trainLayout` go with its part. All of them go when the person moves the model or changes the engine:
   the controller refuses a place that names a part no card has (`check_companions`). The draft's card is named twice, in the list and in the value of
   the role `draft-device`, and goes from both.

`submitRemoteLlamaStart` reads the board once more after the person's «OK» and builds the request of that reading. No reading, no save: the page says the
error. An assembly gone from the board meanwhile is not saved. A new assembly and one that waits for a choice (`buildAdoptRefused`) have no record to
compare with (`recorded` answers null) and are saved whole, as before.

Two tabs may hold one assembly, and the save of the second must not wipe the first's (issue #787). `kept` is the record the words were typed over, as the
controller said it last: a reading of the board, or `saved` in the answer to this tab's own save. It goes with the save as `read`. Where the controller keeps
another one by then, it writes nothing (409 `buildChangedMeanwhile`). The page reads the board, keeps every word typed and says that the assembly was changed in another
tab, with the names of what is changed as the table has them (`CellSettingsStep.changedBetween`). The words then stand over the record of now, so the second
«Apply» writes them over it. A change the open form had heard of in time (`tell`, below) stops no save. A save of the train says `read` too
(`TrainChange`), and lays its change over the record of now by itself.

Every reading of the board that landed is compared with `record` (`CellSettings.followBoard`, `told`). What somebody else changed comes into the open form
(`tell`), what the person typed stays. The other hand may be another browser, or the train, the plan's start and the model list of this very page.
One number is written into its own field: the caret, the scroll, the search and the open half stay. Another model or engine, or a word a list does not
offer, fills the form again with the person's words laid over it. A reading that set out before the answer to the page's own save is passed over
(`SettingsRun.waits`), and so is every one while a save or its question is under way.

When both changed one setting, the typed word stays and a line under it says what is saved: «Currently saved: 2048» (`SavedNow`, hook
`cell-settings-saved-now`), for as long as the two differ. No value saved is said as that, and a secret is not written out. The line describes
its control (`aria-describedby`). «Apply» writes the typed word, «Discard» shows the saved one. The same word typed by both is no change.

`HeldControl` keeps the keyboard where it was when the settings are written again: on the same field with its caret, on the same segment of
a switch, on the same button. Under the settings stands the bar (settings-bar.js). «Discard» or «Apply» pressed by a key goes with the bar or waits for an
answer: the keyboard then stands in the bar's place, and the next Tab goes on from there.

`HeldPress` keeps the rest of what a hand holds, wherever on the machine's page it stands (issue #764): the «⋯» lists that stand open, the rows a person
unfolded (`details[open]`) and the press the keyboard is on — a figure of the machine's head, a cell on the map, the build's «⋯», the cargo. A drawing
used to shut and drop them, and one comes with every fall of a cell. Each is known by its name in the markup (`PoolLive.addressOf`, pool-live.js): its
`data-` attributes, and the `data-t-id` of the block it stands in. So nothing opens in the place of one that is gone, and one that has no name is not
guessed at. `MachinePanes.replace` and `MachineModels.patchBuild` ask for it before they write, and give it back (`back`) last: what knows more of itself —
a field with its caret, a node of the path — has the keyboard already, and keeps it. A list is shut by the press on what was chosen in it, and no drawing does that for it:
the note's button (`CellNote.bind`) used to keep its press to itself, and the «⋯» it was chosen in stayed open.

If the controller saves the settings but the scout does not confirm the autostart change, `BuildEdit.saySaved` warns the operator.

One limitation remains. If someone replaces the engine during editing, a field typed for the previous engine goes with that engine's fields.

Pinned in `scripts/test_js_build_edit.py` (the three records, on hand-made ones), `scripts/test_js_settings_merge.py` (the real tab, form and save over a
page double: the whole request, somebody else's change, the keyboard) and `scripts/test_js_remote_cells.py`.

- Owns: nothing of the page; a `BuildEdit` belongs to the tab, a `HeldControl` and a `HeldPress` live for one drawing.
- Key exports: `BuildEdit` (`NOTHING`, `OF_MODEL`, `recorded`, `readBy`, `changed`, `between`, `any`, `mine`, `pending`, `copy`, `over`, `reads`, `stand`,
  `tell`, `met`), `TrainPlaces` (`KEY`, `kept`), `SavedNow` (`words`, `id`, `html`, `under`), `HeldControl` (`ROOM`, `BAR`, `in`, `back`),
  `HeldPress` (`back`).

## settings-bar.js / settings-run.js

The bar under the card of the Settings step (issue #652; of a new assembly too since #752). `SettingsBar` draws it and keeps it out of the way of the hands. It used to be the last line
of what the stage scrolls: on a window of 1877 × 952 its buttons lay 590 px under what was seen. The Settings node now has two parts
(`CellStage.paramsHtml`): the step, whose table scrolls by itself (`data-setting-list`), and the foot under it (`data-setting-foot`), which sticks to the lower edge of what
is seen of the block (launch-path.css). So the buttons are on the screen wherever the list or the page is scrolled. With nothing to say the
foot is empty and takes no room. It is made at every drawing of the block, as the table over it is (`CellDetails.foot`): a reading that changes nothing of the lanes writes the block over itself
with the details of their last drawing, and a foot kept in those took the two buttons away from a change made since. It names what was changed, three settings and «and N more» (`names`), in the order of the table, «Main» first (`SettingsMain.inOrder`), and after them why a value
is not taken: its row may be scrolled away.
Its place stays on the page all the same, a group named «Settings»: the keyboard of a button that is gone, or waits for an answer, stands there (`paint`, `answered`; issue #750). Its coming moves nothing, with one exception: a field that has the keyboard and would lie under the foot is
brought clear of it (`keep`), by just what the foot hides of it. A press moves the list only when it is on such a field itself, half under the
foot: the whole field comes in sight. A press in any other row leaves the list where it is — «▾» (it takes no keyboard, so the field typed into
may be far out of sight), a value of an open list, a star, the row's name. The words take two lines at most, three in a narrow block; the rest
is scrolled to inside them and is whole in the hover.

After «Apply» over a running process the same place says «Saved. Takes effect after the model restarts.» (`savedHtml`), with no button: the
owner decided on 2026-12-22 that the page offers no restart there. It stands as long as that process runs. A new change takes its place with
the two buttons, and «Discard» gives it back. A model on its way is no different: its start had read the settings before the model was copied
or read, so a save made meanwhile waits for the next one. Of an assembly that stands, and of one whose process runs on these very settings, the same place says «Saved.» (#752). From the press on «Apply» to the
end of the save it says «Saving…», and both buttons are shut.

Of a new assembly the bar says what the person changed and that the launch takes it without saving, with «Discard» and, for an administrator, «Save as a set»: nothing there waits to be applied. Where the browser
does not keep the draft, the bar says that too.

`SettingsRun` decides whether there is such a line. When the page says it and when it stops is `SavedRun` (saved-run.js), the page's one memory
of what a process runs; the train under the map keeps its own place in it, and the line stands only where «Apply» was pressed last. What is
compared there is told by `SettingsRun`: two records of the board cannot be compared as text. A field typed and brought back stays in the record as
an empty word or as the default it was shown by, and the form reads both records alike. So a record and what
the form reads of it are the same settings (`filled`), and so are the record sent, what the form reads of it and the record that came of it (`saved`, `read`). The
places of the train's parts (`trainLayout`) are no field of the form and are taken from the record (`ofForm`): a projector moved to another card is another start (issue
#750). The values of the process brought back and applied leave nothing to wait for: the line is «Saved.». An empty field is no field, the order of the fields
says nothing, and the role words the controller lays over a record (`AliasRoles.KEY`) are left out. The cache switch is not counted, as the
step does not count it as a change.

A reading of the board that set out before the controller's answer may still say the settings of before the save. It is told by the numbers of
the readings (`TOPOLOGY_READINGS`, state.js) and is not believed, so the line does not blink. Every reading that landed is followed
(`CellSettings.followBoard`), for every assembly, also with the tab closed. A reading never puts another foot in the place of one with its buttons: one
of them may have the keyboard. Where the block is written over itself, the new words are laid over the old ones and the buttons stay the same (in-place.js).

The board's `restartPending` compares the saved build with the launch (#772). The controller keeps the same settings fingerprint as a
measurement, including the engine ID, and in the record of the run one of the line those settings start (`runsOn.line`, #787). It takes the build sent at a
successful start. A machine that starts an assembly by itself asks the controller first, and that run goes by the build of the answer. Where nobody answered, its
watchdog starts the fallen process as it ran: the fingerprints of the run before stay, and the page asks for a restart where other settings are saved (#793). Any
other run begun elsewhere takes the build at its first report.

A restart is asked for where both fingerprints are others. A field may change and leave the line as it was: a switch said «off» whose command has no word
for off, the metrics said as the start says them by itself, a field of before a build's move onto its values. The process already runs that line, so the page
asks for nothing. A build that starts from its fields goes by its settings alone, and so does one whose line nobody can say: an engine ID that is gone, a value
its engine refuses. An alias or an engine ID changed under a run is no save of its build and asks for nothing either.

The answer of a save (`save-config`) carries the same word, so the line under the form and the board never say two things. Without it, on a machine that
does not say that the process is up, the page compares the two records by itself.

A change before the first report cannot be distinguished for a start at the machine's boot that no answer reached: the machine goes by the request it kept. A
process already running before this comparison was kept may have no fingerprint. With no comparison the page uses its own observations. A reading asked before a
save cannot overrule it. A settings file changes the saved build and never the launch it is compared with (#787): after a load the page asks for a restart where
the two differ.

Pinned in `scripts/test_js_settings_run.py` (which settings are the same, and the readings), `scripts/test_js_cell_settings.py` and `scripts/test_js_launch_settings_step.py` (the bar of either kind),
`scripts/test_js_remote_cells.py` (`settings_*`: the whole way with the real form and save), and in a real Chrome, by hand,
`scripts/test_js_settings_bar_chrome.py` (where the foot stands in four windows and six languages).

- Owns: `SettingsRun.kept` (one per assembly the board named: which words are the same settings, and what was saved and not read back yet).
- Key exports: `SettingsBar` (`HOOKS`, `NAMED`, `html`, `placeHtml`, `barHtml`, `names`, `savedHtml`, `follow`, `paint`, `answered`, `keep`, `bind`), `SettingsRun` (`follow`, `filled`,
  `saved`, `waits`, `line`, `words`, `ofForm`).

## build-values.js

The values of a build by alias, as the build form reads, writes and shows them (#650 step 4). One job a class: `AliasValueCheck` — whether
a template takes a value, the controller's verdict (template.rs `check_value`) for the same value; `BuildValueFields` — one engine ID's
aliases in the order of /params and the fields each keeps its value in on a build still on its fields: the fields of the role it holds
on the ID, by the engine's registry row (`roleFields`; #651 step 5.4c, R0: the role is the one link between a field and an alias, and
an alias that holds no role keeps its value in no field) —, the reading of a config into values and refusals (`read`, the translation's
`value_of`) and the fields to write for a value (`write`); `AliasLineWords` — the number the launch takes where an alias has no value (`auto`: the model's window, the place's threads), and the hint of its template;
`ModelAdvicePlaces` — the model's advice (llama.cpp's flags, `advice` of a library row, models/advice.rs) placed in the one alias whose
command writes the same flags, and the advice not placed, named; `BuildLineSources` — the source of each word of the line, by the field the
controller says made it, or by the alias the answer names for it (`aliases`); `AliasCatalogReader` — the page's one reader of `GET /api/aliases`, for the form
and for a new assembly. Who asks for the launch command, and when, is cell-lines.js. `scripts/test_js_build_values.py`
holds the reading, the writing and the checks to the controller's half in `contract/build_values.json`: saving the form gives the values
the translation of the fields reads.

- Owns: `AliasCatalogReader.PAGE` — the page's one reading of the aliases.
- Key exports: `AliasValueCheck`, `BuildAliasValues`, `BuildValueFields`, `PlannedBuild`, `BuildDraft`, `AliasLineWords`, `ModelAdvicePlaces`, `AdviceWrites`, `BuildLineSources`, `AliasCatalogReader`.

## alias-settings.js

For a package with its own start line, the registry returns `start.fields` with both substitutions and switches, each once. The manifest separates the two lists.

The rule of one alias of a new launch (#651 step 5.4c): the page reads no dictionary, so an alias is said by its own words, and no field of a build stands behind it. `AliasSettings` is a
rule without state. `defaultWord` says what is decided where an alias says no value, by the role the alias holds, never by its ID: the trained window for the holder of the window, the place's
threads for the holders of the threads, the engine's own word for the rest. `flags` are the flags its command writes. `value` reads a typed word as the value the launch keeps: an empty window
is the model's own (0) only on an engine of llama.cpp's config. Its row is the table's (settings-row.js, #752), and whose value stands in it is said by `LaunchRows`.

- Key exports: `AliasSettings` (`defaultWord`, `flags`, `value`).

## split-mode.js

One value of llama-server's `-sm/--split-mode`, and what it means to say it: the labels, the
one-line hint, and the value a fresh multi-card selection gets. The four legal values live in
`constants.js` with every other field's value set (`fieldChoices.SPLIT_MODE`, which also fills the
Devices field's datalist); this module owns their meaning, so a fifth mode llama.cpp adds is named
in one place. `layer` hands whole layers to each card, which then take turns; `row` and `tensor`
cut every weight between the cards so they work at once — `SplitMode.PARALLEL`.

`SplitMode.DEFAULT` is `layer` (Pipeline): llama.cpp's own default, and the one mode that starts on
every build. It was `row` ("tensor by default", asked for 2026-09-21) until the campaign of
2026-10-17: on the machine with a 3090 and a 5090 (llama.cpp b1141) every start with `row` died on
"device CUDA0 does not support split buffers", so the first multi-card choice — a click on the
cards — was the one that could not start. `classifyLlamaError` now names that failure on the card. The cause is upstream: llama.cpp
removed row split from its CUDA backend on 2026-07-06 ("CUDA: remove -sm row, refactor cuBLAS", #24216) and left the flag, so
on an NVIDIA build from then on `row` cannot start; the "Tensor" tile stays for older builds and says so in its own hint
(`splitHintRow`, naming the two tiles that work).
Llama 3.3 70B there, 300 tokens: `layer` 25.8 t/s, `tensor` 32.0, `tensor` with a split by the
cards' sizes 36.0; `tensor` is marked EXPERIMENTAL by llama.cpp, so it is one click away and not the
default. A mode already chosen survives re-picking a card; only a blank or an unknown value is
filled in. A value llama-server does not know is said out loud under the buttons with none of
them lit, rather than drawn as a fourth mode that simply is not highlighted.

`evenByDefault` says which mode cuts equal parts when no `--tensor-split` is given (`tensor`;
`layer` and `row` follow the cards' free memory), and `suggestedSplit(cards)` is the split to write
for it: the cards' sizes in GB, empty for equal cards (within a tenth), one card, or a size nobody
reported.

- Owns: nothing mutable.
- Key exports: `SplitMode` (`known`, `parallel`, `evenByDefault`, `label()`, `hint()`, `forCards(n)`, `suggestedSplit(cards)`, `html(hook)`).

## favorites.js

Starred launch-form fields: a global set persisted server-side via `/api/config-favorites`.
Canonical inputs stay in their home tabs (they are what `readConfigForm`/preview read); the
Favorites tab shows lightweight proxy controls that two-way-sync with the canonical input by
dispatching its events. Drag-to-reorder included. A list the controller refuses goes back to the last one it took, star and
order, and the refusal is said; a press made meanwhile sent both, and its answer decides for both (#769).

- Owns: the favorites set (module-local, server-persisted).
- Key exports: `getFavFields`, `toggleFavorite`, `attachFavStar`, `renderFavoriteMirror`, `refreshFavoritesPanel`, `wireFavoriteDnd`.

## command-preview.js

The cell editor asks `/api/llama-command-preview` for the selected runner with `runnerCommand: true`, its current fields and its machine.
`renderCommandPreview(pfx)` debounces edits for 160 ms and ignores stale replies. The command pane shows the controller's `command` text.
The script pane takes its path from `tokens`. Without a command the editor shows one line with the reason.

For llama.cpp cells the editor shows the returned tokens as a diff against the saved command. Hovering a token uses the controller's `owners` to identify the field.
The baseline comes from `setEditCurrentCommand()` when the form opens and from `SavedCommand.drawClient()` after an Apply (#388).

- Owns: `_cmdPreviewTimers`, `_cmdPreviewSeq`, `_cmdBaselineTokens` (per-prefix).
- Key exports: `renderCommandPreview`, `renderPreviewTokens`, `splitCommand`, `lcsPreviewIndexes`, `effectiveModelsDir`.

## alias-roles.js

The page's one reader of what a build says for a role (#650 step 3) — the page's side of `BuildRoles` in
`rust/crates/admin/src/domain/aliases/role_values.rs`, by the same three answers: a word; `unset`, an alias holds the role and the build
gives it no value; `noHolder`, no alias holds the role. `AliasRoles.of(row, config)` reads a build of the engine of registry row `row`: a
build on fields in the fields the row names for each role (`roleFields`, written by the controller's `BuildRoles::fields_by_role` — the
page keeps no copy of that rule), a build on values in the role words the controller laid on its config (`roleWords`). `raw(role)` is what
the build keeps for the role as a place read its field (`null` unset, `undefined` no holder), `value(role)` the answer, `word`, `on`,
`pair` (the K and V halves of a cache), `unheld(roles)` the roles a reckoning took as an empty field. The role IDs the page asks by are
written here and nowhere else on the page (`scripts/check_alias_roles.py`); `LLAMA_FIELDS` are llama.cpp's fields of the placement where
no registry row is at hand (`placement.js`, `machine-plan.js`, `machine-head.js`), held equal to llama.cpp's row by
`scripts/test_js_alias_roles.py`. A role no alias holds is said by name, never drawn as a nought: `unheldWords` under the share bar of a
build on values (`CardShare.note`) and beside the parts of the RAM plan (`RamPlan`, the controller's `rolesUnheld`); `namedIn` lets
`errorWords` (i18n.js) say a refusal the controller names by a role ID (`aliasRoleNoHolder`, `aliasRoleNoField`) by the role's name.

- Owns: nothing; the facts are the registry row and the build's config.
- Key exports: `AliasRoles`.

## model-code.js

Whether a model loads with its own Python code, and whether a start of it is refused for that (issue #154) — the browser's copy of
`OwnCode` in `rust/crates/admin/src/domain/own_code.rs`; `rust/crates/admin/tests/contract.rs` and `scripts/test_js_model_code.py` run both
against one table of cases (`contract/model_code.json`). `ModelCode.need(row)` is what a row of the library says — `customCode` true or false,
null for a row that says nothing (a folder whose files did not all answer — not known, never "it needs none"); `ModelCode.field(runner)` the config field a registry row names for
the role `trust-model-code` (`AliasRoles`; vLLM's `TRUST_REMOTE_CODE`, none for llama.cpp or a launcher of its own); a `ModelCode` of the
need, the runner and the launch's fields says `refused` — the need known, the trust not on by role (`1`, `true`, `yes`, `on`, as the controller
reads a switch; a role no alias holds gives no trust) — and `state`, what the Settings node says: `needs`, `trusted`, `unknown` or nothing. `ofConfig(config, runner, rows, artifacts,
modelsDir)` (issue #167) is the same question put of a saved or edited config: the library's row of the model the runner's `modelField` names
— by its place among the models or its path under `modelsDir` — and `null` where there is nothing to say: a runner that carries no trust, a
model no row is (an HF repo id among them), a config.json nobody read. Nothing is refused on a guess, as nothing is by
`fleet/start.rs trusts_its_code`. It is a static of this module, not of the list page: the board asks it of a cell, the cell's form of its
fields. `refusal(name)` says why there is no
start, in the key the controller's own answer names (`startCodeRefused`), and is the words a withheld ▶, a Power's line and the refusal's toast
all say. The launch being built has words of its own (`launchCodeRefused`, `LaunchTrust.words`): they stand beside the press that turns the
trust on (issue #703). The Settings step of either kind of build says it by `bvCodeNeeds`, with that press beside it (`SettingsHead.codeHtml`, #752); the cell's form, where the field of the trust is the box in front
of the operator, by `launchCodeNeeds`.

- Owns: nothing; the facts are the library's rows and the launch's fields.
- Key exports: `ModelCode`.

## kv-cache.js

Which pair of flash attention and V cache type llama.cpp starts with — the twin of
`KvCache` in `rust/crates/rules/src/cell_config.rs`; `rust/crates/admin/tests/contract.rs` and `scripts/test_js_kv_cache.py` run both
against one table of cases (`contract/kv_cache.json`), and `scripts/check_kv_cache_rule.py` holds the rule to one home per language.
`KvCache.refusedType(roles)` is
the quantized V cache type a build pairs with flash attention stated OFF, `""` when the pair starts; it reads the build by role
(`AliasRoles`, #650), so a build on values is refused as its build on fields. `KvCache.refusedRole(roles)`
names the role refused — the model's own `kv-cache` first, then the draft's `draft-kv-cache` (issue #202: the draft
context is held to the same rule, and the K half of either cache needs no flash attention).
`submitRemoteLlamaStart` (remote-cells.js) says it at Apply — "The V cache type q8_0 needs flash
attention…" for the model's own cache, the draft's own words (`kvDraftCacheNeedsFlash`) for the draft's — before the confirm, for the llama.cpp runners only: the fields mean nothing to the
others. A new cell's form opens with flash attention ON (the machine's own setting, when it has
one, wins): with the form's q8_0 caches it offered the pair llama.cpp stops at. A cell that did
crash on it names the cause on its card: `classifyLlamaError(raw, tail)` reads the crashed run's last
lines, where llama.cpp says it, not the line the scout picked ("exiting due to model loading error"). The same
reading names MTP asked of a model without MTP layers ("This model has no MTP layers": a `draft-mtp` type with no
draft file, 2026-10-17) and, apart from the embedding-size mismatch ("Wrong mmproj"), a file given as mmproj that
could not be read as a vision projector at all ("The vision projector could not be loaded", `Failed to load CLIP
model`): damaged, not a projector, of another model or a newer kind than this llama.cpp knows. And a split
by rows this build cannot do ("This llama.cpp cannot split a model by rows": `device CUDA0 does not support split
buffers`), whose hint names the tiles as the page does ("Pipeline", "Tensor + KV").

Issue #161 added three more causes to the same reading, and took one guess away. An architecture this build does not know
("The engine does not know this model's architecture": `unknown model architecture: 'qwen4exp-mtp'` of an MTP draft head) says
that, and its hint says plainly that re-downloading the file changes nothing — what is old is llama.cpp, and an MTP head newer
than the engine is dropped or the engine is updated. A start the machine could not begin ("The start command could not be run":
`status=203`, `Failed to locate executable`) and a port another process holds ("The port is already in use": `address already in
use`, `failed to bind`) are named from the log too, and `permission denied` is deliberately not among their needles: those words
come from a directory as well as from a program, and guessing at them is the defect again. The guess that went is `failed to load
model`: llama.cpp ends EVERY load that failed with that line, so it sat in the not-found rule and turned an unknown architecture,
a bad tensor table and a model that did not fit into one sentence — "model file missing or unreadable — re-download it", and the
operator went to re-download a whole file. A missing file still says itself (`No such file or directory`, `failed to open`), and
now has a hint of its own, naming the path; what says nothing of itself stays the general "Model loading failed". A chat template the
machine does not have says itself by the same words and is no missing model: "Chat template file not found on the machine: {path}" (issue
#772), where the line names the build's `CHAT_TEMPLATE_FILE` or the option `--chat-template-file`, as llama.cpp's own line does. The cousin
causes llama.cpp words beside the architecture (`unknown tokenizer`, `unknown pre-tokenizer type`) are left unnamed on purpose:
the controller's `LoadErrors` table names them where a table of known causes belongs, and a page that guesses where it does not
know has paid for #161 once.

Apply of a vLLM cell needs a model: a pick in the list is written to `VLLM_MODEL` as its place among the controller's models
(`Qwen/nvidia/NVFP4`), which means the same on any machine, for the scout brings that model or shows it. With
nothing picked it says "Select a model". Saving a cell that runs says that it keeps its old settings until it
restarts ("Saved. The running cell keeps its old settings until it restarts.").

## asked-window.js

The window a cell is started with — the twin of `AskedWindow` in `rust/crates/rules/src/cell_config.rs`;
`rust/crates/admin/tests/contract.rs` and `scripts/test_js_asked_window.py` run both against one table of cases
(`contract/asked_window.json`). `AskedWindow.of(field, trained)` is the field's number, and for a
field left empty (or `"0"`) the window the model was trained for — the owner's word of 2026-10-26; `null` when
neither is known or the field is not a number. The form's memory estimate and the cell window's plan count the KV
cache of that window (`KvCache.gb`, cell-plan.js): counted as 0, a cell that starts with 262144 tokens was drawn
keeping no cache. The new-cell wizard (gone, issue #11) weighed a model at it and offered a smaller window the cards hold whole
as a button — it wrote that window into the field, a number nobody typed; an empty field now starts the cell at the trained window (AskedWindow). `modelWindowFor(pfx)` (form.js) is the
most a form's model takes, which every window field shows as its placeholder: the dialog's (`CTX_SIZE` by
`updateCtxYarnHint`, the others by `syncWindowPlaceholder`, llama-edit.js) and the cell window's
(`CellForm.windowField`/`modelWindow`).

## draft-file.js

Which speculative type a draft file is for, read from its path — the twin of
`rust/crates/admin/src/common/draft.rs`; `scripts/test_draft_file.py` runs both against one table of cases.
`DraftFile(path).sidecarType` is the type the first word of the name says (`mtp`, `dflash`,
`dspark`, `eagle3`), else `draft-mtp` for a file under a folder named `mtp`, else `""` — no sidecar,
said rather than guessed; `launchType` adds the `draft-simple` a plain second model runs as.
`DraftFile.cellType(draft)` is what the cell editor writes into the field of the role `draft-type` (`SPEC_TYPE` on llama.cpp and
PrismML): the draft's own type, or with no draft `draft-mtp` (`DraftFile.HEAD`) for a model with an MTP head inside. The family's
type is gone with the family's defaults (#651). Picking a model (form.js) and switching speculation on (remote-cells.js) both write
it — the switch wrote the family's type over a DFlash sidecar until 2026-10-11; switched off it writes "none" (cell-plan.js
`CellDraft.OFF`) — and the cell window's command (topology-nodes.js) names a cell's empty type by `launchType`
through `CellDraft.start`, as the server's builder launches it.

- Key exports: `DraftFile` (`sidecarType`, `launchType`, `cellType`).

## companion-taking.js

Whether a runner takes a kind of companion at all, asked by the field it keeps (`ModelCompanions.FIELD`). `CompanionTaking.takes(runner, field)`
reads the runner's row, never an engine's id: true when the row's `modelFiles` (the fields whose files the engine reads, the package's
`models.model_files`), `ownCompanions` or `start.fields` names the field, or the row is a llama.cpp config (`llamaConfig`), or when the row lists no
files at all (vLLM's folder, a command) or there is no row. The form (form.js `drawModelPickers`, which puts a stale saved companion right) and a
model pick (`ModelPick.writes`) ask it before they touch the saved projector or draft: a runner that takes none, Basalt, keeps the file its build
was saved with (issue #712). Strata's row names the draft but not the projector, so a pick writes no projector for it.

- Key exports: `CompanionTaking` (`takes`).

**Board**

## topology-render.js

The render orchestrator — see "Render & polling pipeline" above for the full mechanics.
Everything that redraws the board goes through this module; nothing else should rebuild whole
lanes with raw `innerHTML`.

Routing a port feeds (`routerId`) is part of the structure: binding a port from Routing's
"unassigned" list changed only that, and Routing kept its old clients and its old badge. So are the
cloud accounts the main board's provider cards draw (`providers`): one added, signed in or tripped
redraws them.

The main board is three columns of one width (the owner, 2026-10-12): the clients, Routing's card,
the machines with the cloud providers under them, and gutters between them wide enough for the
cables (96 px, 64 px below 1480). topology-board.css gives the server column and its lanes up to the
board's grid (`display: contents`), so Routing's lane and the machines' lane are its second and
third columns; a machine's own window keeps its one column. The machines' and the providers' heads put
their buttons on a line under the title, as the clients' column puts its ＋.

The page does not scroll down; its columns do, each on its own (1.3.548; the owner, 2026-10-14: "not the whole
screen — each column by itself"). The body is a column of the window's height (`100dvh`), the board's `main` takes
what is left under the header, the grid stretches its row to that, and the clients' column and the machines' lane
(the two that carry `board-col` in index.html) are each a head and a body (1.3.578; the owner, 2026-10-18: "the headings
outside the area I scroll, shown always" — of Routing's heads first, 1.3.573, then of this board's). The column is a
column of flex that does not scroll itself; its title, `.board-col-title`, is its first child; and the block after the
title, `.board-col-body.board-scroll`, is the scroller (`overflow-y: auto`): nothing sticks, no strip is behind the title,
and no card passes under it. Routing's lane between them is neither: it is a single card, and the windows it opens
(queue, pool) are drawn inside it. A scroller cuts what stands out of it and the dots that end the cables stand 8 px out of a
card, with a 4 px ring when a request runs, so each body has `--board-col-room` (14 px, set on the column so the title can
use it) of padding inside and the same as a negative margin outside: the cards keep their places. (1.3.548 had brackets
20×34 px that stood 24 px out of a card, with that same room: the clients' came out half cut, 2026-10-14 — the dots, one
look with Routing's, stand out less than the room, and `test_columns_scroll_css.py` reads the room it needs from the
dot's own rule.) The title is `--board-head` (28 px, set on the board) high in both columns, so the two stand on one line and
the two bodies start on one (its 22 px line, 6 px more, and the body's 6 px of padding: 12 px from a title to its first row, as
before); a 1 px line under it is clear at rest and shows while the body is `scrolled`, the mark `main.js` puts on a body that is
not at its top. The cloud providers' title under the machines is a `.board-sub-title` inside the machines' body, not a column's:
it scrolls with its section. Once it has scrolled up to the top, the column's title says «Cloud providers» instead of
«Machines», and «Machines» again when the body is scrolled back (board-heads.js, `ColumnHeads`; issue #83, 2026-11-14: the
machines' title stood over the providers' accounts): the title has a word for each section and shows the one whose content
stands at the body's top, `main.js` asking on every scroll of a column. The layer of cables is `overflow: hidden` and cut at the head's height
(`clip-path: inset(var(--board-head) 0 0 0)`), so a cable to a card scrolled out of its body runs off the board's edge, or
under the titles, not across them; an element's scroll does not bubble, so `main.js` hears the bodies' scrolling on the way
down (a capture listener on the document, only for `board-scroll`) and draws the cables again once a frame. A machine's own
window (`data-board-view="machine"`) keeps scrolling as a page, its title and the providers hidden: every rule of this is
for `html:not([data-board-view="machine"])`. A narrow window is the other exception. The board keeps no width of its own (issue #787:
it kept 1148 px at any window of a desk, and from 721 to 1195 px its page scrolled sideways, the machines past the edge): its three
columns share what the window has. From 1195 px down the gaps between them close to 40 px and what has no room on its line stands
under it — a long name of a machine or an account, a card's figures, a speed with its little chart, the entry's buttons — so every
name is read whole at 901 px, where a column is 257 px wide. Wider than 1195 px a graphics card stands on one line, and only its name
gives way there: «GPU 0» and the figures are never broken in two (#794). At 900 px and down (a phone's since 2026-11-07, 720 px until #787) the
columns stand one under another — the clients, Routing's card, the machines with the providers — and the page scrolls as one, no
column by itself; the monitor's drawer goes there. The bar folds by its own widths. Pinned by `test_columns_scroll_css.py` (the rules
and the markup), `test_pages_fit_phone_css.py` (the fold), `test_js_main.py` (the listener) and, for what fits, by
`test_js_board_widths_chrome.py` in a real Chrome.

The cell editor is not part of the lanes: one node that stands in a cell window's Settings tab, so neither the full drawing nor the live
patch reaches it. `refreshTopology` therefore ends by telling the editor's form that the board was read again (`CELL_FORM.followBoard`, issue
#377): the aside's saved command and history are drawn from the new row — drawn at once or held back, since a focused field of the editor holds the
board's drawing back and «Apply» is the moment the hands are there. The Settings tab is told the same way (`CELL_SETTINGS.followBoard`, issue
#652): what was saved over a running process is said until another process runs, and the readings are how the page knows that. So is the
note in «Build details» (`CELL_DETAILS.followNote`, issue #764): the keyboard in its field holds the full drawing back, and another note may have been saved
elsewhere meanwhile. A reading outdated on its way is not followed. Pinned in `test_js_topology_render.py`.

- Owns: `activeView`, `_topologyRenderPending` (setter `markTopologyRenderPending`), `_lastStructureFingerprint`, `_lastRuntimePanelHtml`.
- Key exports: `renderAll`, `renderTopology`, `refreshTopology`, `applyTopologyUpdate`, `syncTopologyLive`, `topologyStructureFingerprint`, `topologyInteractionActive`, `flushPendingTopologyRender`.

## topology-ask.js, topology-merge.js, board-clock.js

How the board's picture is read without the whole of it coming again (issue #85). `TopologyAsk` asks
`/api/topology?since=<version>` with `If-None-Match: W/"<version>"` (`path`, `options`) and lands what comes
back on the copy the page holds (`landed`): null, a 304 — the copy stands, its `time` the controller's clock
now; a set of changes (`changesSince`) — `TopologyMerge.apply`; a whole picture — taken as it is, its moment
heard. `TopologyMerge.apply(held, changes)` is the one place a set of changes meets the copy, and the renderers
never learn there were changes: the machines and the scouts' reports go by `order` (what went is what it no
longer names), a changed machine's record replaces the held one and keeps its held cells, each machine's cells go
by `order.cells` (a changed row replaces the held one; a machine whose cells came whole takes them whole), changed
`parts` replace the held ones and `removedParts` go. Changes reckoned from another version, or naming an item the
page does not hold, put nothing together (null): the copy stays, unconfirmed, without its version, and the next
read is a whole one. `BOARD_CLOCK` (`BoardClock`, board-clock.js) is the controller's clock as the page heard it
with the last picture: the ages the page draws count from it, so a 304 needs no moment of its own. Pinned by
`test_js_topology_merge.py`, `test_js_board_clock.py` and `test_js_topology_render.py`. Every moment the caravan says is
measured by this clock and never by the browser's (issue #787): the 8 s a finished request lights its cable, the ten minutes of an alarm and how
long a request lasts (topology-activity.js), the 12 hours of a quiet client (topology-proxies.js), the day of the incidents (charts.js), the ages in
the history of requests (history.js), the «today» of a client's last call (consumer-access.js, card-rows.js) and the end of a cabinet's code (cloud.js).
`Date.now()` is for what the page itself began: a read of its own, an animation, a press.

## suspect-banner.js

The banner over the board when a fresh llama.cpp build crashes cells: `LlamaSuspectBanner`,
one row per machine whose scout says so (`topology.hostSuspects`, scout 2.6+). The controller's
own row went with its cells in step 6.9: its machine's verdict comes from that machine's scout,
as one of these rows. A row offers the
newest archived build of another commit through `RestoreBuildWindow` (restore-build-window.js:
the build and its machine — the machine's scout restores it; the window has no
restore of the controller's own since #428 and #433) and a dismissal the machine remembers for
that build. A row the operator acted on goes at once and
stays gone while its incident is the same (machine, build, candidate, minute of the last crash).
Each reading writes the rows over where they stand (in-place.js), so the count and the time are the last
crash's, and a button under the hand stays the same button. Until issue #764 a second crash within the
minute was not said, and one in the next minute replaced the rows under the press.

- Owns: `SUSPECT_BANNER` (the one instance); `applyTopologyUpdate()` calls its `render()`.

## topology-activity.js

Derives per-card activity/health classes from `topology` + `ui.latestSystemMonitor` and patches
them onto the existing DOM. `refreshTopologyActivityState()` is fingerprinted
(`buildActivityFingerprint()` against `ui._lastActivityFingerprint`) so the class walk only runs
when something actually started/stopped/errored or a port's last request changed. Also renders
the live runtime panels (cached per group in `_lastRuntimePanelHtml`), the sticky-bar slot
animations, and queue/duration helpers.
Everything here reads the proxy's own records: a server card lights from the routes pointing at its
port, the GPU card from the requests in flight, slot pips fill in request order, and a request's
one-line summary has no speed or context size (its exact speed is in the route's token history).
Until step 6.9 the controller's own single server was read too — its busy slots, context, prompt
cache and last timings — and drawn onto whichever card or request matched it by port or by time.
An incident's likely cause (`IncidentCause`) follows what answered — a cloud provider, a model server on a machine, or nothing
said, which gets no guess — and answers the cases of `contract/incident_cause.json` as the controller does (issue #77).
The route window's Model card (`routeModelCardHtml`) links every path on which the port states its
window, as the controller lists them (`windowLinks`): the model list, retrieve-model on a cloud
port, `/props` and `/v1/props` on a cell's. `MODEL_CARD_LINK_TIPS` gives each question its tooltip.
On the route row, the model's window figure (🪟) is a button: it opens that window on the Model card.
A port's address is the controller's (the row's `endpoint`, ConsumerAddress): where the ports have
no door it is empty, and `routeAddressTip` says why instead of a bare ":23001".
The read-only wait time on an agent card comes from the client's `clientTimeoutSeconds`.
`routeWaitSec` looks up the client by id. A missing or zero value appears as a dash.
Under the token history, the Details tab shows the caravan's own time on the port over the same
range (`routeLatencyHtml`, `GET /api/agent-proxy-latency`): its work before the model, the
connection with the share of kept connections, the processor, and the model's first bytes on a row
of its own — the model's time is never added to the caravan's. Loading, failed and "no
measurements" are three states of their own (`data-t-state`); a measurement the port has no sample
of reads "not measured", not 0. An answer for a window since moved to another port or range is
dropped (`loadRouteLatency`).
A route row shows "⚠ N" from three failed requests in the hour (`routeErrBadgeHtml`, from
`ui.routeErrHour`, the proxy's summary keyed by port). Once a minute `refreshRouteErrBadges` reloads
the summary and redraws each row's badge with that same function and the row's own port
(`routeRowPort`, the rule the row is drawn with). It used to look the summary up by the chip's text
— an address — so every badge vanished each minute until the next full render.

`topologyItemsActivity(matches)` is one reading of how lively a set of the monitor's requests is —
active while one is served (a queued one is not yet), recent for 8 s after one finished, else idle —
given the port each request came in by (its own, else its row's). A router's output and a client's
cable to a pool are both lit by it.

A finished request keeps its ALARM — the red or yellow border, the route row's incident line, the
fold that stays open — only as long as the strip under the clients can show it
(`topologyAlarmIsOver`): the monitor's retention, `ui.latestSystemMonitor.retentionSeconds`, 600 s
unless the operator set another. After that the request is still the card's last one (its label and
title, which then says how long ago) and the card is as calm as after any old request; a request
with no finishing time has no age and its alarm stands. `topologyActivityIncident` is the one place
that says which incident a card shows now, for the incident line, the fold and the route's flag.
Nothing starts or stops when an alarm ages out, so `buildActivityFingerprint` carries each port's last
finished request and a "!" after it once its alarm is over (`topologyFinishedRequestKey`): that change is
what repaints the cards. Until 2026-10-13 a card stayed red as long as nothing else was asked of its port,
under a strip saying "no requests in 10 min".

The key is built from what the painter reads. A finished card follows its port's LAST request, which
is in no `active` row, and a request that starts and ends between two polls (the entry's instant 422,
a refused connection) is never seen running: with the key made of running requests alone, the open
board kept the card calm until some other full render (found live 2026-10-13: still calm at 47 s,
red by 111 s). So the key holds the last request of every port — its own id, else its two times —
beside the running ones. The same request on the next poll changes nothing, and another request
with the same classes still repaints, because its title and incident line are its own.

- Owns: `stickySlotAnims`, `_stickyBarRaf`, the activity/health class lists.
- Key exports: `refreshTopologyActivityState`, `setTopologyActivityClass`, `updateTopologyRuntimePanels`, `topologyStatusPill`, `sortedTopologyAgents`, `topologyQueueRuntime`, `topologyItemsActivity`, `topologyAlarmIsOver`, `topologyActivityIncident`, `topologyFinishedRequestKey`.

## topology-proxies.js

Each agent card shows its primary and fallback routes. `topologyAssignmentsForHost` collects the assignments
and `sortedTopologyRoutes` orders them. The activity charts use `agentChartClients` to follow the same order,
including traffic from ports that no card claims. Clients of the entry call pools and models by name.
- An agent card makes no claim about whether the agent runs: no report says so any more (the
  scout knows hardware only). Every agent carries its ✕ (`agent-remove`); the dialog names the
  ports it leaves free (`savedAgentPorts` in remote-cells.js).
- A viewer's card has neither ✕ nor ✎, and what stands there for reading too — the name of a route's model, its lock, its limit, the tick «from the
  model» — is shown shut (`shut`, topology-activity.js; issue #787). The model's own card opens for everybody.
- The clients lane holds clients only — the operator's records. Since 1.3.466 the lane's ＋ makes
  a client of the entry (consumers.js), whose card stands first, under the entry's address. An
  agent of the older kind is one card too, its own agent's under the same name; no ＋ adds a second
  agent — it did, nobody used it, and the operator asked what it was (2026-09-24).
  A client with several agents from older data still shows a caption row with ✎
  (`clientNeedsCaption`). There is no "delete client" on the board: a card's own × removes that
  card, and the client goes with its last agent. The machine a scout reports is a node, not a
  card here.

## machine-cpu.js

A machine's processor and its memory: the first row of its Compute panel, which the machine's card (its page) and its
glance (the main board) draw through `nodeComputeHtml` (topology-nodes.js) and the live patch writes again
(`syncTopologyLive`, topology-render.js) — both through `MachineCpu`, so the first drawing and the next tick cannot
differ (guard `check_board_live_patch.py`). The head is the processor with its own figure, its load (`loadWords`,
nothing when unmeasured); the cells on the processor follow, by their names, with their hint — the board's only trace of a cell
that runs with no card's help, which is why they keep their names while the GPU rows lost theirs (issue #188); the RAM is a line of its
own — its word, its bar, its figures (`ramFigures`, a dash for what is not told) — with its hover word (`ramTitle`).
Until issue #82 (2026-11-14) the RAM's bar stood under "CPU 0.9%" on the main board and 82% of the memory read as the
processor's load; a RAM nobody measured was drawn as an empty bar — `ramShare` is `null` then, and the fill is hidden.

- Key exports: `MachineCpu` (`of`, `loadWords`, `ramShare`, `ramFigures`, `ramTitle`, `rowHtml`, `patch`).

## machine-heat.js

The hottest sensor of a machine, in the head of its glance card on the main board (issue #341): "🌡 76 °C · processor". The scout (2.68)
puts `nodes[].temperatures` in its report, each `{sensor, part, tempC}`; `MachineHeat` picks the hottest by `tempC` among all parts (no
mean, no sum), says it as a whole degree with "°C" once, and lists every sensor in the hover, hottest first, one line each. The chip is
called by its part in words; a part with no word is called by its sensor's name up to the "@". Each answer is its own word (#371):
sensors; `[]` with the scout's reason `temperaturesUnread` — `no-sensors` "no sensors" (it read and found none), `no-hwmon` (Linux with
no `/sys/class/hwmon`), `root-only` "needs root" (macOS gives its thermometers to root alone, and the scout runs without root), `no-reader`
(another system) —; `[]` with no reason ("reason not said": a scout from before the reason, 2.68–2.70); no list at all ("not reported": a
scout before 2.68). Why a list is empty is the scout's to say: the page never guesses it from the system's name. The reasons are the table's
(`contract/machine_temperatures.json` `unreadWords`, `HEAT_REASONS`), and a machine that has not reported since the controller started
draws nothing. `data-t-state` says which: `reading`, `none`, `unread`, `unexplained`, `silent`, `waiting`. The limits are the page's own numbers (`LIMITS` in the module):
processor and card yellow 80 / red 90, disk 50 / 55, memory 55 / 65, the network and unknown parts never painted; a colour held lets go
3 °C below its limit (`HeatTones` keeps it per machine and sensor), so 80 → 79 → 80 does not blink. A report older than 90 s (the
controller keeps a machine online to 180 s) is shown dim. The page takes `/api/topology` every 1.5 s and the scout reports every 60 s,
so `patch` writes the chip only when what it would say has changed (`data-heat-key`); the chip needs no request of its own.
The machine's own page draws the same chip in its passport, after the scout's (`MachineHead.heatHtml`, `machine-head.js`, issue #359): the head
is a one-line frame and the chip is one of its chips, asked of this class once — the page reads no `temperatures` of its own, keeps no limit and
no dimness of its own, so the board and the page cannot come to say different things about one machine. The page's head stands inside the same
`.node-card` as the glance card did, so `syncTopologyLive` writes it with the same `patch`, and writes nothing while the reading is the same.

- Key exports: `MachineHeat` (`of`, `level`, `state`, `readings`, `hottest`, `words`, `title`, `tone`, `stale`, `html`, `patch`), `HeatTones`, `HEAT_TONES`.
- Pins: `scripts/test_js_machine_heat.py` (the readings, the words, the colours, the patch, and the wiring: both heads ask the class once, and no
  head keeps the report's field, a limit or a threshold of its own); the glance head: `machine_glance_head_hottest_sensor`, the machine's page:
  `machine_page_head_hottest_sensor`, both in `scripts/test_js_topology_nodes.py`; the passport's chip: `js machine-head OK` in
  `scripts/test_js_machine_head.py`.

**The lane is classes too (#687, step 2).** What topology-nodes.js built besides the card is one class a part, each in a file of its own:
`HostWords` (host-words.js: the age of a report, the silence of a machine, the firewall badge, the uptime, `machineAt`, a machine's name by its id
(`nameOf`), the power words),
`NodeGpu` (node-gpu.js: a GPU's row, its sparkline and who holds its memory), `NodeEngines` (node-engines.js: the strip and the shelf of each
engine of a machine, the filter of cells), `NodeLaunchers` (node-launchers.js: the llama.cpp build chip, the group of caravan models, the
driver warnings, the squeeze of memory), `MachineLane` (machine-lane.js: a machine's compute row, its head, its side and the view of its page),
`NodesLane` (nodes-lane.js: the lane itself), `LaneIncidents` (lane-incidents.js: the parked statistics cards, the
telemetry mount, the incidents window) and `NodeFold` (node-fold.js: which machines stand folded, kept in the browser). topology-nodes.js is
left as the names the pages and their pins have always reached the board by, each a three-line face over its class (and `NodeFolding`, the click that
folds a machine and the view mode, which runs nothing when the module loads) (`export function
machineHeadOf(...args) { return MachineLane.machineHeadOf(...args); }`). A new part of the board goes into a class, not into this file.

## topology-nodes.js

The host-centric nodes view (the names below are faces over the classes of #687, above): per-node cards with server cards (lifecycle bar, error
classification, uptime), GPU rows with VRAM bars and sparklines, and the incidents modal. The ways
in to `/models` and to `/hf` are on each machine's caravan strip (2026-09-27; they were a bar over
the machines), both in this tab (2026-10-17; they opened a new one). `parkLaneStats()` / `mountNodeTelemetry()` move the live Server
stats card (CPU, RAM, network, disk, processes of the machine the controller runs on) out of and back
into the node of that machine (`controllerMachine`) around `innerHTML` rebuilds so its canvases
survive. The controller has no node of its own since step 6.9: its machine is its scout's host node,
and `isControllerMachine` / `hostPowerTextKey` give that node's reboot, poweroff and schedule the
words for the machine the board runs on. Collapsed nodes persist to localStorage.
The main board draws each machine at a glance (`machinesLaneHtml`; the owner, 2026-10-11): its head
(name and address — the name on one line; the system word is the machine's window's, since in a column
of the board's one width it broke the name in two, 2026-10-12) — the whole card opens the machine's own
page in this tab (2026-10-17; it was a window of its own), and its name is the link to it (main.js; no "↗ Open"
and no scout's ✕ on the glance since 2026-10-12: a machine is let go on its page) — and its Compute panel, laid out compact there (topology-board.css; the owner, 2026-10-12: smaller
and nicer, nothing lost): no "Compute" title, the CPU's load and RAM on one line over its bar, a card's
model without its maker's words (`gpuNameHtml` sets them apart), each history chart on one line — name,
value, sparkline, its descriptor the hover word — opening under it on hover and whole on a click —
the CPU and its RAM, each GPU, the history charts (`nodeComputeHtml`, the one drawing for both cards,
which the live patch finds in either). The machine's window draws the whole card of that machine
alone (`nodesLaneHtml(id)`), or says the board does not have it (`machineMissingHtml`), with the way
back. Since 1.3.630 that page leads with the head of machine-head.js (`machineHeadOf`) in place of the card's header and its
compute column — since 1.3.632 variant В's map of its memory, a cell chosen on it with its panel, the list of models with its cells
(machine-models.js, 2026-11-02), and since 1.3.636 the column at their right (`machineSideHtml`: the engines, the model disk, the incidents, the
activity). Under them the page keeps only its cells' list, for their windows — a cell in trouble's too (`node-body machine-cells`). `nodeRoleWord` / `nodeGroupName` are the head's role word and the card's name for a screen
reader, one reading for both cards.

- Owns: `topologyNodesViewOn`, `_collapsedNodes`, `_incidentsModalOpen`.
- Key exports: `nodesLaneHtml`, `machineHeadOf`, `machineSideHtml`, `machinesLaneHtml`, `nodeComputeHtml`, `machineMissingHtml`, `nodeServerCardHtml`, `applyNodesViewMode`, `mountNodeTelemetry`, `parkLaneStats`, `classifyLlamaError`, `llamaBuildChipHtml`, `hostAgeText`, `hostSilenceHtml`, `isControllerMachine`, `hostPowerTextKey`, `engineRunnerOf`, `nodeCellFilter`, `gpuOutsideOwners`, `gpuWhoHtml`, `gpuOutsideBar`, `nodeLaunchersHtml`, `nodeCaravanGroupHtml`, `caravanModelsWithoutCell`, `nodeDriverWarningsHtml`, `nodeMemorySqueezeHtml`, `nodeEngineGroupsHtml`, `nodeEngineStripHtml`, `nodeEngineShelfHtml`, `engineRamText`.
- The words on a cell's card are two, each in its own line under the body (`topology.cellNotes` and `topology.cellModelNotes`, both by
  the cell's id). 💬 is the cell's own note, written in its window (up to 280 characters). 📖 is the comment on the cell's MODEL
  (the owner, 2026-10-19): one for every quant of it, written at `/models` (`rust/crates/admin/src/models/notes.rs`) and read here by the folder the cell's
  model file lies in, so every cell that runs the model has it. The cell's own note comes first. The same words on both are said once, as the
  cell's own. A cell whose model path names no model (a file in the root of the models folder, a path elsewhere) has none. The card clamps
  each line to two lines with the whole text in its tooltip; the cell's window reads the model's comment whole (`cell-model-note-full`) under
  its NOTE box. Both maps are in the board's structure fingerprint (`notes`), so a comment written on another page is on the card at the next
  answer. Pinned by `test_js_topology_nodes.py` and `test_js_topology_render.py`.
- A GPU row names who holds the memory that is no cell's (`outside` from the backend): an engine of
  the machine («Ollama 5.9 GB»), else the process's name, else «outside»; each owner from 64 MiB is a
  hatched band laid after the fleet's share of the bar, and the «who» line names those owners beside
  the bar (the cells used to hide an outside job). The fleet's own cells are not named there (issue #188,
  the owner: «давай все же уберем с этого места перепись запущенных моделей»): the glance carries the
  machine's figures, while what runs is listed where it is read — the machine's own page («Запущенные»,
  its Models list) and `/engines` — and four model names wrapped to two lines and stretched the card.
  Absence is said, not drawn: the cells hold the card and no owner is named, the line is empty — «idle»
  there would be a lie, and the figures above it say the card is busy; a card nobody holds still says so.
  The first render and the live patcher write both from one function each (`gpuWhoHtml`, `gpuOutsideBar`
  — the latter with a key, so the bands are rewritten only when they change).
- A cell whose model runs inside an engine (a runner with `engineCell` in the registry — Ollama, LM
  Studio; reserved with its model, see remote-cells.js) has a body of its own (`cell-engine-model`):
  the model's name verbatim as the engine names it (`ENGINE_MODEL`), its job from the engine's report
  when the cell does not say it, the runner chip from the registry (🟠 Ollama, 🟣 LM Studio — the
  chip table falls back to the registry for any runner it does not name), the memory the engine holds
  for the model while the cell runs (≈ the file's size while it does not), the model's parameters,
  quant and window. It is never a CPU cell and has no device chip (its process holds no model), it
  has no ⚙ (no editor tab), its ▶ confirms a model's start, and card, line and window wear the
  launcher's colour (`engine-ollama` orange, `engine-lmstudio` violet — one rule in nodes.css). An
  engine the report does not carry leaves the card naming its engine and nothing it would have to
  guess. `engineRunnerOf(srv)` asks the question once for the card, the machine's CPU line (a cell
  in an engine is not a cell on the CPU) and its chips.
- A machine's chips (`nodeCellFilter`): all its cells, the caravan's, and each engine a cell can run
  in that the machine reports or has a cell in — offered only when there is such an engine. The
  lane passes the chosen launcher to each card (`only`); a launcher the machine no longer offers
  shows all, so no list stays narrowed with no chip to widen it.
- The engines next to a machine's cells (Ollama, LM Studio — scout 2.12+; the operator's choice B,
  2026-09-26, in place of an engine card and its ▾ panel): every engine the machine's chips offer
  (`offeredEngineRunners` — the chips and the strips ask this one question) has a strip between
  the list's title and the chips, always, whichever chip is pressed — an engine's server is the
  machine's. `nodeLaunchersHtml(n, servers)` gives the lane, over the chips, one group per
  launcher (`node-launcher-group`): the caravan first (`nodeCaravanGroupHtml`), then each engine in
  the chips' order (`nodeEngineGroupsHtml`) — its strip (`nodeEngineStripHtml`, `node-engine`) and
  right under it its shelf (`nodeEngineShelfHtml`, `engine-shelf`) — so a model waiting for a cell
  is seen without pressing anything (the operator, 2026-09-26); an engine the machine does not
  report, offered because a cell of the machine runs in it, is a line saying so
  (`node-engine-missing`) — its cells cannot start.
- What a machine's next boot does to its NVIDIA card is said at the head of its Compute column
  (`nodeDriverWarningsHtml`, `node-driver-warning`): the node's `driverWarnings`, concluded by the
  controller, only worded here — the card that will not come back after a reboot and the package
  that brings it, or the driver installed and not yet loaded. A warning coming or going is in the
  board's structure fingerprint.
- Cells squeezed by the ceiling of their own memory scope join that surface, one line each, from the
  same numbers the cell's chip shows, and in the same words saying what the squeeze is and what to
  do (`nodeMemorySqueezeHtml`, `node-memory-squeeze`, `data-t-id` the cell; cell-memory.js decides
  and words the squeeze, this only shows it — #183, #204). No line while every cell of the machine
  has room.
- The caravan's group (round 10's A, 2026-09-27): a strip without a switch — the caravan starts its
  cells, not a server (`node-caravan`). Its first line: «llama.cpp» and the machine's build chip
  (`llamaBuildChipHtml`, moved from the machine's header on 2026-09-27, the operator's move): the build
  and its date, ⬆ when it is not the controller's commit (commits compared by prefix — clones
  abbreviate differently), ⇪ to converge it (⏳ while the scout builds), ⟳ when a running cell
  predates the binary on disk; nothing when the machine reports no build. ⇪ sends the controller's
  llama.cpp commit (`state.llamaCpp.git.head`) and the route reads an empty tag as «the latest release»;
  a controller in a container (the NAS) has no commit, so ⇪ there installs the latest release — and
  says so: the tag, the tooltip and the confirm window are one reading of the controller
  (`ClientLlamaUpdate`, client-llama-update.js, 2026-10-17: «to the controller's build» on a
  controller that has none was the words of one thing over the action of another). The reading is
  taken at the click; until the controller has said what it runs (no `state.llamaCpp.git`) ⇪ is not
  drawn. Its second line held 📦 Models and 🤗 Hugging Face until 2026-10-24; they are in the
  bar of every page now (below), and the header keeps only the machine's power.
  Under all the machine's launcher groups a divider, «Cells» (`node-cells-divider`, 2026-09-27,
  the operator's ask), parts what can be started from what is made — the chips and the cells.
  Under the strip stands the machine's model cache (`ModelCacheLine`, model-cache.js, 1.3.576; the owner,
  2026-10-18, when a disk was 94 % full of model copies: keep the last models only, 1 to 5, 1 by default,
  the setting in a noticeable place, the older ones deleted by themselves): a box for how many of the last
  models the scout keeps (`node-cache-keep`: a change goes to `POST /api/topology/client-llama/cache-keep`,
  the scout trims at once, the toast says what went — or that no model has run since its log began, so
  nothing may go yet), what the cache holds and what the disk has left (`node-cache-figures`; a part the
  scout did not measure is left out, never 0), and — when the folder holds files the scout did not download
  (copied by hand, or there before it kept a record; it never deletes them by itself) — a line with their
  The same block names which library models the machine holds a copy of (`copies.files`, and `copies.more` when its cache holds more names
  than one report carries) — not drawn here, but read by the board's one rule on an assembly's model (`MachineModels.lack`, issue #170: a
  file the library lacks while the machine that holds the cell keeps it is started from that copy, and the path says so) and by the Quant step
  of a new launch, which offers such a file (`QuantRow.copied`, issue #749).
  number and size (`node-cache-foreign`) and a button (`node-cache-delete`) that asks in the confirm window
  and sends the size the window named (`expectBytes`, taken before the window opened): the scout deletes
  only if the files are still that size. A machine whose scout reports no `modelCache` (older than 2.34)
  has no such line. A scout that says `off` (the owner, 2026-11-02: clear it, and turn it off) gets two more buttons: **Clear** (`node-cache-clear`,
  while the cache holds something; the window names how much goes and what becomes of the copies the library lacks, then `.../cache-clear`, and the toast names what stayed: last-copy.js) and **Turn off…** (`node-cache-off`; issue #119: a machine that
  cannot read a model through the controller and knows no library is told so first, and only «Name the folder…» goes on; then where the library lies on that
  machine — `library-folder.js`: a library the machine knows stands in the box as a value, the placeholder is an example for its system, Next is off while
  the box is empty — looked at by its scout (`.../cache-library`) before a window that says what the scout found, what a start will cost and what goes,
  then `.../cache-off`). Off, the line says so, says where it reads from and
  offers **Turn on** (`node-cache-on`, no question: nothing goes); no limit and no folder stand there then. The setting and the foreign files are in the board's structure fingerprint; what the
  cache holds and the disk's free space move with every download and are patched in place
  (`[data-live-cachefigures]`). A scout of 2.38 keeps a budget in GB instead (1.3.649; the owner,
  2026-10-26: «in GB, not in models»): the box is a number of GB then (`node-cache-budget`, empty while
  none is chosen — the last N models rule; a change goes to `.../cache-budget` in bytes, 2^30 to a GB as
  the figures beside it), and the folder the cache is in stands on a line of its own (`node-cache-dir`)
  with a button (`node-cache-dir-change`) that asks the new folder (the present one in the box) and then
  asks again naming what goes — what the caravan downloaded into the old folder, with its size: the
  library's copies, which a cell's start brings into the new folder — before `.../cache-dir`. A scout
  older than 2.38 keeps the count's box and has no folder line. The class reads the node's `modelCache`, which the controller cleaned
  (`rust/crates/admin/src/fleet/model_cache/facts.rs`, `ModelCacheFacts`) and refreshes after each call, so a read a moment later shows the
  new figures. The same figures give a sign in the machine's head — the main board's glance and the
  machine's own card, after the scout-old chip (`node-disk-low`, 1.3.577; the owner, 2026-10-18: «yes,
  a sign "disk almost full" on the machine's card»): «⚠ disk 94% full» when the cache folder's disk is
  used 90 % or more (`ModelCacheLine.DISK_LOW_USED_PCT` — the number is my choice, the owner asked for
  the sign; the share is rounded down so a shown 90 % is 90 % or more). A disk the scout did not
  measure draws no sign. The sign coming or going redraws the head (the fingerprint); the percent is
  patched in place (`[data-live-diskpct]`); the tip says the rule, not the moving figures.
  Under it, the «＋ Add model» line (`node-caravan-add`) that opened the new-cell wizard is gone (issue #11; a stopped
  configuration's Start runs a model again). What remains says the models the cell editor offers
  (`state.models`: this controller's and its libraries' — any machine runs any of them, its scout
  fetches the file) less the ones a cell of this machine names (`caravanModelsWithoutCell`). An empty
  list, or one whose every model has a cell here, is said under it; a list that has not come says
  nothing. An engine's strip wears the engine's colour: the switch
  (the scout's `controls`: stop a running server, start a stopped one; with neither it is off-limits
  and says why — another user's service, or a scout that cannot), name, version, ↟ «starts with the
  machine», VRAM on the machine's cards (`engineVramText`: the owners the GPU bars name, summed,
  patched live) and the RAM its processes hold (patched live), ⤓ download; under them where it
  listens — «this machine only» and `127.0.0.1:<port>` (the isolation the cells rely on — the hint
  says a cell in the engine is the way in), or `:<port>` with its firewall badge — then «stopped»,
  «wants a token» or «does not answer», what the server or a download refused last in its words, a
  download under way (`engineDownloadText`, patched live), «run by another user». An engine's state
  and what it has loaded are in the board's structure fingerprint; its memory is not.

  A cell's note (cell-note.js, 2026-11-03; the owner: "sign the cells, a comment of my own, visible here") is the one
  the cell always had — kept by the controller in its slot (`set_note`, `POST /api/topology/server-slot/note`, at most
  280 characters) and carried by the topology as `cellNotes` — drawn on the machine's page in a saved assembly's Power node
  (`machine-model-note`, 💬 as on its card; a press asks for it again). One with none is written in the Settings node's
  details (the note box of `ServerDetail.rows`); the ✎ that stood by the buttons of its row went with the row's old
  form (issue #104). A cell a start moves to another port keeps it.

  A note typed and not saved stays until it is saved or typed back (`NoteDrafts`, issue #764): each drawing used to write
  the saved note over it as soon as the field lost the keyboard. The words are kept in the page by the cell's id — no
  poll, other step, folded block or other cell takes them, and no other cell shows them; a page that is left has none.
  The field and the question that asks for the note read the same words. The row is lit and says «not saved yet» after
  its name, and so does the head of the folded details. An emptied field is an edit too: saved, it takes the note off.
  Spaces around the words are no edit, and the field holds them all the same (`shown`): it is written over itself at every
  key, and a space, a letter and Backspace used to give the saved words back with no space after them. Another note
  saved meanwhile takes them away.
  When somebody else saves another note meanwhile, the typed words stay and one line under the field says what is kept now
  (`met`, drawn by `SavedNow`); «Save note» writes the typed ones. The answer to a save lets go only the words that were
  sent: what was typed on meanwhile is still unsaved. The note of the answer is the page's at once, so that a reading that
  set out before it brings no old one back. A refusal takes nothing and says why in the reader's language
  (`CellNote.refused`). With nothing typed «Save note» sends nothing.
  Pinned by scripts/test_js_cell_note.py and scripts/test_js_cell_settings.py.

  On the machine's own page the same facts are drawn by `ModelDisk` (model-disk.js, 2026-11-03; the owner: "make it
  prettier", and an SSD cache of its own): the cache's head with its state and buttons, the disk as a bar
  (`Meter`: other files hatched, the cache in its colour; no bar while the disk was not measured), then a row per folder —
  its name and buttons on one line, its path whole under them. `node-cache-work` is the SSD cache: red (`data-t-state`
  `unset`) while none is chosen, when the controller starts no cell that needs it (`RunnerRow.work_folder`, `ModelCache::
  refuse_without_work`); `node-cache-work-set` chooses or changes it, `node-cache-work-remove` and `node-cache-dir-remove`
  remove a chosen folder. A change asks first the folder, then — when the old folder holds something — whether the files
  go with it or are deleted (`appConfirmChoice`); the actions live in `ModelCacheLine` (moveFolder, removeFolder,
  chooseWork, removeWork), so the board's card asks the same. Where files are to be deleted the window says that a copy the library lacks keeps the folder,
  and the refusal names it (last-copy.js). A move under way (`node-cache-moving`) and the words of one
  that failed (`node-cache-move-error`) come from the scout's report; the bar and a move's progress are patched in place
  (`ModelDisk.patch`, from the render's live patch), never redrawn. The SSD cache is a shelf of its own (the owner,
  2026-11-03: the engines' models stay there after a stop, up to a limit he changes): its row says what its models take, with
  their names in the tip, and has the limit's box (`node-cache-work-budget`, `ModelCacheLine.setWorkBudget`, empty for the
  folder's own 300 GB) with the most this disk can give it next to the box (`node-cache-limit-max`, `ModelDisk.maxNote` —
  #164: the bound is the scout's, out of the same report, and the page counts none of its own, so the hint here and the
  scout's refusal of a bigger number cannot disagree; no bound named, no ceiling shown); it says to choose an SSD (`node-cache-work-fast`, also while none is chosen) and what the engines
  write to the disk (`node-cache-work-wear`), and warns in red when the system says the disk spins
  (`node-cache-work-hdd`) or when the limit asks for more than the machine's disk can give (`node-cache-work-short`, measured
  against that same reported bound). What the
  folder holds moves with a copy and is patched in place; its limit, its disk's kind, its models' names and the warning
  are in the fingerprint. It is a card of its own (`node-strata`) under the cache's, not a row under the cache's switch:
  Turn off and Clear are the cache's and never touch it; a move stands in the card of the folder that moves, and the last
  move's failure under both. Its folds — an off cache's block folded to its compact line (issue #61), the SSD cache's quants
  (issue #35) — are the operator's (`ModelCacheLine.cacheOffOpen`, `workQuantOpen`), and are in the fingerprint
  (`ModelCacheLine.foldsOpened`): a caret's press asks for a redraw, and the redraw draws only what moved the fingerprint
  (issue #125: the block stayed folded, the library's Change… under it out of reach). Under the SSD cache's card stands
  the engine's own data folders (issue #258, `ModelDisk.engineDataCard`, `node-engine-data`): what an engine wrote outside
  the library — Strata's `Strata-data` with its draft layer and packs — named by the operator (`ModelCacheLine.nameEngineData`,
  the list comma-separated, an empty list forgets), weighed by the scout, never touched by the caravan: the paths whole with
  their weight and file count, a gone folder in red (`exists: false`, not a zero), one button that names the list and no move
  or delete. A scout from before the folders gets no card. The weight is in the fingerprint — an engine writes at a setup,
  not with every serving chunk, so the card is drawn again when it changes, not patched. Pinned by scripts/test_js_model_disk.py
  and the board's fingerprint by scripts/test_js_topology_render.py.
- The shelf lists the models the engine holds that no cell of this engine serves (a cell's
  `ENGINE_MODEL`): held outside any cell first (they take memory now), then a model still a router
  output, then up to six others and «+N more installed»; the caption counts them all. A line: «+»,
  the name verbatim, ☁ for an Ollama cloud model, a job chip only when it is not chat (embeddings),
  the parameters, what it holds while loaded (its window and when keep_alive lets it go in the
  chip's hint — a clock time; LM Studio's «stays loaded» from the scout, Ollama's from an expiry
  centuries away) or ≈ the file's size. «+» reserves a new cell with the model,
  no dialog (`reserveEngineCell` in remote-cells.js); it waits while a cell is being reserved on the
  machine or an act runs on the model. A model held outside any cell can be unloaded (⏏, confirmed
  like stopping a cell); an Ollama model that is not loaded deleted (🗑, under the pointer, through a
  danger dialog naming the model, the engine and the machine; LM Studio offers no delete). No model
  is loaded from the board: a cell in its engine loads it when it starts. An engine that does not
  answer has no shelf — its strip says why; one whose list did not answer, or that has no models,
  or whose every model has a cell, says so.
- A model is no longer made a router output from the board (the operator's choice, 2026-09-26: a cell
  in the engine is the way to its model; `POST /api/engine-outputs/expose` still takes one). A model
  made one already is named on its engine's strip with its switch (`node-engine-expose`, pressed) to
  turn it off, and stands first among the idle ones on the shelf; the anchor its router cable lands
  on (`data-topology-engine-input` by output id) sits at the edge of its machine's chips, so the
  cable is drawn whichever chip is pressed. In Routing an engine's output is labelled
  «model · engine» and is lit by the output a request was routed to (`routedOutputId`), not by its
  engine's host:port.
- An engine's server is started or stopped with its strip's switch (`node-engine-start` /
  `node-engine-stop`, scout 2.16+, `serveEngine` in remote-cells.js): the stop is confirmed like
  stopping a cell, the start is not. Nothing is downloaded into an engine from the board (the
  operator's call, 2026-09-27): a model gets into Ollama or LM Studio by the engine's own means, and
  a scout that still offers "pull", or reports a download, is not taken up on it.
- `machineAt(address)` — the machine behind an address its cells answer at, `{ key, name }`: its node and
  the node's name (the computer's hostname, from its scout); loopback and the controller's own address
  are the controller's machine (its node, else `topology.server.hostname`); an unknown address is said
  as the address. The one place Routing's server groups and the nvidia-smi sources take a
  machine's name from.
- `cellRunnerId(cfg)` — the runner that launches a cell (its RUNNER, a command cell's `custom`, or
  llama-server) — and `cellJobs(runner, cellMeta, cfg)` — what the cell does (an embedding server
  first, then the live kinds over the words of its runner's package, `engine.jobs`). Both live in model-jobs.js since 1.3.502, beside
  the vocabulary, and topology-nodes.js re-exports them: the controller tells the proxy what each cell
  does by their twins in `rust/crates/admin/src/common/model_jobs.rs` (`cell_runner_id`, `cell_jobs`), one table of cases for both in
  scripts/test_model_jobs.py. The card, its detail window and the
  Routing's rows (output-cells.js) read these two; the card and the window each held a copy of the first.
  A cell this controller holds no settings for (made by the controller that ran on the machine before)
  has no runner on record: its jobs are only its own live kinds — the controller asks the cell's
  /health then (`telemetry.remote_cell_about`), and its model name comes from there too — and with
  none, no job: the runner id's default, llama-server, made every such cell a chat model (2026-10-12).
- A cell's window is said in what its work measures one request by (issue #450). A speech cell — one whose own report
  says a window of sound (`maxAudioMs`), or whose jobs (`cellJobs`, read once per card) take their window as a length of
  sound (`windowInSound`: `asr`, `speech-translate`) — shows that length or nothing, never the CTX_SIZE its config
  inherits; any other cell shows its window in tokens, as before. The window of each job lives in the vocabulary's rows
  (`JOB_WINDOWS` in model-jobs.js: tokens for `llm`, `embed`, `translate`, sound for the two that hear a recording, none
  for a voice, a talk or a robot), the one /models reads too (model-facts.js `TOKEN_JOBS`). A list of four engine ids
  decided it before: a typed command that said `asr` wore a token window, and a whisper cell that said `tts` wore none.
  A runner row that says no jobs makes no speech cell: nothing is guessed from its id.
- A host whose scout names no version (1.x) carries «scout 1.x — update» in its header
  (`scoutOldChipHtml`, `node-scout-old`).
- Every machine with a scout is a node (role `host`), with or without GPUs — the ＋ that reserves a
  first cell lives here. A host whose scout stopped answering is dimmed and gets a banner under its
  header: the age of the last report (`hostAgeText`, the same text the live patcher writes). A host
  node's one ✕ is in its header (`scoutDisconnectBtnHtml`, `node-disconnect` →
  `disconnectScout` → `POST /api/topology/scout/disconnect`); its dialog says «disconnect» for a
  scout that answers and «forget» for a silent one. Hardware readers —
  the remote cell form, stop, the nvidia-smi sources, the GPU lane — take the machine from
  `topology.hosts` (`topologyHost` in remote-cells.js), never from a client row.
- A cell whose files only a library holds wears `📚 <library>` (`cell-model-in-library`, from
  `modelStore`), naming the file when it is not the weights (`· mmproj`); a parked cell's ≈VRAM
  badge counts moved weights by the library's measure.
- A starting cell shows a looping line with the stage its scout read from the cell's own lines
  (`status.progressNote`), and ⚠ with what the previous attempt died of while the scout brings a
  crashed cell back (`status.lastError`). The ⚠ words that death by the same reading as the card's error block and the window's
  log (`classifyLlamaError`, one place, issue #161): the controller sends the attempt's own lines, and what they name is what the
  operator reads — in their language, and not one sentence kept aside for a kind of failure. The measured load of the controller's own cells
  (`cell-load.js`, `loadProgress`) and their journal-classified start failure (`status.error`,
  `errorAt`) went with those cells in step 6.9.
- A cell the scout's watchdog is bringing back is drawn as what it is, and not as a dead end (issue #162).
  The scout counts its own starts and says which one it owes the cell (`crash.retryTry`: the operator's own was
  the first); between a death and the restart it scheduled, the cell is `error` to everything else, and there the
  card's line says "restarting… · attempt 2" over a spinner, the row in the list says the same in the tint of a cell
  on its way, and the cell's window logs it. The ⚠ carries the number while the attempt is being made. What the
  scout owes it stops saying when the run's port is seen listening, so a cell that has served for a day is not "on
  its second attempt". How soon the start is stays with the scout: `due` is its clock, and a countdown read from a
  report goes stale between two of them. The watchdog looks every 2 s: till then the scout says only that the process fell (`justFell`), and the same
  words stand without a number (#787). `SwitchState.retryOf` reads both, for the board, the machine's page and Routing.
  Where the controller refused that start, the note says why (`crash.refused`, `{error, key, params}`, issue #755):
  the chip's hover, the line of the fall in the window's log and the state in «Build details» add it to the reason of the fall, in the reader's language
  (`errorWords`). A model of an on-demand group whose card is another's by then does not come back by itself (`onDemandStartAfterFall`), and nothing says «restarting…».

## pace.js

`Pace` holds the one wording of speed and time left, used by the moves on `/models`. The time left is
worded by the rule of `pace-rule.js`, through the shared dictionary.

- Owns: nothing mutable.
- Key exports: `Pace.speed`, `Pace.eta`.

## units.js

`Units` — a measured figure with its unit in the language of the page (issue #794). The code of the pages used to write «4.2 GB», «8 t/s» and «3h 5m» in every
language, while the dictionaries said «ГБ» beside it. The words of the units are rows of the dictionaries (`unitGB`, `unitTokensPerSec`…), one for a unit, and a
no-break space stands before each. A length of time that stood right beside its figure is worded by Intl in its shortest form (`Units.age`): «45s», «45 с».
The figure stays as the caller wrote it: rounding is the caller's. `/hf` loads no shared dictionary, so it hands its own table over
(`Units.speak(hfText.lang, hfT)`): `unitMB`, `unitGB` and `unitTB` stand in `hf-text.js` too, and `check_i18n_calls.py` keeps the two copies equal.

The module takes the language from `i18n.js`, which says it at each change (`Units.speak`), and imports only `i18n-data.js`: `utils.js` reads it, and `i18n.js` stands
on `utils.js`. `scripts/check_i18n_calls.py` (`BareUnits`) finds a unit that a module writes by itself. `scripts/test_js_units.py` asks the same facts in six languages.

- Owns: the language of the page, for this module alone.
- Key exports: `Units.say`, `Units.word`, `Units.rate`, `Units.age`, `Units.speak`.

## start-strip.js

`StartStrip` — the start of a cell, said in its folded line. The full card used to open by itself while a cell copied its
model, loaded it or warmed up, and the line the operator had folded the cell into was gone for the whole start (the owner,
2026-10-18: "when I start a cell, do not widen it by itself — only in the same thin line, the same as the card says, without the
name of the model, so it comes out shorter"). Now `nodeServerCardHtml` builds, from the facts it already has, a thin strip
under the line's name (`data-t="cell-row-strip"`, `CellRow` `strip`): while the model is copied the bar and the words of the
copy (`ModelCopy.line`: the file, the whole model's gigabytes, the share) — with the file's label cut of the model's name
(`StartStrip.label`: the files of a model are named after it, and the line carries the name; a projector or a draft layer, not
named so, is said as it is, and "Qwen3" is not the name part of "Qwen3.8-…" — a dot is part of a version); while it loads or
warms up, the card's own status words. The live patch (`topology-render.js`) moves the strip's words (`data-live-rowdl`,
the name to leave out in `data-strip-name`) and bar between paints, and the card's own bar with them — it followed
`.remote-dl-bar`, a class the status line does not have, and stood where it was first drawn. The strip is a second row of the
same flex line (fold.css `.cell-row` wraps; test_cell_strip_css.py), the card waits in the window as before.

- Owns: nothing mutable.
- Key exports: `StartStrip.label`, `StartStrip.words`, `StartStrip.download`, `StartStrip.status`.

## model-copy.js

`ModelCopy.part(path)` — a part of a split GGUF by its name (`index`, `count`, `first`), or null for a whole file: the picker
offers first parts only by it and /models gives a later part its first part's facts.

`ModelCopy` — how far the copy of a cell's model onto its machine has got, said for the WHOLE volume the start must bring and in
the pages' own gigabytes (`2 ** 30` bytes, like the model list, the estimate and `/hf`). The scout reports that whole — every part
of a split model, the projector and the draft — and how much of it is here (issue #262), so the bar never falls back when the copy
moves to the next file. Before, the scout reported only the file it was on: a model of two parts read "28.5/29.6 GB · 96%" for its
first part and began again at 0 for the second, and the page added the parts up from the model list, which failed whenever the list
disagreed with the scout. `ModelCopy.of(slot)` gives `{done, total, pct, rate}` straight from the record
(`downloadedBytes`, `totalBytes`, `downloadBytesPerSec`); it adds nothing of its own and does not read the model list.
`ModelCopy.line` words them for the line under the card's bar, drawn by `topology-nodes.js` and patched live by `topology-render.js`.

- Owns: nothing mutable.
- Key exports: `ModelCopy.now` (the record as the page holds it — the only call the two drawers make), `ModelCopy.of`, `ModelCopy.line`, `ModelCopy.gb`.

## pace-rule.js

`PaceRule.eta(seconds, say)` — how a time left is rounded and which of three phrases it takes (seconds in
fives under a minute, minutes rounded up under an hour, then hours and minutes, never days; nothing at all
for zero, a negative or a number that is not finite), apart from the words. The caller hands in its own
`say(key, vars)`: `Pace.eta` the shared dictionary's `t`, `HfFormat.eta` (the `/hf` page, which has a table of
its own) its `hfT`. The rule is one, and `scripts/pace_cases.py` is the one table of cases both screens'
snapshots run against (`test_js_model_moves.py`, `test_js_hf_catalog.py`).

- Owns: nothing mutable.
- Key exports: `PaceRule.eta`.

## cables.js

SVG cable drawing between board cards: board-space rect/point helpers, bezier path builders,
per-id accent colors, status classes, hover highlight with a timed clear, `drawLiveTopologyCable()`
(follows the pointer during a drag) and `drawTopologyCables()` (full redraw into the board's SVG
layer). A cable that cannot be drawn is named in `cableDrops` with the reason, and warned once.
Since the machines' windows (2026-10-11) a router's output to a cell or to an engine's model is put
away on the main board — the cells live in their machine's window — not drawn and not named lost; a
pool's output without its card still is. A machine's window draws no cable at all: its card has no
other end on that page.

A client of the entry has a cable too (the owner, 2026-10-11: a client's activity on the cables, as
the agents' was; 2026-10-12: one cable goes on from a client, and the pools stand in Routing). It leaves from the handle on
its card (`data-topology-proxy-output`, consumers.js) and comes into Routing's card — every client's since 1.3.675, when each
came to see every pool and every model that runs (the owner, 2026-10-27, of these cables: "there are few of them, let them
stay"); it lights with any request of the client (`topologyItemsActivity` on the client's port) — whichever pool and row
serve it, a cell's too, or a model called straight.
From Routing's card a cable goes on to each machine and provider the pools reach (`PoolReach`); a machine's lights while a
request runs on it — any leg but a cloud one whose output is the machine's: a cell, a model of its entry, an engine's model
(1.3.665; before, only a cell's leg lit it, and since 1.3.655 the pools' rows lead to the machine's models: the owner,
2026-10-26, "I don't see the right part of the active lane"). Since 2026-11-03 a leg lights the machine its output stands on
whether that output is a pool's row or a model called straight (Routing's direct column, a pool `live:<output>`), and a machine
reached only straight has its cable while a request runs there or has just ended (the owner: "on the right cables the flow into
it is not seen").

One look with Routing's (1.3.549; the owner, 2026-10-14: "make the main board's connections like Routing's, and keep
how an active one is shown"): a cable ends in a 12 px dot on the card's edge (`.topology-handle`; on a machine's head and a
provider's, which have none of their own, the class `cable-end` that `CableEnds` puts on the head while a cable comes to
it, and `flowing` while that cable carries a request), the line is thin and calm (`--cable-calm`, 1 px) and the accent,
1.5 px, while a request runs or ran in the last 8 s; the cables run from a dot's centre to a dot's centre. What differs
cable from cable is the old agents' role (a fallback's dashes, a priority's colour) and the upstream's health. A cable
that carries a request now has a twin drawn over it (`CableFlow.twin`, cable-flow.js): the same line as drops that run from
the cable's output to its input and, at the same time, from its input to its output (1.3.579; the owner, 2026-10-18: "both
ways at once, not only left to right"); the twin carries the classes a hovered handle finds its cable by, so the hover lights
both. The drops come up and go down: at a cable's two ends they are clear, and a cable that begins to carry a request brings
them up over 600 ms while one that stops lets them go over 900 ms, not at once (the owner: "smoothly, not abruptly"). The dot,
the line and the drops are cables.css, one stylesheet for the main board and Routing; `test_cables_css.py`
reads it. Before 1.3.549 a request was a thick dashed line, and an idle cable was dimmed by how many converged.

From Routing's card (its output, `data-topology-router-output`) cables go to the machines and the
cloud providers its pools lead to (the owner, 2026-10-12): to a machine one of whose cells is a pool's
row, to an account a pool's row calls (`PoolReach`, provider-glances.js) — a row switched off leads
nowhere. The rows themselves stay in Routing; here a cable says only that requests can go there. It
ends at the card's head and lights while a request runs there: a leg names its output (`routedOutputId`, in the running
record and, since 2026-11-03, in the finished one too), and the output's machine is `PoolReach.machines`; a provider's leg
names its account (`cloudAccountId`, `rust/crates/proxy/src/record.rs`). A machine no pool leads to gets its cable only while
a request of a direct route runs there or has just ended; one whose card is missing is named in `cableDrops`.

- Owns: `_cableHighlightClearTimer`, `CableEnds.marked` (the heads that have the dot).
- Key exports: `drawTopologyCables`, `drawLiveTopologyCable`, `topologyCablePath`, `topologyAccentStyle`, `highlightTopologyCable`, `CableEnds`.

## cable-flow.js

`CableFlow` — the drops that run along a cable which carries a request now, for both boards (the main board's cables,
cables.js, and Routing's, pool-board.js). `twin(d, kin, now, { key, from, to })` is the markup of a cable's twin: a
**pair** of paths over the cable's line `d` (1.3.579) — `fwd`, which runs from the cable's output to its input, and `back`,
which runs the other way, half a lap behind so the two do not stand on one another — with the classes of the cable that things
find it by (`kin`) and a lap (`LAP_MS`, 380 ms: one period of the drops' pattern, 26 px, so 68 px a second) and a delay of
their own. The delay is where in its lap `now` stands (`lapAt`): every twin on both pages reads the one clock, so a cable drawn
anew — a scroll, a refresh of the activity — goes on from where its drops were and they do not jump to the start at every
redraw. How the drops look (round, 4.5 px, a glow), which way `back` runs, and that they stand still for a reader who asked
for no motion is cables.css (`.cable-flow`); the lap is here, in the markup, not in the stylesheet, so the two cannot disagree.

The drops come up and go down. Along a cable: with `from` and `to` (the points the cable runs between) the twin has a
gradient (`linearGradient`, in the board's own coordinates) that is clear at both ends and full between `EDGE` (16 %) and
`1 - EDGE` of the length, so a drop is not there at one dot and gone at the other; its colour is the stylesheet's
(`.cable-flow-stop`), so the theme is. In time: a cable that begins to carry a request brings its drops up over `RISE_MS`
(600 ms: the class `rising`, an opacity animation from 0 to 1, `ease-out`), and one that stops lets them go over `FALL_MS`
(900 ms: `fading`, from 1 to 0, `ease-in`, and it stays at nothing). The board redraws its cables many times a second and
the element does not outlive a drawing, so the story is kept here, by the cable's `key` (the same at every drawing:
`main:route:<client>/<agent>/<role>`, `main:router:<machine|provider …>`, `main:consumer:<proxy>`; Routing's
`pb:client:<port>/<pool>`, `pb:row:<pool>/<row>`, `pb:direct:<pool of one row>`): `seen` has what each cable that carried a request was
at its last drawing. A drawing is `round()` — what the last one drew is forgotten — then `twin()` for each cable that carries
now, then `ghosts()`, which is the markup of every cable that was drawn before and is not now: the same pair, fading, from where
`FALL_MS` had got to (the delay says it). A cable seen carrying more than `GRACE_MS` (3 s) ago stopped long ago: no ghost, and
if it carries again it begins anew. A cable that carries again before its drops are gone brings them up from where they had
got to in going down: ease-in down and ease-out up are mirrors of each other, so coming up by the share that is left to
go down is the same opacity. With no `key` — or no points — the twin has no story: the drops are simply there. Pinned by
`test_js_cable_flow.py` (the module itself), `test_js_cables.py` and `test_js_pool_board.py` (what each board tells it:
keys, points, round, ghosts) and `test_cables_css.py` (the stylesheet it leans on).

- Owns: `CableFlow.seen` (the story of each cable that carried a request), `CableFlow.drawn` (what the drawing now under way has drawn), `CableFlow.serial` (the ids of the gradients).
- Key exports: `CableFlow`.

Since 2026-11-08 a page may hold more than one layer of drops — the main board's cables (`main:` keys), Routing's (`pb:`), a machine's
rack (`rack:`, rack-flow.js) — and each draws with its own **scope**: `round(scope)` forgets only the keys that start with it, and
`ghosts(now, scope)` draws the going down of only those, so one layer's drawing does not end the drops of another. No scope is every key, as
before. `twin(…, { shift })` stands a twin `shift` ms away in the lap, so tracks laid side by side (a block's, one for each request its cell
answers) do not stand in columns; a ghost keeps its shift. Pinned in `test_js_cable_flow.py`.

## pool-flow.js

`PoolFlow.of({pools}, agents, now)` — which of Routing's cables carry a request now, read from the monitor's rows
(`ui.latestSystemMonitor.latest.agentProxies.agents`): `active` (a request is served) and `recent` (one finished in the last
8 s, as `topologyItemsActivity` reads the same rows for the main board), as the keys the board's cables are named by
(`client:<port>/<pool>`, `row:<pool>/<row>`, `direct:<pool of one row>`), `direct` — the models called straight, by their
pool of one row (`live:…`), each with the clients whose requests go there and whether one runs now (the rows of «Напрямую»,
1.3.675) — and a `signature` the board decides a drawing by. A request names its own way down the chain: the port it came in
by, and the pool and the row that serve it (`cloudPoolId`, `poolStepId`, `rust/crates/proxy/src/record.rs`). A queued request is not
served yet; a pool the board does not draw lights nothing; a cable that is lit is not also recent. No page in it: pinned by
value in `test_js_cable_flow.py` and `test_js_pool_board.py`.

- Owns: nothing mutable.
- Key exports: `PoolFlow`.

## on-demand.js / on-demand-view.js

The controller decides whose turn it is on the card and measures startup and queue times. The machine's group list, the
assembly page and Routing read the same answer from `GET /api/on-demand/groups`.

`OnDemand.of(answer, now)` reads `{ok, groups}`. `forHost(hostId)` joins groups to a machine, with `"skynet"` and
`"controller"` representing the same machine. `byOutput(outKey)` joins a Routing model to the assembly by its output id.
`reason(outKey)` gives Routing's `pb-queue-why` line. An off group refuses requests at once.
`swap(outKey)` gives Routing's `pb-swap` strip (`OnDemandSwap`, issue #743), which stands in the place of that line while the card
comes to the model by a swap of its group. Who leaves the card for it, and the first moment each may, the controller says in `place` of its row
(issue #751, rust/crates/admin/src/fleet/on_demand/place.rs); the page has no copy of the rule. They leave together, so the strip goes by the last of
them (`OnDemandSwap.last`). While the slice (`sliceMinutes`) of that one runs since it came onto the card (`switch.lanes[].holders[].since`), the strip
counts down to its moment, «not sooner than in M:SS»; after it, «after <model> answers and 10 s of quiet» with no countdown, every one of them named
where several leave; «after <model> answers» where the group waits 0 s or the swap is decided already (`draining`: `holder`, and `holders` for several);
during the start, the load alone, by the last measured start. The moment of one that answers moves with the clock — it is its pause from now at the
soonest —, so the countdown then goes to the end of its slice, which stands still.

The strip names the card the controller names, the one of the group that frees first. The moments are the controller's, so Routing reads them at the
controller's clock (`BOARD_CLOCK`), not at the page's.

No strip where nobody leaves (`place.why`), where the controller promises nothing (`place` is null: its figures are not of now, the card is in a swap for
another, the model takes two cards), for `behind`, `free` and `failed`, or for the model on the card: the line of why it waits stands there. The strip
keeps one height, so a narrow panel cuts its words: each line says them whole in its hover.

`OnDemandPlace` is where a request takes an assembly and who is on that card: `cards`, `others`, `said` — the controller's `place` —, `leaving` — who gives
the card up for it, by id: decided already, or once each may; null where nobody says — and `pairs`: a model of two cards is there or comes, and its
cards are cleared by the pauses alone. The conversation of the machine's page says it in words (on-demand-talk.js). `whyWords` asks it too: «no room» of
an assembly nobody measured is «first the caravan takes … off, then starts this one» (`onDemandWhyAlone`), and one that failed on a card given to it alone
says what to do about it beside the failure (`onDemandWhyBarred`).

`OnDemandGroup.lanes` reads `switch.lanes`, or the first card's lane for older controller answers. `turnOf(lane)` provides the
slice figures where the controller gave a holder, a start time and a slice, and the group is on. `queue` is null when the proxy
does not answer. `OnDemandWaits.words` translates the controller's wait reasons and keeps separate wording for a missing estimate.
The reason `silent` (#761) is neither a start that failed nor a group switched off, and is said in words of its own: the machine by its name, the hour it
was last heard — with the day where that was not today (`OnDemandWaits.heard`, the tile of a silent machine on Routing asks it too) — and that requests to
its models are refused at once.
The reason `at-work` (#761) is no want of memory now: the card has room for the start, and not for the model and those of `beside` once all of them answer. It
is said as a turn the model waits for, never as «no room»: what it needs at work and what would be left beside those there, by name, and with no figures where
the controller has none of now. `draining` says by `why` for which of the two they give the card up, and the strip is the same for both (`OnDemandSwap.SHORT`).

`queue.page` of a row says what the machine's page waits for or is answered (issue #746); the field is there only while there is such a message.
`fromPage(outKey)` gives it to Routing as `{running, waiting, waited}`, null for none.

`OnDemandView` delegates the group list's controls and the assembly page's press «Enable group» on the document. It sends writes
to the controller and reads the groups again after a write. On the machine page the monitor renders without waiting for the
group reading. `GroupRead` updates the page when the answer arrives. `paintList` updates countdowns between readings.

An assembly joins its group and leaves it in the list beside the lanes; its Power step has no row of the group since issue #746
(the owner, #737, remark 8). What it says is of the start, under its facts, whichever tab is open (`OnDemandStart`, `on-demand-cell-start`):
`OnDemandRefusal` reads the last start refusal (`startRefusal` on the assembly's server row), whatever the machine's groups
(`on-demand-cell-refusal`). It uses the page's language for known keys and the controller's text otherwise.
The next controller answer clears the refusal when it reports null. For an assembly of a switched-off group an administrator has «Enable
group» there (`on-demand-cell-enable`), with a line that the group is off unless the refusal says so itself.
`OnDemandView.talk(cellId)` is what the conversation asks of the group (on-demand-talk.js).

## run-strips.js, run-strip.js, run-day.js, run-time.js

Who ran on the cards of a group for the last day, as a strip under their name in the drawer of assemblies (#737). `RunStrips` (one a page, `RUN_STRIPS`,
bound by `OnDemandView.bind`)
holds the day the controller answered (`GET /api/machine-runs`) and what the mouse and the keys light on it. It asks while the drawer is open, and again
only when the machine's `runsRevision` in the topology is another one than the answer's. An answer with `failed: true` is no answer: the controller has not
read its journal. The day is hatched up to now beside the runs it names, and is asked for again after 2, 4, 8 … 30 s (`PollPace`). What moves by itself — the segment of a model that works, «now»,
a silence that lasts — the page counts from the same answer by the controller's clock (`BOARD_CLOCK`).

`RunDay` tells an empty place from a time nobody can speak of. The day begins 24 hours ago to the minute; `runs` are the runs that reach into it, `gaps`
the times with no word and their reasons: `before` the record began, `unread`, a silence of the `machine` or of the `caravan`, and `mute`, a silence that
lasts, from the last report to now. A process that was there before a silence and after it ran through it: its segment is whole, and the hatching lies only
where the runs do not take the whole height.

`RunStrip` is one strip for one moment, made anew with every drawing: its segments and their places, what each says, the sum under it, and what a light
on it lights. It shows every run on the group's cards, of assemblies of no group and of deleted ones too, by the name of then where the assembly is gone or
another model stands under it now. The runs of an assembly that works now wear the accent. `aria` makes the strip a slider whose steps are its marks. Time
goes from the left in every language, as the page is laid out (the owner, 2026-11-07).

`RunTime` says a time in one way for the row and for the strip: `running`, `last`, `stretch`, `lasted`. The row of an assembly of a group says since when it
works or when it last did, after its author (`MachineBuildsRow.clock`); one that starts, stops, fell or is not heard says nothing. Tests:
scripts/test_js_run_strip.py, test_js_builds_rows.py and, in a real Chrome, test_js_run_strip_chrome.py.

## build-emoji.js / build-emoji-tip.js

What a build is best at, in the drawer of assemblies (#792): the emoji of every nomination of /benchmarks its model is first in, at the right of the row under its size. A build
that is second or third somewhere and first nowhere has none.

`BuildEmoji` (one a page, `BUILD_EMOJI`, bound by `main.js` on the machine's page) keeps the last answer of `GET /api/nominations/places`. Who is first the controller alone counts.
The page asks when the drawer is opened, and while it is open once a minute at the most. After a failed request the emoji stay as they were, and the page says nothing of it:
they tell of tests made some day. The row takes its emoji from `html` and the words for whoever hears it from `said`: «1st place: Code. 2nd place: Logic».

**How many have room.** The emoji are drawn over the row, so its height is the same with them and without. `fit` measures the words of the row and leaves as many emoji as stand
beside them; the others are a number, «+2». One stays always. A row is measured once (`data-fit`), and again when the drawer has another width (`ResizeObserver`) or the time
in the row changes its words (`BuildEmoji.anew`). All the rows are read together and written after that, so the page is laid out once.

**The window with the places** (`BuildEmojiTip`) says all the places 1–3 of the build: the nomination, the result, how many were compared. The row of the emoji under the mouse is
lit. Where the build took all its places with loop, the mark stands at its name, else at the rows it took with loop.

| What | When |
|---|---|
| Opens it | The mouse on the emoji, the keyboard on the row (`:focus-visible`), a finger on the emoji. That touch does not choose the build |
| Shuts it | The mouse or the keyboard elsewhere, a touch beside it, a scroll, the row carried or gone, the build first in nothing any more, Escape. The first Escape is of the window, the next of the drawer |

The page draws the list anew every few seconds, so the window is a popover beside the list and not a part of it. After each drawing `drawn` finds the row again, writes
what has changed and puts the window in its place. `MachineBuildsPanel.settled` calls it when the whole page was drawn, once the drawer is open again: a
moment before that the row is there and the drawer is not. Chrome sends `focusout` as it takes the row with the keyboard off the page, before the new row has it. Where the keyboard is
now `BuildEmojiTip` looks therefore after the drawing and not in the event. Over the emoji the hint of the row is silent (`title=""`).

Tests: scripts/test_js_build_emoji.py, test_js_builds_rows.py and, in a real Chrome, test_js_build_emoji_chrome.py.

## on-demand-list.js

The switch in the group's heading turns it on and off. The word next to it says where it stands. A refused press leaves the switch there and puts
an «!» before the word, with no words of its own (#737): the reason is the mark's name and hint and the first line of the switch's hint, which the
keyboard on the switch sees under the heading. `OnDemandView.switchRefusal` is the one place that says whether a refusal stands: until the next
press, and only while the group is not where that press asked it to be. `OnDemandView.say` writes the reason into the drawer's live region once, as
it comes: the region is drawn empty, or every drawing of the page would say an old refusal again. The place of the mark is kept while there is
none, so nothing of the heading moves. Under a group's rows there are no words but those of an empty group.
The device lane shows the same «On demand» badge in both states. The lane caption takes the group's series colour when the
group is on. The lane's caption key lets the live patch update it when the group changes (#457, #458).

`OnDemandList` gives `MachineRack` the group sections and membership. Folding a section leaves its switch and menu
available. The administrator can edit the slice and wait, delete a group after confirmation or create an empty group on a free
card. A member missing from the machine's list has no pick action. A keyed update keeps the open editor and menu.

The «…» of a group is two lines, its figures and its deletion, whatever the group does (#737): an assembly is moved by the drag alone. The menu opens in
the list, under its heading. Where that is under the list's lower edge, `MachineBuildsPanel` scrolls the list until the menu is in sight whole. That can
bring the menu under the pointer, so the second click of a double press on «…» shuts the menu and presses nothing, on a line of it or between two
(`UiMenus.onClick`, `OnDemandView.click`).

`OnDemandMember` is one assembly of a group as the list says it: `state` — `card`, `leaving`, `coming`, `waiting`, `failed`, `silent` (its machine is not
heard: what the last report said of its process is known no more), `stand`, `gone`, the section's order — and `words`, the line under its row
(«on the card · 2:28 more of 5:00», «waits its turn · 1 request, 14 s», «stands ·
start ≈8 s»), with the controller's reason in its hover. What nobody said is said: a start never measured is «start: not measured», a proxy
that says nothing is «its queue not counted», a slice with no clock is «on the card» with no figures, and a group switched off has its
assemblies standing with no start promised. `OnDemandList.paint` writes a line in place; `ON_DEMAND.paintList` calls it on the monitor's beat,
so the slice counts down and the wait counts up between two readings.

While the groups are not read the list says so where they stand (`onDemandReading`, or why they were not read, in the words `api` gave the failed reading) on a
machine with cards: a machine with no group would be a guess. A viewer reads the sections with no press in them. The presses
(`OnDemandView.LIST_PRESSES`: `figures`, `cancel`, `delete`, `add`, by `data-od-list-press`; the panel's form by its submit) go to the
controller one at a time (`listWrite`), their refusals — the switch's apart — stand under the head or the press in the controller's words — the page's own where it
keyed them (`onDemandCardTaken`) —, and the reading is taken again and the page drawn again after each write. Words: `onDemandList*` and
`onDemandCardTaken`, six languages (scripts/test_js_on_demand_list.py). Hooks: `on-demand-list-*` (docs/testability.md).

The assemblies of a group stand by what they do (`OnDemandMember.ORDER`), and among the ones that stand the later one stopped the higher it is (#737,
`LastStop.place`); one that never worked is the last. A machine that falls silent moves no row: each assembly keeps the place it had while the machine was
heard, which the page remembers (`OnDemandPlaces`, one per page) — the controller says of an assembly of a silent machine that it is silent, and no more. A page
opened meanwhile goes by the machine's last word of each process. The heading holds the strip of its cards' last day (run-strip.js) under its line, folded too. The strip moves by itself, so
it is no part of what tells one drawing of the heading from the next (`RackLegend.sumOf`, an item's `live`): it is written into the heading that
stands, and an open menu stays open. The growing time of an assembly that works goes the same way (`MachineBuildsRow.write`).

`OnDemandJoin` (on-demand-joins.js, issue #763) is one assembly that waits to join the group, or one the group did not take: a row of the group's `joining`
(docs/http-api.md). It stands under the group's head, before its assemblies. The row says what the machine does meanwhile and that the assembly joins by itself;
«Cancel» ends the wait, «Close» takes a refusal away once it was read (`OnDemandView.endJoin`, POST /api/on-demand/group/remove with `waiting`). Neither asks
first: nothing of the assembly runs for the group yet, so nothing is stopped. The keyboard goes to the group's «…» then.

- A look for room and a comparison are one wait in the same words: the machine goes from copy to copy, and the lines would jump with it. The state `coming` has
  words of its own: the machine still brings the files of the assembly's former settings, and those of now come after them.
- The copy compared now and how much of it is read are an item of the list of their own, kept empty between two copies. A reading of the groups writes that item
  alone. The press stays the same element, under the pointer and with the keyboard on it.
- A viewer reads the row with no press in it. While the group is folded or a search is typed the rows are hidden, as the group's assemblies are.
- The refusal is said in the page's words where it has a key (`errorWords`), or as the controller said it. The keys of a machine's refusals are
  `rules::GroupCopies`: `test_js_on_demand.py` reads them there and asks each for words in six languages. It is no `role="alert"`: the list is drawn anew with
  the page, and would say it at every drawing.

`OnDemandCeilings` (on-demand-ceilings.js), kept by `OnDemandView`, decides when the controller is asked about an assembly that stands. The
question is `POST /api/cell-ram-plan` through `RamPlanAsk`, an administrator's: once per assembly, its settings and its machine, so the next tick of
the polling asks nothing, and at most two are on the wire. It has two readers. `reserve` says what a start reserves on its card and in RAM (#574,
#578): its answer draws the page again; a question that did not come through draws nothing and is asked again by the next drawing, a refused one (403)
is not. `line` asks the RAM limit for the hover of a row of the Assemblies drawer (#653, `BuildLimit`), with the build's values where it stands on
them (#712), when the pointer or the focus comes to the row; the question of a row the pointer left before it was sent is dropped, and `said` reads the
answer. The line under a standing assembly's name that #479 meant for the limit was never drawn — the list was given no settings to ask by — and is gone.

## machine-build-targets.js / on-demand-drop.js / on-demand-move.js / on-demand-transfer.js

An administrator can drag an assembly by the six dots (`MachineDrag`, 5 px threshold). The whole group accepts a drop, including
the heading, gaps and lower edge, even when empty or folded. Outside groups takes a member out. The frame and status explain the
decision without moving the rows. After release the full refusal stays in an alert through refresh, filtering and folding (#732).
A name conflict and a busy card have separate explanations. The grip only starts a drag, and the drag is the only way to move an assembly (#737):
the keyboard has none. Held at an edge of the list, the assembly makes the list scroll (`MachineDrag.leanStep`), so a row of its very end reaches a group
at its top. The cross of a refusal leaves the keyboard on the «…» of the group that said it. Scrolling over the text stays native.

Each move needs one confirmation, even for a stopped assembly. A fresh reading checks the source, target, permission and
consequences. Cancellation, a known refusal, the current group or a changed decision sends no write. The drawer blocks a second
move of the same assembly while asking or writing. An enabled group may start a stopped assembly automatically if there is
room on the card. A running assembly may need to restart. A disabled destination stays off and a running assembly stops after
its replies. Removing it also lets it finish its replies. If removal succeeds but `stopped.ok` is false, the assembly is already
out and the drawer reports the stop failure separately.

- Adding from Outside groups uses the target's `admits` decision and `POST /api/on-demand/group/add`. Removing uses
  `POST /api/on-demand/group/remove`. Each sends `groupId` and `cellId`. Switching a group on is a separate action.
- An add is taken at once, or the assembly waits for its machine to find room and joins by itself (#763): the answer names it among the group's `joining`, and
  the list has its row from the next reading (on-demand-joins.js). The add did not fail, and nothing says the assembly moved. The same add again, while it waits,
  is no second one: the wait goes on, and `switchOn` of either holds.
- Moving between groups requires #734. The extended answer must have `transferVersion: 1` and a matching decision in the
  destination's `transfers` for `cellId` and `fromGroupId`. Only an allowed move with a valid `expected` can proceed. The
  drawer sends one `POST /api/on-demand/group/transfer` with those IDs, `toGroupId` and the unchanged `expected` from the
  confirmed preview. It never chains removal and addition or sends a separate start, stop or switch.
- A refusal before commit leaves the original membership intact. A committed move stands even if the subsequent start fails.
  `committed` describes membership, `transition` the requested process change and `cells[].run` the reported process state.
  The drawer applies the confirmed membership and reads again. After a lost response it only reads. If that fails too,
  the outcome remains unknown. It never repeats the write.

## params-page.js / params-list.js / alias-*.js / engine-id-label.js

`/params` since issue #649 (the owner's mockup a5 of 2026-12-12): the aliases of the launch parameters, the engine IDs they are written for
and the groups — nothing else. The list stands at the left (one third of the width), the editor of the alias chosen at the right (two thirds).
Everything the page shows is read from `GET /api/aliases` (the controller's #648), `GET /api/auth/me` and `GET /api/engine-catalog`; every write
goes through `POST /api/aliases/{put,move,remove,role,role/preview,ready}` and `POST /api/param-groups/{put,remove,order}`.

- `ParamsPage` (params-page.js) — reads, draws the three parts (the strip of engine IDs, the list, the editor), keeps the choice in the address
  (`?alias=<id>`, `?engine=<id>`) and does every write. A refusal of the controller is said by `AliasRefusal`.
- `ParamsList` (params-list.js) — the rows under their groups, the search (name, ID, comment, role, command words), the engine the address
  names (`engine`, #760: only the aliases with a command for one of its IDs, `params-engine-only` says whose and «Show all» lets go), the filter «System»
  (the 34 roles, those with no alias first), the drag handles. The row's ID frame copies the ID. The engine icons of a row have four places
  (`ParamsList.MARK_SLOTS`): an alias with more engines draws three and `+N` (`alias-engines-more`, its hover names the hidden engine IDs), so the name
  and the label «system» keep the line (#666).
- `AliasCatalog` (alias-catalog.js) — the answer of `GET /api/aliases` as one object: groups, aliases, roles and their holders, engine IDs.
- `AliasDraft` (alias-draft.js) — what is typed before «Save»: dirty or not, what is still empty, the body of `put` (a held role never goes in it).
- `AliasCommandText` (alias-command-text.js) — a command as one line and as the controller's words; `{v}` at the caret; the example line.
- `AliasEditor` (alias-editor.js) — the right pane: name, the ID frame (one button that copies the ID), group, comment, role, the type tiles (`AliasTypeTiles`; a role chosen fixes the type and whole numbers at once; the bounds stay the alias's own inside the bounds of the role, the editor refuses a bound outside them and names them before «Save»), the tabs of engine IDs in the order of the engine IDs block and a panel each.
- `AliasWindow` (alias-window.js) with `AliasRoleDialog` («Pass the role on») and `AliasEngineWindow` (behind «＋» of the tabs).
- `AliasRefusal` (alias-refusal.js) — the controller's English refusals (they carry no `key`) said in the screen's language; an unknown one is
  said by one general sentence and its English words stay in the hover (bug #494). `html()` says the side the sentence is read from (`dir="auto"`).
  Where nobody answered — the way there broke, a gateway answered instead (`unanswered`) — it is not called a refusal of the controller (#772): `AliasRefusal`, a write
  on /params, and `EngineIdRefusal`, a write of an engine ID, say that the change may have been saved and where to look; `ReadingRefusal`, a preview or a reading, says to ask again.
- `EngineIdLabel` (engine-id-label.js) — «E2 · probe», and «E1» when it has no name; the engines page draws the same.

Words: `params*` and `aliasRoles.*` (six languages). Hooks: `alias-*`, `params-strip`, `params-eid*` (docs/testability.md). Tests:
scripts/test_js_params_page.py (the real modules, a fake DOM), scripts/test_params_layout_css.py (the widths).

## model-queue.js

`ModelQueue` — a local model's queue as Routing draws it (1.3.663; the owner, 2026-10-26: "several pools may go to one local model, so the
queue is to be made on the model, not in the pool"; the mockups on canvas Wo63Az2b3Vc7C6sv6h3vyj). `ModelQueue.of(agents, keyOf, slots, now)`
reads the monitor's rows of requests — the rows `PoolFlow` reads — into one queue per model, by the board's key of the model a request is on
now (`ModelQueue.keyOf`, which Routing's `PoolBoard.queueKey` and a machine's page read: a pool's row names it, so a request that went on is
the next row's; a direct route names its cell's output; a subscription's row has none): who holds the slots (`slotAt`, a served one) and who waits (`phase` queued with `queue.since`), the waiting in
the proxy's order (`queue.position`). Each waiting request carries what the proxy decided for it (`rust/crates/rules/src/model_queue.rs`,
`QueueLeave`): when it leaves (`leaveAt`) and where to (`leaveTo`: `next` — the pool's next ready row, `refuse` — a 503). Nothing of that is
worked out here: a request that says no leave is drawn as one that does not leave by itself ("no limit", no bar, no end), a slot count
nobody said (`slotTotals`) is "?". A request is named by its client and its pool's name (`html(rowOf, poolName)`, `PoolBoard.poolName`):
the pool's id beside another model's queue read as the model the request was for (`gpt-6-1-sol` at qwen3.8's, 1.3.665); a request of the
built-in client is named by the model, as Open WebUI calls it — its pool of one row is not in the file, and `PoolBoard.poolName` finds it in
the client's `catalog` by its `pool` (1.3.670: the strip said "Open WebUI · live:mm:3a5…"). A slot says how long it has been held and how
long its client still waits — the moment the proxy says on the record (`clientDeadline`, 1.3.666) — and since 1.3.670 stands on its
client's scale (`runSpan`): from the moment the proxy received it to that deadline, amber for its wait in the queue, stripes for its work,
the rest what its client still waits (the owner, 2026-10-27: "why is the end unknown? we know when the request came and where it is cut
off"). The model never says how long its answer is, so the bar ends where the client stops waiting, not where the answer will; a record
without a deadline keeps the stripes with no end. A model no request is on finds its slots by the name of its queue on its output (`slotGroup`, which
the controller gives each output of a cell or of a machine's model — `capacity.slot_groups`; `PoolBoard.slotsOf`): before 1.3.664 an idle
model's strip said "0 of ?". `chip()` is the model's line ("1 of 1 · 2 waiting", amber while someone waits, nothing while nothing
happens). Every moment in these rows is the proxy's, so the board counts from the controller's clock (`PoolBoard.controllerNow`, `BOARD_CLOCK`), and not
from the computer's (issue #772): by a clock five minutes behind, a request that leaves in 25 s read "waited 0:00 · 5:25 left". The cables are lit by the same
clock (`flowNow`). `rowWait(pool, row)` are the words of a pool's row whose request waits ("waiting · 25 s left"); `html(rowOf)` the queue in
the model's strip — the slots on their clients' scales, each waiting request with its position, "next for the slot" on
the first, how long it waited and how long is left, a bar on a scale of round steps (`QueueScale`: ticks and labels, minutes or seconds,
the unit at the end) and a mark of its end — "→ row 2" by the number of the pool's next ready row (`PoolBoard.rowOf`, from the proxy's word
on each row) or "→ 503". `QueueTime` says the times ("1:05"; what is left rounded up). The three stand in the parts of the page that live (pool-live.js,
issue #754): the tile of the machine, the pool's row, the panel; on the monitor's beat each is written over in place, and what would read the same is
not touched. The list scrolls in its holder (`data-pb-scroll="dock"`), which stays while the list in it is written anew, and takes the height the phrase
and the facts of the model leave it (pool-board.css): the list
was a scroller of its own, 112px high — the second of two waiting requests was cut in half over an empty foot, and a scroll went back to
the top with every reading (1.3.670). A model on no card has no places, and the head «Busy 1 of 1» does not stand over its queue (`stands`, issue #754). Pinned by `test_js_model_queue.py` and `test_js_pool_board.py`.

The messages a person writes on the machine's page (issue #746) are no requests of the entry, so the monitor has no rows of them: the queue takes
what the group's answer says of them (`page`, `OnDemand.fromPage`; `PoolReading.queue` puts the two together, and the proxy's count of the slots). One
being answered is a slot taken — never more than there are (`busy`) — with a row of its own, `pb-queue-slot` `data-t-state` = `page`; those that wait
are said over the strip, in the place of «Nobody waits» or beside the programs' count. The line on the model's card (`chip`) counts both alike (`waits`),
and its hover says how many of them are messages: until issue #772 it counted the programs' requests alone, and a model two messages waited for said nothing.

- Owns: nothing; the board's `queueDrawn` keeps what each mark holds.
- Key exports: `ModelQueue`, `QueueScale`, `QueueTime`.

## client-name-settings.js

`ClientNameSettings` — the one name every client goes to the cloud providers under (1.3.692; the owner, 2026-10-31: "let us present ourselves as one; it is purely for the home, and if they ban us, let
them"). The head of Routing's Clients column carries `buttonHtml` ("Seen as: own names", or the name that is set), which opens `panelHtml` at the top of the column: the field, and what filling it means. A field
let go is saved as the proxy's policy (`POST /api/agent-proxies/policy`, `clientName`) as it was typed: the rule of what can be a name is the server's alone (`rust/crates/rules/src/client_name.rs`), so what it refuses
comes back in its words and the field goes back to what it keeps. The field holds the board's drawing while typed in (`PoolBoard.typing`).
Saves take turns with those of the queue's fields, for the policy is one (`PoolBoard.savePolicy`).

- Owns: `open` (the field shown).
- Key exports: `ClientNameSettings`.

## model-queue-settings.js

`ModelQueueSettings` — the settings of the models' queue, one for every model (the owner, 2026-10-26: "let us first make one for all";
"let it be seconds and minutes"): `queueYieldSec` — how long a request waits for a busy model while its pool has a ready row further on
(0: it gives way at once, as before) —, `queueLimitSec` — how long it waits with nowhere to go before its client gets 503 (0: no limit,
it waits until the client gives up, as since 2026-06-07) — and `clientTimeoutSec` — how long the clients wait for an answer, 60 min
unless said, from 1 min (1.3.666; the owner: "I plan to give all agents this waiting period"). `FIELDS` is the twin of the proxy's `ModelQueuePolicy.FIELDS`
(names, defaults, bounds), held to it by `test_js_model_queue.py`; all three are typed in minutes and kept in seconds (`per`). The
patience goes by half a minute and is no longer than a limit that is set (1.3.681; the owner, 2026-10-29: "not in seconds but minutes, and
no more than the value in 'wait up to'"): the form refuses more, `ModelQueuePolicy.values` cuts it, so a limit lowered under the patience
takes the patience with it. The head of
the Models column carries `buttonHtml` ("Queue: 1.5 min · 25 min", "at once" and "no limit" for the zeros), which opens `panelHtml` — the two
fields at the top of the column; a model's strip says them in words with the legend of its scales (`sideHtml`) and a "Change" that opens
the same fields. The words end with how long the clients wait — the timeout to give the agents (`pbQueueClientWaitSaid`; the owner,
2026-10-26: "write 'set this for your agent' so they match"). The strip's settings begin at its top, beside the model's state and its
queue (`.pb-queue-main`), 340px wide, in a strip 204px tall: measured on the live strip in all twenty languages, the tallest (French)
ends 14px above the strip's foot, Russian 17px, English 49px. A field let go is saved as the proxy's policy (`POST /api/agent-proxies/policy`), refused before it is sent when it is
no whole number in bounds; the board then draws with the policy the controller keeps. The fields hold the board's drawing while typed
in (`PoolBoard.typing`). Fields let go faster than the answers are saved one after another (`PoolBoard.savePolicy`, issue #772): each when its turn comes, held
to the bounds of the policy kept by then, and the page is drawn by the answer to the last. Until then the second field was not sent at all, under the first's «Saved».

- Owns: `open` (the fields shown).
- Key exports: `ModelQueueSettings`.


## server-order.js

Routing stores the order of the Models column on the controller (`POST /api/topology/server-order`).
`ServerOrder` puts machines and accounts in that order. It keeps the relative positions of cards
outside the current view when the operator moves a card. Pool rows have their own order.
The board redraws the columns when the order of machines, clients or pools changes in another window.

## topology-dnd.js

`bindTopologyDragAndDrop()` binds the board's controls after each render. A click or Enter on the
Routing card opens `/routing` in this tab. The buttons and help inside a card have their own actions.
The same module binds the account windows, request details and cable highlighting.

## output-cells.js

`OutputCells` looks up the model behind a local row in the Models column. The output identifies
a machine's model (`mm:<hash>`) or an engine's model (`eng:<id>`). A machine model can have several copies.
- `upstream(out)` — the proxy's queue group of an output, as it stamps its requests: `host:port/model` for a machine's model,
  `host:port` for an engine.
- `nodeAt(out)` — the machine the output names (`hostId`); null when the board has none of that id.
- `modelOf(out)` / `copies(out)` — the machine's model as its scout last said it (`entryModels`), and its cells.
- `state(out)` — `running | stopped | starting | failed | unknown` from the scout's word on the model (an engine's model from
  its engine's state); a model the board does not have, or an output of any other kind, is `unknown` — never stopped, never
  idle. A cloud output has none (`""`). A machine's model whose process is up and has not answered its health yet is `starting`
  (issue #751): its scout says `loading: true` beside `running`, and its lamp is amber with the word beside it until it can answer.
  Of two copies the one that answers makes the model `running`. An older scout sends no such word.
- `name(out)` — the model's name, an engine's label (else "model · engine"), else the output's label; never a port, and ""
  when nothing names it.
- `marks(out)` / `jobs(out)` — what the model does, as the cell card's chips draw it.

## routers.js

`renderTopologyRouterCard` draws the Routing card on the main board. It counts clients and pools.
`routerOutputsState` distinguishes an empty list of outputs from an unread list. The activity light
follows requests from clients of the entry and any older client assigned to this router.

`PoolBoard.machines` groups local outputs by machine for the Models column. `setEngineModelExposed`
in remote-cells.js handles the model switch shared by the board and the Engines page.

**Modals & panels**

## topology-modals.js

A row of the request log in one line (`topologyLogSummary`, the head of the window that history.js opens over it), the thresholds of the
queue as `POST /api/queue-thresholds/recalc` last answered (topology-activity.js draws them over a waiting request) and a client's own name
(`editTopologyClientAlias`). The windows that gave the file its name are gone: the controller's own server's detail and GPU logs with its cells in
step 6.9; the queue and priority window, the priority window, the proxy logs and the raw `agent-proxies.json` with #787 — the last button that opened
them had left the board long before. `check_page_leftovers.py` holds the pages to it: a window has a way in, a hand has its button, a word is said.

- Owns: `queueThresholds`.
- Key exports: `topologyLogSummary`, `recalcQueueThresholds`, `editTopologyClientAlias`.

## llama-edit.js

The cell editor's shared parts (the `tr-` form; its opening and saving live in remote-cells.js):
applying a saved config to the form, the runner tabs and what each runner can launch, the
command-cell preview and the script it names, the running-cell beam, and the
preview baseline via `setEditCurrentCommand()` so the diff compares against the cell's own
command. A field of a runner panel opens on the cell's own value or, where the cell's config does not name it, on
its own default in the markup (`PanelField`: the option marked selected, a box as drawn, an input's value
attribute) — never on what the cell opened before left in it (1.3.614); a box reads "1", "true", "yes", "on" as
ticked and nothing else. Also closes the shared confirm modal (`closeConfirmModal`, resolving through
`ui.pendingConfirm`). The controller's own cell editor (`te-`), its start-server.sh backups and
snapshots, and the classic single-server confirmations went with its cells in step 6.9.

The command aside's two panels that say what the cell has **saved** — «Current command» and the history of its commands — are
`SavedCommand` (issue #377). They are read from the board's row of the cell (`slot.savedCommand`, falling back to the custom cell's
`COMMAND`; `slot.commandHistory`, whose row is drawn by `shown`, with the keys hidden, while ↺ puts its `command` back whole, issue #772), not from the form, so they follow the board: `renderCommandCellPreview` draws them on a typed field,
a pick and a language change, and `CellForm.followBoard` (remote-cells.js) draws them at every reading of the board, which
`refreshTopology` tells it of — also while a focused field holds the board's own drawing back. Drawn only on a typed field they kept the
line the cell had before an Apply until the page was reloaded (v2.1.140: Apply at 14:14, and at 14:26 the block still said
`--resident-budget-gib auto` while the controller served 30). A panel is written only when what it says changed — a reading comes
every 1.5–5 s, and a rewrite would take the selection of a command being copied and the ↺ button from under the pointer; the history
counts its words among what it says, so a language change draws it again. A form that holds no kept cell, or a cell the board shows no
row of, draws nothing: a row that is not shown is not a command that was never saved. Pinned in `scripts/test_js_llama_edit.py`,
`scripts/test_js_remote_cells.py` and (the call from `refreshTopology`) `scripts/test_js_topology_render.py`.

The llama.cpp panels are the same thing (issue #388): «Command (on client)» (`tr-currentCmdline`) and the baseline `_cmdBaselineTokens` that «New
command (on client)» is compared with. `setEditCurrentCommand` draws them at the form's **open**, from the form's fields (a saved cell's are as
its record says them, so an unedited form says «no changes»); the open also notes which saved config it drew from (`_editCmdKey`, `SavedCommand.configKey`).
After that the cell saves something — «Apply» — and `CellForm.followBoard` → `SavedCommand.follow()` draws the panel and the baseline again from the
row's `slotConfig`, asking the controller's `/api/llama-command-preview` for that config (not for the fields: a typed field that is not applied stays a
change in «New command»). It asks only when the row's saved config is not the one noted, so a reading every 1.5–5 s costs nothing; until the answer
comes the panel and the baseline keep what they hold (the open blanks them, a follow does not: a blank baseline marks every flag as added); no answer
asks again at the next reading; an answer outdated by a newer open or follow (`_editCmdSeq`) is dropped. There is one call for «Current command», the
history and these two, so no panel has its own way of noticing that «Apply» saved. Until #388 only the open drew them: after «Apply» the panel kept
the command the cell had before it and «New command» marked what was saved as changed. Pinned in `scripts/test_js_remote_cells.py` (`client_command_*`).

What the form shows of a field's words is decided in the markup and two places of code. A **note** is
`<p class="field-note" data-i18n="…">` and is shown, compact, under its field; the editor's CSS
(`monitor.css`, `.topo-edit-form .field p:not(.field-note)`) hides every other paragraph of a field —
the **descriptions**, whose words are the (?) tips'. A field written as a bare label and input gets
its tip by id from `_STATIC_TIP_FIELDS`; a value only the shared picker sets has a carrier `.field` of
its own, which `applyCellKindUI` hides without the panel around it. `scripts/check_cell_form_text.py`
holds all of it: prose without a key, a hidden paragraph with no tip, a carrier that takes its panel
with it. It has no known exception now. The model-cache panel was the last: its note is three
parts with keys (the words before the path, `<code>`, the words after) and what `purgeRemoteModelCache`
writes goes to a status line of its own (`tr-purgeCacheStatus`, cleared when the form opens), so the
note is never rewritten and every number is said by a key with `{n}` and `{gb}` (`topologyPurgeCacheResult`,
`cacheTotal`). What stays is named there and in the toast (last-copy.js), and the list of copies is read again after the
clearing (`listRemoteCache`), as when the form opens: it was drawn as empty whatever stayed. The machine asks the library
first, for up to half a minute, so an answer that comes when the form holds a cell of another machine writes nothing there.

An optional toggle (`optionalToggleFields`) reads back as stated only while it is marked in
`dirtyOptionalToggles` (form.js `readConfigForm`); since 1.3.625 the config that fills the form sets
the marks — a cell's stated "0" or "1" is marked, an unstated toggle is not. The marks lived from
whatever the page touched last: a cell saved with `KV_OFFLOAD` "0" lost it at its next Apply from a
page just loaded, and a toggle touched for one cell came stated into the next one opened.

- Owns: `_editCmdSeq`. The command tab has no presets (1.3.611): whisper and the TTS engines are runners, and a server
  is a runner, not a preset.
- Key exports: `applyConfigToForm`, `applyCellKindUI`, `wireCellKindToggle`, `renderRunnerTabs`, `closeConfirmModal`, `setEditCurrentCommand`, `renderCellPreviews`, `syncLoopSwitch`, `renderOwnCodeNote`.
- The runner tabs read everything of a runner from the registry (`state.runners`, `rust/crates/admin/src/domain/runner/row_json.rs`): its words
  (`labelKey`, `benefitsKey`, `minusKey` — the costs in the tab's tip — and `needsKey` — why the tab is grey), whether it
  has llama's flags (`llamaConfig`), a CPU mode (`gpuOnly`), and whether it runs on one card (`oneCard`).
- `runnerAvailability(runner, pfx, file)` is that one question — can this engine run this file — and the form's runner tabs ask it. The
  launch builder and the «Engine ID» field of a saved build's settings stopped asking it in issue #720 (the owner's variant Б): they refuse
  no engine ID for the model's file, the marks of the engine IDs order their cards, and the engine finds out at its start. A file whose architecture
  some engine claimed for itself (a runner's `stArchs`/`ggufArchs`, `ModelArtifact.declaredBy`) is not run by a wildcard either:
  «accepts anything» is no evidence (issue #160 — the TTS checkpoint `qwen3_tts` had vLLM standing bright first in the shelf, its start dying
  on «Transformers does not recognize this architecture» while 📢 Qwen3-TTS stood beside it equally bright and nobody could tell which of the
  two to pick; the shelf caption had promised the dimming all along). The generic kinds — `safetensors`, `llm-gguf` — answer to no claim and stay open to the wildcard, and so does a file
  the library holds no architecture for: the board greys what it knows cannot run the file, not what it has not read. A kind a package
  declares — a folder its table of models names, a file of an ending its `formats` declare (`.basalt`) — is the first kind that package
  names (`artifacts`), and only an engine that names that kind runs it: a wildcard has no reader for such a container (issue #440: the
  page wrote the word `basalt` and three kinds of its own; its table of cases is `contract/model_artifact_kinds.json`).
  An engine that ignores the shared picker is not judged by the picker's model.
- `renderCellPreviews(pfx)` draws the controller's launch preview for the selected runner, the Strata draft note and the Loop
  switch of a Qwen4 build (`syncLoopSwitch`). Call it after writing fields the preview reads. `scripts/test_js_cell_previews.py` pins a
  pick, a pick that keeps the runner, a form opening and a typed edit on the page's real
  listeners. A typed or chosen edit of ANY field reaches it through the form's own `input` and `change`
  listeners (remote-cells.js): nothing keeps a list of the fields a runner's command reads. A list
  of that kind, in `wireCellKindToggle`, had no `ALIAS`, no draft file, no language field and no port,
  so typing there left "New command" on the old text; it is gone.
- `syncLoopSwitch(pfx)` (#547) shows the Loop switch of the Strata panel for a Qwen4-35B-A3B build alone (cell-config.js `Qwen4Build`,
  the rule the config keeps the switch by) and hides it for a Flash-Next pack, a file beside the build and an engine whose row
  carries no `loop`. Only `renderCellPreviews` calls it: every open, pick, edit and switch into Strata ends there. Under the switch
  stand the field's help of #530 and one fact of Strata's: with thinking off a request skips Loop (`strataLoopEffortOff`).
  `scripts/test_js_cell_previews.py` pins it on the page's real listeners: ticked, the line asks `STRATA_LOOP` «1» and the preview
  shows `--loop on`; a saved build with Loop opens with the switch shown and ticked.
- `syncBuildFields(pfx)` (#557) hides in the same panel what a Qwen4 build takes none of — the draft's picker and its line, the draft's
  vocabulary, the reserve of the card — and shows a draft or a reserve the start would refuse. Under the panel a pack and a DeepSeek set
  read `strataPanelNote`, which says the draft layer their start brings; a build reads `strataBuildPanelNote` (#563): its start brings
  the build's files and no draft layer. Only `renderCellPreviews` calls it. `scripts/test_js_llama_edit.py` pins both.
- `renderOwnCodeNote(pfx)` (issue #167) says above the box of the trust what the model these fields name says of its own Python code —
  `ModelCode.ofConfig` read of the form's own fields (`readConfigForm`'s way: a ticked box is "1"), in words of its own
  (`launchCodeNeeds`), nothing at all while nothing refuses the start. It runs from both redraws of the panel: `renderRunnerTabs`
  (open, picked model, switched runner, language) and `renderCellPreviews` (every edit, the tick of the box among them), so the line
  never outlives the field it was read from. `scripts/test_js_llama_edit.py` pins it, negative for an HF repo id, a row whose config.json
  was not read, a runner that carries no trust and a panel with no such node.

## remote-cells.js

Remote cell lifecycle on client hosts: reserve cells, start/stop via `/api/topology/client-llama/*`,
the `tr-` remote edit form (per-host model caches, GPU pickers, nvidia-smi source buttons — `nvidiaSmiSources`
lists the controller's machine only while it can read its GPU, and with no source the monitor drawer
on the board's edge hides, 2026-10-08),
model-cache purge, and client/agent/slot deletion. Optimistic
pending-start placeholders drive `startRemoteStartWatch()` — a 2 s `refreshTopology()` loop that
stops itself when nothing is starting, with a 240 s timeout turning placeholders terminal.
`formOnControllerMachine(pfx)` says whether the cell form's machine is the controller's own (its
node's `controllerMachine`), whose cells run through its scout since step 6.8: then its files are
the controller's — the models tree it lists and the home it reads scripts from. Only there does the
form write a vLLM model as a path of that tree (anywhere else the pick is its place among the models), and offer the seamless runner and
its language, and the content of a script its command
names; any other machine keeps them held back.

`reserveEngineCell(hostId, kind, model)` is the «+» on a model's line under an engine's cells:
nothing is asked — the line names the engine and the model — and the new cell's name is the controller's answer;
one reserve at a time on a machine. It sends through `postReserve` (the machine's spinner until the
new cell is on the board, its flash, the controller's refusal as the toast —
`rust/crates/admin/src/fleet/engine_cells.rs` holds the words). The Reserve-cell stub under a machine's cells,
with its "where does the new cell run" dialog (`reserveServerCell`, `reserveEngines`), left in
1.3.393 (the operator's call): a caravan cell began at «＋ Add model» (the wizard is gone, issue #11), an engine's at its shelf. `actOnEngineModel`
unloads a model (confirmed like a stop) or deletes it (the danger look, the machine named); it sends
no other act — no model is loaded from the board. `cellServiceAction` asks when a start comes back
`short` — a cell in an engine whose model would not fit into the cards' free memory: the numbers
("≥" when the need is the model's file alone), and on "start anyway" the same start with `force`.

The new-cell wizard that «＋ Add model» on a machine's card and page opened (add-model.js, 1.3.638) is gone (issue #11). What the launch
builder's Start assembles the new cell's config from the launch data (launch-config.js `LaunchConfig.of`). The plan saves
the config through `save-config` and starts the returned cell through `server-cell/action`. In the Settings tab the operator
opens the model picker from its field. The picker and memory estimate read the form's model, projector and draft through
`modelChoiceOf`: the words in the form's lists. An empty list is a choice — text only, no draft — and no file of the record the form was opened on
comes back into it (#750). No form has a
PORT field since 2026-11-08: a cell's port is leased by its scout at each start, and a command's preview says `{{PORT}}`
(`LEASED_PORT`, the twin of `LlamaArgs::LEASED_PORT`). A saved cell reveals the caravan's
cells on its machine's chips (`CARD_FOLD.reveal`), so the new cell is not saved out of sight.

`CellForm` (`CELL_FORM`, 1.3.625) is the `tr-` form — the one editor of a cell's settings, standing in the Settings tab
of its block (cell-settings.js): `fill` (the cell's saved config; `fillCellForm` does the filling and shows no screen of its own),
`holds`, `read`, `set` (as typing would), `checked`, `locked`, `settle` (what leaving a field does), `caching` (the switch of the copy on
the machine's disk, read or turned), `lay` (the inputs written with the four parts of a record), `sendable` (a record as a save sends
it, with the rules said before it), `save` (the
editor's Apply, true when saved — `submitRemoteLlamaStart` answers it; `{confirmed: true}` skips its question when the
caller asked it already; `edit` is what the person changed of a saved assembly, build-edit.js: with it the record read after the question is
sent with that change over it, without it the form whole), `placeMap`, and the events `filled`, `answered` (the question of a save is closed),
`saved` (with the record sent and the id of its assembly) and `moved` (the host the
editor came to and the one it left). Every method takes a cell's key — its id, or `new:<machine>`
for a cell not made yet. The «Assembly settings» dialog that used to hold this form is removed whole (issue #195, step 2):
its overlay, its header Apply and Cancel, `openCellForm`, `show`, the `hidden` event and the keeper negotiation went with it.
The card's ⚙ and every other door lead to the machine's page with the Settings node of the cell
(topology-nodes.js `openNodeServerDetail`); the tab asks about edits not applied itself (`CellSettings.leave`) before a filling.
The form's Apply button is the tab's foot's (`data-cell-window-apply`); the busy signal while a save is on its way is the
foot's own (its buttons disabled), not a header button's. A save over a running process is said in the foot's place for as long as that
process runs (`SettingsRun.saved`, settings-run.js), any other one as «Saved.» in the same place; a save of a build that has no row on the board yet, by the toast.

The editor's DOM is one node, `#cellEditor` (index.html), waiting in its hidden home `#cellEditorHome` between mounts,
and `mount(hostId)` is the only hand that places it; `hostId()` says where it stands ("" while nothing has placed it — an absence,
not the home). One node and several hosts, moved rather than copied: copied into two tabs it would be two live editors of one cell —
two sets of `tr-` ids, and `wired` wires only the first it meets. A node moved within the DOM keeps the listeners it was given,
so the fields, the runner tabs and the command previews come along; that is why the seam moves the node instead of building it again.
The form's parts are found under the node itself (llama-edit.js `_cellEditorRoot`), not under its current host — the runner tabs,
the static tips and the running-cell beam work wherever the editor stands.

A cell is keyed by its id across the module (2026-11-08): `cellServiceAction(cellId, action)`, `deleteServerSlot(cellId)`;
a cell's buttons carry `data-cell-id` and are read by `CellButton`. The port
picker, its swap, the exclusions and the scan went with the port a cell held whether it ran or not, and so did the board's own
"starting" record of a machine and its stop of every cell (`submitLlamaStop`).

A confirmed stop is held by `CELL_STOP_HOLD` (`CellStopHold`, issues #87 and #124): `begin` takes what the cell holds from the board's
topology before the stop is asked (its figures leave the topology before its memory does), `until` reads the topology anew every 1.5 s
until it says the cell let go and its card says the memory is free (cell-stop.js `CellStop.freed`), or that another run of the cell began
(`CellStop.began`, issue #652), or 120 s pass, and `end` drops a refused or failed stop. Its records (`stops`) leave on every way out; the machine's page reads the machine through `over`
(topology-nodes.js `machinePageView`).

- Owns: the pending-op collections — `_stoppingHosts`, `_deletingSlots`, `_reservingCells` (by machine: a reserve has no cell yet), `_newReservedCells`, `_stoppingCells`, `_pendingCellActions` (by cell id) — plus `_remoteStartWatchTimer`, `_nvidiaSmiSource`, `CELL_FORM` (its hearers and what the form holds: `held` of cell id, machine, cards and CPU, `openedOn`, `wired`, `cachedModels`, `purging`, the editor's `node` and `host`), and `CELL_STOP_HOLD` (the stops under way and what each cell held).
- Key exports: `reserveEngineCell`, `reserveEngineButton`, `preselectModel`, `actOnEngineModel`, `serveEngine`, `submitRemoteLlamaStart`, `cellServiceAction`, `startRemoteStartWatch`, `remoteStartupInFlight`, `fillCellForm`, `boardCell`, `formCell`, `bindServerSlotControls`, `formOnControllerMachine`, `CellForm`, `CELL_FORM`, `CellStopHold`, `CELL_STOP_HOLD`.

## cell-stop.js

`CellStop` (issue #124): a stop asked of a cell, from the moment it is asked until its machine's readings say its memory is free. No
machine says "stopping": the scout reports a cell it stops as running, then as stopped once it dropped it, and the cell's own figures
(`gpuMem`, `ramBytes`) fall apart before its memory goes — on the live page a card held 31 GB ~4 s after "stopped". The record keeps the
machine as the board read it when the stop was asked: `cardsLeft` says what the cell still holds on each card (its own figure while the
card measures it; else what the card holds past its other cells and past what was nobody's cell's there then, up to the most it held,
0 below 256 MiB, null where a reading says nothing), `ramLeft` its own piece of the RAM by the RAM lane's rule (0 once its process is
gone), `freed` whether every card let it go, `places` the lanes it held. `CellStop.over` is the machine as the stops leave it, as the
machine's page reads it: each stopped cell's row in the page's phase `stopping` with what it still holds — a piece on a card is what the
card still measures of it and what no name is on there and was not before, up to the most it held — and `stopping` = {places, measured,
freed}. Issue #142: while a cell stops, the card's figure of its process is no whole of it — the scout reads the cards and their
processes in one look, every 5 s, and a process frees its memory before its card says so (Basalt's process said 6.3 GB while its card held 31.2) — and a
process gone between two reads is one nvidia-smi cannot name (`CellStop.named`: processes that name themselves — an engine's by the
engine — are someone's, unless the cell's own, unbound). A card where a piece took what no name is on keeps only the named processes in its `outside`, so the map draws that memory
once, as the cell's block, never as «other processes». Issue #145: a named process is the cell's own too when the cell's row names no
process (`namesProcess`: its pid, or any under it — what the controller binds a card's memory by). A report samples the card's processes
before the cell's view (scout report.rs), and a stop that ends between the two leaves the row with no pid while the list still names the
process holding the cell's memory — the controller binds it to no cell and lists it outside under its program's name («llama-server ·
2.3 GB» for a second where the stopping assembly's block stood). Such a name — no engine's, and not one the card's outside carried when the
stop was asked (`namedThen`) — is taken like what no name is on, up to what the cell held, in the order the cells were made; the card's
`outside` keeps what no piece took. A row that still names its process keeps every named owner outside: the controller put only other pids
there. Issue #652: the stopped assembly may be started again before its card is free — an on-demand group does so by itself — and the page
said «stopping» for 120 s over a model that answered. `began` says that the row tells of another run than the one asked to stop. A run is
its process (`runOf`: the pid and the moment it began), or a start that has no process yet; the phase alone does not say it, since a stop
asked while the model loads leaves «loading» to the run it stops. Once a reading said that the cell let go, whatever runs in it is another
run. A stop asked before its start had a process does not know that process: the first report that names one may still be of that start, so
the next report decides (`told`). Pure: nothing here touches a page.
Pinned in `scripts/test_js_machine_head.py` (the issues' timelines, raw and as the page reads it), `scripts/test_js_topology_nodes.py` (the
head through `machinePageView` with the board's owners) and `scripts/test_js_remote_cells.py`.

## cloud.js

The cloud accounts the pools' rows stand on: the provider picker, the account window and the sign-in by a
one-time code. The pools left the main board for Routing on 2026-10-12; the lane they stood in there, a card
for each pool, was drawn into a place no page had until #772 took its code away, and the window that added a step or a pool
stood with no way in until #787 (a row is added by hand in Routing, pool-board.js). The provider picker and the account window serve the main board's providers
(provider-glances.js): "＋ Add cloud provider" opens the picker, whose tile puts a provider on the board
as an empty block (`addBoardProvider`, `POST /api/board-providers/add`); the
"＋" in a block connects an account of it (`connectAccount`: a subscription goes straight to its
sign-in code — the account is saved and the code asked for at once, named "ChatGPT subscription N"
until renamed — a key provider opens the new key's window); an empty block's ✕ takes it off
(`removeBoardProvider`, 409 while an account stands under it); ⚙ opens an account's window. Routing
sets no account up (2026-10-12).

The address in an account's window is the one the controller tells now (account-address.js, #794): the field follows it until the person types there. An
address typed is saved only over the one the account has: before the save the window asks for it, shows another one and says that nothing was saved.

What a key account's provider says about it (OpenRouter its key's limits, the OpenAI API its spend, DeepSeek its
balance: `KEY_REPORTS`) stands in the account's window, each with a ↻ that reads it again (topology-dnd.js, `refreshUsageReading`).
The window is drawn with the page, so a reading that lands while it is open draws the page (`READING_LANDED`), or
waits for the field in the hand; until #772 the window said "loading limits…" until something else moved, and its ↻
were heard by the pools' lane alone. The breaker's tripped endpoints (`cloudApiIssuesHtml`) stand on the account's row and
on its card in Routing; "retry" on the row is `retryCloudApi`, and on the card the Routing page's own save.

"Done" after a sign-in, ×, Cancel and the backdrop close the account window (`closeCloudProviderModal`).
A new account is saved before its key, and from then on the window edits it: a key the provider
refuses no longer makes a second account on the next Save. A new account stands in no pool by itself
— a row of a pool names it.
The picker stands in two groups — a subscription that signs in, then the providers that take a key —
and every tile's name and line come from the language tables (`CLOUD_PICKER_META`,
`cloudProviderName`; the lines used to be English in every language). Its tiles are one height, the
provider's colour on its sign alone and its line on one line — the group says "API key" once for all
(the owner, 2026-10-12: "the windows are not pretty"). From the main board a provider already on the
board is a pale tile not to press, "already on the board". The windows' × is a quiet icon:
the window's rule for buttons had made it a framed 32px box. A subscription's window names the plan
its limits' last reading named (Plus, Pro; none read — no word), and a key's window carries its
provider's word — OpenRouter its key's limits, the OpenAI API its costs, DeepSeek its balance — which stood under the
Routing's ⋯ until 2026-10-12. The account window is one of
nine plain states, a pure function of the form and the account (`cloudAccountWindowState`, pinned
by value; `data-t="cloud-account-window"` carries it in `data-t-state`): `connect` (a new
subscription: a name and **Sign in with ChatGPT**), `waiting` (the code, which copies on its own click
and on Enter or Space; one **Copy code and open OpenAI ↗** link that copies it too; three steps, until
when it works, **Get a new code**; a refused clipboard says the code is not copied, rather than leave the
operator to paste what the clipboard held before), `ended` (why the sign-in ended
without a login — a newer code, an expired one, a controller that forgot it, a deleted account — and
the one way on, `CLOUD_ENDINGS`), `connected` (who, and what comes next — "add one of its models to a pool on the Routing page"; one **Done**),
`subscription` (signed in or not, **Sign in again**), `newKey` / `newNoKey`, `keyAccount` (the key's
last four, a field for a new one) and `noKey`. An address field shows only for a provider whose
address is the operator's (`custom`, `ollama`). A new subscription is named as its block and its tile
name it, with its count ("ChatGPT subscription 2"; until 1.3.494 "OpenAI subscription 2"): two windows
named alike made "which one is out of limits" a guess.
`startCloudOauthLogin` saves a new account with `POST /api/cloud-accounts/save` before its code. The
window of an existing account lists the pools its steps stand in (`usedIn`), or that it stands in
none. `cloudDeleteWords(acct)` is what the delete confirmation says: its steps leave their pools
(each pool named once), the pools keep their other steps; the sign-out at OpenAI is said only where
the server says so. The sign-in is by code only (`startCloudOauthLogin`
→ `/oauth/device-start`, `pollCloudOauth` every 2 s up to `DEVICE_LOGIN_POLLS`): the return through
localhost:1455 is gone. A poll of a code this window no longer shows stops quietly. ×, Cancel and
the backdrop go through `cancelCloudAccountWindow`, which takes back an account the window made for a
sign-in that never finished; it used to stay on the board as a subscription that "needs key".
Deleting an account whose sign-in the server will end at OpenAI (`signOutOnDelete`) says so in the
confirmation, and the toast after it says whether OpenAI confirmed. The
account modal's open/form state lives in `ui` (`topologyCloudModalOpen`, `topologyCloudPickerOpen`,
`topologyCloudForm`).
The codex `client_version` the caravan sends to chatgpt.com (and where it came from) is shown under
⚙ — in a subscription account's window (`codexVersionHtml`), not on the card (variant A); no line
when it is unknown. `isSubscriptionAccount` is the one test for a ChatGPT subscription account.

- Owns: `topologyCloudBusy`.
- Key exports: `openCloudPicker`, `openCloudAccountModal`, `closeCloudProviderModal`, `cloudAccountWindowState`, `cloudProviderName`, `cloudApiIssuesHtml`, `retryCloudApi`, `cloudDeleteWords`, `saveCloudAccount`, `startCloudOauthLogin`, `pollCloudOauth`, `cancelCloudAccountWindow`, `deleteCloudAccount`, `isSubscriptionAccount`, `codexVersionHtml`.

## unread-lists.js

The clients, the pools with the accounts, and the accounts' keys are each in a file of its own, and a file may not read (#769): a comma too many in it, half
of it, no right to it. The board's answer names such files (`unreadLists`), and `UnreadLists(top)` is how a page asks: `isUnknown(name)` — nothing is known of
the list since the caravan started —, `html(...names)`, a line that names the file, the cause and the way out, and `over(name, drawn)`, that line over what is
drawn of the list, or the line alone while the list is unknown. An empty list is drawn only for a file that says so. The line stands where the list does: over the
columns of `/routing` (`pool-board.js`), over the clients' and the providers' lanes of the board (`topology-render.js`, `provider-glances.js`); a count
of an unknown list is «?» (`routers.js`). An account whose key nobody read has words of its own, not "no key yet" (`PoolCards.unsigned`).

What else stands in an unknown file is not drawn by its default (`whenKnown(name, drawn)`): the one name for the providers and the models' queue, both in the
clients' file, have no button in the heads of `/routing`, no model is said to be in no pool (`PoolReading.poolsUnknown`), and the panel under the columns
does not say to connect a first account (`PoolBoard.dockHtml`). «＋» over the clients says the same line (`words(name)`) and asks for no entry: whether it is
set up is in that file (`consumers.js`). What the controller works out of the three files together
is null in its answer, and is drawn as not known: how many models a client sees, what there is to block — a chip of a block keeps its key as it is written and is
not said to be gone (`PoolBoard.unfound`) —, and the reader block is not drawn (`reader` null).

- Owns: nothing.
- Key exports: `UnreadLists`.
- Pinned by `scripts/test_js_unread_lists.py`; where each page says it, by `test_js_pool_board.py`, `test_js_topology_render.py`,
  `test_js_provider_glances.py`, `test_js_routers.py` and `test_js_consumers.py`.

## provider-glances.js

The cloud providers on the main board (the owner, 2026-10-12): under the machines, in the board's third
column, each provider a block of its accounts — ChatGPT subscriptions, OpenRouter, the OpenAI API…
"＋ Add cloud provider" opens the picker, which puts a provider on the board as an empty block
(cloud.js); the "＋" at the foot of a block adds an account to it — "＋ subscription" goes straight to
the sign-in code, "＋ API key" (an address, for a custom provider) opens the new key's window — and the
same sign-in may be added twice. An empty block says so and has a ✕ that takes it off; a block with
accounts has none. Which provider an account stands under, and in what order the providers stand, is
the controller's word (`topology.boardProviders`, `rust/crates/admin/src/cloud/board_providers.rs`); the board works
none of it out. `ProviderGlances` draws each block: the provider's sign in its colour, its name, how
many accounts; each account a row — its name and whether it can serve, a signed-in subscription's
small "↺ N" (`SubscriptionResetCards.chipHtml`, a button while a saved reset can be spent: the window
of choice is the one place one is spent) and ⚙, then its windows as last read — no ⟳: they are read
when the page loads and again when it is come back to after a minute — or an API key's spend through
the caravan (a plan with a flat monthly price says in the hover that the plan covers it, as a subscription's does) — and,
under it, the credit left when the operator typed one (`CreditLeft`, credit-left.js, below) —
and a tripped endpoint when there is one ("API issues", `cloudApiIssuesHtml`: the endpoint, its state, the reason said
whole — under the name when the card is narrow, "retry" at the end of the line, which lets the endpoint be called again:
`retryCloudApi`; 1.3.571, the owner: "on an error the
labels run off to the right, past the screen" — the grid of cards has one column that may shrink, `minmax(0, 1fr)`,
and the reason may break anywhere: test_board_cards_fit_css.py). The rest about an account stands in its window
(cloud.js). Never its models: Routing has them. No provider — the line that says so.
`mount(container)` draws into `#boardProviderCards`, binds the "＋"s, ✕, ↺, ⚙, "retry" and the plan-limit banner's ▸ once on the column,
and registers once on `READING_LANDED`: a reading that lands draws the blocks again, then the cables
(their ends moved when a block grew).
A row's status says whether the account can serve now (`stateOf`, issue #80): a subscription whose last reading says OpenAI
refuses its requests (`SubscriptionVerdict`, usage-stats.js) reads "Limit until <moment>" in the warning colour, not
"Connected"; the banner over its bars then says who refuses, one short line without the moment, and folds out what
carries requests.

**The credit left (credit-left.js; the owner, 2026-10-17, after adding an Anthropic key and a model: "why can't I
see how much money is left on this API?").** The provider does not tell: Anthropic's Console shows
"Organization credits" and its API has no call for it (the Admin API reports what was spent and the spend
limits, not what is left); OpenAI's keys read no balance either. So a key account holds the figure the operator
types in its window ("Credit left on the account, $": what the console shows NOW; a decimal comma is read as a
point; blank takes it away) and the moment it was typed (`creditUsd`, `creditAsOf`), and the controller counts
what went through the caravan since (`sinceCredit` of the spend reading, `cloud_spend_summary`: tokens × the
model's price). `CreditLeft.html(account, spend)` draws the subscription limits' meter with its words in full —
"≈ $183 left" before the bar, "of $200" after it, in the limits' own tones — and one muted line, "estimate,
counted from Jan 15": it is an estimate, and what the same key spent anywhere else is not in it. "Not read" is
its own state: a credit with no spend reading, or one made for another figure than the account's now (its
`sinceCredit.asOf` is not `creditAsOf`), draws the figure alone and says the spend is not read yet — never "all
of it left". A figure that is too high says why, one line each: requests whose model nobody priced (they add
nothing — a price typed in the statistics panel counts here too, one rule, `ModelPrices`), and logs that do not
reach back to the moment the figure was typed (the proxy keeps them 30 days). The same line stands in the
account's window under the field; saving a changed figure reads the spend again at once (`refreshProxySpend`),
since a reading from before it counts nothing from it. A subscription has limits, not a dollar credit: no field.

`PoolReach.of(topology)` is where Routing's pools lead — the accounts their rows call and the
machines whose cells they call (a row's output → the router's output → `machineAt` its address, the
rule Routing's machine rows go by). A row switched off and an output gone lead nowhere: no cable
says a request can go there. cables.js draws Routing's card's cables by it. `PoolReach.machines(topology)` is that rule
alone, output id → machine: a pool's row and a request's leg are told their machine by it; a cloud's output and one whose
machine the board does not know stand on none.

- Owns: the column it draws into (`container`), the topology it drew (`top`) and the subscriptions'
  saved resets (`resets`, read at most once a minute each).
- Key exports: `PoolReach`, `ProviderGlances`, `PROVIDER_GLANCES`.

## pool-board.js

Routing page (the owner, 2026-10-12): clients, pools and models in three columns since 1.3.675 (titled "Clients",
"ID (Pools)" and "Models" — a pool's name is the id of a model a client puts in `model`; the key `pbPoolsSection` is the
column's own, the plain "Pools" of the main board's card and its counters is `topologyLlamaServersSection` still, and the
strip's path names the columns by the same keys; a pool's card says `id:` in front of its name, a quiet label
(`pb-pool-id`), and `scripts/test_routing_titles.py` keeps all of it in the 20 languages) — the clients 30% narrower than a
pool (1.3.500: "the whole scene on a laptop's screen", 1070px of board in the narrowest window) — their heads on one line.
The owner, 2026-10-27: "every client we make has every model and every pool; the pools pass for models of their own; sets
seem not to be needed; on a client we set which models or pools it may NOT have; the cables show only when we draw them, OR
when a block is selected, OR when requests run" — and of the mockups (canvas 6PnTgz3rT3827iJCWCNWSt) he chose В2: «Напрямую»
pinned on the top of the pools' column, its rows coming and going with the paths that run straight, all of them shown. So
no cable stands at rest, and none crosses a column. In a column that width an account's head puts its note on a second line
and a subscription model's row its pools under its name, so the bars keep their room. `PoolBoard` draws the controller's
reading and works out nothing of its own; `POOL_BOARD` is the page's one board, drawn by `renderTopology` into
`#topologyProxies` in place of the router's workspace (`html(topology)`, then `mount(container)`).

- **Clients** — the clients of the entry (`ConsumerCards.of`), in the operator's order (1.3.503,
  `topology.layout.clientOrder`; the clients it does not name after them, by name), the built-in one, Open WebUI, first,
  with no seat and no grip — it stands first whatever the order — and a chip saying what it is, but a card as any
  other's (no line under it since 1.3.675). OpenCode's clients are carried as any other's (#786). A card is the name, the
  key's last four characters, how many models the client sees against what a client blocked for nothing sees (`ConsumerCards.seesText`, `topology.entryModels`:
  "Sees all 20", "Sees 17 of 20", "Sees 0 of 20"; "not known" when either was not read), the badge of its errors, a chip
  "⊘ name" for each thing blocked for it (`denyLabel`: a pool or a model by its name, an account or a machine by its
  card's; a key whose pool, model or source the board no longer has is said as gone — it blocks nothing — and is taken
  off in the window) and "＋ Block" (`data-pb-deny-open`), quiet until the card is pointed at. Its dot at the right edge
  is where its cables leave from, a passive mark (`data-pb-anchor`): nothing is drawn from it by hand — a client calls what
  it names. Clients are made on the main board, and the column has no ＋ of its own (the owner, 2026-10-12); with none, it
  says where they are made. In the strip: the entry's address without its scheme — the hint names it whole — with ⧉
  (`copyUrl`, the whole address), then the client's questions by GET — `/v1/models`, and `/v1/models/<model>` for the
  model chosen in the list beside it, the one its tests name (`probeModelHtml`, `probeModelOf`: a link for each of twenty
  models was a column) — each a link to `GET /api/consumers/ask`, where the controller asks the entry with the client's key
  and hands on the answer as it came (`rust/crates/admin/src/proxies/as_consumer.rs` `AsConsumer`). A link to the entry itself would only be
  refused for want of the key, and the page never holds one. No entry, no links; no model to see, no model to ask about.
  Then the client's work by POST, folded under one line, "Test as the client", until it is opened (`probesHtml`, the open
  ones in `tests`; 1.3.500 — six buttons were four lines of the narrow card), one button per kind
  (`topology.clientProbes`, the controller's table that sends them — chat, responses, speech to
  text, text to speech, pictures, embeddings): a press sends the shortest standard request of that
  kind as the client (`runProbe`, `POST /api/consumers/probe`) naming the chosen model, and a window over the board
  (`probeHtml`) shows what went out and what came back — status, type, time, size, the body laid
  out, or a player for speech; ✕ or Escape closes it, and an answer for a window already closed
  lands nowhere. A picture may cost money: its button asks first. Under the links, the client's
  errors of the last 30 days (`missesHtml`, `misses` from `rust/crates/admin/src/cloud/misses.rs`): method
  and path, status, how many times and when last, the reason in the hover, the rest counted — a
  record from before 1.3.495 has no method and shows its path alone. No errors — no list.
- **What is blocked for a client** (1.3.675, option А of the mockups: "chips on the card, and a window to choose") —
  "＋ Block" opens a window (`denyHtml`, `data-pb-deny`; `openDeny`, `closeDeny` — "Done", ✕, Esc or a click beside it):
  the controller's `denyChoices` (`rust/crates/rules/src/entry_models/board.rs` `EntryModels::choices`), each source — an account, a
  machine — with a box that blocks all of it and its models under it, then the pools, each box ticked while it is
  blocked. Listed at once are the models that run and the ones blocked already; the rest are counted and found by the
  search over names (`denyFind`, `data-pb-deny-query`) — a stopped model can be blocked before it runs. A model a blocked
  source blocks is ticked and cannot be unblocked by itself ("blocked with Box"). A model blocked for the client that one
  of its pools still calls says so ("Its pools still call it: …"): the pool works whole (the owner's choice "а"). A key
  the board no longer has stands apart, to be taken off. Each tick is saved at once (`toggleDeny`,
  `POST /api/consumers/deny`, the whole list), the board drawn with the answer and the box keeping the keyboard's focus.
  The list is made when the edit's turn comes, from the one the client has by then, so of two boxes ticked faster than the answers both stand (issue #772);
  a box not answered yet is drawn as it was left (`ticks`). Not read — the window says so, not an empty list.
- **«Напрямую»** (`StraightBlock`, pool-rows.js; `data-pb-direct-block`; option В2) — the first block of the pools' column, and not pinned
  there (the owner, 2026-11-06: it is always the top block, and the reader block stands directly below it): a row for each
  model a client calls by its own name, without a pool, while such a request runs or ran
  a moment ago (`PoolFlow` `direct`) — one row a model, whatever number of clients, with the mark of what it does, where it stands and
  who calls it — and, while a client, a model or one of its rows is pinned, the models called straight over three days
  (`calls`, `rust/crates/admin/src/cloud/misses.rs` `ClientTallies`): "12 in 3 days" (`directRows`). Named by `topology.liveCatalog` (every model the
  board knows, with its pool of one row and whether it runs); a call to a model the board no longer knows makes no row,
  a request to one it does not know does, named by its pool's id. None — the head says "nobody now" and the block is one
  line. It is written over in place, before the cables are measured (`paintDirect`), as the paths come and go.
- **The move** (`moveHtml`, `data-pb-move`; `rust/crates/admin/src/cloud/entry_move.rs`) — once after the move to clients without sets:
  what each client had and what it sees now, the sets that went with their pools, and the pools that became twins of
  their model — one row named as that model, which every client now calls straight by the same name — each ticked to
  be deleted (the owner: "delete them"; `moveKept` holds the unticked, `paintMoveButton` says how many go). "Delete
  ticked" deletes them one by one (`answerMove`, `POST /api/pools/delete` — a failed deletion is reported) and "Keep all" deletes nothing; either marks the move seen (`POST /api/entry-move/seen`), and the window
  does not come back. Esc does not close it: it waits for its answer.
- **What a model does** (1.3.502) — beside a pool's name
  (`PoolParts.kindHtml`), the controller's word on what the pool's rows do together (`pool.kind`,
  `rust/crates/rules/src/model_kind.rs` — what GET /v1/models tells the clients): the jobs' marks (model-jobs.js
  `JOB_MARKS`), 🖼 for a chat that takes pictures, the jobs, pictures and languages in the hint; ⚠ when
  the rows do different work — the list then says nothing of the model. Unknown, nothing is drawn.
  What a key's model does is the operator's word (1.3.631, `modelJobs` of the topology,
  `rust/crates/rules/src/cloud_models.rs`; `workOf`): "What it does" in the model's strip
  (`workFieldHtml`) — "not said" or one of the jobs the controller offers; several kept are named as
  they are in one disabled line — saved by `saveWork` (`POST /api/pools/model-jobs`, an empty list
  takes the word back), and held like a pool's name while the list is open (`typing`). The model's
  card wears the marks, or a quiet "?" while nobody said it (`workChipHtml`). A subscription's and an
  Anthropic key's or a DeepSeek key's models — their type says it (`modelJobs.fixed`) — and a controller that says
  nothing of words get neither.
- **Pools** — with none, how to make one, and how to cable it where there is a model to cable it to (`modelsThere`, issue #772: a new Caravan
  advised to carry a model from a column that had none); each pool a card (`PoolCard`, pool-rows.js): its name in place (saved on change, the pool cards' `save`), ✕ for its
  deletion (the pool cards' `remove`: what holds it, where it goes); its last switches (🕘 until 1.3.532),
  its settings and its "＋ row" are in the panel below (1.3.533, pool-panel.js). Its rows in order (`pool-ladder`, carried by ⠿ — StepCarry, the order saved by the
  pool cards' `sort`), each of three kinds: a subscription's model with its account, a machine's model or an engine's
  (`mm:<hash>`, `eng:<id>`; only an engine's row says a port, `PoolParts.enginePort`), or a row with no cable. What a row says — the triangle
  of the one that takes the pool's next request, the mark of what its model does, its card, a word where these leave something unsaid — is decided in
  pool-step.js (issue #754); until then each row said the proxy's last word on it, which may be from before its model stopped. A target that is gone is
  said in red, with no cable, its dot a dashed ring. A deleted model's row keeps the name, the day and «Replace» (issue #775): where they have no room side by
  side, the day stands under the name, at any width of the window. The
  "＋ row" row, in the pool's panel (and on a pool with no row), is a row that starts a new cable (`PoolParts.newOutHtml`,
  1.3.500 — a button added an open row until then): carried from any point of it onto a model, it adds the
  row with its cable in one write
  (`POST /api/pools/add-row` with `target`); dropped elsewhere it adds nothing, and a click does nothing.
  A row with no cable comes only from a cell deleted under it. ✕ removes a row after a question
  (`POST /api/pools/remove-step`). "＋ New pool" makes an empty one, its name chosen in the field.
  **Pool settings** in the pool's panel, shut until opened (`settingsHtml`; the owner, 2026-10-12 — they had
  left with the main board's pool cards in 1.3.486; under the rows until 1.3.532): the window the pool states to its clients, blank for
  "not stated", and "use the smallest window its steps' models report" (`contextAuto`), each saved by
  itself over what the pool holds by then (`saveField`, the pool cards' `save`), a refusal putting back what the controller keeps.
  Under them, what the pool states now: the controller's word, `window` (`rust/crates/admin/src/topology/windows.rs`
  `annotate_pool_windows`, the proxy's own rule), "states no window" when it states none, and no line at
  all when the reading lacks the word. While a pool's name or window is typed, the board's own drawing
  waits for the field to let go (`typing`, landed on `focusout`).
- **Models** — the accounts' and machines' cards, each in its seat with a grip, in the order `topology.layout.serverOrder` keeps for them
  (1.3.683: `PoolBoard.sources`, a `ServerOrder` of its own, read at every drawing so a poll older than a save does not put the old order
  back; `ORDERS.models` merges the carried order into the whole list, and the cards the column does not show keep their places). A model or a source blocked for some clients says for whom, in the colour of a refusal: "⊘ Bot" on a
  machine's model or an account's model (`EntryClients.closedBy`, `PoolParts.closedHtml`, `PoolParts.denyKey`: `out:<output>` → `model:<output>`, `acc:<a>/<m>` →
  `model:acc:<a>/<m>`), on an account's or a machine's head for the source whole (`PoolParts.hostsOf`: the machine a card's outputs
  stand on), the clients named in its hover (the owner, 2026-10-27, of the mockups: "closed to: SpiderMonkey"). Until
  1.3.675 the models a built-in client sees carried its kind's mark (OW, OC); every client sees every model now, and a mark
  for each would say nothing. Then each account: the models added to it (the owner, 2026-10-12: "only the ones I added",
  `topology.addedModels`, `rust/crates/rules/src/cloud_models.rs`), in their order, then any a pool's row names
  that the list lacks (`PoolBoard.shown`) — never the account's whole catalogue. "＋ model" opens the
  account's list in its card (`pickerHtml`): a search field and the chat models it finds there
  (`PoolBoard.candidates`, the catalogue read when it opens — `GET /api/cloud-accounts/catalogue`, read
  again if it failed or was never fetched), at most 60 with the rest counted — and when the search finds
  none, the typed id offered as it is; a press adds one (`POST /api/pools/add-model`), Enter the first found,
  Escape closes. What is typed redraws the found models alone (`find`), and a drawing that lands while
  the field is typed in keeps it and its caret (`redraw`); a model of the list is pressed with the field
  keeping the focus, so the page's deferred drawing cannot replace the button between press and click.
  When the list shows nothing it says why: no sign-in, being read, unreadable, never read, no chat
  model, all added, no match. A model no row names has ✕ on hover (`POST /api/pools/remove-model`); a
  model a row is cabled to stays — the controller adds it with the cable. A subscription's
  model's own two levels on the 5H and WEEKLY bars (usage-stats.js, the handles keyed by the
  model: `data-level-account`, `data-level-model`, saved by `POST /api/pools/level`), its pair or the
  controller's default (`topology.modelLevels`) — no reading, no handles — stand in the model's strip
  (1.3.534, `levelsHtml`); the card draws the account's limits once (`limitsHtml`; 1.3.541, as the mockup draws them:
  the provider's word when the limit is reached, and each window as one line of `subscriptionMetersHtml` — a label,
  a 6px bar, what is left —, two to a row, a red tick on the bar for each level at which a model of the card stops
  (`stopsOf`); when the window resets is in the meter's hover and under the bars of the strip) and a model is a line of 24px:
  its name, and at the right the marks that are news — its switch level ("switch 20% (7d)", `switchChipHtml`; none
  when the switch is not above the stop), a chip when its pool has stepped aside ("↓ yielding") or stopped it ("■ stopped";
  `levelTagHtml`, from the proxy's last word on the row: the stop first; the long word in its hover),
  "in no pool" when none uses it, and ✕; its handle ⠿ stands in the line's
  left edge. The pools that use a model are its strip's route. Each machine: a monitor, its name (its address in the hover)
  and under it the count of its models by what they do, then a tile for each of its video cards with the models that belong to it, and last the tile of
  the models that do not come up by themselves (pool-tiles.js, issue #754: the owner's choice of 2026-12-22, «Плитки карт»). Each model
  (grouped by machine in `PoolBoard.machines`) is a line — the mark of what it does, the marks of its jobs (every job in the hover),
  its name (an engine's model its port too, `PoolParts.enginePort`), and at the right the memory it takes. A machine whose entry lists its models (scout
  2.28+) stands by them, by name, with no port (1.3.655, step 3 of the owner's plan: the pools' rows name the machines'
  models): its cells are their copies, and no cell stands on the card by itself since 2026-11-08.
  A machine with no entry stands by its cells, as before. A row, the panel and the history find a cell off the card all the same (`PoolReading.output`). Subscriptions are added on the main board
  (provider-glances.js), so the column's head has no ＋: an account's own "＋ model" adds its models; it stands in the
  account's head, quiet until the card is pointed at (a card with no model shows it at rest).
  An account's card sets nothing of
  the account up (the owner, 2026-10-12: "no settings of subscriptions in Routing"): its window ⚙,
  its saved resets and its provider's word are the main board's (provider-glances.js, cloud.js), and
  the spend line under ⋯ is gone — it said little. The card says the account's state (a lit lamp and "Connected", an amber one
  while it waits for a sign-in or a key), its limits (`limitsHtml`), and its tripped endpoints with Retry and the routed errors
  of the last day, where the rows that call it stand. The readings say when they land (`READING_LANDED`, usage-stats.js), and the
  board draws itself anew then; a read the cache skips lands nothing.

The cables (`drawCables`) are drawn only when there is something to show (1.3.675; the owner, 2026-10-27): the path of
the card pinned by a click (`PoolBoard.path`) and every cable a request runs through now or ran through a moment ago
(`PoolFlow`); none at rest — what a client may call is on its card, and a cable for each would be every client to every
pool. Each is measured from dot to dot by its key (`cableOf`: a client's from its card's mark to a pool's input or to its
row of «Напрямую», a «Напрямую» row's on to its model, a pool row's to its model), in an SVG under the columns, 1px as the
main board's (1.3.504; the serving row's and the lit path's 1.5px); the cable in the hand has an SVG of its own above them
(`data-pb-live-layer`, 1.3.533: under the cards it would show in the gutters only, and a cable that leaves the panel starts
under a column). A pool row's cable has a wide invisible twin the pointer finds — a click on it cuts it after one question
that names both ends; a client's and a «Напрямую» row's are what was called, with nothing to cut and no twin. A press on an
output's dot that travels more than 5 px (`SLOP`) carries a new cable (`press`, `follow`, `release`; one that leaves the panel
comes out of its top edge, `track`): a row's on a model (`POST /api/pools/connect-row`), a pool's "＋ row" — in its panel — on
a model (`POST /api/pools/add-row`), a model's — from its ⠿ or its input dot (1.3.587, `PoolParts.pullHtml`, hook
`pb-pull-model`, drawn from the pointer to the dot, `REVERSE`) — on a pool (`POST /api/pools/add-row`) or on the Pools column
off any pool (`POST /api/pools/create` with its `target`). A client draws no cable and a pool's input is no handle since
1.3.675 (`source` starts nothing of another kind). What each kind lands on is one table (`ONTO`), and what joining an output to
a place asks of the controller one rule (`PoolBoard.ask`), the same for a cable and for the chooser; the model's name goes
along as `nameAfter` — a pool under the board's name takes it (`rust/crates/admin/src/cloud/pool_edits.rs`). A "＋" row (`data-pb-grab`) is pressed
anywhere: its cable leaves from its dot all the same. Near an edge of the board's box the cable leans on it (`edgeLean`,
56 px) and the board scrolls under it frame by frame (`lean`, `scrollStep`), the page when the board is at its end. Dropped
elsewhere, cancelled or let go by Esc, it sends nothing; the click that ends a carried cable is swallowed (`OwnClick`, step-carry.js). A
press that does not travel is a click: a click on an output opens **the chooser** (`openChooser`) — the places its cable can
go (`choices`: a row's models — `targets`, the accounts' models on their cards and every machine's cells — a model's own new
pool first, then the pools), each with its line; where a cable goes now — for a row, every model its pool holds — ticked and
disabled; a search over them (`found`, at most 60, the rest counted); Enter picks the first, Esc or a click elsewhere closes
it. It stands under the output in the board's scrolled box (upward when there is more room above), put in without drawing the
board anew (`showChooser`). A cable that cannot be placed is named in `drops`; one whose end is missing for a known reason —
a row whose model is gone (said on the row), a port that is no client of the entry — is not (`quiet`).

A drawing never lands under a hand that holds something: a cable, a card, a level's handle, a field typed in (`busy`, `unsent`) — and, since
issue #772, any button of the page that is down (`pressed`). The answer to a carry comes a moment after it, and by then the person may be
pressing the next button: drawn anew, that button was another element when it was let go, and its click never came. The page knows the
answer at once (`know`) and draws it when the hand is empty (`rested`); nothing says of every press that it ended, so it looks again every 60 ms.

The panel below (1.3.532, `pool-dock.js`, `PoolDock`; of three mockups the owner chose "details in a
strip below", 2026-10-13): the last thing in the board's box, under the columns in the flow, of one height whatever it says and always
shown since issue #8 (2026-11-12: «давай этот блок внизу всегда отображать. под ним не должно быть контента»), so pointing at a card moves
nothing and no card stands under it. It reads the board's trace — the card under the
pointer, or the pinned one: `PoolDock.aim(key)` says which card, `dockReader` gives its name, the route
lit across the columns (`routeOf`, in names, a model two accounts offer told by its account) and its
details (`dockDetailsHtml`). It is one of the parts of the page that live (pool-live.js): `paintDock` writes over it where it stands with every
`lightPath` and on the monitor's beat, and one that would read the same is left alone, so a field typed in it keeps its focus. A pointer that left
the cards leaves the last one's words there for 300 ms (`point`, `PoolDock.LINGER`): the gap between two cards does not flash the hint. With nothing
chosen it says what to do and, on a line under it, what the marks of the page mean (`PoolDock.KEY`, issue #754); a board with no machine and no account
says where to begin. While the controller does not answer, a line over all the panel says so, and since when (`oldHtml`, issue #772): the panel keeps
its height and the line takes its room inside; with nothing chosen it stands instead of what to do, or a phone would have no room for the marks.
Only what the panel says of a pinned card takes the pointer: of any other it is `inert`. The place of that line never is, so a screen reader is told
when its words come. To use a control in the panel, click the card first (it pins; Esc lets go). A client's details are its two GET questions, "Test as the client" and
its errors, in one wrapper that carries its id (`display: contents`), so every handler finds the client
by `closest("[data-pb-client]")` as it did on its card. A pool's and a machine's model's are drawn by modules of their own (pool-panel.js,
model-panel.js, below). An empty pool keeps its "＋" on its card: it is all it needs there. A row of «Напрямую»
is about its model (`PoolDock.aim`: `direct:<pool>` → the model's details). A subscription's model
(1.3.534, `modelDetailsHtml`) has the account's two limit bars with the model's own
levels and their handles — pressing a handle in the panel holds the board still as it did on the card
(`switchDrag`) — and, under each bar, when its window resets (1.3.541: the card's meters say it in their hover only); one of an
account with no limits to read, its state in words. Where the panel has no room for a second column of them (issue #772) the limits stand in one
column and it scrolls. A window of 552px and less, a phone's, has no room for one column of details beside the name either: 290px of the name, 33px of
edges and a column of 230px (issue #772; on 340px the limits stood in 17px, their words cut). There the panel is one column: the name, the details over
the whole width, the route, the foot; and it scrolls as one (`.pb-dock-in`). A drawing of the page leaves it where it was scrolled to (`data-pb-scroll`);
another card is another element (its `data-t-id`) and begins at its top. A client's card is a name, a key, how many models it sees
and a badge "⚠ N" (`missBadge`: how many times the lines it keeps say it was refused, "+" when lines were
cut off); the entry's address stands once under the column's head (`entryHtml`, with its ⧉).

The path through a card (`PoolBoard.path`, 1.3.503): from a card's key — `client:<port>`, `pool:<id>`,
`row:<pool>/<row>`, `direct:<pool of one row>`, `model:<key>` — up to the clients that reach it and down to the models it
reaches, never sideways. Since 1.3.675 a client reaches what it called over three days (`calls`): a pool, or a model
straight through its row of «Напрямую» — every pool and model is open to it, and a path to each would light the whole board. The pointer over a card lights it
(`hover`, `lightPath`: `tracing` on the board, `on-path` on its cards and cables) and takes nothing away; a click on a card's
free place pins it (`pin`, `traced`), the rest of the board steps back and its cables are drawn (`drawCables`), a click on it again or Esc lets it go (`escape`,
bound on the window: the window of a client's refusals closes first, then the chooser). A pinned path shows only its own cables (1.3.580, `path-alone`; the owner, 2026-10-18:
"hide the other cables while blocks are selected, so they cannot be seen or clicked — they are hard to see anyway, and when I want
to let the selection go I sometimes hit them"): the others are `display: none` (a click on a cable cuts it, and the wide twin of a
cable is found by `pointer-events: stroke`, which `opacity` and `visibility` do not take away), so the click that lets the pin
go lands on the board's ground. Only while a card of the path is on the board: a pin on a card that is gone dims everything, as
before, and keeps the cables; during a drag the path is not lit and every cable is drawn. Pointing at a card, with no pin, leaves them
as they are. What steps back is the stylesheets' rule, under `.pb.tracing.traced` — a pinned path that is lit (1.3.676; the owner,
2026-10-27: "do not make the other blocks transparent when I only point at a block — only when I chose one"): until then pointing dimmed
the rest as well, and a pointer crossing the board made the whole of it blink. Under `.traced` alone it would not do: while a cable is
carried the pin stays and the path goes dark, and every card would dim (scripts/test_path_dim_css.py). A click that is on neither the pinned card nor the strip lets the pin go too (1.3.540, the
owner: "I click another pool, or an empty place between the blocks, and the focus does not leave"): on an empty place of the board
(`emptyPlace`: the columns with the gaps and heads between the cards, or the box that holds them — not the strip, the chooser or a
window), or in a text field of another card (the field takes the keyboard's focus; `isField`). A click on another card's own
place pins that card; a button of any card does its own work and leaves the pin. The cables and the frames are one quiet colour, and the lit path
is the only place with the accent: pools had a colour of their own from 1.3.503 to 1.3.530 (`hueOf`),
and three of the eleven shared theirs with another. The calm look (1.3.531, the owner: "crowded and
motley"): a card's tools — the ✕ of its head, a row's ✕, a client's ⧉ — and the grips show
while the pointer is on the card or the keyboard in it (`--pb-quiet` is their opacity at rest, .8
where there is no hover), the marks of jobs and the key are grey. What a row's model does is said by its mark, and a word stands only where the mark
leaves something unsaid (pool-step.js, issue #754; a dot and a word of the proxy's last answer until then). A row's rank is a number,
in the accent on the row that takes the next request; its grip and ✕ take no room at rest. A pool of one row is one
line under its name (`PoolCard`, `single`: no box, no rank, no triangle — there is nobody to be the next instead of); of two rows and more a
ladder (`turns`: "N in turn"); what the pool does with each of its rows stands in its panel, with its settings, its history and its "＋ row". "⇅ Arrange" asks `POST /api/pools/arrange`. The cards of Clients and Pools stand in
seats (`seat`, `data-pb-seat`) in their columns (`data-pb-list`), carried by the ⠿ in their head
(`cardCarry`, StepCarry with `CARDS`); the order a carry leaves is saved by its column's rule
(`ORDERS`: the pools' by `PoolCards.sortPools`, the clients' by `POST /api/consumers/order`), and a refusal draws
the board again from what the controller keeps once the carry has let go (`redrawAfterCarry`; the
rows' order the same, `sortRows`). While a cable, a row or a level's handle is held, the page is
not drawn anew (`busy`, read by `topologyInteractionActive`); the drawing it waited for lands on the
release (`settled`; after a carry — once its order is answered, the carrier's `onRest`). Only the
drawing waits: the page takes the controller's answer at once (`applied`), and draws the newest it
knows when the hand is empty and no field holds what the controller was not told (`unsent`). Until issue #762 the answer
to one edit drew the page over a name half typed in another pool's field, and the browser, which took that for the end of
typing, had the half of it saved. A field that was sent holds nothing back (`told`: what each was last sent as): Enter in a
field shows the answer at once, and what is typed on after it stays. The board and its cards' saves read one picture (`know`: read by the
page's drawing, by the monitor's beat, by an answer and by a row's order). Until issue #764 the beat
wrote the rows over while the saves kept the list of the last whole drawing: an order that made that
older list again was taken for no change and nothing was sent. An order, a pool's rows' and the pools' own, goes onto what stands
there now (`PoolEdits.carried`, pool-edits.js): what another window took off during the carry does not come
back. Opening a machine's "more", a pool's history or "＋ model" redraws the board
alone (`redraw`). The page draws the board whole after an action (a model added, a cable drawn), the
scrolled box with it: `html` reads where the old box stood scrolled and `mount` gives it to the new
one, so the columns do not jump back to the top.

The path followed to what lies off the screen (1.3.592, `pool-reveal.js`, `PoolReveal`; the owner, 2026-10-18: "I hover a row whose cable
leads to something beyond the edge of the screen, left or right, it makes no difference: scroll what is beyond the screen into view by
itself, smoothly"). A path touches cards in three columns, each column scrolls on its own and, on a window narrower than the columns, the
board's box scrolls across; what lies beyond the edge of a column, under the strip or beyond the window is not seen, and the lit path
ends there. The pointer resting on a card for 220 ms (`scheduleReveal`; a pointer passing over cards on its way elsewhere moves nothing, and
going on to another card or off the cards ends the wait) makes the board read where the cards of its path stand (`revealInput`: every card
of `PoolBoard.path`, cut to what counts of it — the whole of a row, the head, 56 px, of a card — the room of each column's body, the box,
the window and the strip's top) and `PoolReveal.plan` answer how far the box and each column must scroll; `bringIn` does it, smoothly, or
at once for a person who asked for less motion. The rule, over plain rectangles (`scripts/test_js_pool_reveal.py` pins it by value): the card
under the pointer and its column stay where they are; what is already in view is left alone, even when more of the path lies out of it;
what is out of view comes in, the nearest column first (of two as near, the one the card's own cable goes to: `PoolReveal.side` — a
row's, a set's row's and a client's go right, a model's comes from the left), as much of it as fits, with 12 px of clear room round it; the
strip covers the columns' foot, so what stands under it is out of view too. Across, the card under the pointer must stay in view with what
comes in, but is not chased. A click that pins a path follows it at once. The board does not fight the person: for 700 ms after a wheel
or a finger it leaves the scrolling alone (`userScrolled`), nothing moves while a cable or a card is in the hand, and when the box
scrolled across, the cards that pass under a pointer that has not moved are not pointed at (`settling`: the path stays on the card the person
was on until the pointer goes 4 px).

The board does not scroll down (1.3.548; the owner, 2026-10-14: "not the whole screen — each column by itself"): the
four columns do, each on its own: the body of each (`.pb-col-body`, `overflow-y: auto`, marked `data-pb-scroll`, and
`data-pb-list` where the cards can be put in another order). The box (`.pb`) is a column
of flex with the grid of columns (`.pb-cols`) taking its height, and scrolls only across, on a window narrower than the
columns. A drawing replaces the columns, so each one's place is read before and given back after, by its mark
(`columnScrolls`, `scrollColumns`: in `html`/`mount` for the page's drawing and in `redraw` for the board's own). The
dots of the cables stand 8 px out of a card and a scroller cuts what stands out of it: a body has `--pb-col-room`
(14 px) of padding inside and the same as a negative margin outside (the column that holds it too, so its head stands over
the cards' edge), and `--pb-foot` (14 px) under its last card. A column's scroll does not bubble: the board hears it on the way down and draws the cables again once a
frame (`scrolled`); the layer of cables cuts what runs off the board (`overflow: hidden`), the cable in the hand does
not. A cable in the hand that leans on the top or the bottom scrolls the column the pointer is over (`columnAt`,
`lean`, `scrollStep`; across, the box); a card is carried along its column, scrolls that column when it leans on the
column's edge (StepCarry's `scroller` is told the list), and sways only `SWAY` (10 px) to the sides, since the column cuts
the rest. Pinned by `test_columns_scroll_css.py`, `test_js_pool_board.py` and `test_js_step_carry.py`.

A column is its head and its body (1.3.573; the owner, 2026-10-18: "the headings outside the area I scroll, shown always — it is
not pretty when I scroll a column down"). `PoolBoard.column` puts the head (`.pb-col-head`: its title and its tools) first and
the body after it, and the body is both the list the cards are carried along (`data-pb-list`, which `StepCarry` measures its
offsets from, so the body is positioned) and the scroller (`data-pb-scroll`): the head is not in what scrolls, nothing passes
under it, and it is always shown. Until 1.3.573 it was the first child of the scrolling column and stuck to its top, with a
blurred strip behind it. The four heads are one height (`--pb-head`, 28 px, declared on `.pb-cols`: the tallest head's own
height — a pill of the tools and the 2 px over it), so the four titles stand on one line and the four bodies start on one;
the body keeps 10 px of padding over its first card (the gap the head's margin was, and the room for the ring of a lit first
card). The address the clients are given is the first line of the clients' body, not part of the head: it scrolls away with
the cards. A body that is not at its top is `scrolled` — the mark `scrolled(column)` puts on it and `scrollColumns` puts at
once on a body drawn anew — and a line shows under its head: the head's own border, clear at rest, so nothing moves when it
shows. The layer of cables is cut at the heads' height (`clip-path: inset(var(--pb-head) 0 0 0)`): a cable to a card
scrolled up out of its body would run over the head and end beside the title; the cable in the hand is not cut. The main
board's column titles still stick (columns.css). Pinned by `test_columns_scroll_css.py` (the boxes: `RoutingColumns`,
`FixedHeads`) and `test_js_pool_board.py` (the markup of a column).

The cables show a request (1.3.549; the owner, 2026-10-14: "carry how an active connection is shown to Routing too"), as
the main board's do: one that carries a request now is lit and has drops run along it, both ways (`cableHtml`, `CableFlow.twin`) and its
two dots have a ring (`.flowing`); one that did in the last 8 s is lit. Which cables a request runs through is read from the
monitor's rows by `PoolFlow` (pool-flow.js) on this board's pools: the client's cable to the pool that serves the request
and the pool's row that serves it — or, for a model called straight, the client's cable to its row of «Напрямую» and the row's on
to the model. Such a cable is drawn while it carries one, pinned or not. The board asks the monitor each time it was read
(`ACTIVITY_SEEN`, topology-activity.js; `paintFlow`) and draws the cables anew only when the picture changed.

- Owns: `POOL_BOARD` — what the operator opened (`expanded`, `history`, `picking` — the
  account whose "＋ model" is open and what is typed, `tests` — the clients whose tests are open, `denying` — the client
  whose refusals' window is open and what is typed, `moveKept` — the twins the move's window keeps), the catalogues read,
  the cable being carried, the parts of the page as they were last written (`live`), the card whose words the panel still says (`left`).
- Key exports: `PoolBoard`, `POOL_BOARD`.

## model-mark.js / model-state.js / model-room.js

What a machine's model does and what it takes, read one way for the whole page of Routing (issue #754): the tile of its card, a pool's row,
«Напрямую», the count under the machine's name and the panel below show one model with one mark and one figure. Until then the page asked the scout
alone, and said «assembly off» of a model that starts by itself and of one that never does.

`ModelState.look` is decided from three voices: the machine's scout (output-cells.js: its process stands, starts, failed, is stopped), the answer of
the on-demand groups (on-demand.js: whether a request brings it up) and the monitor (who waits in its queue, a few seconds before the groups' answer).
That its process stands is the scout's word; that a request reaches it is the group's: `live` is a standing one whose mark is `open`. Held by its group, it
gives its card up — also the card outside the group it was added from, which no lane of the group names — or has just come up (issue #772). The groups
are read every 5 s, and a small model is up sooner: a run that began after that reading (`heard`) has just come up, whatever they said before it.

| look | when | what a request gets |
|---|---|---|
| `live` | it stands on its card | an answer at once |
| `held` | parked: its group is on, it is off the cards; or the run on its card is a check's own and answers nobody else (`check`, issue #778) | it comes up by itself |
| `ask` | parked, and a request waits for it already | the same |
| `up` | it is on its way to the card; or it fell, and its machine starts it again: it said so (`crash.retryTry`), or has not looked at the fall yet (`justFell`, 2 s) | waits for it, in a group; outside one its engine may refuse until it is loaded |
| `down` | it gives its card up: to another of its group, or a card outside the group it was added to | waits, it is parked next |
| `ending` | its group was switched off, it still ends its answers | a refusal |
| `bar` | it is outside the group on whose card it stands, and the group is on | a refusal |
| `bad` | its start failed, and requests are refused for a while (`waits.retryAt`) | a refusal |
| `again` | the same, and the while is over; or it fell, and its machine does not raise it by itself: its group has no place for it now (`crash.refused`, #755) | it is tried again |
| `dead` | nobody tries it again by itself: `retryAt` is null (`place.why` `failed`), no card takes it (`cardFit.words`), or it fell outside every group and its machine gave up, or its start came to no process | a refusal |
| `unsure` | it fell, its machine does not raise it, and the groups did not read: one of them may raise it by a request | nobody knows |
| `goff` | its group is off | a refusal |
| `off` | it is in no group and does not run | a refusal |
| `idle` | it is stopped and the groups did not read | nobody knows |
| `lost` | its machine is silent | a refusal, in a group that is on, once the controller says the machine is silent (`waits`, #761); else nobody knows |
| `untold` | its machine says nothing of it | nobody knows |
| `gone` | there is no such model any more | a refusal |

`ModelStates.groupsOf(node)` says why the groups of a machine are not known — `reading`, `silent`, `broken` — and what of them reads all the same: a
group beside a broken record keeps its tile. `ModelMark` draws the look: shapes, not only colours (pool-tiles.css), the state's word as the accessible
name and «state: what comes of a request» in the hover; where the word stands beside the mark a screen reader is told it once (`beside`). `ModelRoom` is
how much of which card it holds or would take: measured on the cards now (`now`), by its last run (`last`), of a run before its settings changed
(`stale`), or never measured (`none`) — said in words, never as nothing taken. Pinned by `test_js_model_state.py`.

- Owns: nothing; a reading of the page keeps one state and one room for each model.
- Key exports: `ModelMark` (`html`, `word`, `next`, `both`, `say`), `ModelState`, `ModelStates`, `ModelRoom`.

## pool-tiles.js / group-switches.js

The Models column's machine (issue #754; the owner, 2026-12-22, of the mock-ups: «Плитки карт»). Under its name the count of its models by what they
do, each model once (`MachineTiles.COUNT`); then a tile for each video card in the order of their numbers (`CardTile`) with how much of the card is
free — the machine page's own figure and place (`TileCard.free`, `CardRoom`) — or what is wrong with it: its group is off, an assembly outside the group
holds it. In the tile stand the assemblies of the group that has the card, before them one outside every group that stands there. A group of two cards is
one tile with a line for each. The bar under a name is the card's memory, in one measure for every card of the page (`RackScale`): those that stand take
it one after another, the share of any other starts at its beginning. Last the tile of the models that do not come up by themselves: those a pool's row
names stand in it always, the rest fold under one button. A silent machine has its tiles and no figure of its memory: it is of the time it was heard.

«Включить» of a group that is off is the press of the machine's page (`GroupSwitches` over on-demand-view.js `switchGroup`), with its refusal and the two
ways out of one that an assembly outside the group caused (`OnDemandList.recover`): the drawer of the machine's page draws neither since #737. A refusal is
over once the group came on, by whoever's press. An assembly taken in from here may wait for its machine first, or be refused at the end of that wait (#763):
the tile says it by its name in the words of the machine page's row (`OnDemandJoin`), and the press that ends it is on that page. The name stands in a
`<bdi>`: the line begins with it, and an Arabic one is still written from the right (#772). Pinned by `test_js_pool_tiles.py`.

- Owns: `GroupSwitches.views` — a view of the groups for each machine: the press on the wire, its refusal, its ways out.
- Key exports: `MachineTiles`, `CardTile`, `ModelRow`, `TileCard`, `GroupSwitches`.

## pool-step.js / pool-rows.js

A pool's row (issue #754). `PoolSteps` joins a pool's rows with the controller's answer who takes the pool's next request (`poolsRuntime.next`,
docs/pools.md: a row, nobody, or not known); the page works none of it out, and «not known» marks no row. `PoolStep` decides what the row says: the
triangle (`next`), the mark, the card it stands on (its machine too where the page has several), and a word only where these leave something unsaid
(`word`) — a request of the pool that waits here, a load that the next request would wait for, a state that is
neither live nor parked. One that does not start says nothing but its red mark (#737). `PoolTarget` is the same without a row: a model of «Напрямую».

`PoolCard` draws the pool, `StraightBlock` «Напрямую», `ProxyLine` the line over the pools while the proxy is silent: then nobody knows who answers and
no triangle stands. Of a controller that does not answer nothing is said here (issue #772): the panel says it, and the marks and the triangles stay as they
were said last. A pool that nobody would answer says so in its head. Pinned by `test_js_pool_rows.py`.

- Owns: nothing.
- Key exports: `PoolTarget`, `PoolStep`, `PoolSteps`, `PoolCard`, `StraightBlock`, `ProxyLine`.

## model-panel.js / pool-panel.js

What the panel under the board says of a machine's model and of a pool (issue #754). `ModelPanel`: the mark and one phrase — what the model does and what
comes of a request —, beside it «Switch the group on» where its group is off, under it why it does not start, or which machine is silent and since
when, then the facts in a line: its card, the
memory it holds or will take, its load, who stands on that card now, how long the group waits before it gives the card up; when they do not fit, the names
of those on the card are cut first. Then its queue (model-queue.js), which says no reason the phrase has said, and counts places only where the engine
answers (`ModelState.serves`), as the model's tile does. While the proxy is silent nobody knows who waits, and that is what it says.

`PoolPanel`: each row of the pool with its mark, its name, its card and one phrase of what the pool's next request does here (`RowPhrase`): it takes it,
the request comes here if row N refuses, the pool passes it over and why. Beside the rows a new row to pull onto a model, the pool's settings and the
history of its switches. The controller's words on a row — `ready`, `busy`, `switch`, `probe`, `unread`, `unreached`, `failing` — let a request go there; every other
one is why it is passed over (`PoolStep.FIT`). A row whose provider takes no connection (`unreached`, #772) or failed a moment ago (`failing`, #787) says
«Unavailable», and in the panel that a request comes to it if the row before it does not answer. Both are pinned by `test_js_pool_panel.py`.

- Owns: nothing.
- Key exports: `ModelPanel`, `PoolPanel`, `RowPhrase`.

## pool-reading.js / pool-live.js / pool-parts.js

`PoolReading` is what one drawing of Routing reads, each thing once: two parts of the page that show one model read one word of it. The board makes a new
one for every drawing and every beat of the monitor (`PoolBoard.reading`).

`PoolLive` keeps the parts of the page that change while a person looks at them — each machine, each pool, «Напрямую», the line of the proxy, the panel —
as they were last written, and writes over the ones that read otherwise since, in place (in-place.js): the keyboard keeps its button, a long name goes on
moving under the pointer. A function handed to `paint` only draws: it keeps nothing itself. After a drawing of the whole page the rings turn on from where
they were (`turn`) and the keyboard goes back to its button (`addressOf`, `focus`; the machine's page asks for the same, held-control.js `HeldPress`).

`PoolParts` are the small things the cards, the tiles and the rows share: the grip, a model's socket and its handle, who is blocked for it, that no pool
names it, the marks of its jobs, the chip of its card, the row a new cable starts from — and a model's key.

What of all this only a browser shows — what is cut, what stands on what, the way of a long name, a cable in the hand, the keyboard through a drawing —
is held by `scripts/test_js_routing_chrome.py`, in four windows and six languages, a deleted model's row in six (issue #775), by hand (AGENTS.md).

- Owns: `PoolLive` — the markup of each part as it was written.
- Key exports: `PoolReading`, `PoolLive`, `PoolParts`.

## pools.js

A pool is what an agent's cable goes to (the operator, 2026-10-10): an ordered chain of steps, each
one account with ONE model and, on a ChatGPT subscription, its own switch levels on the 5H and WEEKLY
windows. The proxy takes the first step that fits and moves on for limits only — the step's level,
429, 402, 401 (`rust/crates/proxy/src/pool_steps/mod.rs`), and on a failure before the first byte (a 5xx, a failed connection, a 404 of a machine's engine). Another
model is another pool. `PoolCards` is what is done to a pool: saved, put in another order, deleted. Routing's board draws the pools
(pool-board.js) and asks it. It has its name from the cards it drew on the main board until 2026-10-12.

`REASONS` are the words of the proxy's reasons and their looks: every reason `rust/crates/proxy/src/pool_steps/rows.rs` gives has its words, and
an unknown one is "unavailable", never a guess (pool-step.js says them on a row).

`remove(poolId)` reads what leads to the pool from the controller (`GET /api/pools/refs`); when it
cannot say, the pool stays. With nothing leading there the question is plain; with cables or rules
it asks where they go — onto another pool, or disconnected (`PoolCards.CUT`) — and names a router's
default among them. A pool has no port of its own since 1.3.487 (the owner, 2026-10-12: every client
comes in through one address with its own key), so there is none to name. The clients of the entry that
call the pool by name are named too (`clients`, the controller's reading): they lose the model with
it, and the deletion takes its id out of the lists that ticked it. Every edit goes by `PoolEdits` (below). One of a pool's
settings or of its rows' order is `save(poolId, change)`: `POST /api/pools/save` with only what the pool keeps
(`PoolCards.payload`: the level reached, the ports, the reading's time stay on the board) and, beside it, its version.
`change(pool)` says the fields of the pool as it stands when the edit's turn comes, or null where the edit means nothing there
any more; a pool that says all of it already (`PoolCards.says`) is not sent. The order changes by carrying a step by its grip
(step-carry.js; `sort(poolId, ids, from)`: the order the carry left, and the one it began from); the pools' own
order is `sortPools(ids, from)`.

- Owns: `edits`, its one PoolEdits; the pools as last read (`pools`, `board`).
- Key exports: `PoolCards`.

## pool-edits.js

An edit of a pool, made from what the page shows and saved in its turn (issue #762). The pools' file has more hands than this
page's: another window, an agent, the report of a machine that renamed a model. Until then a window left open wrote its whole
pool over what had come since, without a word.

- **One at a time** (`send(path, make)`): the next edit is made from the answer to the one before, so the page never refuses its
  own second, and no older answer is drawn over a newer one. `make` says the body when the edit's turn comes.
- **With its version** (`from`): the `revision` the board says of the pool the body was made from. The pools' order says the
  order it was made from (`was`).
- **Once more on the board a 409 brings** (`made`): what the other hand did stays, the edit stands beside it, and the toast says
  so (`staleCopyRetried`). Nothing is drawn between the two: a name just typed would blink as the old one.
- **Or it stands already** (`NOTHING`): another window has made the very edit, or a name was typed that the pool has. Nothing is sent and
  nothing is said, and the answer is this word, not null: null puts a carried row back, and the carry after it would be counted from an
  order nobody keeps.
- **Or not at all** (`staleCopyNotSaved`): the pool or the row is gone, the row leads elsewhere, the rows stand in another order,
  or the second try is refused as stale too. The page draws what there is. Any other refusal is said in the reader's language where the
  controller names a key with it (utils.js `refusalSaid`), else in the controller's own words. Those a person meets on Routing have their
  keys (issue #772): a name taken, a model a cable leads to, a viewer's account.
- **A page left too soon has the browser ask** (`askBeforeLeaving(win, hands)`, `beforeunload`; the words are the browser's own): an
  edit that waits for its turn is lost with the page. It is asked about where one waits — here (`unanswered`) or in a hand that carries,
  which first sends what it still held back (`StepCarry.leave`) — and where the one on its way has had no answer for longer than `LATE`
  (1 s) since its request went: answers take 30 to 400 ms, so that one may not have reached the controller. A fresh edit alone is not asked
  about: a name typed and a link pressed at once is the usual way, and the request is with the controller. What is left of it: refused after
  the page has gone — another hand changed the pool before this page heard of it —, that edit is neither made once more nor named. The
  waiting ones are not sent all at once instead: each is made from the answer to the one before, and the controller would refuse them as
  made from an older pool. The board of Routing says it as it is mounted, the lane as its delegates are bound.

`row(poolId, row, path, body)` is an edit of one row — cabled anew, cut, taken away. It holds while the row leads where the
person saw it lead (`still`), or where this page itself has put it since (`own`): put onto another model by another hand, or
renamed by its machine, it is not the row the person meant. `carried(now, ids, from)` is the one rule of an order, a pool's rows'
and the pools' own: what came since keeps its place, what is gone does not come back, and a carry means nothing where the
others stand in another order than the person saw. The order a carry began from is asked beside the version because the board may
bring another window's order while the card is in the hand: the page then says the newest version, and the place is still another.

A row's number is not the row: the controller gives the number of a row taken away to the next one added. So `rows(pool, seen)` asks
where each row leads before an order is laid on them: one that leads elsewhere than the person saw is another row — it keeps its place
as one that came since, and a carry of it is not saved. A model its machine renamed is the same row still, and it is known as the
controller knows it (`MachineRows::renames`): the board has the model the row led to no more, and the model it leads to now serves every
assembly the former one had. So what is remembered of a row the person saw is where it led and which assemblies served it then
(`PoolEdits.seen(steps, board)`). A model that is gone says nothing of itself: a model deleted, its row given to another one, was taken
for a renamed one until issue #772, and the carry went to a row nobody carried. Where no assembly was known, the row is another one.

- Owns: the turn (`last`), how many edits have no answer (`unanswered`), when the request of the one on its way went (`sentAt`) and the
  rows this page has cabled (`own`).
- Key exports: `PoolEdits`.
- Tests: `test_js_pool_edits.py`; over the pages, `test_js_pools.py`, `test_js_cloud.py` and `test_js_pool_board.py`; in a real Chrome, with
  another window's edit in between, `test_js_step_carry_chrome.py --only other same` and `test_js_routing_chrome.py --only hand`.

## step-carry.js

Carrying a pool's step to another place in its order, the way the home start page carries its cards
(the home portal's sort.js; the operator, 2026-10-11). `StepCarry` binds one lane container: a press on
a step's grip that travels more than 5 px lifts the step — the card follows the pointer by a
transform, its list item stays in the flow as the dashed empty place (`carried`, `--hole-h` is the
card's height), the list is marked `sorting`, the body `step-carrying` (grabbing cursor, no
selection). The empty place goes before the first step whose middle — read from the layout
(`offsetTop`, counted from the list itself when the list is positioned, `within`), not from what is
seen mid-slide — is below the pointer; the others slide aside (`Slide`: first, change, play, 220 ms).
Near the top or bottom of what scrolls — the window, or the element `scroller` gives (Routing's
board) — it scrolls. What a seat, its list, the grip, an id and the card that travels are is
`STEPS` for a pool's steps and is told otherwise by `parts`: Routing carries its clients', sets'
and pools' cards with the same carrier (1.3.503), and `onMove` is told each step of a carry (the
Routing draws its cables again). Letting go
glides the card into its place (180 ms; a timer lands it if the tab is not painted) and hands the
new order to `onSort(poolId, ids, from)` with the one it was carried from: an order alone does not tell what the person
moved from what another window did (issue #762). Esc puts the steps back and saves nothing; a carry whose list was
drawn over lands nothing. Alt+↑/↓ on a focused grip moves the step one place and saves once, 700 ms
after the last press.

A quick hand's carry counts as any other (issue #764; 50 quick carries of a row gave 14 orders before it, 50 since):

- **Where the button is let go decides**, however few moves were heard before it — a quick mouse or a busy page sends one or
  none. The 5 px are measured from the press to that place, so a press that trembles is still a click. A move that says no
  button is held means it was let go where the page could not hear it, and ends the carry at the last place heard.
- **The next step may be taken while the last one glides or its order is being saved.** `phase` is the hand's alone; a press
  ends the last landing, and the orders wait in `changes` and are saved one after another, each compared by the caller with
  the answer to the one before. A card is taken again out of its own glide by its grip; the rest of it lets the pointer
  through until it lands, for it may cover another's grip.
- **An order that was not kept goes back alone.** `onSort` answers `null`, or throws, when the controller did not keep the
  order: that step returns to its place, and the steps carried since keep theirs (`OrderChange` keeps which step was put
  where, not the list it made). The words of the refusal are the caller's; a throw is named in the console besides.
- **A finger** carries by a grip that says `touch-action: none` in its styles: without it the browser takes the finger for
  scrolling and cancels the carry.
- **A click made at once after a carry is the person's** (issue #772; `OwnClick`, for a card as for a cable). A browser may send a click
  of its own as the pointer is let go: it comes with that or not at all, so the next press ends the wait for it, and a click no pointer
  made is never taken for it. Until then the first click within 0.4 s of a carry was lost, whatever it was on.
- **The page is left** (`leave()`, issue #762): what was let go is told at once, not when the glide or the keyboard's 700 ms are over, and
  the answer is whether an order still waits in `changes` for its turn. That one is lost with the page, so its caller has the browser ask
  (pool-edits.js).

`busy` holds the lane from the press until every order is answered, and `onRest` is called when the hand is empty and nothing
waits: there the caller draws what it held back. The module imports nothing, and its test loads it alone.

- Owns: the hand's phase (`idle`, `pending`, `carrying`, `landing`), the orders on their way to the controller (`changes`) and
  the keyboard's unsaved moves (`keyed`).
- Key exports: `StepCarry`, `Slide`.
- Tests: `test_js_step_carry.py`; in a real Chrome, over Routing's own page, `test_js_step_carry_chrome.py` (by hand, it needs
  Chrome).

## cloud-ref-words.js

`CloudRefWords` says what still points at a pool, in the words its deletion lists it, from
`GET /api/pools/refs`: its ports, agent routes, cloud fallbacks, queue and rescue roles, rules and the
count of cables (`lines(refs)`), and the line under the question — those lines, or that nothing
points there (`detail(lines)`). "Delete pool" (pools.js) reads it. It imports only `t`, so the pool
card's snapshot loads it with `utils` stubbed.

- Owns: nothing mutable.
- Key exports: `CloudRefWords`.

## consumer-access.js

How a consumer reaches the caravan, as Routing's clients panel shows it (2026-10-07). Every
consumer calls one address — the entry — with its own key; `ConsumerAccess.lineHtml(proxy)` draws
a route's line in place of its port number: the key's last four characters (`keyTail`) and
"entry only", or "no key"; and when the consumer last called. A client has no port of its own
(the owner, 2026-11-02): the ways to give a key to one, close it and open it again left with them. `entryHtml(topology.entry)` is the panel's line with the
entry's address and a copy button, or "The entry is off". `copyEntry` copies it. The address is the controller's (`ConsumerAddress`),
never built here. The client cards use the same access details as the Clients column.
The entry is set up here (2026-10-08; it was settable only through the API, and "The entry is off"
led nowhere): `setupEntry` asks the public address (the board's own name with `-api` offered,
`suggestedAddress`), then the port (23999 offered; empty turns the entry off), and calls
`POST /api/agent-proxy-entry`; "Set up the entry" stands on the off line and ✎ on the address line.
The address line names the port too ("port 23999", `data-t="routing-entry-port"`), unless the address
says it already: the reverse proxy must lead the public name to it, and it used to be seen only in
the second window of ✎ (the owner, 2026-10-11). ✕ (`turnOffEntry`, `data-t="routing-entry-off"`)
turns the entry off after a question that names the port: `{port: 0, publicUrl: ""}`. The controller
refuses while a client of the entry exists and names it; the board does not count the clients itself.
"No address" is two cases: the entry is off, or it listens where only this machine reaches it and has no public
name (`data-t-state="nameless"`). "no key" is red only where the ports have no door
(`topology.portsReachable === false`): elsewhere an open port without a key is how consumers have
always called.
A viewer reads the line and copies the address, and has no «Set up», ✎ or ✕ there (`entryHtml(entry, { admin })`, issue #787); a caller that does not say who
looks gets a viewer's line.

- Owns: nothing (the instance `CONSUMER_ACCESS` holds only its collaborators).
- Key exports: `ConsumerAccess`, `CONSUMER_ACCESS`.

## consumers.js

The consumers of the entry on the board (the owner, 2026-10-11: the caravan speaks the OpenAI API
as a company's gateway does). A consumer is a route of kind `"consumer"`: a name and its own key; since 1.3.675 it
sees every pool and every model that runs, but what is blocked for it in Routing (`deny`, `rust/crates/admin/src/cloud/consumers.rs`). The
clients column draws them first, under the entry's address line (`ConsumerAccess.entryHtml`), and
the client records of the old kind with their ports after them. A card says the name, the key's last
four characters and when it last called, on one line with its three actions at the end — a new key,
✎, ✕ — quiet until the card is pointed at or holds the focus (`.consumer-acts`; the owner, 2026-10-12:
as clean as Routing's card); and its recent requests under that line, one row of the activity chart
(`activityHtml`, `data-t="consumer-activity"`; charts.js draws it). A click on the row opens every
client's activity, ⤢.

＋ in the column's head is `create()`: the entry first when it is off (`setupEntry`), then the
name, then `POST /api/consumers/create`, and the key shown once beside the address and the models it
sees — or the words that none runs yet (`consumerNoModels`). The window (`showKey`) gives two things away and stays over
both (`appCopies`, copy-out.js): "Copy the key" and "Copy the OpenCode config" (#786); "Done" and Esc shut it and lose the
key for good. The config (`opencodeSetting`) is OpenCode's own form: the provider `caravan` at the entry's address, and
`discovery`, which has OpenCode read the list of models there by itself, from its 2.6.0 on. The key is not in it: it is typed into
OpenCode by `/connect`, and the line under the buttons says so. It names the client's pools and no other model (`models`,
`EntryClients.chatPools`; no such pool — no `models`), and says nothing under a name: what OpenCode knows of a pool still comes from
the list. While the caravan is silent, an OpenCode with such a name in its file stays on the pool chosen in it and says what is wrong; with
none it begins a new talk with a cloud model of its own. The provider is `caravan` as in the
file the board gave before: a model once chosen is kept as `caravan/<its name>`. The list is read in the form `openrouter`:
in it OpenCode learns a model's window and whether it takes pictures, in `openai` nothing but the names. The button is there
for any client, since the caravan does not know which program takes the key, but not for Open WebUI's, which is one; without
an address of the entry there is none. The entry gives its list at `/v1/models` alone, though it takes a question without the
`/v1`: an address saved without a path gets `/v1` in the config, one with a path stands there as it is. The config asks the list
with `?show=accepted`: what the entry hands on under a name, pictures and thinking levels among it, not what the model promises.
OpenCode counts `discovery.path` from the host's root, so it is made of the same address, its own path included, and starts with one
slash whatever the address has: for a path that starts with two OpenCode drops the provider and says nothing.
`newKey` says first that the old key stops working at once (`POST /api/consumers/key`);
`rename` and `remove` go through the route's own doors (`route-policy` with `label`,
`route-delete`). `bind(lane)` catches the column's buttons — the entry's copy and setup among them —
with one listener, bound once: the cards are drawn anew on every render.

Who may only look has none of these buttons (issue #787): the controller answers a viewer's press with a refusal, and the page offered it. `admin()`
(`ui.accountRole === "admin"`; not known yet is no administrator) decides it for the whole column: the three actions of a card (`actsHtml`), the first key
of Open WebUI, the entry's line, and in topology-render.js the ＋ over the column and the ✎ of a client of the old kind. What a viewer reads stays: the
names, the ends of the keys, the requests, the steps of connecting, the entry's address with its copy. An empty column says «None yet.»
(`consumerNoneYet`) to a viewer, and to an administrator that ＋ makes a client.

A card lights while its client's request runs, as an agent's route row does: it carries
`data-topology-proxy` and the client's proxy id, so the activity walk (topology-activity.js) sets its
classes and a hover lights its cable. Its handle on the right is where its cable leaves from, to Routing
(cables.js); every client has one (the owner, 2026-10-27: "the cables on the main board — there are few of them, let
them stay").

**The block of the built-in client** (1.3.700; the owner, 2026-11-01, variant Б1). `ConsumerCards.blockHtml` draws one
`consumer-block`: the program's name, what the client is and how many models it sees, and under them the client's row with its
key and its cable. A row that never called keeps the steps of connecting behind a button (`howto`): they took 315 px of a
client nobody connected. Open WebUI has one client, and `POST /api/consumers/create` with its kind answers 409 when it is there;
two of them, made while there could be many, share the block, and what they do not see alike is said on their rows. OpenCode's
clients had a block of their own until #786, with a ＋ and a file that held the list of models. OpenCode reads the list by
itself now, and they stand among the others: the same card, the operator's order, a ✕ on the last one too. The page has one ＋.

The built-in client, Open WebUI (the owner, 2026-10-27; `EntryClients.builtin`, entry-clients.js), stands
first whatever the operator's order, right under the entry's line — which then has no ✕: the client is
not deleted and calls only through the entry (`entryHtml(entry, { stays })`). Under it a line, "Other
clients" (`data-t="consumer-divider"`), then the others; with none there and no client of the old kind
below (`laneHtml(top, { others })`), the line says what the place is for. Its card (`builtinHtml`,
`data-t-state="builtin"`) says what it is, its key and when it last called, a new key and ✎ — a ✕ only while another of its kind stands —
and how many models it sees, in Routing's words (`liveHtml`, `seesText`: "Sees all 20", "Sees 17 of 20", "Sees 0 of
20"; "not known" when it was not read, never "none"). Until its first request it says how Open WebUI is connected
(`connectHtml`): where in Open WebUI, the entry's address with copy, and "Give a key" (`firstKey`, no
question first: the key it was made with was shown to nobody; a viewer reads there that an administrator gives it). The built-in clients are a table,
`EntryClients.KINDS` (the twin of the controller's `BuiltinClient.KINDS`), of one row since #786: the mark
`builtin: "opencode"`, which a record made before still has, is no kind.

- Owns: nothing (the instance `CONSUMER_CARDS` holds only its collaborators; the entry's desk is
  read when it is used, since this module, consumer-access.js and the renderer import one another).
- Key exports: `ConsumerCards`, `CONSUMER_CARDS`.

## entry-clients.js

Three rules about the entry's clients, one place for the three readers — the main board's cards
(consumers.js), its cables (cables.js) and Routing (pool-board.js): which client is a built-in one
(`EntryClients.builtin`, `kind`, `rank`: its route's `builtin` names a kind of `EntryClients.KINDS`, the twin of
the controller's `BuiltinClient.KINDS` — never its name), what a client sees against what a client blocked for
nothing sees (`EntryClients.sees(p, entryModels)`: "all", "some", "none", or "unknown" while either was not read),
and which of the pools it calls may hold a chat (`EntryClients.chatPools(p, pools)`: all but those whose `kind` says
other work — a pool nobody said the work of, or whose rows do different work, may).
Every client's cable goes on to Routing since 1.3.675: each sees every pool and every model that runs.

- Owns: nothing.
- Key exports: `EntryClients`.

## scout-release.js

`ScoutRelease` is the machine's ⋯ menu item **Update the scout** (`node-scout-update`): one press. It reads
`GET /api/fleet/scout-release?hostId=`, and `offer` decides from that value alone: no release on this
controller, a scout that says no release and cannot replace itself, the same release already, the same
program under another commit (`sameScout`, the rule the controller follows by itself after a delivery), a release
that carries scouts but none for the kind of machine this scout says it was built for (`platform` not among `platforms`:
a Mac's scout, when the delivery could not build it), or a new one. Only the last asks the operator; yes goes to `POST /api/fleet/scout-update`. A scout busy for now is taken over by the
controller's own cycle (the owner, 2026-11-08: the menu, with the cycle): the answer says `waiting`, and the words say how often and
how long it is asked again — figures the answer does not give are dashes — and nothing is watched for. A scout that took the
release while requests pass through it restarts once they are done: its answer says `waitsFor` (what it waits for, and `mostSec`,
the most it waits for the requests), the words say so (`scoutUpdateTakenWaits`), and the watch for its report lasts that much
longer; a wait the answer puts no figure on adds nothing to it. "It took the release" and
"it runs the release" are different words: the second comes only when the machine's next report says it,
and a machine that does not report within a minute (and the wait it said) is named as such, not shown as done.

## scout-platforms.js

`ScoutPlatformNames`: the names on the board of the kinds of machine a release carries a scout for, by the
words the controller says them in (`platform`, `platforms` of `GET /api/fleet/scout-release`;
`contract/scout_platforms.json`). Product names, the same in every language; a word the page has no name for is
shown as the controller said it, never taken for another kind.

## scout-add.js

The Add scout box under the Machines head: the one way a machine that lends its GPU or CPU joins the
fleet. `ScoutInstallLine` shows the one command that puts a scout on a new machine, as the controller
names it (`GET /api/fleet/scout-release`, read when the box opens), with a copy button, and under it the
kinds of machine the command works on (`platforms`, `scoutInstallPlatforms`; none said, no line); a controller
that carries no scout says so and shows no command. Its state is on it (`data-t-state` idle, loading,
ready, copied, none, error). `ScoutAddForm` takes the address that command printed and pairs it
(`POST /api/topology/scout/connect`); the box is static markup beside the lane, so a typed address
survives the lane's repaints. Its state is on the block (`data-t-state` idle, working, ok, error).
It is closed until one of two buttons in the Machines head opens it — the section's main action
(the owner, 2026-10-11): ＋ Add scout (`open`, again to close; the scan closes with it) and
🔍 Find, which opens the box with the scan. A page without the head buttons keeps the box open.
`ScoutFinder` is that 🔍 Find (the owner, 2026-10-11): it opens a field for the networks to
scan — empty means the controller's own — and asks the controller to look
(`POST /api/topology/scout/scan`, `rust/crates/admin/src/fleet/scout_scan.rs`). Each found scout is a row with its
machine, address, version and state: free (with Connect, which fills the form and pairs it as if
typed), already on the board, or held by another caravan. The networks typed last are remembered in
this browser as a convenience; the panel's state is on it (`data-t-state` idle, working, found, none,
error). A page without the panel gets the form alone.

- Owns: nothing (each instance holds its row's elements).
- Key exports: `ScoutAddForm`, `ScoutFinder`, `mountScoutAdd`.

## usage-stats.js

The usage & spend modal: overview/account/local scopes (scope, expanded row and day range live in
`ui.usageStats*`), model tables, pricing edits (`saveApiPrice`, `saveLocalPricing`) and provider
cost fetches — API costs, OpenRouter limits, proxy spend, subscription usage — cached with no TTL:
read once, then again only by the ↻ button, a spent reset or a return to the tab after a minute
(`refreshUsageReading`, `refreshUsageOnReturn`) — no timer, the operator's choice. A read again keeps
the bars as last read and marks them as being read — a light runs along them, `refreshing` and
`aria-busy` on the panel — until the answer lands; it is forced past the "good data held" refusal but
never past a read in flight. The first read, with nothing to show, draws a spinner and "loading
limits…" (`sub-usage-loading`). Until 1.3.463 a refresh forgot the reading first, and the bars
vanished from the card until the answer came. An account's row carries its "⇄ 30 days via the caravan" line
(`proxySpendHtml`): requests, tokens and the total at API prices (cents below a hundred dollars, `Money.dollars`, money.js — it used to be whole
dollars, and said "≈ $0" for $0.07), its hover saying on a
subscription that the subscription covers it. A model the price table does not know is named, never added in as $0
(`SpendCost`, issue #79): "API price unknown: <models>" when no request had a price, "≈ $12 at API prices, without
<models>: price unknown" when some had — the controller counts each model's requests with no price (`byModel[].unpriced`).
A limit bar's number says it is what is left, "49% left" (issue #81).
What a provider says of a key by itself — OpenAI's spend, OpenRouter's limits, DeepSeek's balance — is labelled in the reader's language (`usSpentOver`,
`usDailyTokens`, `usUsedOf`…, #787). Where no figures came, one line stands in their place (`keyUnreadHtml`): that the key is refused, or the provider's or the
reading's own words, or «unavailable» when neither gave any.
A window is named by the page, in its language (`LimitWindow`, limit-window.js, #772): in full where there is room — "Weekly limit",
"5h limit", "resets Jan 29 10:00 AM" on a model's bars, in the hovers and in the banners — and by its length alone on a small meter and in
the levels' words, "5h", "7d", in the language's own short units (`Counting.span`). The controller's answer carries the same name as one
English line, `label`: it is a meter's `data-t-id` and is never shown. Only a window of exactly seven days is weekly. The QwenCloud
cabinet's windows are credits, named by `CreditWindow` beside it.

The limit bars of a subscription's model in Routing carry the model's two levels (`subscriptionLimitRowHtml(id, lim,
step)`; the operator, 2026-10-11; one level in every pool that names the model since 1.3.486): ▲ the stop under the bar, red, and ▼ the switch over it, yellow
(the owner, 2026-10-12, in place of the emoji of the day before) — each a triangle pointing at the bar,
worn as a range input's thumb (an SVG in modals.css, filled with the level's colour — `--level-stop`,
`--level-switch`, which the hatching, the names and the legend's signs read too), keyed by
the window's length, ranging to the server's ceiling
(`step.switchMax`) and spanning that share of the bar, so a flag stands where its hatching ends — red
under the stop, amber between the stop and the switch. Only a flag's thumb takes the pointer, so the
two can stand on one mark and both be grabbed. Each level is named beside its own flag, on the flag's
side of the bar (`LEVEL_MARKS`: the switch only above the stop, the stop only when there is one) —
right of it, or left of it past the middle, where the name would run into the reset time; `place`
reads the flag's width from `--level-thumb` (modals.css), the one place it is said. The level names are in a softened hue of their handle. The hooks and hovers come from
`LEVEL_HANDLES`, which also holds each level's sign, and one line under the bars says what ▼ and ▲
mean — the same signs in every language, in their handles' colours (`levelsLegendHtml`; pinned by
test_js_usage_stats.py). A bar that is no model's, a window
without a length and a reading without the ceiling get no flags: a setting that does nothing is not
drawn.
While a flag moves (`previewSwitchLevel`) the stop pushes the switch up and the switch rests on the
stop, as the server keeps them. Letting go saves that level (`saveSwitchLevel` → `POST
/api/pools/level` with `level`, the board drawn from the answer); a failed save is said in a toast and
the flag goes back to the saved level. While the pointer holds a flag the page is not rebuilt
(`switchDrag`); it is redrawn on release. When the model's stop is reached (`step.stopReached`), a red
banner says it does not serve until the reset; below its switch (`step.switchReached`), a banner
says until when the pool sends requests to its next steps first — the controller's reading by the
proxy's rule. OpenAI's own limit banner comes first.

- Owns: `usageStatsData`, `apiCostsCache`, `openrouterLimitsCache`, `proxySpendData`, `subscriptionUsageCache`, `usageStatsApiPriceEdit`, `switchDrag`.
- Key exports: `openUsageStatsModal`, `renderUsageStatsModal`, `fetchUsageStats`, `fetchApiCosts`, `saveApiPrice`, `saveLocalPricing`, `proxySpendHtml`, `subscriptionLimitRowHtml`, `saveSwitchLevel`, `previewSwitchLevel`, `switchDrag`.

## history.js

The request-history modal over `/api/agent-proxy-logs`: a table of the finished and refused
requests (`event=finished,blocked`), date selection, client/via/status
filters, and a per-row detail popup. A request the caravan turned away before any model answered
(no key, a wrong one, a paused or unrouted route, a full queue) ends as `blocked`, and until
2026-10-11 it left no row. Its row says "refused" with the reason
(`historyVia(row)` — one reading for the tag and the via filter, which offers it), its status as an
error, and "—" for a duration it never had, not "0ms".

- A row's client cell is the address the proxy recorded. (The monitor's client labels are gone
  since step 6.9 — both arms of the old "labelled?" choice drew the address anyway.)
- The detail card's Stream section is what the fold read: events, letters, the finish reason, tokens,
  and the lines it counted and did not read (`linesPastCap`, 2026-11-04). A stream read only in pieces
  has no events, so the section used to vanish together with the one number that says it was read in
  pieces; now the number is shown, and the row is drawn only when there is something to name —
  a stream read whole says nothing about the cap.
- Owns: `historyRows`, `historyCurrentDate`, the filter values.
- Key exports: `openRequestHistory`, `closeRequestHistory`, `loadRequestHistory`, `renderHistoryTable`, `openHistoryDetailPopup`.

## sign-out.js

`SignOut.ask()` is «Log out» of every page (#794). It asks `POST /api/auth/logout`. The sign-in page comes once the controller has answered, or has said that
the session is over (401). Any other answer leaves the page where it is, and a toast says why (`authStaysIn`). /hf has a table of words of its own, which this
sentence is not in: there the toast says the reason alone. No page asks the controller to end a session by itself (`scripts/test_js_sign_out.py`).

## version-chip.js, restore-build-window.js, board-tips.js

What the pages kept in the module of the old System tabs until #768, a class each.

`VersionChip`: the chip beside the caravan's name — the version the controller runs, and in its hover the build: a branch of a checkout, or the commit an image was made of. A page
that never reads the controller's state fills the chip from `/health` (`fillVersionChipFromHealth`, utils.js).

`RestoreBuildWindow`: the question of the board's crash banner (suspect-banner.js) before a machine goes back to an earlier build of llama.cpp. It names its machine always; the
machine's scout does the work.

`BoardTips`: which place of the board says which help behind its «?».

- Owns: nothing.
- Key exports: `VersionChip`; `RestoreBuildWindow`; `BoardTips`.
- Pinned by `scripts/test_js_version_chip.py`, `scripts/test_js_restore_build_window.py` and `scripts/test_js_board_tips.py`.

## polling.js

State loading and every polling loop: `loadState()` against `/api/state`; the self-rescheduling
live-refresh chain (every `LIVE_REFRESH_MS`, 1.5 s — the board's topology; it read the header's checkout chip from
`/api/project-git` too until issue #84, and the whole `/api/state` for that chip until step 6.9; on Routing the topology as well,
`refreshRoutingState`, and whether the controller answers at all, `CONTROLLER_SILENCE`); the checkout chip read again when the page comes back into view (`CheckoutChip`); the
hover-driven monitor drawer (nvidia-smi with a localStorage-persisted interval, routable to a
remote client); and the 1 s system/topology monitors that feed `ui.latestSystemMonitor` (which in
turn drives activity classes, runtime panels and the activity charts). A partial monitor answer
is appended to the samples, the incidents and the scouts' rows (`hosts`); the controller's own
token-speed series (`tokenGenSamples`) went with its cells in step 6.9.

On the machine page `GroupRead` keeps the five-second group interval. With the drawer closed and no operation in progress,
`GET /api/on-demand/groups` reads ordinary membership. Opening the drawer, dragging or opening the move choices asks for
`GET /api/on-demand/groups?hostId=…&transfers=1`. While the drawer is open its regular reading is extended too. Concurrent
requests share a reading where possible. A fresh check follows a write even if the drawer closed. Machine metrics do not wait
for the groups, and the groups do not wait for them: both are asked in one beat (`monitorBeat`, issue #772).
An ordinary answer without a version leaves transfer support undecided. A successful extended answer without a supported version
leaves addition and removal available on an older controller and disables moves between groups.

The machine band and drawer count all unique assemblies, including hidden matches. Where a group reports `run`, `ready` and
`running` count as running. `failed` and `stopped` do not. `unknown` and `leaving` show Checking alongside any known counts.
A stale process figure alone cannot establish readiness. An ordinary reading keeps a known uncertainty for the same member
until the scout's `lastSeen` advances. If the drawer closes before a delayed report, the band can temporarily show Running
from that report. Reopening the drawer requests the group report again.

- Owns: every timer and inflight guard — `liveRefreshTimer`, `liveRefreshInflight`, `monitorState`, `systemMonitorTimer`, `topologyMonitorTimer`, and the checkout chip's reading (`CHECKOUT_CHIP.reading`).
- Key exports: `loadState`, `scheduleLiveRefresh`, `refreshRoutingState`, `sayMissed`, `LIVE_REFRESH_MS`, `CheckoutChip` / `CHECKOUT_CHIP`, `startTopologyMonitor`, `startSystemMonitor`, `bindMonitorDrawer`, `formatTps`, `formatCtxTokens`.

## charts.js

Canvas 2D chart rendering: metric charts, GPU/token-speed/VRAM/power history drawn per node, node
telemetry rows with mini sparklines, the chart expand modal (node charts), route-activity drawing
and hover tooltips. Charts are redrawn by the monitor tick and once per full render (canvases have
zero size while their `<details>` card is closed — the toggle handler in main.js redraws on
open). A node's route activity counts the requests its cells served (`nodeEndpointSet`); the
controller's own machine (`controllerMachine`) also answers on 127.0.0.1 — the proxy on it reaches
its cells over loopback. The monitor's correlations (every local route with a request in flight,
whichever machine serves it) belong to the fleet-wide picture only.
The Server card (`drawTopologyServerStats`, the controller's own machine) reads every figure through `ServerFigures`: the value over
a chart and the chart's own line read one thing, the figure or `null` where the controller measured nothing — a memory it could not
read (`memory.ok` false), a processor share or a rate no two readings gave (the first sample after a start; a Mac, which has no
`/proc`). Its charts are drawn with `gaps`: `null` breaks the line and stands no bar (`drawMetricChart` leaves such a sample out of
its bucket, for bars as for lines), and the value says «—»; a measured 0 stays 0. The value said «—» while the line drew 0 % used,
an unmeasured machine drawn as an empty one (issue #137).
The VRAM and Power charts (`drawTopologyVramHistory`, `drawTopologyPowerHistory`) read the cards' figures through the same
`ServerFigures` (`vram`, `power`) and draw with `gaps`: a point no card measured breaks the line and says «—», a measured 0 stays 0,
and the Power scale stands on measured watts alone. They drew an unread card as 0 % of memory and 0 W — an idle card nobody measured
(issue #150). `NodeGpuTelemetry.sample` no longer invents a 0 % share for a memory nobody read: the share is missing, as the watts are.
The GPU card's activity chip (`topologyGpuActivity`, the monitor's `correlatedActivity.gpu`) reads the card's load and VRAM share
through `CardFigures.load` — the one rule of a device's figures, the same the node cards' rows read by: a figure the card never named
says «—» («— GPU · — VRAM»), a measured 0 stays 0. It drew an unread card as «0% GPU» and dropped an unmeasured VRAM share silently
(issue #211); the controller now names such a figure null (`gpu_sample`, `Activity::correlate`), as the scout's own rows do.
The incidents panel (`IncidentRows`) draws the newest eight rows, one per incident the operator can tell apart: a kept record's
`key` once, however many answers carried it, and requests the panel would draw alike (the same moment, words and way) as one row
with "×N"; the board's "⚠" counts these rows (issue #78).
The controller keeps the exit name in `exit` and passes `upstreamType` through to new incident records. Draw a cloud only for
a cloud exit. Older records without a type keep their literal text. A leading cloud in a name can belong to the operator.
A machine's GPU panel (`NodeGpuTelemetry`) is ONE panel for the machine, however many cards it has, and its figures are
the machine's: the busiest card's load, the cards' memory and power added up ("4.8 / 55.8 GB", the title names each card),
the history merged by time; a card the monitor did not read is "—", not 0. A machine with two cards used to show the
first card's figures under a title that named both (2026-10-17).
The panel also draws each card on its own (the owner, 2026-10-17: "the combined chart, like you did now, and a
chart for each of the cards"): on a machine of two cards or more, under the combined line of utilisation, memory and
power (not of token speed — a cell serves the tokens, not a card), `nodeTelemetryRowsHtml` lays a line per card, "GPU 0"
and "GPU 1" by the card's own number (the board's, the order of the machine's list is not the number), with its value
and its sparkline, always shown; the card's name is the line's hover. `NodeGpuTelemetry.cardSamples` gives the card's
samples (the monitor's rows by card number, else the history of its reports) and `cardCurrent` its figures now, a
reading that is missing staying missing, not 0; `drawNodeTelemetry` writes them under `data-node-metric-val` /
`-spark` keys `<machine>:<metric>:<card>`. The expanded chart of a metric (⤢) stays the combined one.
A machine's token speed (`NodeTokenTelemetry`, the "Token speed · prompt / gen" line of the same panel) is what the machine generates now. The scouts keep
the last request's rate while a cell is idle (the cell's line says `last` before it, cell-speed.js), so the figures are the rates of the running cells
that **answer a request** (`working()`, `CellSpeed`'s rule, the same as on the lines): a cell that only holds its last rate adds nothing (1.3.590; the
owner, 2026-10-18: "clean the sum and the graph too"). With no cell answering a request the figures are the held ones, summed over the running cells,
and `held()` is true when one of them is above 0: `last` stands before the figures (`tpsLastLabel`, its hint `tpsLastHelp` on hover, 1.3.589). A request
that has no speed yet is work and shows dashes — not a held figure of another cell. A cell that says no count (an older scout) cannot be called live
beside one that does, and with no count anywhere the figures are summed as they were. The graph and its sparkline are drawn from the history ring the
topology keeps for each cell (`tpsHistory`, `rust/crates/admin/src/fleet/remote_cells.rs`): a cell that says it answers no request records zeros, not the rates it holds
(`TokenRates`, one rule with `CellSpeed.count` — both run against the table `COUNTS` in `scripts/cell_speed_cases.py`), so the idle minutes lie on the
baseline and not on a plateau at the last speed. Samples recorded before 1.3.590 are gone with the restart of the controller (the ring is in memory).
The controller's own GPU/token/VRAM/power widget, its token series and the llama-clients panel went
with its cells in step 6.9. A token-speed point is `{tokens: {promptTokensPerSecond,
predictedTokensPerSecond}}` built from a cell's `tpsHistory` (`topologyPromptTps`/`topologyEvalTps`
read nothing else).

A client's recent requests stand on its own card (`drawClientActivity`; the owner, 2026-10-11 for
the strip under the clients, 2026-10-12 for its rows on the cards): every request the client made over
the monitor's window, the cloud's too — a machine's strip shows only what its cells served. Each
`canvas[data-consumer-activity]` gets its client's one row, without its name (the card's head has it),
drawn as the strip was: a mark per moment a request ran, on the dark ground (the owner, 2026-10-12: a
grey bar on the card's own ground said nothing). A row with no mark says so in words, with the
window's length (`idle`, "no requests in N min"); no sample yet — "no data". Either way, not an empty
row that would read as a quiet client. A
click opens the activity window whole, titled "Client activity", its rows `clientActivityLabels()`: the
clients of the entry as their cards stand (`ConsumerCards.of`: the operator's order, then by name),
then the older clients' routes in their cards' order. A strip of rows is drawn at its own height (`chartSize` with `minHeight`): with
the floor of 120 a two-row strip was drawn 120 high and squeezed into 43. Only the window sets
`_routeActivityDrawState` (`hover`): the strips drawn after it on every sample took it over, and the
window's tooltip named another chart's rows.

- Owns: `_routeActivityDrawState`, `CHART_EXPAND_CONFIGS`, `_chartExpandType`, hover-binding flags.
- Key exports: `drawMetricChart`, `drawTopologyGpuHistory` (the per-sample redraw of everything above), `drawTopologyTokenSpeedHistory`, `drawTopologyServerStats`, `nodeEndpointSet`, `nodeActivityFilter`, `miniSparklineSvg`, `systemSamples`, `drawClientActivity`, `clientActivityLabels`.

## model-meta.js

Model-name parsing (`parseModelName`), model/projector icons, per-server bench fetches, and the
Artificial-Analysis score queue (batched, self-pumping). Fetches `/api/proxy-daily-stats` into a module
cache that renderers read synchronously. `/api/model-pricing` is asked by no page since #787: the prices stood in the
window that added a step.

- Owns: `proxyDailyStats`, `aaScores`, `serverBenchCache`, the AA queue internals.
- Key exports: `parseModelName`, `repoOnlyWords`, `topologyModelIcon`, `fetchProxyDailyStats`, `fetchServerBenchIfNeeded`, `aaBadgeHtml`.

**HF page**

## money.js

`Money.dollars(amount)` — dollars as the board says them (1.3.585): whole from a hundred up, cents below, no ".00", none for a junk figure ($0, not
NaN), and an amount above zero that cents cannot show (under half a cent) is "<$0.01", not "$0". The provider's spend line (`spendCost`,
usage-stats.js: "⇄ 30 days via the caravan", its requests and tokens, "≈ $… at API prices") and the credit left (`CreditLeft.money`, credit-left.js) ask
it, so the two agree. The line used to round every spend to whole dollars and said "≈ $0" for $0.07 — held against the provider's Console, which says
cents (the owner, 2026-10-18). Pinned by `test_js_money.py`, with the wiring: neither caller keeps a copy of the rule.

- Owns: nothing mutable.
- Key exports: `Money`.

## river.js / river-prefs.js / river-background.js / river-dock.js / river-*.js

The brook behind the pages (1.3.527): a living stream seen from above, WebGL water with trout,
leaves and ripples, under every page. Every page loads `river.js`; it puts one switch in the
header, before the tour (before the language picker on a page without a tour), and the switch is
**off by default**: off loads nothing — no canvas, no WebGL, no sound, not even the brook's code.
The viewer's choice (on, the brightness, paused) is kept in localStorage by `river-prefs.js`, so the
brook is there, or not, on every page alike; a refused store reads as the defaults.

On, the switch brings in `river-background.js`: the stage (`river-core.js`) under everything the page
draws, a shade over it for the brightness, and the dock (`river-dock.js`: brighter / softer / darker,
pause, sound). The dock hangs under the switch and opens from a ▾ that joins the switch while the
brook runs; a dock fixed at the bottom of the window covered the end of the lists on /hf and
/routing and sat on /hf's own dock. While the brook runs `html.river-on` is set, and only then does
`river.css` make the page's ground give way and its panels let a little water through; text that
stands on the ground with no card under it gets a dark halo, and /hf's two columns get a pane
(the repository column only while it shows a repository). The pointer stays the page's: movement
ripples the water, and a press on open space (no control, no painted card under it) drops a fly.
Sound is synthesized (`river-sound.js`), a calm brook only, and off on every load: a browser starts
sound only from a click. The scene is `river-scene.js` over `river-world.js`, `river-water.js`
(WebGL, `river-gl.js`), `river-life.js`, `river-fish.js`, `river-frogs.js` and `river-art.js`.

Words come from the shared dictionary through `i18n-data.js` (`translate`), not `i18n.js`: `i18n.js`
imports form.js and with it half of the board. The switch reads that dictionary after the page is up, for
its own few words, on /hf too; the HF page's own text stays on `hf-text.js`.

The banks (1.3.536; the owner, 2026-10-13: "the fish and the striders go under the bank"): the bank is
drawn over the water's edge, so nothing alive may cross it. `Channel.inward` says how far a point must
move across the stream to stand a margin inside the edge; a fish keeps every point of its body — snout,
middle, tail — inside (`Swimmer.stayInWater`, `BANK_ROOM` 0.2 of its length) and a strider its legs'
reach (`Strider.BANK_ROOM`, 1.8 body lengths), and what carried them into the bank is lost. A scare — a
fast pointer over a trout, a minnow or a strider, or a double click — sends the animal along the stream
only (`Channel.away`: downstream or up, whichever lies away from the danger; level with it, downstream).
A double click makes a big ring and, 0.16 s later, a smaller one (`Echoes`); it threw drops into the air
before, and a trout's rise to a fly did until 1.3.546 (`Specks` is foam now). Pinned by `test_js_river.py`: the geometry,
a trout pressed at either bank, a fish turned away from a bank with its tail across the edge, the scares,
a strider, the rings.

The rocks (1.3.603; the owner, 2026-10-20: "the fish run away but stop against a rock, instead of going
round it as they come up to it"). A fish looks along the way it wants to go (`Swimmer.steer`): as far as
it would swim in `LOOK` (0.7 s), never less than `LOOK_LEAST` (half its length), and no further than the
place it goes to — a want made by `seek` or `Trout.meet` carries that place (`to`); a flight and a shoal's
sum of pulls lead nowhere in particular and carry none. A rock whose outline, grown by `ROCK_ROOM` (a
quarter of the fish's length) and by `TURN_LEAD` (0.08 s of its way: the room its turn needs), crosses that
line is gone round on a line that grazes the grown outline (`pastRock`): a rock ahead along the stream by
its side toward the middle of the stream (`Channel.middleSide`; the owner, the same day: "not the side
nearer the goal — a fish at the bank would go between the bank and the rock and get stuck"), a rock on the
middle line by the side the fish is on, a rock that lies more across the stream than along it by its end
nearer where the fish goes. The side, once taken, is kept while that rock is in the way, and the way turned
past it is looked along once more for another rock — never the same one: a way along a rock's outline
touches it, and seen again it was gone round afresh, the goal jumping half a turn frame after frame. A
place in the water about a rock (a lie, a hiding place, a fly drifting by the stone) is gone to straight,
and that rock is in the way only when the line passes the stone itself. Inside the room it passes a stone
with, a fish goes along the stone, and, come within `ROCK_ROOM` of the stone itself, out of the room too,
the more the nearer: straight along, the current set the nose of a fish that had come close a little into
the stone, and the brakes held it there. A fish never swims at a stone
faster than it could stop short of its margin (`ROCK_TOUCH`, 0.12 of its length) in `STOP` (0.4 s): a fish
brakes with its fins; it comes up to the stone itself only when where it goes is at the stone, so that a
fly drifting by a stone can still be taken. No point of its body — snout, middle, tail — comes within the
margin, and the way into the stone is lost (`stayInWater`, as at a bank). A startled trout turns at once,
from rest too (the flight's own `agility`); turning as slowly as it swims about, it stood at the rock it
holds behind while its way round was still ahead of it. Until 1.3.603 a rock only pushed a fish straight
away from its centre within 0.9 of its length: head on that push braked the fish and steered it nowhere,
and it kept the snout off the stone but not the body. Pinned by `test_js_river.py`: on which side the
middle of the stream lies, how far a trout looks for its speed, the middle side of a rock ahead and the
nearer end of one beside, the side kept, a rock beyond the place, a way along a rock that keeps its side
whichever was taken, the way out close to a stone, which wants carry a place, the brakes, the whole body
off a stone, and 45 trout
startled behind the rocks of 18 streams (none touches a rock in its flight; with no look ahead and no
brakes all 45 run into their rock).

The chase and the drop (the owner, 2026-10-14: "the fish eats the moth while its mouth is still far from it", "remove the
splashes", "let the sound be like a drop falling into water"; 2026-10-19: "return the behaviour to the very first version: the
movements, the time the chase of the moth begins, all the behaviour"; and the same day, after 1.3.597: "again the fish can take
the moth very far from the mouth, and as soon as it appears they swim after it; they used to think longer before they started to
swim"). Since 1.3.597 a fish behaves as it did in the first version of the brook (1.3.528, 2026-10-13): the tail, the
bend and the fins (`Swimmer.animate`), the one law of turning, the layout of the brook's stream. Two things of the first version are
not back, because the owner took them for faults, twice. A trout **takes a fly at its mouth**: when the fly's centre comes within
`Trout.GAPE` (0.08 of its length) of the tip of its snout (`Trout.mouth()`: the nose the outline draws, `TroutShape.NOSE`, ahead of the spine's first point),
somewhere along the way the tip went in the step, so that a slow frame cannot carry the mouth over a fly unseen (`Trout.takes`,
`M.segmentGap`); the first version took it 0.42 of the length from the head's first point, 0.39 from the nose. To get the mouth there
the chase meets the fly where it will be (`Trout.meet`: the fish feels 0.35 of the current and the fly all of it), slows with the
distance (`Trout.EASE`) and turns sharper than the other states (the chase's own `agility`, against `Swimmer.AGILITY`); measured on the real
fish, a fly that drifts down to a trout is taken every time at 0.07 of its length from the snout's tip (95th percentile 0.08), a fly thrown beside it
in 96 of 100 chases. And a trout **thinks a fly over** before it moves: it goes from `hold` to `notice` the step it sees one, makes the fly its own, keeps
its lie as in `hold` with its eyes on the fly (`Trout.look`) for a time drawn between `Trout.THINK.least` and `.most` (0.8 and 1.8 s, a different one
for each fly), and only then chases; a fly that is gone by then, or that another fish has made its own, is let go. The drawing comes from a stream of the trout's
own (`thinkRng`), so the brook's stream keeps the order the first version drew it in (a trout takes 180 numbers from it, as it did with its 55 dots,
`Trout.DOT_DRAWS`; a shoal of twelve takes 109, a minnow's pattern coming from a stream of its own), and every seed lays each trout where it was and
sets when it goes roaming. From sight to the take a trout needs about 2.7 s, where the first version needed 0.9 s. Kept from 1.3.546, because they are the world's habits and not the fish's:
the banks and the scares along the stream (above), a take that leaves a ring at the fly and no spray, and the sounds of a fly landing, a trout's take and a
hand's plop, one voice, `SoundKit.plink`: a sine whose pitch climbs 1.8 times as it dies away, a small drop high and short, a big one low and long
(there is no noise burst left in the kit). Pinned by `test_js_river.py`: where the mouth is, what it takes and what it passes, the chase on the real fish
(40 flies of each kind, on a fast frame and on a slow one), the sharper turns of the chase and of the flight only, the thinking (when it starts, how long, in a stream of its own, a fly
that goes, the eyes), the layout of the stream, a take without spray, the voice of each sound.

The silver minnow (1.3.593; the owner, 2026-10-18: of three mockups of the shoal, drawn without the water from the old code, he chose the
third). The old minnow was a beige oval with a dark one inside it, a dark wedge for a tail and no eyes. What it does stays in `river-fish.js`
(`Minnow`, `MinnowShoal`; the first version's again since 1.3.597); how it looks is `river-minnow.js`: `MinnowShape` (a half width through twelve keys, eight segments, a blunt head and
one steady taper into a thin stalk) and `MinnowArt` (nested outlines from the duller side to the dark back; blotches along each side and flecks on
the back, which the fish is made with; a forked tail that grows out of the stalk at the stalk's width; two small fins; two eyes; the shade). The
shade is read from `BROOK.sun`: the flank away from the sun darkens. Nothing shines (the owner, 2026-10-19: "remove the shine, they should be darker,
these are river fish, they should blend with the bed"): the palette is of the bed's own tones and the eye has a faint catchlight and no more.
A node of a fish's spine points half way between its two segments (`Swimmer.smooth`, `M.meanAngle`). `SoftShape` (an ellipse with a soft edge, its gradient built once for each table of stops) and
`FinFan` (a fan of rays) in `river-art.js` are what the eyes and the fins are made of. A drawing leaves the canvas as it found it. Cost: 61
canvas calls a minnow against 15, about 0.5 ms a frame for a shoal of 10 to 14 (measured on the mockup), no textures. Pinned by
`test_js_river_minnow.py`: only what can break unseen; how it looks is the owner's eye.

The living trout (1.3.595; the owner, 2026-10-18: of four mockups of the trout, drawn without the water, he chose the third and the fourth together,
"the motion from the third, the light and the volume from the fourth", and then "yes, it suits, do it"). The old trout was a flat stick: an olive body
with three darker bands, 55 round dots, two blades for fins, a wedge for a tail and a black dot for an eye. What the trout does (hold, chase, return, flee)
stays in `river-fish.js` (`Trout`, `TROUT_STATES`). How its body moves is the first version's, since 1.3.597 (the owner, 2026-10-19: "return the movements from the
very first version"; the third mockup's motion, with a table of beats, a flick of the tail and a slow sway, was in its place from 1.3.595): `Swimmer.animate` and
`Swimmer.angleAt`, the same for a minnow. The tail goes round 1.4 times a second at rest and 1.3 more for every length a second, its reach is 0.08 at rest and grows with the
speed and the turn, a turn bends the body and the fins row. `Trout.animate` adds only what the drawing reads: `eff`, how hard it swims (0 at rest, 1 at 1.4 lengths a second),
the swing and the spread of the tail as the first version's tail had them, the gills breathing, and the eyes, which look at the fly while the trout thinks it over and at the one it chases when it is near. How it looks is `river-trout.js`:
`TroutShape` (a half width through sixteen keys, sixteen segments, a rounded snout of 0.050 of the length across at its tip — 1.3.595 had 0.034, the first version 0.0527; the owner, 2026-10-19: "not such a sharp
snout, rounder, like the first version's" — one steady taper into a thin stalk of 0.019 of the length, the nose), `TroutSkin` (the
skin painted once for each trout on a canvas of 400 x 80 px, in the skin's own units: three noises and a grain, black spots with pale halos, red spots with
a blue ring, flecks, the lateral line, a hint of scales), `TroutLight` (the grey map of each of 69 strips of the body from the brook's sun, `overlay` for the
light, nothing composited with `screen`, no sparks, no specular map, the lightest grey 0.7; a map is made once for every 4 degrees of a strip's
direction and shared) and `TroutArt` (tail, fins as fans of rays, the
body with its skin and light, the head with an eye that looks at the fly, the dorsal and the adipose fin). The sun is `BROOK.sun`, nothing of its own. The
skin and the maps need a page for their canvases (`TroutSkin.canvasOf`, `TroutLight.canvasOf`; a test names its own). `TopFishPainter` grows its buffer to
the points a body has (a typed array drops what is written past its end without a word). Cost: about 100 canvas calls and 0.2 ms a trout (measured on the
mockup). Pinned by `test_js_river_trout.py`: only what can break unseen; how it looks is the owner's eye.

The frogs (1.3.605; the owner, 2026-10-21, of the mockups of the frogs of Adjara: "Д, all of them, a few of each", "the big ones twice
smaller, all of them no bigger than the middle of the big ones", "the plop quiet", "tadpoles, yes"). Who lives by the brook is
`FrogPond.CAST` in `river-frogs.js`: two marsh frogs (Pelophylax ridibundus) on stones that stand out of the water and one afloat in slow
water by a bank, a long-legged brown frog (Rana macrocnemis) on the bank at the water's edge, two eastern tree frogs (Hyla orientalis) on
fern fronds, two Caucasian parsley frogs (Pelodytes caucasicus) in the shallows, and five tadpoles in slow water by a bank
(`TadpoleSchool`). No frog and no tadpole is longer than `FrogKinds.LARGEST`, 0.026 of the short side, half the mockup's marsh frog; a
phone's narrow brook has room for fewer. A place is never under a fern frond or the alder branch (`FrogPond.covered`): the mockup put a
frog and the tadpoles out of sight there. A frog sits most of the time, breathing and now and then blinking or turning a little. A fly in
reach in front of it (`FrogPond.REACH`, 1.45 of its length from its middle) is taken with the tongue, even one a trout is rising to (the
trout lets a fly that is gone go); one further off or to the side is turned to. A hand moving fast within 3.5 of its lengths, or a hand's
plop within 0.4 of the short side, sends it into the water: a crouch, a jump (further, up to `FrogPond.FAR` times, when its stone is too
big to clear), one ring and one quiet drop (`FrogPond.PLOP`: lower and longer than a trout's take, higher and shorter than a hand's plop,
quieter than anything else on the water), the minnows near it scatter, kicks under the water, up again with only its eyes out, and back
to its own place; a tree frog jumps to another frond in reach instead (clumps stand 0.6 of the short side apart, too far for a jump). A
floater carried 2.5 of its lengths off its place swims back (the mockup's went 352 px down the stream in 45 s). In the brook's layers:
the frogs on stones and on the bank, a floater's head and a wader's body are drawn before the ferns, the tree frogs after them
(`drawTop` 'low' and 'high'); a floater's body and a wader's legs go under the surface, tinted by the water; every frog's shadow goes into
the shade layer, so it shows where the sun falls. How a frog looks is `river-frog.js`: `FrogKinds` (outline, eyes, limbs and skin of each
kind), `FrogPose` (the angles of the joints: sitting, crouching, in the air, landing, the three phases of a stroke, afloat), `FrogShape`,
`FrogLimbs`, `FrogInk` (every table of stops of a kind, made once), `FrogLight` (the brook's sun as a grey map laid with `overlay`, the
lightest grey 0.62, made once for every 4 degrees), `FrogSkin` (painted once a frog, 154 x 102 px, in body units, with every mark that
stays put; `FrogSkin.canvasOf` as the trout's) and `FrogArt`; `TadpoleArt`. Nothing shines: a catchlight in the eye fainter than the
trout's is all. A frog at rest (sitting, or afloat and still) is laid on the brook as a picture of its own (`FrogStill`, a `Sprite` as the
leaves are; one for what is above the water and one for what is under it), painted once and again only when the sun falls across it
another way (every 4 degrees of a turn); a frog that blinks, puts its tongue out or moves is drawn live, and the shadow of one at rest is
its picture's silhouette. Drawn stroke by stroke (about 150 canvas calls a frog) the frogs cost the brook 2.6 ms a frame against its 10.4,
the cost spread over the limbs, the body and the eyes alike; as pictures 0.5 ms (measured on the brook, 2026-10-21). The frogs draw from a
stream of their own (`BROOK.layoutSeed + 21`) and are made last in `BrookLife.populate`, so every seed lays the rest of the brook out as
before. Pinned by `test_js_river_frogs.py`: only what can break unseen; how they look is the owner's eye.

- Owns: the switch (`RiverSwitch`), the brook while it runs (`RiverBackground`), its dock
  (`RiverDock`), the stored choice.
- Key exports: `RiverSwitch`, `RiverPrefs`, `RIVER_LEVELS`, `RiverBackground`, `RiverDock`, `Stage`,
  `BrookScene`.
- Pinned by `scripts/test_js_river.py`, `scripts/test_js_river_minnow.py`, `scripts/test_js_river_trout.py` and
  `scripts/test_js_river_frogs.py`.

## Model nominations on /benchmarks (#777)

`nominations-page.js` reads `/api/nominations` and keeps the current filter, the opened row, which of its two parts is open, the opened task and the focus.
While any source reports `loading` or a check runs, the page retries every 2.5 seconds even after an unsuccessful request,
every 15 seconds while judges are at work (#779), and every 30 seconds while a check is still to come (#778).
It also reads itself once at the time the controller asks again for a model nobody knows yet (`unidentified.again`, #783).
While a source has the error `read_failed`, the page reads itself ten minutes and a second after it first heard of that failure:
the controller leaves such a source alone for ten minutes. Each source has a time of its own. A reading for another reason does not put it off.
The page has one timer, `later()`, set for whichever comes first. A hidden tab has none, and reads at once when it is looked at again.
All but the first wait while a window stands over the page, and none of them draws where nothing has changed.

**An opened row (#784).** The head of a row holds two buttons and is none itself. `data-do="open"` has the name of the category and lies over the whole head
(its `::after`). The number of the tasks (`data-do="tasks"`) lies over that one. A press on the row opens «Results by participant», or «Tasks» where nobody was
tested. The number opens «Tasks» in a shut row and in an open one, and shuts nothing. A row without tasks has no parts. The state is `NominationsPage.part`,
and `unfold` sets it. The window opens a row by the same rule: a hidden category that is shown again, and one that was just made, which opens on its tasks.
Such a row comes on the screen and gets the keyboard (`NominationWindow.arrive`).

| Place in the row | What stands there |
|---|---|
| Over the two buttons | The meaning, the threshold, the judges' panel, and the last change when it was of the category itself |
| «Results by participant» | The table, whom nobody has asked, the outside sites, and the last change of marks, scores or answers |
| «Tasks» | The list, the removed ones, «Ask an agent…» and «+ Task», and the last change of the tasks |

The last change is said in one line (`NominationRows.history`). Results of one participant have its name («{name} · tasks 4»). Those of several say how many there
were of them and of the tasks («participants 8 · tasks 1»), and an entry from before the caravan counted them the number of its marks alone («8 in all»): that is
neither of the two (`whose`, #779). An undo stands where the change it took back stood and names that change with its own numbers: «Results
undone · {name} · tasks 4», and after «Restore» «Results restored · …». `undone` finds the change by the chain of undos. The caravan keeps the last 200 changes, so an
older one is «Earlier change undone». A new kind of change needs its own words in `kinds`.

The overall row lists every category's tasks under its name, numbered in each (`NominationList.all`): the tasks the controller counts its scores by, those of a
hidden category and of one for judges too. Nothing is added or taken off there: a task goes in its own category, where the list of the removed is.

What is pressed stays in its place on the screen, whatever shuts above it: `paint` measures the pressed line before and after and scrolls by the difference.
After a press on the number of the tasks `reveal` brings the beginning of their list: where it has no room, the head of the row goes up to the bar of the site. The row
the window has opened is brought in the same way, and one that is seen with its beginning stays where it is.

The list of the tasks has the new ones first, and while a task is open it stands still (`stood` in `NominationList`, beside `live`): each task keeps the place and the
number it had when that one was opened. A check would send every task to the end of the list with its first answer otherwise. One that an agent adds meanwhile is the last,
and one that is taken off leaves the rest in their order. The usual order is back once the task is shut or taken off, the row is shut, or another row, part or view is
opened. The overall row keeps the order within each category.

A page that draws itself holds what a person has opened and sees (`held`): the open task, or the participant whose answer is open, for one participant goes over another
while a check runs. Where nothing is open, or it is off the screen or no more on the page, the head of the opened row stands, else the first row on the screen. A browser
scrolls by whole points, so `place` remembers where the line is to stand: without that the page would creep with each reading. Nothing can be scrolled above the top of the
page: what has gone from there, as the strip of a check does, is left blank until the page is scrolled. A press takes nothing from the blank and adds nothing to it, or the
pressed line would go from under the hand; while it is there the first row on the screen stands too, with nothing open.

**The emoji of a nomination (#792).** `nomination-emoji.js` draws the emoji before the name of a row, the overall one too, and the choice a press on it opens. It is a
button over the head of the row, as the number of the tasks is, so a press on it opens no row. A nomination without an emoji has a «+» there. A viewer has
no button, and nothing where there is no emoji.

| What is in the choice | What it does |
|---|---|
| The ready ones (`READY`), eight in a row | A press gives that one. One that another nomination has is pale, and its hint and a press on it say whose it is: «Taken: Code» |
| The field «Your own» | Takes what a keyboard types, by Enter or as the field is left. What one emoji is and whose it is the controller alone decides, and its refusal is said in the choice |
| «Remove» | Leaves the nomination without one |

The choice is a popover of the page and not a part of the row: the page may draw itself while somebody chooses, and `painted` then takes the new button and says anew who has
what. It opens under its button, or over it where it has no room below, and stays on that side. The arrows go over the ready ones, Tab leads to the field, Escape shuts the
choice and gives the keyboard back to the button. Each choice is saved by itself (`NominationEdit`), so there is nothing to apply.

`nomination-mark.js` (`NominationMark`) draws an emoji and a place in one way for this page and for the builds of a machine: an emoji by our tasks is in its colours, one by the
numbers of a site is grey, and a place is a digit on gold, silver or bronze. In «Results by participant» the digits 1–3 stand before the names, as
`place` of the score says (`Places` of the controller, [backend-admin.md](backend-admin.md)). It is the place among all: under «Regular» and «With loop» the first one shown
may be the third. The names of the others begin where theirs do. The numbers of an outside site stand without digits.

`nomination-list.js` filters the ranked participants and keeps one external score per model: the controller says which and in what order (`order` of a source), and the page counts no place.
`nomination-rows.js` shows solved tasks out of those asked. The threshold and strip cover all scored tasks.
Where judges check, the judges' mean stands in the place of that fraction, under the name of the best one and in the column «Solved»: «8.7 points», with both numbers in its
hint (`NominationWords.result`, #779). The rows are in the order of the controller: by the solved, by the mean as it is read, by the time. «And N more» counts those that are
equal to the best one in the first two. The overall row and a category with correct answers have no mean and show the fraction.
«Regular vs loop» has the points of both as the rows have. The word beside the name says what the loop changed: by the tasks solved («loop +1»), and where the two have
solved as many by the points over the tasks both were scored in («loop +2.2 points», `NominationRows.delta`). A model with no mark yet has words in the place of the figure:
«not tested yet» or «waiting for judges». The pair is one grid: its two strips start and end together.
A narrow collapsed row shows the fraction solved. The expanded strip wraps. Each external score has its own
source, date and scale.

`nomination-unidentified.js` says why a model has no outside score yet (#783). Under the site's name and date stand the number of models nobody
has identified and the time of the next question, or that their pages on Hugging Face are being read. A page that is not there, or is closed, is told
apart from a silent site and has no time beside it (`no_page`, #787). «Which models» opens the names, those of the two sorts each under its sentence. A collapsed row
says «scores still being read» in place of «no data yet» where the site's table is here and only the models are not known. Of a model without a page nothing is awaited.

`nomination-window.js` keeps the administrator's dialog and input in the document during refresh.
`nomination-edit.js` remembers accepted changes so a retry sends only the unsaved part. A conflict refreshes
the page and waits for the user to retry. `nomination-people.js` manages launch variants.
`nomination-brief.js` asks the server for instructions and enables copying only the latest response.

A task says «too easy» where everybody who was asked has solved it, and they are five at least and half of the participants at least, the hidden ones aside
(`NominationList.isEasy`, #784). What the strong models alone were asked tells nothing yet. `nomination-brief.js` offers to replace those very tasks, and nothing where there are none.

Tests live in `scripts/test_js_nominations.py`, `scripts/test_js_nomination_emoji.py`, `scripts/test_js_nomination_parts.py`, `scripts/test_js_nomination_means.py`, `scripts/test_js_nomination_check.py`, `scripts/test_js_nomination_unidentified.py`, `scripts/test_js_nomination_password.py`,
and in a browser in `scripts/test_js_nominations_chrome.py`, `scripts/test_js_nomination_emoji_chrome.py`, `scripts/test_js_nomination_parts_chrome.py`, `scripts/test_js_nomination_check_chrome.py` and
`scripts/test_js_nomination_unidentified_chrome.py`.

**A check of the models (#778, #784).** `nomination-check.js` has the bar of the check, the buttons that start one and the window they open. Whom a check may ask and how
long that takes is the controller's word (`Plan::time`, [backend-admin.md](backend-admin.md)): the bar shows `check.left`, the line of the nightly switch `check.due`, and
the window adds up `startSeconds` and `seconds` of the offers it has chosen.

| State | The bar |
|---|---|
| `scheduled` | «Check scheduled for 02:00: 2 participants, about 50 min» and «Stop». Nobody is asked yet, so there is no task and no strip |
| `running` | The model, the category, «task 3 of 11», «14 of 60 in all», «about 35 min left», the strip and «Stop». The last seconds are «less than a minute». While the check waits for the card no time is said. After an update of the caravan the bar says «The caravan was updated. The check will go on in a moment.» until the machines report (`resuming`, #790) |
| `stopping` | «Stopping…» and the strip |
| `done`, `stopped` | None. Where a task was passed over, a text was not kept or an error is told, the bar stays until the next check and names the reasons |
| `restarted`, `failed` | It stays until the next check and says what happened |

A viewer sees the bar and none of the buttons. A stop names the current run, so a page that is old cannot interrupt the next one. The switch controls the nightly checks.

Each button opens the window with what it stands beside already chosen (`choice`):

| Button | Where it stands | What is chosen |
|---|---|---|
| `check` | The toolbar | Every category with a task the caravan can give, and nobody of the models |
| `check` with a task | An opened task | That task alone, and nobody of the models |
| `checkCategory` | An opened row, beside «⋯» | That category. In the overall row, every one |
| `checkPerson` | A name under «Not tested yet» | That model and the category of the row |
| `checkAgain` | Beside the number of the outdated | The outdated, and every category |

The choice is an object of ids. It is taken when the button is pressed, before the password of the answers is asked for: the page may be drawn anew by then. A refusal
because the page is old (409) draws the window anew by the same object. While a check goes none of these buttons is on the page. A model that cannot be asked is a name with the
reason in its hint. In the window whoever is chosen as it opens comes first, for the list is a few rows high on a phone. Then come the models nobody asked, the outdated,
the rest, and those that cannot be asked. The order is made once, and a press moves no row. The page that reads itself keeps the window and its choice.

**The models' answers (#778).** `nomination-answers.js` puts «Show the answer…» under a mark and «Show the answers…» under a task, where a text is kept. An open
text leaves the page with the password that opened it, and with any change of the book. The page is drawn by the clock before it is read again, so a text
goes in its time with no network too. The page is of the account it was loaded for: `NominationsPage.own()` asks for the name before the remembered password is
used and when the tab is looked at again, and loads the page anew under another one. `nomination-password.js` holds the four windows: make a
password up, type it, change it, forget it. Two of its functions are for the rest of the page:

- `await page.answers.password.ready()` before a check begins. True: there is a password, or the person has just made one up. False: they shut the window,
  or the file of the answers does not read.
- `await page.answers.password.open(run, sentence)` where a password is needed. `run(password)` asks the controller, and the window stays until that
  takes the password. `sentence` is the key of the words that say what it opens. `null`: the window was shut, or the page is being loaded anew.

A window whose request is on its way stands until the answer comes (#794): nothing else on the page would tell it. Esc does nothing meanwhile, and a window
the browser shut by itself opens again (`NominationPassword.closed`).

`password-memory.js` remembers the password for 15 minutes by the clock, for a timer stands still while the computer sleeps. The password is in that object
alone, and «Log out» in the header takes it away with every open answer. The field asks for a one-time code (`autocomplete="one-time-code"`): Chrome offers to save what is typed into any other password field, `off` or not.

**The judges (#779).** A nomination says how its answers are checked: with the correct answer, or by judges. The form asks for the first or for
«What is worth a 10» (`NominationWindow.checks`, `key`). An answer that waits for judges is neither solved nor failed: it stands in no list of
results, and its mark is `pending`.

| File | What it does |
|---|---|
| `nomination-judges.js` | What the page says of a nomination's judges: how many answers wait, how far each judge is, what each gave once the names are open. It decides which press the owner is offered next |
| `nomination-jury.js` | The window «Choose judges…»: names, the owner's own seat, then a text with a key for each agent. A text is shown once, so the window asks before it goes with one that was not copied |
| `nomination-seat.js` | The owner's own scores: one answer at a time, from 0 to 10 |
| `nomination-verdicts.js` | The names after the round: the mean of each answer, every judge's score and reason, and the answers spoiled on purpose. The answers stand as the rows over them do: by the mean as it is read, then by the time. Such an answer is named by what was done to it (`what`), or by a number where whoever wrote it did not say. Where the models have answered again meanwhile and no score has come to any answer, it says that |

A mean is rounded to one figure after the comma by `NominationJudges.shown`. The controller rounds the means of the rows by the same rule, and `contract/judges_mean.json`
holds the two together.

Before «Revoke the keys» and «Finish without the rest» the window reads the page once more and asks by what it says then (`NominationWindow.over`, `sure`). The first
question says how many judges are done, for their scores go with the keys. The second names every judge who is not, with the number of its scores that go. Where no score
goes there is nothing to ask. Either request carries how many judges were done when the owner was asked. A refusal brings the new number, and the question is asked again.
It carries the end of the round as well (`until`, #787). Where that round is over by now, whoever ended it, the window says so and asks nothing more: its keys are dead, or another
round has been given in another window (`NominationWindow.ended`). A question may stand open for hours, so the window looks at the round once more after the owner has agreed (`agreed`).

A key is told once, so a window with a text nobody copied does not go by itself (`NominationJury.holds`). Chrome shuts a dialog at the second Esc in a
row without asking the page, so the key itself is caught (`keydown`). Reading the page anew asks first (`beforeunload`).

Until the names are open the texts of a round are closed whatever the mark. The controller names their tasks (`judging.closed`), and the words «Locked until
the judges are done» stand in the place of the button and of a text that was open, for every participant alike (`NominationAnswers.shut`). An undo may wait for
judges too. The refusal brings the ID of the nomination that is judged, and the window says it by its title in the reader's language (`NominationWindow.attempt`).

The controller sends no score and no name before the round is over, so the page has nothing to hide. `NominationPassword.open` asks for the password
in every window that needs it. What the windows hold leaves the page with them (`NominationWindow.part`). The four windows are parts of one dialog:
`NominationWindow.turn` puts one in the place of another. So is the window of the check (`NominationCheck.show`). A window whose request is still on its way holds no text yet, and a second Esc shuts it. The keys of a
round are told in that answer alone, so the texts come all the same (`NominationJury.deal`); a score is kept, and no window comes back for it (`NominationSeat.press`).
The window takes no press while a request of its own is on its way. The texts do not wait for the page under them to read itself, so «Copy» is heard at once.
The owner's own seat waits for it: it stands on what the page reads.
The test in a browser is `scripts/test_js_nomination_judges_chrome.py`.

## hf-page.js / hf-dialog.js / hf-catalog.js / hf-stars.js / hf-copies.js / hf-bench.js / hf-repo-view.js / hf-disk-cell.js / hf-rows.js / hf-standing.js / hf-deletion.js / hf-fetch-new.js / hf-downloads.js / hf-comments.js / hf-paint.js / hf-text.js / hf-format.js / hf-tour.js

The HuggingFace browser at `/hf`, as classes. Two columns and a dock: on the left the search, its
filters, the HF token and the list with two tabs (results, ★ favorites); on the right the
repository, and the list gives way to its files down to 360 px; along the bottom the selection plan and the downloads. The header is the shared one.

- **hf-page.js** — the entry (`HfPage.boot` on `DOMContentLoaded`). Clicks are delegated to containers that never change; `paint()` rewrites a container
  only when its markup changed and puts focus back; the list is not redrawn while a pointer is
  held over it (a row replaced between mousedown and mouseup swallowed the click); a comment box
  being typed in is not rewritten — `paint()` hands the container to `HfPaint` to draw around it,
  and when the new markup has no place for the box (its row left) the container waits until the box
  is let go. One reading of `/api/model-notes` gives the list its marks and the boxes their comments;
  it is read again when the page comes back into view (they are written at /models too, most likely in
  another tab), and when a repository is opened after a reading that failed. A repository's
  file list and on-disk check are one request pair however many callers ask. Loads the token,
  the favorites and the jobs at start and marks the page ready with how many got nothing. A search
  Hugging Face answered only in part (`partial` of `/api/hf/search`, issue #745) keeps what was found
  and says over it that the list is not whole, and why. The hint of the search box is read whole with
  the column at its narrowest, 360 px, in every language: `scripts/test_js_hf_page_chrome.py` measures it.
  A row of the list (`rowHtml`) is drawn before its files and its benchmarks come, and neither moves it (issue #727): the first
  line is the name, its format and the icons; the second one the facts (downloads, likes, size, age), whole at any width, what of
  the model lies here, and the scores in the room that is left — a score is there whole or not at all, the bar gives up its length
  first; the owner's 👍/👎 and the marks of engine IDs stand on a third line, which a model without them does not have. The same
  test measures the row at 360, 400 and 452 px.
  An address `?repo=<id>&file=<name>&pick=<quant>` (the quant step's «download», issue #268) opens the repository and ticks the file it names by any
  of its parts; with no `file`, or one the repository does not hold, every file of the quant, as before (issue #772: two models of one quant were both
  ticked). The folded group a ticked row lies in is opened: the row was ticked out of sight, a number in the dock and nothing else.
  The bar is worded from the page's own table by the keys the bar itself names, its texts and its icons' hovers alike (issue #106, #772):
  `check_i18n_calls.py` holds each of them to the shared dictionary, so a word the bar gains cannot stay in English here.
- **hf-dialog.js** — `HfDialog`, the page's own question: a title, the sentences under it (`lines`), and paths, which scroll where they are many, so
  the buttons stay on the screen. A dangerous one opens with the keyboard on «Cancel»: Enter pressed by habit deletes nothing. A `notice` has one button.
  Tab goes round in it, a held key answers it once, and the answer gives the keyboard back: `HfDialogKeys`, the shared keyboard of question-keys.js (#787).
- **hf-catalog.js** — `HfCheckpoint` (one folder a repository downloads whole, issue #441: a row of the answer's
  `table` — a package's table of models that lists the repository, #437, the folder its runner reads — or the safetensors
  checkpoint; what the row and the question before its download call it, its format or the word of its runner's field, and
  which row a button names, by its kind and its folder; the keys of before, `ctranslate2` and `translate`, are not read),
  `HfRepoFacts` (one repository: size read off the name as a whole token,
  capabilities, format, date, what is on disk: GGUF files and checkpoint folders, what a box on the card can tick — `pickable`, the
  files the caravan reads and the weights of a format it does not read, issue #483) and `HfCatalog` (results, server-kept favorites,
  filters, faceted chip counts, a stable sort by downloads/likes/size/date/AA/Open LLM). A filter
  that cannot tell yet does not count as a match, and the list says how many it hid. No DOM.
- **hf-bench.js** — `HfBench`: benchmarks per repository (one request each, a background queue a
  newer queue replaces), the frontier list, and the AA Intelligence score drawn on the frontier's
  scale — ticks in the list rows, the model between its two neighbours in the repository header,
  the full panel with group names and descriptions in the page's language.
- **hf-repo-view.js** — `HfQuant` (rank, bits, the average bits the one rank table holds, the quality band a quant
  earns by those average bits (`band`, `isLow` asking it — issue #274, guarded by `scripts/check_quant_band.py`),
  the quant in a file name — the pattern is built from the dictionary's
  two lists, `quants` and `prefixes`, whose word-for-word mirrors stand here and `scripts/check_quant_rule.py` holds equal to the file;
  the `-00003-of-00006` tail of a split model's parts is cut off first, as `rust/crates/admin/src/models/hf/quant.rs` cuts it for the files of the listing; both are run
  against the one table `contract/hf_quant.json`, issue #217: a UD- variant keeps its prefix and is a label of its own) and
  `HfRepoView`: the head (name, ☆, Verify, and under them the owner's comment on the model, drawn by the `HfComments`
  it is given), quants grouped by bit depth, a group folded only when EVERY quant on it loses too much (issue #274:
  the fold used to ask a bit-depth number of its own, so a whole shelf went away while a 3.8-bit first choice stood on it),
  a row for each file of a quant (`HfRows`, below), a split file as one row (until 1.3.565 only
  `BF16` and the `IQ…` quants were: every part of a `Q8_0` or `Q4_K_M` model read its own tail as its quant, so each part
  was a row of its own on the page and, as a quant names the folder a file lands in, a folder of its own on the disk),
  companions — every file the server's one rule (`ModelListing::gguf_kind`) does not call a model, which the page lists by
  what it is and never as a quant: every mmproj, the MTP nearest the chosen quant, a model's vocabulary, its tokenizer, its
  vocoder, each in a grey badge of its own word (#169: the page kept its own list of three kinds while the library kept its own rule,
  and the two had drifted — LFM2.5-Audio's tokenizer, hidden in the library since #146, stood here as a second Q8_0 to download),
  our copy against Hugging Face
  (✓ same / ⇪ another build / ? cannot tell, sha256 when verified), the folders it downloads whole — a row of a package's
  table of models for each folder a table gives the repository (its format's badge only where the answer names one, the two
  Qwen4 builds as two rows, the button naming its folder) and the safetensors checkpoint —,
  the weights of a format the caravan does not read (issue #483: the server's `otherWeights` — in a repository with no checkpoint, a
  name ending in a framework's format, `.onnx`, `.bin`, `.pt` …, or in one of the caravan's behind a tail, unsloth's `.gguf_file`
  Engram tables; they lay in the folded grey card beside the licence, with no box to tick) as an open section, a box on each, under
  it where they land — `<model>/<author>/default/`, the folder the download names — and that the caravan neither lists nor starts
  them; it has no column of what we have, since the page does not look for them on the disk and an empty column would read as "not
  here"; no weights, no section —
  the model tree and the other files. What we have of a file is shown for this disk (✓ ⇪ ?, 🗑,
  Verify) and for every library holding a copy (📚 with the same comparison, a violet row when only a
  library has it) — from `libraryFiles` of `/api/hf/local-check`. Beside the local count on the repository
  list row, 🖥 names the machines that reported shelf copies in `localFiles[].alsoOn`, with the shelf
  paths and sizes in the tooltip. Two parts of the same cached quant share one entry in that tooltip.
  A checkpoint folder on this disk
  (`checkpointFolders`) gives a repository with no GGUF file the Verify button too, and the answer
  for it is one line per copy under the checkpoint row — counts of what matched by hash, differs, is
  missing, has the wrong size, or was held by size only because the hub gave no hash (a gated
  repository hides it: that copy is "?", not "✓"); the file names are in its tooltip, not on the page.
  A file we already have is not ticked again (1.3.594; the owner, 2026-10-18: "do not let the box be ticked on files that are already
  downloaded here, so as not to download them twice"). `HfRepoView.haveIt` says where we have a file — "disk", "library" or none —
  from the same comparison as the column beside the box: a copy that is the build HF has now (✓) or cannot be compared (?) is ours,
  one that differs by size, by day or by a verify (⇪) is not, so a newer build can still be downloaded over it after the page's question.
  The box on a file we have is `disabled`, empty, and says why on hover (`onDiskNoPick`, `inLibraryNoPick`); a row of parts keeps
  its box open while a part is missing or another build, and the box takes only those parts (`rowOpen`, `rowOn`); a quant we have
  whole is never "chosen", so it marks no companions. The page keeps the selection to the same rule at every repaint of the
  repository on show (`pruneSelection`, `HfDownloads.unpickWhere`): a file that landed since it was ticked, or that a verify found the
  same, leaves it. Files in a running job are not covered: the job's files are out of the selection, the box on them is not shut.
- **hf-rows.js** — `HfRows`: the model files of a repository as rows, one for a file and not one for a quant (issue #772). A quant says how the weights
  are packed, not which model they are: a repository with a 26B and a 31B, each a `Q4_K_M`, had one row for both, one box ticked the two, and one of
  them on the disk made the row say "matches". Which paths are the parts of one file `QuantFile.place` says, the rule of a machine's quant step. Where a
  quant has more rows than one, each says under the quant what tells it apart (`twin`): the words the names differ by (`QuantFile.apart`), and
  the folder where two names are one. `asked` is which rows an address asks for.
- **hf-copies.js** — `HfCopies`: which of our copies is which file of a repository (issue #772). A repository may keep `full/unet.gguf` beside
  `small/unet.gguf`, and a name alone is then no answer: one copy on the disk was drawn as the copy of both, the bin of either took both, and both
  downloads went to one place. The listing marks such a file with a folder of its own (`variant`), the download goes there
  (`HfDownloads.destDir`), and `origin` tells a copy by the sum a check read in it, by that folder, by its size — the controller's
  `Namesakes::origin`, both held to `contract/hf_namesakes.json`. `key` is what the page and a check call a file by: its name, or its path in the
  repository where the name is not its own. A copy nothing tells apart is "?" on every file it may be, with the reason on hover and no bin; the
  boxes stay open, since the download has a folder of its own and writes over nothing. «Verify» reads it, and the page looks at the disk
  again when the check ends.
- **hf-standing.js** — `HfStanding`: the words, the colour and the hover of the "on disk" column. A row of parts shows its worst part; one that lacks
  parts is not the file, whatever its parts match, and says how many of them are here ("3 of 5 parts", the machine page's words), with our size held
  against the whole one's. It has no mark: ✓ and ⇪ both speak of a whole file.
- **hf-deletion.js** — `HfDeletion`: the bin of a row, through the one question and the one door of /models (`ModelDeletion`). The names being deleted
  are kept here and the bins are drawn from them, off and with the mark of work, so a redraw in the middle does not free them (issue #772:
  the mark stood on the pressed button, and the button a redraw put in its place asked the question again). The row of a model that is a folder has a bin
  while the folder is on this disk (`HfRepoFacts.foldersOf`), and none where another path of the library leads to the folder by a link. A folder that no row
  downloads has a row of its own, with its place, its size and the bin (`rowlessFolders`, #787): the repository is no whole model by its table's rule, or
  its file list was not read, and the page had only the reason to show. While a download
  under way writes into the folder, a paused one too, the bin is off and says why (`landing`); the page reads the list of downloads once more right
  before the question, since one may have been started from another window. The bin stays pressable then (`aria-disabled`), and says the reason in a
  toast: a phone has no hover. `keyboard` gives the focus back to the bin once a window or a drawing took it, and with the bin gone to what else its row
  offers.
- **hf-disk-cell.js** — `HfDiskCell`: what a row says of the copy on this disk, "fetch new" beside one that differs, the copy in a library, and the bins.
  The columns of the table of files follow the table's own place (`@container hf-files`, hf-page.css), not the window: beside the list, 360 to 452 px wide,
  a window of 901 px leaves the files 505 px, and one of 900 px has one column and leaves them 864 (issue #787). From 760 px of place every row but the one of two
  files of one quant stands on one line; down to 505 the columns keep to their longest words, and a file's name to twelve letters at least; under that, as on a phone, the
  name has a line of its own, whole, and the date folds away. Only a name ends in «…», with the whole path on hover: any other cell goes on to a second line, for a cell that
  ends in dots drops a button whole («fetch new» was never seen in Russian). `scripts/test_js_hf_page_chrome.py` measures it in 18 windows and six languages.
- **hf-fetch-new.js** — `HfFetchNew`: "fetch new" of a row asks and posts by the one rule of /models (staged-fetch.js). What is asked is held (`StagedPosts`) by
  repository and path, so a redraw leaves the button shut with «starting…» until the caravan answers (#787). The answer's job joins the dock by its ID at
  once (`HfDownloads.attach`), whether the list of downloads can be read or not; while it brings the file, the row has no button, as on /models
  (`HfRepoView.toFetch`, `HfDeletion.landing`), and one that failed gives it back.
- **hf-stars.js** — `HfStars`: a star pressed is drawn at once and the whole list goes to the controller. What the controller did not take is drawn as it
  has it (`keptFavoriteIds`, hf-catalog.js), and the page says why; a star pressed since then decides for both.
- **hf-comments.js** — `HfComments`: the owner's own comment on a model, written where the model is looked at
  and where it downloads (the owner, 2026-11-08: "while I look at a model or while it downloads, I want to write my
  own comment about it right there"). It is the comment /models shows — `modelComments` in the admin document,
  `POST /api/model-notes` with `field: "comment"`, one for the model whatever its quants — not a second store: a
  repository's model is the folder its download lands in (`HfDownloads.modelOf`, the repository's name: the
  same folder `LibraryPath.model` reads off the path of every file the download makes, pinned against it), and a
  model not downloaded yet keeps its comment under that folder's name, which the controller takes whether the
  folder is there or not. Nothing is moved when the download lands. Two authors of one model share it, as they
  share its mark. The box stands in the repository's head, under its name and ☆ (`hf-repo-comment`), and in the
  row of each download that names a repository (`hf-download-comment`); both draw from one state, so a comment
  saved in one shows in the other. No box until the comments are read, nor after a reading that failed, which
  says why: an empty box over a comment it did not read would save over it; a later reading that fails keeps
  what was read. Typed words are kept in the object, not in the markup (a redraw shows them, a failed save keeps
  them); letting the box go — a click elsewhere, or Enter, which lets it go — sends them, unless they were not
  touched since the box opened (it may show a comment older than a reading that landed meanwhile, and must not
  write it back) or are what is kept; Shift+Enter is a new line, an input method's Enter is its own, Escape puts
  back what is kept. One save of a model at a time, the newest words last, so the controller keeps what was typed
  last. Beside the box: saving, saved (it goes after 4 s), removed, or not saved and the controller's reason (a
  viewer's "read-only account") with the words still in the box. The page draws again on the next turn, after the
  focus has moved, so a press in another box is not drawn away. Its name and placeholder, and saved and removed,
  are the models page's words, copied under the models page's keys (`mdl…`), which `check_i18n_calls.py` holds
  equal language by language.
- **hf-paint.js** — `HfPaint`: a container drawn anew around a field being typed in (`data-hf-keep`). The dock is
  redrawn every poll of a running download, 600 ms apart, and a field rewritten under the person typing in it loses
  what an element holds and markup cannot: the caret, the selection, undo, an input method's half-made word. So the
  field and every element it sits in stay the same objects, each takes the attributes the new markup gives it, and
  everything beside them is the new markup; the progress beside a comment box moves on while it is typed in. When
  the new markup has no place for the field, or puts it in other elements, it writes nothing and says so.
- **hf-downloads.js** — `HfDownloads`: a selection across repositories and its plan (where each
  file lands as `<model>/<author>/<quant>/`, whether it fits with room to assemble a split file,
  what it would write over); one job per repository; jobs polled while they run or retry, Cancel
  on the server, interrupted partials with Resume and Delete (1.3.686: after a window that says how much goes, the partial, its manifest and
  the folders left empty; a partial with no manifest has Delete alone). An interrupted row is a job (2026-11-03): with more than one file
  still to fetch it says how many ("· 2 files left"), Resume follows them all (`totalFiles` from the row), and the Delete window says the
  rest of the job will not be downloaded. A running row ends with the time left
  ("~12 min left"): the bytes still to come over the job's `pace`, a speed that moves 0.05 a poll toward the
  last step (the speed on the row moves 0.3, and an estimate that follows every wobble of the line is none).
  The row says nothing — not "0 s", not "∞" — while the job does not run (a dropped connection), has no pace
  yet (the first answer, a resumed job still counting the part on disk), stalls (under 1 KiB/s), or has nothing
  left; the wording is `HfFormat.eta`. The page follows the server's own list: every 10 s (`follow` → `adopt`) it reads
  `/api/hf/download/jobs`, polls a live job (`running`, `retrying`) it does not hold and opens the list — a download started by another
  tab, a script or an API client shows up without a reload (until 1.3.566 the list was read once, at load: the owner saw nothing
  of a queue running on the server). It never takes in a finished job (it would come back every look), waits while a job of its own
  has no id yet (the list may already name it: held twice, it would show twice), and a missed answer is the next look's.
  Jobs survive a reload through the server's list, with this browser's copy as the fallback. A job the hub refused at a gated repository carries
  `access` (the repository's page, where its terms are accepted): the page that started the job
  opens it in a new window once, a job a reload brought back does not, and the row's "Open the
  page" button opens it any time — also when the browser would not open the window. A job's row carries the comment
  of the model it downloads (`commentHtml`, the page's `HfComments`), a failed one too; an interrupted partial does not.
- **download-refusal.js** — `DownloadRefusal`: why a download did not begin, for the row of its job. A file refused with `place-taken` has another one on its way to its place
  (#793): both are said by their names, in the language of the page. Any other refusal is in the words of the controller.
- **hf-text.js** — the page's words: `HF_LANGS` (a mirror of `LANGS`), the six-language `HFS`
  table and `HfText` (`t`, `ago`, `tour`); the numbers are hf-format.js's (`HfFormat`: counts, sizes, `eta`), the tour hf-tour.js's
  (`HF_TOUR`, `HfTour.of`, its own module since #720), so the table's file stays under its ceiling (#677). The page says its own words from here; the shared
  dictionary is read for a deletion, whose words are the same on three pages, and for a refused download (`DownloadRefusal`). `check_i18n_calls.py` holds the table to the
  shared rules (every key in every language, same placeholders, actually translated); `check_tour_i18n.py` the tour and the mirror. `HfText.own(key, vars)` is the words of a
  key this table has, null for any other: hf-page.js registers it through `sayRefusals`, so a caravan that did not answer, or an answer that broke off, is said in the
  reader's language before the shared dictionary is there (#787); any key it has not goes to whoever spoke before it.
  `HfFormat.eta` words a time left with the rule of `pace-rule.js` — the same rule the models page uses —
  and the table holds its three phrases (`moveEtaSeconds`, `moveEtaMinutes`, `moveEtaHours`) as copies of the
  shared dictionary's, which `check_i18n_calls.py` compares language by language, so one wait does not read
  two ways on two screens. The models page's words for the owner's comment are held so too.

Nothing on disk is deleted or written over without a question: 🗑 asks (model-deletion.js: every copy of the row's names on this disk, by its path, with
the assemblies that name one), clearing the token asks, a
download larger than the free space asks, and a download that would land on a file already there
is refused by the server (`code: "exists"`) until the page has asked and resent it with
`replace: true`. The owner's comment is the one text the page writes without a question, as /models does:
it is the owner's own words, and Escape puts back what is kept until the box is let go.
Snapshots: `scripts/test_js_hf_{catalog,repo_view,bench,downloads,comments,paint,page}.py`.

## quants-page.js / quant-name.js

The pages that read a quant's name aloud. **quant-name.js** is the reading and nothing else: `parts` breaks a
name into its tokens (an unreadable name is `null`, not a guess), `note` and `chipsHtml`'s chips, the legend and
its groups (`legend`, `legendGroups` — each token answers exactly one of the groups' questions), the size as a
share of an F16 file (`sizePct`). It also holds the WORDS a band wears — its short word (`BANDS`, `bandWord`),
its colour's name (`tone`) and the order of the scale (`STEPS`) — and the FAMILIES the names fall into
(`family`, `sharedTokens`, `variant`: what a row says that its family's header does not). The VERDICT is not
here: `band()` asks `HfQuant.band()`, which decides by the AVERAGE bits the one rank table holds (issue #274;
`scripts/check_quant_band.py` keeps both apart, and a page naming a band key is red).

**quants-page.js** is `/quants`, redrawn by issue #274 to the owner's variant 1 «Поиск и одна таблица»: what a
quant is, the owner's example of a choice (IQ4_XS against Q4_K_S) first, ONE list of the 44 weighed names after
it, and only then the key to the columns and the formats. The list is grouped by family — a family's header is a
row of its own, so what every name of it shares is said once and a row keeps what sets it apart (a token may say
so with `row`: the legacy header already says «legacy», so `Q4_0` adds nothing and `Q4_1` adds only «+ offset»).
An em dash is drawn where a row adds nothing, which is a said «nothing», not a blank indistinguishable from
«unknown». A search finds by name,
letter or number (every typed word must stand in the name), the family chips are the shared `Pill` of /engines,
and a search that matches nothing says so with the words typed. Typing repaints `[data-t="quants-rows"]` and the
count only — the field is not drawn again, so the caret survives. The bands' ranges stand under the table as one
line read from the same table, which is why they cannot drift from the column beside them; the second list of 44
band chips and the scale's steps are gone, and their styles with them. The list fits the width it is given
(item 6): `table-layout: fixed` with the columns as shares of the page, no floor of px, nothing beside it
scrolling sideways; under 760 px the page spends its room on the words — the narrow gap, the fact's size, the
size bar beside its percent on one line — because measured at 390 px the desktop's numbers made every row
85 px tall and the list 900 px longer than the same words need (`scripts/test_quants_css.py` holds the phone
block to those four rules).

The launch's Quant step reads a name by the same two objects: its grade and the words of its letters are `QuantName`'s, its bits
`HfQuant`'s («The Quant step» in the machine page's section; the ribbon of cards under an axis of dots, quant-carousel.js, went with issue #749).
Snapshots: `scripts/test_js_quants_page.py` (the page and, through its re-export, the reading of a name),
`scripts/test_quants_css.py`, `scripts/test_quant_scale_css.py`.

## launch-safety.js

`LaunchAssembly` owns the optional fixed snapshot of a new launch, without creating a cell or saving a shared set.
What each of the two switches shows is decided by `SwitchState` (launch-switch-state.js, issue #87): its state, whether it is on, how it goes
(`lamp`, in the words of the state line's own lamp: at rest, on its way, working, in trouble), the constant label, the line under it and its
hover — from what the builder, the plan and the board know, with no DOM; the redesign of the block (issue #104) and the look of 2026-12-27 reused
it as it was. `LaunchSafety.html` draws a `SwitchState` and nothing
else, in one form — in the launch path among its steps (launch-path.js); `MachineBuild.switches` hands the decision its facts.

The look is the owner's of 2026-12-27 (issue #753), over a picture of the tile: «еще переключатели такие надо реализовать». It took the place of the
one he chose on 2026-11-14 (#87, variant Г): the marks I and O, the lever, the cover with its lock and the lamp are gone. A switch is a tile, 30 × 34 px,
in a frame of its colour, blue for the lock and red for the power, with one plate in it: at the top in the frame's colour — on, at the bottom and grey — off.
On its way it is amber and blinks with the lamp of the state line; in trouble it is hollow with a red edge, for a solid red plate at the top is a model that
runs. A tile that may not be pressed is faded, and the line beside it says why; one that stops is not, it is watched. The line is grey, and green only for
«ready to start» and «running». `LaunchSafety.classesOf` says a state in classes, and launch-safety.css gives each class its colours by three properties
on the switch, so one rule outweighs another by its place alone. The path is written anew with every new word of an assembly: `LaunchSafetyMotion`
carries the plate from where it was and keeps the beat of the blink, which each drawing would begin again (`keepBeat`).

The power is an administrator's to press, on a saved assembly as on a launch being built (issue #753, the owner's picture of 2026-12-27). Both ask
one word at every drawing, `panel.deps.admin`. For a viewer `SwitchState.powerOfCell` gives no press at all: a state keeps its words, and the hover says
«administrator only» in the place of what a press does; where an administrator would be given a start the state is `admin`, and the line over the path says
who can start it (`PathPhase.ofCell`). What keeps everybody from a start — no file, a code not trusted, a line of its own refused, no room — has the first
word. The lock is anybody's: a stopped assembly is released into a draft, and nothing is written.

Who looks is answered by `/api/auth/me` (`WhoLooks`, who-looks.js; `bindUserChip`, main.js), and an answer that comes after the first drawing draws the machine's page
again at once. Until it comes nobody is known (`ui.accountRole` is null), and nobody known is no viewer: the power and the settings of a new build are an
administrator's, and the controller refuses a viewer who presses them. The question is asked until it is answered. An answer that is lost, refused or
away for 15 s is asked for again after 3 s, then after 6, 12, 24 and 30 s. It was asked once, and one lost answer shut the power to an administrator until
the page was reloaded (issue #753). What else asks for an administrator — the settings of a saved build, a model's disk, the groups — waits for the
answer. /models and /hf ask by the same `WhoLooks`: their marks of the engine IDs are read-only until the answer, and one lost answer left them so to an
administrator.

Releasing the snapshot retains the builder's selected parts; a fixed
launch alone supplies a virtual map cell. Power uses the existing plan or cell action and its confirmation, with no new API;
a saved assembly has no Start or Stop of its own beside its power switch, and a cell dragged off the lanes presses that switch. A confirmed stop
holds "stopping…" until the topology says the cell let go and its card says its memory is free (remote-cells.js `CellStopHold`, issue
#124), so the switch never flips back on and no "ready to start" comes while the card still holds the cell's memory. The word goes at the
first reading that tells of another run of the same assembly (issue #652): the switch then shows that run.
The live machine patch writes again only the part of the block that changed (`MachineModels.patchBuild`: its own tag, the path, the
stage) when placement or observed cell phase changes. The lock may not be pressed while the saved assembly shown runs, and the power's plate is solid
red only in phase `running`.
See [the selected behavior](launch-safety.md), `scripts/test_js_launch_safety.py` (states by value, negative transitions),
`scripts/test_launch_panel_css.py` (the look, and the six languages' words measured to fit) and, by hand in a real Chrome,
`scripts/test_js_launch_switches_chrome.py` (what a person sees of every state, and the moves between them).

## Invariants for contributors

1. **Never rebind an imported binding** — it throws `TypeError` at runtime under ES modules.
   Rebind through the owning module’s setter, such as `setState` or `setTopology` in state.js, or
   `markTopologyRenderPending` in topology-render.js. Before shipping, audit for
   `importedName =` assignments (the check that caught the fourteen sites fixed in `9de2510`).
2. **New cross-feature flags go into `ui`** in state.js — property writes need no setters. A
   mutable that is written by exactly one module stays a module-local exported `let` there.
3. **utils.js stays i18n-free and app-state-free.** The /hf modules import it (with
   `onboarding.js`) and nothing else shared; an `i18n-data` (or `state`) dependency here would
   pull the translations into the HF page.
4. **CSS files are cascade-ordered contiguous slices** of the old `styles.css`. Keep the `<link>`
   order identical on every page, add rules in the file they belong to, and never regroup
   rules across files — equal-specificity rules depend on their order.
5. **Function names stay unique across all modules.** The split was verified by a census: 572
   functions, each defined exactly once. Keeping names unique keeps cross-module imports
   unambiguous and greps trustworthy.
6. One-line-body functions (`function f(x) { return y; }`) are fine — the splitter bug that once
   swallowed them into the preceding item is fixed. The split tooling ran once and is gone.

`request-reasoning.js` owns per-request reasoning badges, requested/forwarded details and concurrent model request lists. `test_js_request_reasoning.py` checks absence, adaptation, budgets and parallel request identities.


## engine-ids.js / engine-ids-view.js / engine-id-windows.js / engine-id-form.js / engine-ids-drag.js — the block «Engine IDs» on /engines (#649, step 2)

The table of /engines (`<div id="enginesIds">`, anchor `#engine-ids`): the engine IDs the caravan keeps — the number
it gives (`E1`…), an optional name, an engine and a rule of version («by package»: it follows the package's pin; «exact»: it stays on one
version). Which version of an engine its assemblies start on is the ID's choice, not the machine's. The data is `GET /api/engine-ids` and the
writes of #648 (`preview`, `put`, `remove`, `order`); the page makes no other route of its own.

- `EngineIds` — the list as read, `state` (`asking` / `read` / `failed`: a list not read is never an empty list), the rows
  a person opened and the words of the search, the order a drop gives (a whole permutation, written at once), and `write(path, body)` that returns `{done, error}`: the refusal is the
  caller's to say — a window says its own, the block keeps only the order's. The list is read again after a write whatever came of it: it
  may have changed meanwhile, and a write that got no answer may have been done. `inTurn` is the same write once the one on its way is over (#772): a second row dragged
  at once, a press in the table and the adapter's files of «Launch…» wait for their turn, and the order is counted then, from the rows as they are.
- `EngineIdsView` — the table: grip, the arrow that opens the row (`EngineIdDetail`, above), number and name (`EngineIdLabel`), engine, version with its rule, assemblies, commands, machines without
  the version, and for an administrator «Name…», «Reassign…», «Delete»; folds; reading, failed and empty say so.
- `EngineIdWindows` — the windows, each one native dialog (`AliasWindow`): «＋ Engine ID», «Reassign…» (both ask `preview` before they write and
  draw «What moves»: was → becomes, assemblies, commands, the warning when the engine changes, machines without the version; nothing to say, and there is no
  block: a new ID of an engine with no version), «Name…» and
  «Delete» (a refusal that names the assemblies the ID holds, else one question; of an engine's last ID it says how many version folders stay, on which
  machines, and that «＋ Engine ID» brings the engine back to the table). A refusal of the controller is said inside the window by
  `EngineIdRefusal` and the window stays. It speaks of the form as it was sent: another name typed takes it away and opens the button again (#772). An answer that comes late leaves alone the window opened since: the page says the refusal then (`toast`), and the
  question of «Delete», which asks the controller first, stands over no other window. While another write is on its way the main button of the first two is
  off (`follow`, called by every drawing of the page). A write with no answer of the caravan's own — the way there broke, a gateway
  answered instead — is said so: there was none, and the table tells whether the change was saved.
  «＋ Engine ID» and «Reassign…» then ask for no other write till they are opened anew, or a repeat would make a second ID.
- The windows of the page share one layout, `.engine-id-window` (engines.css): what stands between the head and the buttons scrolls by itself, so in a low window
  the buttons are in sight. A sentence in them says the side it is read from (`dir="auto"`), and a name, a number or a flag in it stands in a `<bdi>`.
- After a refusal a window changes nothing a person chose in it, or their next press would write what they never asked for. A select stands on the choice that is gone by now
  (`EngineMoveWindow.toHtml`, `EngineIdWindows.fromHtml`). A box they emptied stays empty, and a ticked one stands only while its row says what it was ticked by
  (`EngineMoveWindow`, `EngineRemoveWindow`, `EngineOffersWindow`).
- «Launch…» (`EngineIdLaunchWindow`, engine-id-launch-window.js) is one object for one opening (#772): an answer that comes after the window was shut touches no other window,
  writes the adapter's files all the same, and what it refused the page says. «Mark as reviewed» and «Restore this revision» write their own and leave what is typed: the line,
  the health path, the weight formats, the files a person changed. Files nobody changed are those of the revision in force; each is read from the revision it was listed in.
  Two files picked one after the other are read each for itself: the answer about the first does not open the second one empty (#787).
- A late answer touches the window that asked, and no other (#787). «Accept the commands» (`EngineOffersWindow.write`) compares its `<dialog>` with the one that stands, as «Name…»,
  «Delete» and «＋ Engine ID» do; shut meanwhile, the page says the refusal. A list a shut window was still reading does not come into the window of another engine
  (`EngineTicksWindow.show` ends that reading), and the preview of a shut «Reassign…» does not draw the field of «Name…» anew under the typing.
- `EngineIdChoices` / `EngineIdForm` — which engines (the ones added to the caravan; for a new ID, after them, those only an ID of the table names and those it can still add) and versions (the pin,
  what a machine holds whole, what the package names) can be chosen, and the body a preview or a write takes; an engine with no package versions has the version «none». An engine the catalogue
  does not have starts by a launch line of its own: choosing one opens the fields of that line, its folder's name filled in. The write of a new ID carries the key of its row (`rowId`),
  drawn at the press: a browser that says the request again by itself after a broken connection gets the row it made, and not a second one (#772).
- `EngineIdsDrag` — a row is dropped before the row it lands on (upper half), after it (lower half) or last.

Pinned by `scripts/test_js_engine_ids.py` (the list, the form, the windows) and `scripts/test_js_engine_ids_table.py` (the table).

## engine-moves.js / engine-ages.js / press-answer.js / engine-moves-view.js / engine-moves-room.js / engine-ticks-window.js / engine-move-window.js / engine-remove-window.js — the strip over the engine IDs (#760)

A strip over the table of the block «Engine IDs»: a line for each engine that has something to say, by the engine's name. It moves the builds of an
engine to its new version all at once, puts them back, and deletes the versions nobody needs. For an administrator only: a viewer has no strip, and the
page does not ask for it. The data is `GET /api/engine-moves` and its five writes (`preview`, `move`, `back`, `strip`, `remove`); the numbers of commands and
the names of machines come from `GET /api/engine-ids`. The controller queues running builds for restart at commit time (#767). The window shows measured load times only
where available and counts checked builds with newly active settings. The strip polls while a restart is pending. It names the active build first, then a queued build on a live machine,
then a silent machine. Every unresolved failed or spared build stays visible beside that work. The tooltip gives each reason.
A return of failed builds is independent of cancelling the current drain. The strip also checks for manual recovery every 15 seconds while only refusals remain.
A silent job alone leaves the restart buttons for other builds available in the removal window, and its line keeps the return: a machine that says nothing holds nobody (#772). It translates the controller’s key and parameters in `why` and preserves the machine’s own words. The controller fills `why` with what a person knows: the build by its name, an on-demand group by its cards; `name` of a restart has the cell beside it where another build of the engine is called the same (#772). A return uses the same queue. The removal window can restart a process left on an older version by sending
`restart` with the cell ID and the saved target row through `move`.

- `EngineAges` — one engine as the answer gives it, its versions put in order by `VersionOrder` (#748), the only place that knows which version is newer.
  `newest`: the newest version a build can start on — an engine ID, a whole folder, an adapter that needs no review; `olds`, `older` (the builds on them),
  `free` (nobody needs them), `moved` (what came of the last move), `kind` — the one thing the line says now: `restart`, `failed`, `moved`, `offers`, `move`, `old`,
  `removed` or nothing. Versions are compared, never engine IDs: two IDs of one version are not old to each other. `moved` says how many assemblies are still older than the version of the last
  move (`rest`), and whether they can follow there (`follow`): a version deleted since is offered to none (#772).
- `EngineMoves` — the answer read and the writes. `EngineIds` reads it with every reading of its list (`beside`), so the strip and the table are drawn
  together. The table does not stand empty for an answer that is slow: 0.3 s after the list it is drawn without the strip (`EngineIds.TOGETHER`), and the strip
  when it comes. A reading waits for its answer 15 s (`PATIENCE`): then its request is closed, the line over the table says that the caravan did not answer, and another goes 15 s later,
  as after any reading that failed (#772). While a version is being deleted the strip is read again every 2 s, while a moved build waits for its
  start every 15 s, otherwise never, and not at all while nobody looks at the page. One write at a time (`busy`): the buttons of every line are off meanwhile.
  A reading asked for before a write and answered after it is thrown away. `renew` reads the strip alone — on a beat, when the window of a deletion opens, after a
  409 — and, where the builds of an engine ID, the ID itself or a version on a machine is another by now, the table and the installed versions too: the line,
  the table and the window under a person's eyes say one thing, whoever changed it.
- `PressAnswer` — what a press was answered with: a refusal, the builds that did not go back. The line says it, or the window that is open, while what is said of
  the engine stays the same (`EngineAges.fingerprint`): «wait for the end» goes when the end has come. The reading the page makes after a 409 takes nothing away.
  A build the line itself names with the reason why it cannot go back (`held`, `elsewhere`) is not named once more under it.
- `EngineMovesView` — the lines and their buttons; the presses. A press on a line that would say another thing by now draws the new line and writes nothing.
  When a press takes its own button away the keyboard goes to the line, and from a line that is gone to the next one or to the head of the block.
  The same buttons stand in every line and in every row of the table: a reader of the screen is told whose each one is (`aria-label`, the words of the button and
  the engine or the number of the engine ID).
  A table drawn before the strip keeps a place for it, which says that the versions are being read. It is as high as the strip was when this browser drew it last
  (`EngineMovesRoom`, `localStorage` `engineMovesRoom`), so a strip that takes what it took then moves nothing. A browser that has drawn none yet keeps one line; where
  the strip said nothing the last time there is no place. Once it is known what the strip says, it is as high as its lines: one with nothing to say leaves no hole over
  the table. The room of «Show the hidden» in the head of the block, which comes with the same answer, is kept the same way.
- `EngineTicksWindow` — what the two windows share: a list to tick that scrolls by itself, the notes under it, a refusal said over the list, a drawing in
  place that keeps the ticks, the keyboard, the caret and the place of the list. While the list is read again the main button is off. A press on it when the
  window would say another thing by now draws the window anew and writes nothing, as on a line of the strip. The row that ticks all sticks to the top of the
  list, and the list keeps room for it (`scroll-padding-top`): a box the keyboard goes back to is not hidden under it.
- `EngineMoveWindow` — «Move the assemblies of …»: the version (one a build cannot start on stands there with the reason), the builds of older versions, ticked
  but for those a person looks at first — one that loses a setting, one that would be the same as another, one its on-demand group would find no card for
  (`cardFit` of the preview, said by `OnDemandTalk.missed` as everywhere else), one that cannot go. Where the start line of the version writes no setting
  (`takesSettings` of the preview is false), that is the one reason for all a build loses, said once with their names. A build whose machine is silent is not called
  a running one: the window names the machine and says that the build restarts once it answers; one the caravan stopped for a version it did not start on is counted
  among those that restart, till a person says a word of it (`starts` of the preview, #772). A setting that begins to act on the new version (`woken`:
  the old one wrote nothing for it) is said at its build by its name and its value, in a line that warns of nothing: the build loses nothing, and stays ticked.
  What was seen goes with the write; a 409 reads the list again and keeps the ticks of the builds that are what they were. From ten builds on there is a search.
  A box a person set is theirs on whatever version they look at next (`hand`): an emptied one stays empty, a ticked one stands where the same is said of its
  build. So are the builds a move was asked for: after a refusal the window ticks no other by itself (`tried`). «Move the rest…» opens on the engine ID the last move went to: a move to another one would begin its list anew, and the builds moved first could not be
  put back. An engine ID that is gone while the window is open stays chosen in it, after a refusal too: `engine-move-gone` says why, and the main button is off (`bar`).
- `EngineRemoveWindow` — «Delete old versions of …»: the window ticks what nobody needs by itself once, by the reading made at its opening; from then on a hand
  alone ticks. A version that was freed or grew old while the window is open stands without a tick, and a tick goes for good when its row asks more of the person
  (`STATES`): the version is needed, its folder is not whole, builds left it. One with builds, with a running process or named by its folder cannot be ticked,
  and the row says by whom — of a folder named by its path, also where the path is typed (`EngineVersionNeed.PLACES`): a field or a setting of the build, the
  launch command of the engine ID or the command of a setting. A field that the build's form does not have is said so (`unshown`, form-fields.js). One that builds left and have not started past is left to the person, with a warning. The
  button is the only question.
- `EngineMovesWords` — a build's name (with its cell where two are called alike), a list of builds, a size, a refusal. A list of words is joined by
  `Listing` (`i18n-data.js`, CLDR) and each word stands in a `<bdi>` (`IsolatedWords`); a word that is a phrase of the page, «dune-8b (the COMMAND field)»,
  is an `IsolatedPhrase`: its names stand apart, its own words run on with the sentence.

Pinned by `scripts/test_js_engine_moves.py` (every line, the beats, the keyboard, six languages) and `scripts/test_js_engine_move_windows.py`, both over a
made-up caravan of a real one's shape (`scripts/_js_engine_moves.mjs`); what an eye and a hand meet is `scripts/test_js_engine_moves_chrome.py`, run by hand.

## weight-endings.js / weight-endings-view.js — the block «Weight endings» on /engines (#722, step 3)

The block under the engine IDs of /engines (`<div id="enginesEndings">`, `#weight-endings`): the endings the operator adds to what the caravan counts as the weights of one file. GGUF and the formats the engine packages declare the caravan knows by
itself (#722 gathered all three sources into `RunnerRegistry::weight_formats`); this block holds only the operator's words, one list for the
whole caravan. The data is `GET /api/weight-endings` and `POST /api/weight-endings/save`; the page makes no other route of its own and copies
none of the controller's rule — it sends the field as the person left it and keeps the answer.

- `WeightEndings` — the list as read: `state` (`asking` / `read` / `failed`: a list not read is never an empty list), `words`, `warning(word)`
  (the controller's warning of a saved word, `{word, code, says}`, or `null` — the block never guesses what an ending means), `formats` (the
  endings the rule counts by now, the controller's own first), `changedBy` (who saved the list last, in the one shape the caravan says who did
  a thing), and `add()` / `remove(word)`, each of which writes the WHOLE list and keeps what the answer says, not what was typed. One write at
  a time (`busy`); a refusal is kept in `refused` for the block to say, and the draft stays in the field; `load()` numbers its readings, so an
  older answer never overwrites a newer, and `reading` says one of ours is still on its way — `retry()` is the same reading for a list that did
  not come, and it sends nothing while an answer is away. An answer that names no list is said by the block's own words for a list that did not
  come, never by English of the page, and `save()` answers `done: false` for it, as it does for a refusal. A viewer (`admin()` false) writes nothing.
- `WeightEndingsView` — the block: head with the arrow, the counter and «Add», one phrase of what the list is for, each word a tag with its dot
  and its own «×», the field with its button (the button is the form's own, so Enter in the field is the same press) and the hint of a word's
  shape. Reading, failed and empty are three pictures; the failed one offers «Read again», the same reading the page did when it opened, greyed
  while an answer is away; a viewer has no «×», no field, no «Add» (the offer to read again is made to a viewer too — reading writes nothing). A warned word is marked and its reason is said
  under the list, in a warning and NOT in the red of a refusal — the write went through, and red would say it did not; a code of a warning the
  page has no words for is said by the general line, not by silence. The foot says what the rule counts by now and who saved the list last, and
  names no author where none saved.
- `PageFocus` (`static/js/page-focus.js`) — the keyboard of a block drawn anew: which control held it, and putting it back. It moved out of
  `engines-page.js`, which stood at its ceiling of lines (#677); the block's «Add» uses it to put the keyboard in the field when the head opens
  a folded block.

Pinned by `scripts/test_js_weight_endings.py`. What is NOT here: the hint beside the grey list of /hf — `static/js/hf-text.js` holds at its
ceiling, so the phrase waits in #722 with the work that shortens that dictionary.
