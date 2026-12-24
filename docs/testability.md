# Testability contract

An E2E suite drives this UI from outside, through a browser, as a user does.
That only works if a few things about the page are promises rather than
accidents. This document is the list of promises.

The previous suite, `lama-caravan-playwright`, was removed on 2026-10-07. New
tests will be written from scratch against this same contract.

## The page is called Routing; its names are still `routing`

Since 1.3.575 the UI calls the page that joins the clients, their sets, the pools and the models **Routing** (it was
"Routing board": the owner, 2026-10-18, wanted a name for what it does). Only what a person reads changed: the
`<title>`, the `<h1>`, the strings in every language and the prose docs. The address is still `/routing`, the page's
`data-t-page` is still `routing`, and every `data-t` name below that starts with `routing-` keeps it: a test finds the
page by those, never by its words, and renaming a name is a breaking change (below).

## `data-t` is public API

An element carrying `data-t` is one an automated test depends on. Renaming or
removing one is a decision, not a side effect of a refactor, and it belongs in
`CHANGELOG.md` like any other breaking change.

The cost of getting this wrong is asymmetric and easy to underestimate: a silent
rename breaks a test without a single line changing in the test, and the failure
reads as "the tests broke by themselves" — which is how a suite loses the trust
that made it worth writing.

**Naming.** `<section>-<object>-<action>`, lowercase latin, hyphens:

```html
<button data-t="models-path-save">…</button>
<button data-t="system-tab-security" role="tab">…</button>
<div    data-t="routing-node" data-t-id="node-42">…</div>
```

Repeated elements — board nodes, list rows — share one `data-t` and carry
`data-t-id` with the entity's own id, so a test can ask for *all* of them or for
*that* one.

**`data-t` is added alongside** existing `id`, `class` and `aria-*`. Nothing is
removed to make room; the other attributes have their own jobs.

**Priority: elements with `data-i18n`.** Their text changes with the interface
language, so a locator that matches on text passes in English and fails in
Russian — and every translation edit becomes a test failure in a working
application. `data-t` does not move when the words do.

## The header is the same on every page

Left to right, on every page:

```
[← main board] [brand] [version] · [page title h1] · [page actions] [account] [brook] [tour] [language]
```

It is ONE template (`scripts/gen_header.py`, class `AppHeader`), written into each page between two
marker comments, and `scripts/check_header.py` fails CI when a page's bar is not what the template
renders: a page is never edited by hand there. What a page may do differently is one table in that
file, and nothing else differs: its title; the product's long name under the brand (the board only);
the Tour button (none on `/models` and `/system`, which have no tour); the account menu's «Security»
entry (the board and Routing, whose script wires it); and what the page adds before the account
(a link on `/models`; the disk badge and a link on `/hf`).

The way back is `data-t="header-back"` (1.3.552; Routing's own `routing-back-link` is gone), in the
bar of EVERY page. `index.html` is two pages — `/board` and `/machine?host=…`, told apart by
`data-board-view` on `<html>` (`board-view.js`) — and the link is hidden on the main board alone, by one
rule of `base.css`: the board is where back goes. A machine's window shows it. Until 1.3.552 that window
had no way back to the board, because the bar was a copy written by hand into five pages.

The brook switch (1.3.527, `static/js/river.js`) is put into the header by
script, the same on all five pages, in a group of its own (`.river-switch`):
`data-t="header-river-toggle"`, with `data-t-state` `off` or `on` and
`aria-pressed` to match. It is off until a viewer turns it on, and the choice is
kept in the browser's localStorage (`riverOn`, `riverLevel`, `riverPaused`).
While it is on, a ▾ joins it in the group, `data-t="header-river-settings"`
(`data-t-state` `closed` or `open`, `aria-expanded` to match), and opens the
dock under it: `data-t="river-dock"`, its buttons `river-level` (with
`data-t-id` `bright`, `soft` or `dim` and `aria-pressed` on the chosen one),
`river-pause` and `river-sound`. A press outside the dock or Escape closes it.

It was not so until 1.3.180: `/hf` and `/routing` had bespoke headers with no
brand, **no account menu and no language picker at all** — the only way to
change language on `/hf` was a picker buried inside its tour — `/models` had no
version chip, and the back-link sat on the right on two pages and the left on
two others.

`/hf` keeps its own dictionary (it does not load the shared one), so its
language picker is built from that table and reloads the page on change;
its version chip reads `/health` rather than the fleet state it never fetches.
Every page's chip (`header-version-branch`) says the version alone, and the build — an image's commit or a
checkout's branch — in its `title` (issue #89: a full bar cut it to «v2.1.7 · b460eaa…»).

## One `<h1>` per page, and it names the page

Every page has exactly one `<h1>`, and it is the page's own name — `Main board`,
`Models on disk`, `System & settings`, `Routing`, `HuggingFace Browser`.
The product name in the banner is **not** a heading; it is a plain container
with the same class, so nothing moved visually.

It was the other way round until 1.3.179: the banner's `LAMA CARAVAN` was the
`<h1>` on every page, so navigating by heading told you the product's name
wherever you were. `/models` and `/system` had a *second* `<h1>` in their hero
(now `<h2>`, since the topbar names the page), and `/routing` and `/hf` had none
at all.

```ts
page.getByRole('heading', { level: 1 })   // exactly one, on every page
```

**Do not assert on its NAME to identify the page.** It is translated, like
everything else visible — under `?lang=ru` it reads `Доска`, not `Main board`. For
"which page am I on", use `data-t-page` or the URL; both are language-
independent. The heading is for people, and for `getByRole` by role rather
than by name.

The `header-page-title` hook is on it, on all five pages.

## Which page: `data-t-page` on `<body>`

```html
<body data-t-page="board" data-t-state="loading">
```

| value | page |
|---|---|
| `board` | `/board` |
| `routing` | `/routing` |
| `models` | `/models` |
| `system` | `/system` |
| `hf` | `/hf` |
| `login` | `/login` |
| `setup` | `/setup` |

It sits in the HTML, so it is true **from the first byte** — before any script,
while the loading screen is still covering the page. That is precisely the
moment nothing else can be asked.

The **URL** is the other honest answer, and since 1.3.178 it is unambiguous:
one address per page, with the old ones redirecting (`/` and `/index.html` →
`/board`, `/router` → `/routing`). Assert on either; they cannot disagree.

The two that do NOT work: the **title** is English on every page and always
will be, and the **header subtitle** is the opposite problem — it follows the
interface language, reading `Models on disk` or `Модели на диске` depending on
who is looking.

What `data-t-page` still adds over the URL is *when*: it is readable at
`waitUntil: 'commit'`, before any script has run, while the loading screen
covers the page — and after a client-side redirect it says where you ended up
without parsing anything.

**It pairs with `data-t-state`, and the pair is the point.** They answer
different questions and a test usually wants both:

```ts
await expect(page.locator('body')).toHaveAttribute('data-t-page', 'models');   // where
await page.waitForFunction(() => document.body.dataset.tState === 'ready');    // how far along
```

**The loading screen is not a page.** `#appLoader` is a `<div>` in the same
document, hidden by `window.__plHide()` once the app paints — same URL, same
title, same `data-t-page`. It has no name of its own on purpose: naming it would
say a navigation happened when none did. It is a *state*, and
`data-t-state="loading"` is what reports it.

## Page readiness: `data-t-state` on `<body>`

Pages paint first and fill from `/api/*` after. Without a signal, anything
driving the UI has to guess which of those two moments it is looking at, and a
guess is how a suite starts failing one run in ten.

```html
<body data-t-state="loading" aria-busy="true">   <!-- in the HTML, before any script -->
<body data-t-state="ready"   aria-busy="false">  <!-- first load arrived and rendered -->
<body data-t-state="error"   aria-busy="false" data-t-state-detail="…">
```

One flag on `<body>`, not one per container: each page has a single first load
that fills it, so per-container flags would be more moving parts saying the same
thing.

**`error` matters as much as `ready`.** A page stuck at `loading` forever makes a
waiter time out slowly with nothing to show for the wait; `error` fails it
immediately and puts the cause in `data-t-state-detail`.

The cause is the same words the page shows in its red banner (`boot-error`, with a Reload button), put there by the
inline guard at the top of every page's body — the one script that cannot fail to arrive. It names a file that did not
load (`assets did not load: /js/main.js`), the first words of a script that threw or of a module that could not be
linked (`scripts did not initialise: …`, with `(+N more)` when there were more), and where the boot stood
(`(the boot was waiting for: /api/state)`; `(no step reported)` when it had said nothing). A module that cannot be linked
fails the page at once; any other trouble waits for the guard's 20 s. A page that was slow and not dead says `ready` when it
is done, and the banner goes (`data-t-state` turns `ready` again — a waiter that gave up at `error` can look once more).

Where it is set:

| page | ready when | file |
|---|---|---|
| `/board` | the topology rendered for the first time | `static/js/topology-render.js` |
| `/routing` | topology fetched and the router rendered | `static/js/main.js` |
| `/models` | the model tree is drawn | `static/js/models-page.js` |
| `/system` | `/api/state` + `/api/controller-info` settled | `static/js/system-page.js` |
| `/hf` | token status, favourites and download jobs settled; the detail counts the start-up loads that got nothing | `static/js/hf-page.js` |

Helper: `markPageState(state, detail)` in `static/js/utils.js`.

## `/health`

Open, unauthenticated, cheap. It is what a CI run asks before it has
credentials — or when the question is precisely whether credentials can be
checked at all.

```
GET /health        (also /api/health)
200 {"ok": true, "service": "lama-caravan", "version": "1.3.453",
     "commit": "5ff3bbe", "authRequired": true, "setupRequired": false,
     "time": 1785342505}
```

The shape is **stable**: a monitor polls it forever, so fields can be added and
never taken away. It touches no fleet state — no host probes, no config — so the
liveness check can never itself become the slow or flaky thing.

`authRequired` is `true` on every install since 1.3.453, when a fresh one
stopped being open; `setupRequired` says the first account is still to be made
at `/setup`, so a suite learns it before it tries to sign in to nobody.

## `/openapi.json`

The API a suite drives, described as OpenAPI 3.1 — open, like `/health`, and
built from the route tables and the handlers' docstrings when the controller
starts, so it cannot fall behind the code (the hand-written list had). The same
list, for people, is [http-api.md](http-api.md).

```
GET /openapi.json
200 {"openapi": "3.1.0", "info": {"version": "78adf78b", "x-release": "1.3.459"}, "paths": {…}}
```

`info.version` is the commit `/healthz` names (the controller's version when none is known); the release number is `info.x-release`.

Level 1: every path and method with `summary` (and `description`), the query
parameters and top-level body fields the handler's code reads, the content
types it answers with, and who may call it — `security` plus `x-caravan-roles`
(`["admin", "viewer"]` or `["admin"]`). Types and answer shapes are not
described yet, and the document says so rather than drawing empty ones. Where
a handler passes its query or body on whole, `x-caravan-query-complete` /
`x-caravan-fields-complete` is `false`: it may read more than is listed.
The document is a file, `rust/crates/admin/src/routes/openapi.json`, held to the
route tables by a test.

## `/api/packages`

What the running controller is made of, named as osv.dev names it — open, like
`/healthz`, for the vulnerability check of the home network. `version` is the
commit `/healthz` names. The crates go by what the release's build wrote; in the image the
system's packages go by their Debian SOURCE package; a system the controller cannot read says
`"listed": false`, one it cannot tell is `"os": null`.

```
GET /api/packages
200 {"version": "78adf78b", "runtime": {"name": "rust", "version": "2.0.0"},
     "os": {"name": "debian", "version": "12", "listed": true},
     "packages": [{"ecosystem": "crates.io", "name": "rustls", "version": "0.23.46"},
                  {"ecosystem": "Debian:12", "name": "glibc", "version": "…"}, …]}
```

## The internet, stood in for

A test of the programs asks nothing outside its machine: whether the runner's network answers must not decide a run (#654). The
controller asks the internet by itself, for the benchmark tables, for npm's versions, for prices. So a test starts it with
`CARAVAN_OUTSIDE_URL=http://127.0.0.1:<port>`, and the controller asks there in place of every `https://` address:
`https://a.example/b` at `http://127.0.0.1:<port>/a.example/b`. The fleet's own addresses are `http://` and are asked as they are.

- `SilentOutside` (`scripts/_outside.py`) is that port for a test of the running programs. It takes a connection and never answers:
  a page that waits for an outside answer is late by its whole wait on every run, and not once a month on a bad day of the network.
  A test with more patience than that still passes. So what may not wait at all has a unit test, with a stand-in the test itself
  holds silent: `a_read_of_the_board_does_not_wait_for_npm`.
- `TestApp`, the controller of a unit test, asks a port that refuses at once. A test of what the internet says names its own stand-in.
- The library of models is stood in for by a server that answers, `CARAVAN_HUB_URL`.

A live controller is given neither variable.

## Read-only account

Roles are `admin` and `viewer`. `viewer` is enforced **server-side**, in the auth
guard: every `GET` passes, everything else answers `403`, logout excepted. It is
not a UI convention that a crafted request can step around.

```sh
# as an admin; the Security panel of /system does the same
curl -b <session cookie> -d '{"action": "create", "username": "<name>", "password": "<password>", "role": "viewer"}' \
     http://<controller>/api/auth/users
```

Run the read-only half of a suite as a `viewer`. A test is code that clicks
faster than a person and never hesitates; under `admin` a wrong locator is a
wrong button, and the blast radius is the whole fleet.

## Labels

Every input has a programmatic label — `<label for>`, `aria-label` or
`aria-labelledby` — so `getByLabel` works. This is the most readable locator
there is, and the same change is what lets a screen reader name the field. The
sign-in form already does this.

## The names, as they stand

Generated from the source, not from memory: the list keeps no count (#369), `--check` says it in its log.
Write it with `python3 scripts/testability_names.py --write`; `--check` fails when this list and the
source disagree. One name to a line, so two branches that add names in different places merge by
themselves.

**agent**
- `agent-no-route`
- `agent-remove`
- `agent-rename`
- `agent-row`
- `agent-store`
- `agent-stores`

**alias**
- `alias-command-line`
- `alias-command-off`
- `alias-command-on`
- `alias-commands`
- `alias-commands-none`
- `alias-commands-wait`
- `alias-comment`
- `alias-copy`
- `alias-copy-to`
- `alias-delete`
- `alias-delete-system`
- `alias-editor`
- `alias-editor-empty`
- `alias-empty`
- `alias-engine-add`
- `alias-engine-from`
- `alias-engine-mark`
- `alias-engine-none`
- `alias-engine-window`
- `alias-engine-window-close`
- `alias-engines`
- `alias-engines-more`
- `alias-example`
- `alias-example-line`
- `alias-extensions`
- `alias-filter-all`
- `alias-filter-note`
- `alias-filter-system`
- `alias-foot`
- `alias-group`
- `alias-group-add`
- `alias-group-delete`
- `alias-group-fold`
- `alias-group-head`
- `alias-group-menu`
- `alias-group-new`
- `alias-group-rename`
- `alias-group-select`
- `alias-id-copy`
- `alias-id-frame`
- `alias-insert-v`
- `alias-lead`
- `alias-list-empty`
- `alias-message`
- `alias-name`
- `alias-new`
- `alias-new-empty`
- `alias-note`
- `alias-note-choice`
- `alias-note-choice-add`
- `alias-note-choice-note`
- `alias-note-choice-remove`
- `alias-note-hint`
- `alias-note-hint-add`
- `alias-note-hint-note`
- `alias-note-hint-remove`
- `alias-note-lock`
- `alias-note-shared`
- `alias-note-switch`
- `alias-notes`
- `alias-notes-problem`
- `alias-number-integer`
- `alias-number-locked`
- `alias-number-max`
- `alias-number-min`
- `alias-number-unit`
- `alias-panel`
- `alias-pick`
- `alias-ready`
- `alias-ready-list`
- `alias-reassign-link`
- `alias-role`
- `alias-role-assign`
- `alias-role-counts`
- `alias-role-does`
- `alias-role-free`
- `alias-role-go-role`
- `alias-role-go-values`
- `alias-role-move`
- `alias-role-new`
- `alias-role-now`
- `alias-role-preview`
- `alias-role-to`
- `alias-role-window`
- `alias-role-window-close`
- `alias-row`
- `alias-sample`
- `alias-save`
- `alias-search`
- `alias-slot`
- `alias-slots`
- `alias-state`
- `alias-system-mark`
- `alias-tab`
- `alias-tab-add`
- `alias-tab-remove`
- `alias-type`
- `alias-type-block`
- `alias-type-locked`
- `alias-types`
- `alias-undo`
- `alias-value-row`
- `alias-values`
- `alias-values-hints`
- `alias-values-list`
- `alias-values-switch`
- `alias-warnings`

**app**
- `app-toast`

**bench**
- `bench-bar`
- `bench-bars`
- `bench-bars-add`
- `bench-cell`
- `bench-center`
- `bench-chart-foot`
- `bench-chart-key`
- `bench-chart-source`
- `bench-charts`
- `bench-empty`
- `bench-frontier`
- `bench-group`
- `bench-intro`
- `bench-kill-zone`
- `bench-kind`
- `bench-kind-none`
- `bench-kind-row`
- `bench-kinds`
- `bench-kinds-legend`
- `bench-links`
- `bench-model-col`
- `bench-ours`
- `bench-refresh`
- `bench-resource`
- `bench-resources`
- `bench-row`
- `bench-scatter`
- `bench-scatter-point`
- `bench-scatter-svg`
- `bench-source-chip`
- `bench-source-row`
- `bench-source-view`
- `bench-sources`
- `bench-tab`
- `bench-tabs`

**benchmarks**
- `benchmarks-page`

**board**
- `board-agent-card`
- `board-client-caption`
- `board-clients-lane`
- `board-consumer-card`
- `board-density`
- `board-gpus-lane`
- `board-incidents-list`
- `board-incidents-open`
- `board-llama-suspect-banner`
- `board-llama-suspect-row`
- `board-machine-cards`
- `board-nodes-lane`
- `board-processes-list`
- `board-provider-cards`
- `board-router-lane`
- `board-routing-card`
- `board-routing-counts`
- `board-scout-add`
- `board-system-open`

**boot**
- `boot-error`

**builds**
- `builds-search`

**cabinet**
- `cabinet-code`
- `cabinet-credits`
- `cabinet-new-code`
- `cabinet-open`
- `cabinet-pair`
- `cabinet-pair-ended`
- `cabinet-pair-start`
- `cabinet-pair-wait`
- `cabinet-paste`
- `cabinet-sign-out`
- `cabinet-status`

**cell**
- `cell-broken-error`
- `cell-card`
- `cell-chat`
- `cell-chat-attach`
- `cell-chat-attach-pick`
- `cell-chat-attach-remove`
- `cell-chat-cancel`
- `cell-chat-clear`
- `cell-chat-draft`
- `cell-chat-facts`
- `cell-chat-over`
- `cell-chat-refused`
- `cell-chat-send`
- `cell-chat-status`
- `cell-chat-turn`
- `cell-chat-wait`
- `cell-chat-why`
- `cell-config-search`
- `cell-config-search-hit`
- `cell-config-search-results`
- `cell-config-tab`
- `cell-configure`
- `cell-crashed`
- `cell-ctx-native`
- `cell-ctx-yarn-hint`
- `cell-delete`
- `cell-details-button`
- `cell-details-item`
- `cell-details-menu`
- `cell-details-more`
- `cell-details-panel`
- `cell-engine-model`
- `cell-gpu`
- `cell-job-asr`
- `cell-job-embed`
- `cell-job-llm`
- `cell-job-robot-policy`
- `cell-job-speech-translate`
- `cell-job-translate`
- `cell-job-tts`
- `cell-job-voice-chat`
- `cell-live`
- `cell-log`
- `cell-log-lines`
- `cell-log-refresh`
- `cell-log-run`
- `cell-log-show`
- `cell-mem-limit`
- `cell-model-disk-newer`
- `cell-model-in-library`
- `cell-model-note`
- `cell-model-note-full`
- `cell-model-stale`
- `cell-page`
- `cell-ram`
- `cell-remote-basalt-fields`
- `cell-remote-basalt-resident-gib`
- `cell-remote-basalt-vision`
- `cell-remote-cache`
- `cell-remote-cache-folder`
- `cell-remote-card`
- `cell-remote-command`
- `cell-remote-command-preview`
- `cell-remote-compute`
- `cell-remote-conversation-cache`
- `cell-remote-cpu-offload-gb`
- `cell-remote-draft`
- `cell-remote-draft-depth`
- `cell-remote-draft-role`
- `cell-remote-env`
- `cell-remote-estimate-unknown`
- `cell-remote-fields`
- `cell-remote-gr00t-backbone`
- `cell-remote-gr00t-embodiment`
- `cell-remote-gr00t-fields`
- `cell-remote-gr00t-steps`
- `cell-remote-health-path`
- `cell-remote-kv-cache-dtype`
- `cell-remote-max-model-len`
- `cell-remote-max-num-seqs`
- `cell-remote-memory-ceiling`
- `cell-remote-mmproj`
- `cell-remote-model`
- `cell-remote-model-name`
- `cell-remote-model-picker`
- `cell-remote-moonshine-model`
- `cell-remote-moonshine-model-picker`
- `cell-remote-page-fields`
- `cell-remote-page-url`
- `cell-remote-placement`
- `cell-remote-placement-all`
- `cell-remote-placement-card`
- `cell-remote-placement-fit`
- `cell-remote-placement-held`
- `cell-remote-placement-kv`
- `cell-remote-placement-limit`
- `cell-remote-placement-none`
- `cell-remote-placement-ram`
- `cell-remote-placement-threads`
- `cell-remote-placement-verdict`
- `cell-remote-reasoning-parser`
- `cell-remote-runner`
- `cell-remote-runner-tab`
- `cell-remote-seamless-lang`
- `cell-remote-split`
- `cell-remote-split-about`
- `cell-remote-split-compare`
- `cell-remote-strata-context`
- `cell-remote-strata-draft`
- `cell-remote-strata-ds-files`
- `cell-remote-strata-engram`
- `cell-remote-strata-fields`
- `cell-remote-strata-kv`
- `cell-remote-strata-loop`
- `cell-remote-strata-loop-switch`
- `cell-remote-strata-meta`
- `cell-remote-strata-qwen-only`
- `cell-remote-strata-reserve`
- `cell-remote-strata-reserve-note`
- `cell-remote-strata-vocab`
- `cell-remote-translate-model`
- `cell-remote-translate-src`
- `cell-remote-translate-tgt`
- `cell-remote-trust-remote-code`
- `cell-remote-tts-engine`
- `cell-remote-vllm-model`
- `cell-remote-vllm-model-picker`
- `cell-remote-voice-clone-fields`
- `cell-remote-whisper-model`
- `cell-remote-whisper-model-picker`
- `cell-remote-workdir`
- `cell-row`
- `cell-row-ctx`
- `cell-row-failed`
- `cell-row-start`
- `cell-row-stop`
- `cell-row-strip`
- `cell-settings`
- `cell-settings-add`
- `cell-settings-advice`
- `cell-settings-alias`
- `cell-settings-code`
- `cell-settings-details`
- `cell-settings-draft`
- `cell-settings-engine-id`
- `cell-settings-fields`
- `cell-settings-fields-host`
- `cell-settings-fields-more`
- `cell-settings-group`
- `cell-settings-line`
- `cell-settings-open`
- `cell-settings-pick`
- `cell-settings-provenance`
- `cell-settings-query`
- `cell-settings-save-set`
- `cell-settings-saved-now`
- `cell-settings-shut`
- `cell-settings-star`
- `cell-settings-tab`
- `cell-settings-take`
- `cell-settings-trial`
- `cell-settings-trust`
- `cell-settings-unplaced`
- `cell-source-stale`
- `cell-start`
- `cell-stop`
- `cell-talk`
- `cell-window-apply`
- `cell-window-dirty`
- `cell-window-discard`
- `cell-window-saved`
- `cell-yarn-chip`

**client**
- `client-add`
- `client-add-kind`

**cloud**
- `cloud-account-plan`
- `cloud-account-pools`
- `cloud-account-status`
- `cloud-account-window`
- `cloud-connected`
- `cloud-deepseek-balance`
- `cloud-device-code`
- `cloud-device-login`
- `cloud-device-open`
- `cloud-done`
- `cloud-model-speed`
- `cloud-new-code`
- `cloud-pick`
- `cloud-picker`
- `cloud-provider-note`
- `cloud-provider-word`
- `cloud-sign-in`
- `cloud-sign-in-ended`
- `cloud-sign-in-wait`

**comment**
- `comment-cancel`
- `comment-closed`
- `comment-edit`
- `comment-edit-form`
- `comment-feed`
- `comment-form`
- `comment-form-close`
- `comment-form-hint`
- `comment-form-open`
- `comment-item`
- `comment-label`
- `comment-machine`
- `comment-none`
- `comment-pin`
- `comment-pinned`
- `comment-pinned-list`
- `comment-refusal`
- `comment-remove`
- `comment-submit`
- `comment-text`
- `comment-version`

**confirm**
- `confirm-accept`
- `confirm-cancel`
- `confirm-check`
- `confirm-check-all`
- `confirm-choice`
- `confirm-field`
- `confirm-input`
- `confirm-input-why`
- `confirm-meta`
- `confirm-overlay`
- `confirm-path`
- `confirm-text`
- `confirm-title`

**consumer**
- `consumer-activity`
- `consumer-block`
- `consumer-block-count`
- `consumer-builtin`
- `consumer-connect`
- `consumer-connect-copy`
- `consumer-delete`
- `consumer-divider`
- `consumer-give-key`
- `consumer-howto`
- `consumer-key`
- `consumer-live`
- `consumer-new-key`
- `consumer-oc-config`
- `consumer-others-none`
- `consumer-rename`

**credit**
- `credit-left`
- `credit-since`
- `credit-warn`

**disk**
- `disk-check`
- `disk-choose`
- `disk-search`

**engine**
- `engine-catalog`
- `engine-catalog-add`
- `engine-catalog-delete`
- `engine-catalog-editor`
- `engine-catalog-note`
- `engine-catalog-row`
- `engine-catalog-save`
- `engine-id-custom-command`
- `engine-id-custom-engine`
- `engine-id-custom-exact`
- `engine-id-custom-health`
- `engine-id-delete`
- `engine-id-delete-close`
- `engine-id-delete-do`
- `engine-id-delete-held`
- `engine-id-delete-held-close`
- `engine-id-engine`
- `engine-id-error`
- `engine-id-exact`
- `engine-id-from`
- `engine-id-from-hint`
- `engine-id-held`
- `engine-id-kind`
- `engine-id-launch`
- `engine-id-launch-close`
- `engine-id-launch-command`
- `engine-id-launch-error`
- `engine-id-launch-file-add`
- `engine-id-launch-file-content`
- `engine-id-launch-file-editor`
- `engine-id-launch-file-exec`
- `engine-id-launch-file-name`
- `engine-id-launch-file-pick`
- `engine-id-launch-health`
- `engine-id-launch-mode`
- `engine-id-launch-revert`
- `engine-id-launch-review`
- `engine-id-launch-save`
- `engine-id-launch-weight-formats`
- `engine-id-launch-weight-warn`
- `engine-id-launch-weight-warns`
- `engine-id-moves`
- `engine-id-name`
- `engine-id-name-clear`
- `engine-id-name-close`
- `engine-id-name-field`
- `engine-id-name-save`
- `engine-id-new`
- `engine-id-new-close`
- `engine-id-reassign`
- `engine-id-reassign-close`
- `engine-id-version-none`
- `engine-id-write`
- `engine-ids`
- `engine-ids-adapter-revert`
- `engine-ids-adapter-status`
- `engine-ids-assemblies`
- `engine-ids-commands`
- `engine-ids-delete`
- `engine-ids-fold`
- `engine-ids-install`
- `engine-ids-launch`
- `engine-ids-launch-badge`
- `engine-ids-launch-detail`
- `engine-ids-launch-edit`
- `engine-ids-launch-open`
- `engine-ids-launch-warn`
- `engine-ids-missing`
- `engine-ids-name`
- `engine-ids-new`
- `engine-ids-note`
- `engine-ids-number-note`
- `engine-ids-offered`
- `engine-ids-reassign`
- `engine-ids-refusal`
- `engine-ids-row`
- `engine-ids-rule`
- `engine-ids-table`
- `engine-ids-weight-formats`
- `engine-install-copy`
- `engine-install-copy-failed`
- `engine-install-link`
- `engine-install-link-hint`
- `engine-install-machine`
- `engine-install-no-machine`
- `engine-install-refusal`
- `engine-install-text`
- `engine-menu-block`
- `engine-menu-params`
- `engine-model`
- `engine-model-reserve`
- `engine-move`
- `engine-move-close`
- `engine-move-find`
- `engine-move-says`
- `engine-move-to`
- `engine-moves`
- `engine-moves-act`
- `engine-moves-answer`
- `engine-moves-hidden`
- `engine-moves-line`
- `engine-moves-unread`
- `engine-offers-changed`
- `engine-offers-check`
- `engine-offers-decline`
- `engine-offers-empty`
- `engine-offers-list`
- `engine-offers-reading`
- `engine-offers-refusal`
- `engine-offers-row`
- `engine-offers-take`
- `engine-package`
- `engine-remove`
- `engine-remove-close`
- `engine-shelf`
- `engine-ticks-all`
- `engine-ticks-cancel`
- `engine-ticks-do`
- `engine-ticks-note`
- `engine-ticks-refusal`
- `engine-ticks-row`
- `engine-tile`
- `engine-tile-menu`
- `engine-tile-name`
- `engine-tile-said`

**engines**
- `engines-card`
- `engines-card-act`
- `engines-card-band`
- `engines-card-band-note`
- `engines-card-danger`
- `engines-card-note`
- `engines-card-offer`
- `engines-card-panel`
- `engines-card-params`
- `engines-card-params-open`
- `engines-card-provenance`
- `engines-card-remove`
- `engines-card-tab`
- `engines-card-trial`
- `engines-card-versions`
- `engines-frozen`
- `engines-frozen-why`
- `engines-group`
- `engines-incidents`
- `engines-incidents-count`
- `engines-incidents-open`
- `engines-job-filter`
- `engines-list`
- `engines-list-none`
- `engines-machine`
- `engines-machines`
- `engines-page`
- `engines-runtime`
- `engines-runtime-move`
- `engines-search`
- `engines-trial-box`
- `engines-trial-gate`
- `engines-trial-lines`
- `engines-trial-stage`
- `engines-trial-why`
- `engines-version-delete`
- `engines-version-error`
- `engines-version-foot`
- `engines-version-ids-hint`
- `engines-version-ids-link`
- `engines-version-in-use`
- `engines-version-machine`
- `engines-version-newer`
- `engines-version-note`
- `engines-version-refusal`
- `engines-version-row`
- `engines-version-takes`
- `engines-version-trial`
- `engines-version-trial-caches`
- `engines-version-trial-figures`
- `engines-version-trial-row`
- `engines-version-trial-run`
- `engines-version-why`

**fit**
- `fit-grid`
- `fit-grid-empty`
- `fit-grid-engines`
- `fit-grid-filter`
- `fit-grid-reset`
- `fit-grid-search`

**fold**
- `fold-pin`
- `fold-unpin`

**hardware**
- `hardware-array-axis`
- `hardware-array-bar`
- `hardware-array-bars`
- `hardware-array-fill`
- `hardware-array-frame`
- `hardware-array-legend`
- `hardware-array-mark`
- `hardware-array-measured`
- `hardware-array-member`
- `hardware-array-members`
- `hardware-array-part-of`
- `hardware-array-read`
- `hardware-array-rule`
- `hardware-array-total`
- `hardware-array-write`
- `hardware-back`
- `hardware-board`
- `hardware-error`
- `hardware-hint`
- `hardware-legend-flag`
- `hardware-legend-route`
- `hardware-link`
- `hardware-measure`
- `hardware-measure-start`
- `hardware-measure-step`
- `hardware-node`
- `hardware-note-cancel`
- `hardware-note-edit`
- `hardware-note-input`
- `hardware-note-save`
- `hardware-nothing`
- `hardware-page`
- `hardware-panel`
- `hardware-panel-link`
- `hardware-path`
- `hardware-paths`
- `hardware-route`
- `hardware-route-clear`
- `hardware-route-drag`
- `hardware-silent`
- `hardware-slot`
- `hardware-slot-badge`
- `hardware-slot-clear`
- `hardware-slot-other`
- `hardware-slot-scheme`
- `hardware-slot-status`
- `hardware-slot-unknown-board`
- `hardware-slot-value`

**header**
- `header`
- `header-app-title`
- `header-back`
- `header-benchmarks`
- `header-engines`
- `header-hardware`
- `header-hardware-link`
- `header-hardware-machine`
- `header-hardware-menu`
- `header-hardware-open`
- `header-hf`
- `header-lang-current`
- `header-lang-menu`
- `header-lang-open`
- `header-machine`
- `header-machines`
- `header-machines-menu`
- `header-machines-note`
- `header-machines-open`
- `header-models`
- `header-page-subtitle`
- `header-page-title`
- `header-pages`
- `header-params`
- `header-quants`
- `header-routing`
- `header-tokens`
- `header-user-chip`
- `header-user-logout`
- `header-user-menu`
- `header-user-menu-open`
- `header-user-name`
- `header-user-security`
- `header-version-branch`

**hf**
- `hf-bench-panel`
- `hf-bench-refresh`
- `hf-bench-toggle`
- `hf-capability-filter`
- `hf-checkpoint`
- `hf-checkpoint-download`
- `hf-checkpoint-verified`
- `hf-confirm`
- `hf-confirm-cancel`
- `hf-confirm-ok`
- `hf-disk-card`
- `hf-dock`
- `hf-download-cancel`
- `hf-download-comment`
- `hf-download-comment-input`
- `hf-download-discard`
- `hf-download-dismiss`
- `hf-download-interrupted`
- `hf-download-job`
- `hf-download-open-page`
- `hf-download-repo`
- `hf-download-resume`
- `hf-download-start`
- `hf-downloads`
- `hf-downloads-toggle`
- `hf-fetch-new`
- `hf-file`
- `hf-file-check`
- `hf-file-delete`
- `hf-file-in-library`
- `hf-fits`
- `hf-frontier`
- `hf-frontier-open`
- `hf-frontier-refresh`
- `hf-in-library`
- `hf-limit`
- `hf-load-progress`
- `hf-low-toggle`
- `hf-mask`
- `hf-other-toggle`
- `hf-other-weight`
- `hf-other-weights`
- `hf-quant`
- `hf-quants-help`
- `hf-repo`
- `hf-repo-comment`
- `hf-repo-comment-input`
- `hf-repo-star`
- `hf-result`
- `hf-search-input`
- `hf-search-partial`
- `hf-search-submit`
- `hf-selection-clear`
- `hf-selection-plan`
- `hf-selection-remove`
- `hf-selection-toggle`
- `hf-shelf-copy`
- `hf-site-link`
- `hf-size-filter`
- `hf-sort`
- `hf-sort-dir`
- `hf-star`
- `hf-tab`
- `hf-token-clear`
- `hf-token-edit`
- `hf-token-input`
- `hf-token-menu`
- `hf-token-save`
- `hf-tree-repo`
- `hf-tree-toggle`
- `hf-verify`

**host**
- `host-power-schedule-at`
- `host-power-schedule-cancel`
- `host-power-schedule-daily`
- `host-power-schedule-enabled`
- `host-power-schedule-modal`
- `host-power-schedule-next`
- `host-power-schedule-save`

**launch**
- `launch-quant-arrow`
- `launch-quant-band`
- `launch-quant-fetch`
- `launch-quant-legend`
- `launch-quant-line`
- `launch-quant-load`
- `launch-quant-row`
- `launch-quant-viewport`
- `launch-safety-state`
- `launch-safety-toggle`
- `launch-set-editor`
- `launch-set-name`
- `launch-set-save`

**live**
- `live-close`
- `live-hangup`
- `live-line`
- `live-lines`
- `live-mode`
- `live-mute`
- `live-speak`
- `live-start`
- `live-status`
- `live-window`

**llama**
- `llama-build-archive`
- `llama-build-archive-row`
- `llama-build-job`
- `llama-build-latest`
- `llama-build-move`
- `llama-build-now`
- `llama-build-panel`
- `llama-build-restore`
- `llama-build-update`
- `llama-package-chip`

**login**
- `login-error`
- `login-form`
- `login-lang`
- `login-password`
- `login-submit`
- `login-username`

**machine**
- `machine-band`
- `machine-band-errors`
- `machine-bench-peak`
- `machine-build`
- `machine-build-alias`
- `machine-build-card`
- `machine-build-cargo`
- `machine-build-change-words`
- `machine-build-check`
- `machine-build-checks`
- `machine-build-code-warning`
- `machine-build-command`
- `machine-build-dirty`
- `machine-build-empty`
- `machine-build-engine-card`
- `machine-build-engine-facts`
- `machine-build-engine-hint`
- `machine-build-engine-menu`
- `machine-build-engine-note`
- `machine-build-engine-note-open`
- `machine-build-engine-params`
- `machine-build-engine-retry`
- `machine-build-estimate`
- `machine-build-fact`
- `machine-build-flags`
- `machine-build-group`
- `machine-build-how`
- `machine-build-how-step`
- `machine-build-locked`
- `machine-build-missed`
- `machine-build-model`
- `machine-build-model-code`
- `machine-build-new-set`
- `machine-build-none`
- `machine-build-not-sent`
- `machine-build-number`
- `machine-build-part`
- `machine-build-path`
- `machine-build-phase`
- `machine-build-place`
- `machine-build-place-hint`
- `machine-build-place-line`
- `machine-build-place-move`
- `machine-build-place-part`
- `machine-build-place-part-advice`
- `machine-build-place-part-grip`
- `machine-build-place-part-lay`
- `machine-build-place-part-lock`
- `machine-build-place-part-now`
- `machine-build-place-partlist`
- `machine-build-place-parts`
- `machine-build-place-parts-total`
- `machine-build-place-service`
- `machine-build-place-volume`
- `machine-build-quant-card`
- `machine-build-quant-facts`
- `machine-build-quant-help`
- `machine-build-quant-line`
- `machine-build-query`
- `machine-build-rate`
- `machine-build-retry`
- `machine-build-save-changed`
- `machine-build-save-set`
- `machine-build-set-act`
- `machine-build-set-menu`
- `machine-build-sets`
- `machine-build-setting`
- `machine-build-settings`
- `machine-build-settings-tab`
- `machine-build-show-power`
- `machine-build-stage`
- `machine-build-star`
- `machine-build-step`
- `machine-build-switch`
- `machine-build-tab`
- `machine-build-tab-panel`
- `machine-build-talk`
- `machine-build-talk-fit`
- `machine-build-talk-start`
- `machine-build-text`
- `machine-build-text-add`
- `machine-build-text-box`
- `machine-build-text-cancel`
- `machine-build-text-command`
- `machine-build-text-copy`
- `machine-build-text-edit`
- `machine-build-text-input`
- `machine-build-text-link`
- `machine-build-text-more`
- `machine-build-text-save`
- `machine-build-texts`
- `machine-build-to-engine`
- `machine-build-trust-code`
- `machine-build-trust-now`
- `machine-build-undo`
- `machine-build-version`
- `machine-edge-drawer`
- `machine-edge-panel`
- `machine-edge-tab`
- `machine-glance`
- `machine-head`
- `machine-map`
- `machine-map-block`
- `machine-map-call`
- `machine-map-config`
- `machine-map-engine`
- `machine-map-grip`
- `machine-map-group`
- `machine-map-lane`
- `machine-map-legend`
- `machine-map-legend-other`
- `machine-map-metric`
- `machine-map-more`
- `machine-map-say`
- `machine-map-shelf`
- `machine-map-stopped`
- `machine-map-total`
- `machine-menu`
- `machine-missing`
- `machine-missing-back`
- `machine-model`
- `machine-model-choose`
- `machine-model-context`
- `machine-model-ctx`
- `machine-model-fits`
- `machine-model-jump-hf`
- `machine-model-jump-models`
- `machine-model-note`
- `machine-model-rate`
- `machine-model-repo`
- `machine-model-said`
- `machine-model-stop`
- `machine-models`
- `machine-models-filter`
- `machine-models-find`
- `machine-models-job`
- `machine-models-none`
- `machine-models-sort`
- `machine-models-strip`
- `machine-open`
- `machine-peak-forget`
- `machine-pick`
- `machine-plan-cancel`
- `machine-plan-start`
- `machine-quant-card`
- `machine-quant-chip`
- `machine-quant-help`
- `machine-ram-limit-words`
- `machine-side`
- `machine-side-activity`
- `machine-side-disk`
- `machine-train-apply`
- `machine-train-discard`
- `machine-train-line`
- `machine-train-reason`
- `machine-train-retry`

**model**
- `model-file-stale`
- `model-fit`
- `model-fit-add`
- `model-fit-off`
- `model-fit-pick`
- `model-fit-pop`
- `model-fit-star`
- `model-fits`
- `model-in-library`
- `model-job-asr`
- `model-job-embed`
- `model-job-llm`
- `model-job-robot-policy`
- `model-job-speech-translate`
- `model-job-translate`
- `model-job-tts`
- `model-job-voice-chat`
- `model-mark-count`
- `model-rate-box`
- `model-rating`

**models**
- `models-comment`
- `models-comment-add`
- `models-comment-cancel`
- `models-comment-edit`
- `models-comment-input`
- `models-comment-save`
- `models-delete-selected`
- `models-filter`
- `models-filter-clear`
- `models-filter-empty`
- `models-filters`
- `models-fits`
- `models-folder-item`
- `models-fresh-auto`
- `models-fresh-check`
- `models-fresh-get`
- `models-fresh-keep`
- `models-fresh-stamp`
- `models-hf-open`
- `models-import`
- `models-incoming-row`
- `models-job-filter`
- `models-jobs`
- `models-library-file`
- `models-machine-places`
- `models-model-select`
- `models-move-branch`
- `models-move-dest`
- `models-move-dismiss`
- `models-move-menu`
- `models-move-open`
- `models-move-progress`
- `models-move-selected`
- `models-move-stayed`
- `models-move-stop`
- `models-move-target`
- `models-moves-summary`
- `models-note`
- `models-note-add`
- `models-note-cancel`
- `models-note-chip`
- `models-note-edit`
- `models-note-input`
- `models-note-save`
- `models-notes-unknown`
- `models-params`
- `models-params-add`
- `models-params-cancel`
- `models-params-edit`
- `models-params-input`
- `models-params-save`
- `models-path-cancel`
- `models-path-edit`
- `models-path-edit-row`
- `models-path-input`
- `models-path-save`
- `models-path-value`
- `models-picked-summary`
- `models-place-all`
- `models-place-card`
- `models-place-open`
- `models-places-error`
- `models-places-machines`
- `models-places-none`
- `models-quants-help`
- `models-rate`
- `models-rename-dismiss`
- `models-rename-done`
- `models-rename-open`
- `models-rename-progress`
- `models-rename-stayed`
- `models-rename-stop`
- `models-row-jobs`
- `models-row-window`
- `models-search`
- `models-selection`
- `models-shelf-copy`
- `models-staged-download`
- `models-staged-progress`
- `models-staged-revert`
- `models-store`
- `models-store-add`
- `models-store-add-cancel`
- `models-store-add-open`
- `models-store-add-path`
- `models-store-add-row`
- `models-store-files`
- `models-store-meta`
- `models-store-remove`
- `models-store-repath`
- `models-store-repath-cancel`
- `models-store-repath-input`
- `models-store-repath-row`
- `models-store-repath-save`
- `models-store-state`
- `models-store-why`
- `models-store-why-command`
- `models-stores`
- `models-stores-error`
- `models-summary`
- `models-summary-bar`
- `models-summary-facts`
- `models-tree`
- `models-tree-group`
- `models-tree-group-toggle`
- `models-tree-head`
- `models-unused-select-all`
- `models-unused-summary`
- `models-window-filter`
- `models-windows`

**night**
- `night-model`

**node**
- `node-cache`
- `node-cache-budget`
- `node-cache-clear`
- `node-cache-delete`
- `node-cache-dir`
- `node-cache-dir-change`
- `node-cache-dir-remove`
- `node-cache-figures`
- `node-cache-fold`
- `node-cache-foreign`
- `node-cache-keep`
- `node-cache-library`
- `node-cache-library-set`
- `node-cache-limit-max`
- `node-cache-move-error`
- `node-cache-moving`
- `node-cache-off`
- `node-cache-on`
- `node-cache-through`
- `node-cache-work`
- `node-cache-work-apart`
- `node-cache-work-budget`
- `node-cache-work-disk`
- `node-cache-work-fast`
- `node-cache-work-hdd`
- `node-cache-work-remove`
- `node-cache-work-set`
- `node-cache-work-short`
- `node-cache-work-wear`
- `node-caravan`
- `node-cell-filter`
- `node-compute-waiting`
- `node-disconnect`
- `node-disk-low`
- `node-driver-warning`
- `node-engine`
- `node-engine-busy`
- `node-engine-data`
- `node-engine-data-dir`
- `node-engine-delete`
- `node-engine-expose`
- `node-engine-job`
- `node-engine-missing`
- `node-engine-server-busy`
- `node-engine-start`
- `node-engine-stop`
- `node-engine-unload`
- `node-engine-vram`
- `node-gpu-card`
- `node-gpu-cards`
- `node-heat`
- `node-hide-idle`
- `node-memory-squeeze`
- `node-power-schedule`
- `node-poweroff`
- `node-reboot`
- `node-scout-old`
- `node-scout-silent`
- `node-scout-update`
- `node-scout-waiting`
- `node-strata`

**on-demand**
- `on-demand-cell-enable`
- `on-demand-cell-note`
- `on-demand-cell-refusal`
- `on-demand-cell-start`
- `on-demand-list-add`
- `on-demand-list-add-refused`
- `on-demand-list-cancel`
- `on-demand-list-delete`
- `on-demand-list-drop`
- `on-demand-list-end`
- `on-demand-list-figures`
- `on-demand-list-group`
- `on-demand-list-leave`
- `on-demand-list-menu`
- `on-demand-list-note`
- `on-demand-list-out`
- `on-demand-list-panel`
- `on-demand-list-refused`
- `on-demand-list-row`
- `on-demand-list-save`
- `on-demand-list-switch`
- `on-demand-list-switch-refused`
- `on-demand-list-voice`
- `on-demand-list-why`

**param**
- `param-group-editor`
- `param-group-name`
- `param-group-save`

**params**
- `params-eid`
- `params-eid-link`
- `params-eid-none`
- `params-list`
- `params-page`
- `params-page-note`
- `params-strip`
- `params-unread`

**pb**
- `pb-account`
- `pb-account-issues`
- `pb-account-state`
- `pb-add-model`
- `pb-add-pool`
- `pb-add-row`
- `pb-arrange`
- `pb-cables`
- `pb-choice`
- `pb-choose-close`
- `pb-choose-note`
- `pb-choose-query`
- `pb-chooser`
- `pb-client`
- `pb-client-ask`
- `pb-client-builtin`
- `pb-client-copy`
- `pb-client-count`
- `pb-client-deny`
- `pb-client-links`
- `pb-client-miss`
- `pb-client-misses`
- `pb-client-misses-badge`
- `pb-client-name`
- `pb-client-name-open`
- `pb-client-name-panel`
- `pb-client-probe`
- `pb-client-probe-model`
- `pb-client-tests`
- `pb-clients`
- `pb-deny`
- `pb-deny-by-source`
- `pb-deny-chip`
- `pb-deny-close`
- `pb-deny-done`
- `pb-deny-group`
- `pb-deny-item`
- `pb-deny-more`
- `pb-deny-none`
- `pb-deny-open`
- `pb-deny-query`
- `pb-deny-still`
- `pb-deny-unread`
- `pb-direct`
- `pb-direct-count`
- `pb-direct-row`
- `pb-dock`
- `pb-dock-body`
- `pb-dock-cell`
- `pb-dock-client`
- `pb-dock-empty`
- `pb-dock-fact`
- `pb-dock-facts`
- `pb-dock-foot`
- `pb-dock-id`
- `pb-dock-levels`
- `pb-dock-pool`
- `pb-dock-say`
- `pb-dock-side`
- `pb-dock-step`
- `pb-dock-switch`
- `pb-dock-why`
- `pb-dock-work`
- `pb-entry`
- `pb-history`
- `pb-history-toggle`
- `pb-kind`
- `pb-limits`
- `pb-machine`
- `pb-machine-cells`
- `pb-marks-key`
- `pb-model`
- `pb-model-closed`
- `pb-model-grab`
- `pb-model-level`
- `pb-model-remove`
- `pb-model-schedule`
- `pb-model-size`
- `pb-model-switch`
- `pb-model-unused`
- `pb-model-work`
- `pb-models`
- `pb-models-none`
- `pb-more`
- `pb-move`
- `pb-move-client`
- `pb-move-delete`
- `pb-move-done`
- `pb-move-keep`
- `pb-move-sets`
- `pb-move-twin`
- `pb-no-clients`
- `pb-no-models`
- `pb-no-pools`
- `pb-pick-close`
- `pb-pick-model`
- `pb-pick-note`
- `pb-pick-query`
- `pb-pick-typed`
- `pb-picker`
- `pb-pool`
- `pb-pool-copy`
- `pb-pool-delete`
- `pb-pool-name`
- `pb-pool-nobody`
- `pb-pool-turns`
- `pb-pool-window`
- `pb-pool-window-auto`
- `pb-pool-window-stated`
- `pb-pools`
- `pb-probe`
- `pb-probe-close`
- `pb-probe-status`
- `pb-proxy`
- `pb-proxy-silent`
- `pb-pull-model`
- `pb-queue`
- `pb-queue-chip`
- `pb-queue-edit`
- `pb-queue-field`
- `pb-queue-mute`
- `pb-queue-panel`
- `pb-queue-settings`
- `pb-queue-side`
- `pb-queue-slot`
- `pb-queue-wait`
- `pb-queue-why`
- `pb-reader`
- `pb-reader-block`
- `pb-reader-bypass`
- `pb-reader-note`
- `pb-route`
- `pb-row`
- `pb-row-next`
- `pb-row-remove`
- `pb-row-word`
- `pb-schedule`
- `pb-schedule-add`
- `pb-schedule-cell-note`
- `pb-schedule-close`
- `pb-schedule-enabled`
- `pb-schedule-grid`
- `pb-schedule-needs-window`
- `pb-schedule-no-windows`
- `pb-schedule-now`
- `pb-schedule-save`
- `pb-schedule-window`
- `pb-schedule-zone`
- `pb-settings`
- `pb-settings-panel`
- `pb-swap`
- `pb-tile`
- `pb-tile-card`
- `pb-tile-news`
- `pb-tile-note`

**pool**
- `pool-add-step`
- `pool-board`
- `pool-card`
- `pool-delete`
- `pool-empty`
- `pool-levels-legend`
- `pool-loose`
- `pool-loose-account`
- `pool-name`
- `pool-new-first`
- `pool-none`
- `pool-settings`
- `pool-step`
- `pool-step-account`
- `pool-step-cancel`
- `pool-step-check`
- `pool-step-connect`
- `pool-step-custom`
- `pool-step-list-state`
- `pool-step-model`
- `pool-step-name`
- `pool-step-query`
- `pool-step-remove`
- `pool-step-submit`
- `pool-step-window`
- `pool-stop`
- `pool-switch`

**provider**
- `provider-add`
- `provider-edit`
- `provider-glance`
- `provider-group`
- `provider-group-add`
- `provider-group-empty`
- `provider-group-remove`
- `provider-none`
- `provider-resets`
- `provider-state`

**quants**
- `quants-anatomy`
- `quants-band`
- `quants-band-note`
- `quants-bands`
- `quants-chip`
- `quants-compare`
- `quants-compare-side`
- `quants-count`
- `quants-family`
- `quants-family-chip`
- `quants-find`
- `quants-format`
- `quants-formats`
- `quants-intro`
- `quants-legend-group`
- `quants-legend-head`
- `quants-legend-row`
- `quants-name`
- `quants-nothing`
- `quants-page`
- `quants-row`
- `quants-rows`
- `quants-search`
- `quants-table`

**qwen**
- `qwen-night`

**route**
- `route-caller`
- `route-context`
- `route-context-line`
- `route-context-model`
- `route-context-prefer`
- `route-detail-delete`
- `route-detail-tab`
- `route-latency`
- `route-latency-row`
- `route-model`
- `route-model-card-link`
- `route-model-lock`
- `route-state`
- `route-wait`

**routing**
- `routing-cable`
- `routing-cables`
- `routing-canvas`
- `routing-consumer-key`
- `routing-entry`
- `routing-entry-copy`
- `routing-entry-off`
- `routing-entry-port`
- `routing-entry-setup`
- `routing-entry-why`
- `routing-fit`
- `routing-input-wait`
- `routing-model-queue`
- `routing-model-queue-toggle`
- `routing-node`
- `routing-onerror-same`
- `routing-out-state`
- `routing-palette-add`
- `routing-queue-setting`
- `routing-queue-settings`
- `routing-queue-settings-toggle`
- `routing-quiet-cells`
- `routing-save-status`
- `routing-unassigned`
- `routing-unclaimed`

**scout**
- `scout-add-address`
- `scout-add-connect`
- `scout-add-find`
- `scout-add-open`
- `scout-add-port`
- `scout-add-status`
- `scout-find`
- `scout-find-connect`
- `scout-find-list`
- `scout-find-networks`
- `scout-find-row`
- `scout-find-run`
- `scout-install`
- `scout-install-command`
- `scout-install-copy`
- `scout-install-note`
- `scout-install-platforms`

**server**
- `server-step-down`
- `server-step-up`

**setup**
- `setup-form`
- `setup-password`
- `setup-password-repeat`
- `setup-submit`
- `setup-username`

**spend**
- `spend-cost`

**sub**
- `sub-meter`
- `sub-meter-stop`
- `sub-meters`
- `sub-usage-banner`
- `sub-usage-loading`

**system**
- `system-controller-info`
- `system-diag-checks`
- `system-diag-service-repair`
- `system-driver-auto-check`
- `system-driver-auto-install`
- `system-driver-check`
- `system-driver-log`
- `system-driver-summary`
- `system-driver-update`
- `system-gc-close`
- `system-gc-delete`
- `system-gc-list`
- `system-gc-modal`
- `system-gc-open`
- `system-gc-select-all`
- `system-gc-selected`
- `system-gc-summary`
- `system-hero-stats`
- `system-llama-update-log`
- `system-security-info`
- `system-security-logout`
- `system-settings-export`
- `system-settings-file`
- `system-settings-import`
- `system-settings-info`
- `system-settings-passphrase`
- `system-settings-secrets`
- `system-tab-controller`
- `system-tab-diag`
- `system-tab-driver`
- `system-tab-security`
- `system-tab-settings`
- `system-tab-vllm`
- `system-vllm-engines`
- `system-vllm-list`
- `system-vllm-machine`
- `system-vllm-move`
- `system-vllm-package`

**talk**
- `talk-clear`
- `talk-close`
- `talk-consent`
- `talk-keep`
- `talk-keep-name`
- `talk-memory`
- `talk-mode`
- `talk-notice`
- `talk-record`
- `talk-sample`
- `talk-sample-forget`
- `talk-sample-record`
- `talk-sample-text`
- `talk-sample-use`
- `talk-say`
- `talk-system`
- `talk-text`
- `talk-timing`
- `talk-turn`
- `talk-turns`
- `talk-voice`
- `talk-voices`
- `talk-window`

**tokens**
- `tokens-about`
- `tokens-delta`
- `tokens-empty`
- `tokens-error`
- `tokens-head`
- `tokens-kind`
- `tokens-loading`
- `tokens-model`
- `tokens-order`
- `tokens-page`
- `tokens-period`
- `tokens-periods`
- `tokens-providers`
- `tokens-spark`
- `tokens-table`
- `tokens-tail`
- `tokens-total`
- `tokens-totals`
- `tokens-window`
- `tokens-window-sect`

**value**
- `value-combo`
- `value-combo-own`

**weight**
- `weight-endings`
- `weight-endings-add`
- `weight-endings-counts`
- `weight-endings-fold`
- `weight-endings-form`
- `weight-endings-hint`
- `weight-endings-note`
- `weight-endings-refused`
- `weight-endings-remove`
- `weight-endings-retry`
- `weight-endings-saved`
- `weight-endings-send`
- `weight-endings-state`
- `weight-endings-warn`
- `weight-endings-warns`
- `weight-endings-word`
- `weight-endings-words`

Repeated elements carry `data-t-id`: `cell-card` and the cell lifecycle buttons
use the cell's id (`cellId`: `c<port>` for a cell made before 2026-11-08, `c` and eight hex digits for a new one; `host:port`
until then), `routing-node` uses
the node id (`rule:…`) — or, for the two side panels, `inputs:block` and
`outputs:block` — `routing-input-wait` uses the input
port's id (`skynet:proxy:<port>` — `"skynet"` is the controller's internal id in
the data model, not a hostname), `routing-palette-add` mirrors its `data-cv-add`.

The agent accounts of System → Security (#364) show the libraries an account may download models to: `agent-stores`, its
state in `data-t-state` — `allowed`, `none-allowed` (no library is allowed: the agent cannot download), `none-known` (the
controller names no library) or `unread` (its answer has no `resources.stores`, so nothing is offered). Each box is
`agent-store`, the library's ID in `data-t-id`; a granted ID the controller does not name keeps its box, said in words.

The placement map of a llama.cpp cell (`cell-remote-placement`, 2026-10-24) says its plan in `data-t-state`: `fitted`
(llama.cpp fits by the handles), `held` (something set stops it from fitting — the note `cell-remote-placement-held`
names it in its own `data-t-state`: `off`, `layers`, `split` or `moe`), `tensor` or `unknown`. A card's lane, handle
and buttons (`-card`, `-limit`, `-all`, `-none`) carry the card's index in `data-t-id`, the KV buttons `cards` or
`ram`, and the verdict pill `cell-remote-placement-verdict` its verdict in `data-t-state`: `fits`, `spill`, `kvRam`,
`ramShort`, `over` or `unknown`. `cell-remote-placement-threads` is the RAM lane's «Use N», drawn while the cell computes
its part in RAM with fewer threads than the machine has cores; pressed, it gives the place's threads (`PLACE_THREADS`) every
core and empties `THREADS` and `THREADS_BATCH`, which held the cell to fewer (issue #127).

The speculative draft a llama.cpp cell loads (2026-11-07) is its own part of the form's estimate line, `cell-remote-draft`,
drawn only while the start loads a draft file (none for `SPEC_TYPE` none, ngram-*, an embeddings cell or no file). Its
`data-t-state` says where its weights live: `cards`, `ram` (`SPEC_DRAFT_N_GPU_LAYERS` 0), `split` (its experts in RAM by
`CPU_MOE_DRAFT`), `unknown` (its place cannot be said here, and it is counted on the cards) or `unsized` (the library has not its
file: its figure is "—", and it is in no sum).

A cell's line says the window it is set to and the most its model was trained for: `cell-row-ctx`, with `data-t-state`
`both`, `over` (set past the training — stretched), `set` or `max` (only one is known); with neither it is not drawn.

A model's comment on /models (one for all its quants, 2026-10-19) hangs on the model's own first-level row: `models-note-chip` (a 💬 on the folded row, the comment in
its tooltip) and, once the model is opened, `models-note` (the description, with `models-note-edit`) or `models-note-add` (a model with none); `models-params` and `models-comment` (the developer's recommended parameters and the owner's own comment, 1.3.688) have the same parts, and `models-rate` (`data-t-id` `<model>:like` or `:dislike`) sets its mark, which `model-rating` shows on its row, in the pickers and on /hf. The box is
`models-note-input` with `models-note-save` and `models-note-cancel`; all of them carry the model's folder in `data-t-id`, and a page that could not read the comments
draws none of them but says `models-notes-unknown` under the list. On a cell's card the comment on its model is `cell-model-note` (`data-t-id` = the cell's id) under
the cell's own note, and the cell's window shows it whole as `cell-model-note-full`.

The engine IDs a model is marked for (issue #720; they replaced the engine marks of #23) hang on the same row: `model-fits` (`data-t-id` =
the model's folder) wraps one `model-fit` chip per marked engine ID a build can run by (`data-t-id` = `<model>:<number>`, e.g.
`Qwen3.8-Flash-Next-GGUF:E2`; `data-t-state` = `auto` — seen working, set by the controller — or `manual` — said by a person), the ones seen
working first; a mark of an ID with no engine, or of a number the page's table of engine IDs does not name, draws nothing. In the opened
model's foot the same marks stand in `models-fits` (`data-t-id` = the folder) with the way to change them: each chip names the engine and has
its × `model-fit-off` (`data-t-id` = `<model>:<number>`), and `model-fit-add` («＋ Engine ID ▾», `aria-expanded`) opens `model-fit-pop` under
it — a search box (`.fit-pop-search`, no hook of its own) over a `model-fit-pick` row per engine ID a build can run by (`data-t-id` =
`<model>:<number>`, `aria-pressed` = marked), the marked ones first; a row the search does not find is `hidden`. A press on × or on a row sets
one mark or takes it off (`POST /api/model-fits` with `{model, engineId, fit}`); a mark the controller refuses says why in the page's toast,
the chips as they stood. The marks are read from `GET /api/model-fits`, the engine IDs from `GET /api/engine-ids`. The same box stands in
/hf's repository head (`hf-fits`) and in the column of the machine's Models list (`machine-model-fits`, compact: no engine's name and no ×,
«＋» alone beside the chips — a mark is taken off there by its row in the picker), and /hf's list rows show the chips as the folded row does.
A viewer sees the chips and nothing to press; a model with no marks draws no chips; a page that did not read the engine IDs offers no box.
A build of no model file (an empty `MODEL_FILE`) has no model, so no marks, and that is no error.

In Routing, a model's queue is a lane under the model's row: `routing-model-queue`
carries the model's output id in `data-t-id` and what the queue is doing in
`data-t-state` — `idle`, `running` or `waiting` (a request standing in line beats one
running). The lane is shut until `routing-model-queue-toggle` is clicked; the overflow
port is on its line either way. The queue policy — overflow point, reserve, loading
wait — is one line at the head of the SERVERS panel, `routing-queue-settings`; its three
`routing-queue-setting` fields (`data-t-id` = the field's key) are in the DOM but hidden
until `routing-queue-settings-toggle` is clicked, so a test types into them after that.

A SERVERS row whose cell is not serving says so: `routing-out-state` stands at the row's end
with the state in `data-t-state` — `stopped`, `starting`, `stopping`, `failed` or `unknown`
(no record of the cell, or a phase the board does not know); a running row has none, and the
row itself carries `data-cell-state`. A model that loads is `starting` until it answers its health (issue #751); on the pools'
board it is `up` (below). A machine's stopped cells that nothing leads to are
under one row, `routing-quiet-cells` (`data-t-id` = the machine's key), folded until clicked —
their rows are not in the DOM while it is folded. `routing-unassigned` is the head's badge of
ports that could feed this router and do not (a `<details>`: its list opens on a click, and a
port joins on a click on its row). `routing-fit` is the
canvas's ⤢ Show all, and `routing-onerror-same` is the line a 🛟 node shows when main and
backup end on one output.

Routing's card on the main board says its counts in `board-routing-counts`, with `data-t-state` `counted` (the clients and the
pools), `nowhere` (the router has no outputs and the entry calls nothing: "no outputs: requests have nowhere to go") or `none`
(no outputs, while the entry may still call a subscription's own model: "no outputs"; issue #114).

On the main board each cloud provider is a block, `provider-group` (`data-t-id` = the provider's kind:
`openai-subscription`, `openrouter`, `openai`, `anthropic`, `ollama`, `custom`), its accounts rows of it,
each a `provider-glance` (`data-t-id` = the account) with `provider-state` (`data-t-state` `ready`; `limited` — a subscription
whose last reading says OpenAI refuses its requests until a window resets, "Limit until …"; or `waiting` — not signed in, no
key), a subscription's
`provider-resets` (`data-t-state` `some`, `none` or `unknown`; a button only while one can be spent) and
`provider-edit` (⚙). `provider-group-add` adds an account to the block — a subscription opens its
sign-in code at once — and `provider-group-remove` stands only on an empty block, `provider-group-empty`
saying it is empty. `provider-add` opens the picker (`cloud-picker`), where a provider already on the
board is a `cloud-pick` tile that is `disabled`; pressing another puts it on the board as an empty block.
A key account whose operator typed a credit (⚙, "Credit left on the account") shows it under its spend line as `credit-left`
(`data-t-id` = the account; `data-t-state` `known` — a bar, "≈ $183 left of $200", with `credit-since` saying it is an estimate and
from when — or `unread` while the spend reading is not there: the figure alone, no bar), and a `credit-warn` line for each reason
the figure is too high (requests with no price; logs that do not reach back). The same line stands in the account's window.
The spend line's cost is `spend-cost` (`data-t-state` `priced` — "≈ $12 at API prices"; `partly` — the sum leaves out models the
price table does not know, named; `unknown` — no request had a price: the models named, no sum, never "≈ $0").

On Routing a machine (`pb-machine`, `data-t-id` = the machine; `data-t-state` = `silent` for one nobody hears) holds the count of its models
(`pb-machine-cells`) and a tile for each video card (`pb-tile`, `data-t-id` = `gpu-<index of its first card>`; `rest` for the models of no card and no
group), whose head is `pb-tile-card` — one for each card of a group of two — with `pb-tile-news` where something is wrong with the card in the place of
its free memory, and `pb-tile-note` for a line of words under the head: a refusal, an empty card. `on-demand-list-switch` (`data-t-id` = the group) is «Switch on»
of a group that is off; refused because an assembly outside the group holds the card, it gives its place to the two ways out
(`data-od-list-press` = `take-and-switch` and `stop-and-switch`). A model is a `pb-model` (`data-t-id` = `out:<output>`) with what it does in `data-t-state`: `live`, `held` (parked: a request brings
it up), `ask` (parked, and a request waits), `up`, `down`, `ending`, `bar` (it stands on the card of a switched-on group it is not in), `bad`, `again`, `dead`
and `unsure` (its start failed: refused for a while, tried again, refused for good, not known — the groups did not read), `goff` (its group is off), `off`,
`idle` (stopped, the groups did not read), `lost` (its machine is silent), `untold`, `gone` — the same words in `data-look` of every mark and in `data-t-state` of `pb-dock-cell`. What it takes
is `pb-model-size`; those that no pool names and nothing brings up are folded under `pb-more`.

In the pools' column `pb-proxy` holds `pb-proxy-silent` while the proxy is silent. A pool is a `pb-pool` (`data-t-id` = the pool), `pb-pool-nobody` in its
head when no row would take a request. A row is a `pb-row` (`data-t-id` = `<pool>/<row>`), its `data-t-state` the model's look or, of an account's model, the
controller's word (`ready`, `switch`, `reserve`, `quota`, `login`…), or `open`, `gone`, `closed`, `disabled`. `pb-row-next` stands in the one row that takes
the pool's next request — in none while nobody does or it is not known, nor in a pool of one row — and `pb-row-word` is what the mark leaves unsaid, its tone
in `data-t-state`: `go`, `warn`, `wait`, `mute`.

The panel under the columns is `pb-dock`, with what it is about in `data-t-state`: `client`, `pool`, `model`, `direct`, or `empty` — then `pb-dock-empty`,
with the key to the marks in `pb-marks-key`. A panel that is not pinned is `inert`: click a card before pressing anything in it. `pb-dock-id` and
`pb-dock-body` carry the card (`model:out:<output>`, `pool:<pool>`) in `data-t-id`. A machine's model is `pb-dock-cell`: its phrase `pb-dock-say`, why it does
not start `pb-dock-why`, its facts `pb-dock-fact` with the fact's key in `data-t-id` (`pbFactCard`, `pbFactHolds`, `pbFactTakes`, `pbFactLoad`,
`pbFactOn`, `pbFactYields`…), «Switch the group on» `pb-dock-switch`; its queue is `pb-queue`, or `pb-queue-mute` while the proxy is silent. A pool is
`pb-dock-pool`: each row a `pb-dock-step` (`data-t-id` and `data-t-state` as its `pb-row`) with its phrase `pb-dock-say`, and beside them
`pb-dock-side`.

On Routing's MODELS column an account's card (`pb-account`, `data-t-id` = the account) holds
only the models added to it, each a `pb-model` (`data-t-id` = `acc:<account>/<model>`); none
added — `pb-models-none`. The card's head says what the account says of itself: `pb-account-state`
(`data-t-state` = `connected` or `waiting` for a sign-in or a key). Its limits stand once, in `pb-limits`, as
`sub-meters`: a `sub-meter` for each window (`data-t-id` = its label, `data-t-state` = `known` or
`unknown` — a reading that gave no number draws a dash, not 0%), and a `sub-meter-stop` tick on it for
each level at which a model of the card stops. On a model's line: `pb-model-work` (what a key's model does,
1.3.631: `data-t-state` = `said`, its jobs' marks, or `unsaid`, a "?" — none for a subscription's or an
Anthropic key's model, whose type says it; in the model's strip `pb-dock-work` holds its "What it does"
select, in the same two states), `pb-model-switch` (its switch level),
`pb-model-level` (its pool has stepped aside, `data-t-state` = `reserve`, or stopped it, `stop`),
`pb-model-schedule`, `pb-model-unused`. `pb-add-model` stands in the card's head and is quiet until the
card is pointed at (a card with no model shows it at rest): it opens `pb-picker` in its place: type into
`pb-pick-query`, then press a `pb-pick-model` (`data-t-id` = the model) or `pb-pick-typed` (the
typed id, offered when the search finds nothing); `pb-pick-note` says what the list holds when
it shows nothing (being read, unread, no chat model, all added, no match) and `pb-pick-close`
closes it. `pb-model-remove` stands only on a model no pool's row names; it shows on hover, so
a test presses it by its hook, not by a pointer over it. Enter in `pb-pick-query` adds the first
model found and Escape closes.

The machines' shelves under the places of `/models` (issue #252) are not
scopes of the list, so they draw no buttons: `models-places-machines` is the
heading, one `models-machine-places` per machine with its id in `data-t-id`,
`models-places-none` the sentence that no machine keeps a cache, and
`models-places-error` the answer that did not come — three different facts, and
no test should tell them apart by an empty block. In the tree, `models-shelf-copy`
stands on a row whose file another machine also keeps, with the file's path in
`data-t-id`; a row the controller did not answer about at all carries no such hook.
`models-summary` says which place it summarises in its own `data-t-id` (`all`
or a store id). `models-filter` uses `moving`, `unused`, `used` or `newer`, and
the filter that is on has `aria-pressed="true"`; a filter that would keep
nothing is `disabled`. Two hooks exist only after a step: `models-store-add-row`
(its path box and buttons) after `models-store-add-open` is clicked, and the
selection bar `models-selection` is `hidden` while nothing is picked.

A model on its way (issue #47): while a live download writes a file that neither
this disk nor a library holds yet, the tree draws `models-incoming-row`
(`data-t-id` = the destination path) at its `<model>/<author>/<quant>` place —
grey and inactive, no checkbox and no move/update buttons, a "not here yet" word
and the download's own `models-staged-progress` bar. Its branches open on their
own and carry a ⬇ count of the files on their way. The row leaves when the job
ends: a finished file is picked up by the disk listing as a normal row (never
doubled), a cancelled or failed one leaves nothing behind.

What a model does and how long a context it takes (1.3.637, `model-facts.js`): the side column's `models-jobs` and `models-windows` hold the buttons `models-job-filter` (data-t-id = the job: `llm`, `embed`, `asr`, `tts`, `translate`, `speech-translate`, `voice-chat`, `robot-policy`) and `models-window-filter` (data-t-id = the least window: `131072`, `262144`, `1048576`), each with `aria-pressed`; every row of the tree carries `models-row-jobs` and `models-row-window` (data-t-id = the file's path or the branch's chain), the latter with data-t-state `known`, `unknown` (a model that takes a window in tokens and states none) or `none` (no model in the row, or a job with no window in tokens).

On the board, every engine next to a machine's cells that its chips offer
(Ollama, LM Studio — scout 2.12+) has a strip between the list's title and the
chips, always: `node-engine` with `data-t-id` `<node>:<kind>:<port>` and
`data-t-state` for how it answered — `ok`, `stopped`, `auth` (it wants a token)
or `unreachable` (its port is silent). An engine the machine does not report,
offered because a cell of the machine runs in it, is a line
`node-engine-missing` (`<node>:<kind>`) instead of the strip. The strip's
switch starts or stops the engine's server (scout 2.16+): `node-engine-start` /
`node-engine-stop`, `data-t-id` `<node>:<kind>:<port>`, beside
`node-engine-server-busy` while it runs; a switch the scout offers no act for is
`disabled`. Nothing is downloaded into an engine from the board (2026-09-27):
there is no `node-engine-pull` and no `node-engine-downloading` any more.
`node-engine-vram` says what the engine holds on the machine's cards (empty
when nothing).

What a machine's next boot does to its NVIDIA card is said at the head of its
Compute column, `node-driver-warning` (`data-t-id` `<node>:<kind>`:
`nextBootNoDriver` — a new kernel will boot without a driver Secure Boot
accepts; `rebootForDriver` — the driver installed is not the one loaded). One
line each, `role="status"`; none when there is nothing to say. A cell whose charge has passed the soft ceiling of its
own memory scope shares the same surface, `node-memory-squeeze` (`data-t-id` the cell): one line per squeezed assembly with
its figures and the words of what the squeeze means and how to fix it (cell-memory.js words both —
#183, #204), none while every cell of the machine has room under its ceiling.

The caravan's own strip comes first over the chips, `node-caravan` (`data-t-id`
`<node>:caravan`). The caravan's two model pages are in the bar of every page since
2026-10-24: `header-pages` holds `header-models` (/models), `header-hf` (/hf) and, since 1.3.684, `header-routing` (/routing) and the
list of machines, `header-machines`: `header-machines-open` opens `header-machines-menu`, read when it opens, with a `header-machine`
(`data-t-id` the machine) for each or a `header-machines-note` saying why there is none. Before it, since issue #117, the way to a
machine's hardware map, `header-hardware`: on a machine's page `header-hardware-link` leads to that machine's map
(`/hardware?host=<id>`) and `header-hardware-open` is hidden; on every other page the link is hidden — it has no address until a
machine's page gives it one — and `header-hardware-open` opens `header-hardware-menu`, with a `header-hardware-machine` (`data-t-id`
the machine, to its map) for each or a `header-machines-note`. The machine page's own `machine-hardware-link` is gone. On
its own page a link carries `aria-current="page"` (the strip's `node-caravan-models` and
`node-caravan-hf`, the board's `board-pages` with `board-models-open` and `board-hf-open`,
and /hf's `hf-on-disk` are gone). The «＋ Add model» line that used to stand under the strip (`node-caravan-add`,
`data-caravan-add`) is gone with the new-cell wizard (issue #11); a stopped configuration's Start runs a model again.

Under the strip stands the machine's model cache, `node-cache`
(`data-t-id` the node; scout 2.34+ — a machine whose scout reports no cache has no
such line): `node-cache-keep` is the box that says how many of the last models the
cache keeps, `1` to `5` (`data-cache-keep` the node; a change goes to the scout at
once and it deletes the older models' files) — on a scout of 2.38, `node-cache-budget`
in its place, the number box of GB (`data-cache-budget` the node; empty while none is
chosen) — `node-cache-figures` what the cache holds and what the disk has left (empty
when the scout measured neither), and on a scout of 2.38 `node-cache-dir`, the folder
the cache is in, with `node-cache-dir-change` (`data-cache-dir` the node), which asks
the new folder in the prompt window and then confirms in the confirm window. When the
cache folder holds files that the scout did not download — copied by hand, or there
before the scout kept a record; it never deletes them by itself — a second line,
`node-cache-foreign`, says how many and how big, and `node-cache-delete`
(`data-cache-delete-foreign` the node) asks, in the board's confirm window, and
deletes them only if they are still the size the window named. On the machine's own page the off cache folds to its compact line (issue #61): `node-cache-fold` is the caret that opens it into the disk and the rows, or folds it back (`data-cache-fold` the node; the fold survives the redraws).

`node-disk-low` (`data-t-id` the node) is the sign in a machine's head — on the main board's glance and
on the machine's own card, right after the scout-old chip — that the disk of its model cache is used
90 % or more: «⚠ disk 94% full» (scout 2.34+; none when the scout did not measure the disk). Its tip
holds the rule, not the figures; the percent is patched in place.

Right under an engine's strip, over the chips and whichever of them is pressed,
the models it holds that no cell serves stand on a shelf, `engine-shelf`
(`<node>:<kind>`), one line each, `engine-model` with
`data-t-id` `<node>:<kind>:<model>`. A line's `engine-model-reserve` ("+", the
same id) reserves a new cell with that model, with no dialog;
when the pressed chip would hide the new cell, the engine's chip is pressed
instead (`node-cell-filter` `<node>:<kind>`, `aria-pressed="true"`). "+" is
`disabled` while a cell is being reserved on the machine or an act runs on
the model. A model held outside any cell has `node-engine-unload`; an Ollama
model that is not loaded has `node-engine-delete`, asked through a danger dialog;
both with the line's id, replaced by `node-engine-busy` while the act runs. A
model the engine types other than a chat model has its job, `node-engine-job`,
`data-t-id` the job (`embed`). No model is loaded from the board: a cell in its
engine loads it when it starts. A model made a router output before that keeps
its switch `node-engine-expose` on the strip (`data-t-id` the output's id
`eng:<hash>`, `aria-pressed="true"`) to turn it off.

## Hooks that carry a value but are never visible

Some controls are a hidden native `<input>`/`<select>` under a custom widget, or
a container the current runner does not use. Their hook still reports the value
— `inputValue()` works on a hidden select — but **a visibility assertion on them
can never pass**, and that is not a defect to chase.

| hook | what it is | how to use it |
|---|---|---|
| `cell-remote-model` | native `<select>` under the model picker | read the value |
| `cell-remote-model-picker` | the visible widget above it | click this |
| `cell-remote-runner` | hidden input holding the chosen runner | read the value |
| `cell-remote-runner-tab` (+`data-t-id`) | the visible tabs | click these |
| `cell-remote-card` (+`data-t-id` = the card's number) | the one-card chips under the compute tile, on a machine with two cards or more, for a runner that runs on one card (`oneCard` in the registry) | click one: it writes `CUDA_VISIBLE_DEVICES=<n>` into the cell's ENV (the box itself stays hidden for these runners); the chip lit is the pinned card |
| `cell-remote-whisper-model`, `cell-remote-moonshine-model` | hidden carriers — the size / language is chosen in the SHARED model picker | read the value |
| `board-gpus-lane` | a GPU mini-summary `nodes.css` hides on purpose — redundant with the node card's own GPU rows | read the values; it has no landmark role for the same reason |

## Landmark regions

The panels and lanes carry `role="region"` with a name, so they can be reached
as `getByRole('region', { name })` and a keyboard user can jump between them:

| page | region name | source of the name |
|---|---|---|
| `/` | Pools, Machines, Clients | the section's own `<h2>` |
| `/system` | Controller, vLLM runner, GPU driver, Security, Settings file, Diagnostics | the panel's own `<h2>`/`<h3>` |
| `/models` | Model files; the side column's `navigation` landmarks Model stores and List filters | their own string (no heading exists) |
| `/routing` | Routing graph | its own string |

Eight of the eleven are named by `aria-labelledby` pointing at the heading a
sighted user already reads, so the name follows the interface language — under
`?lang=ru` the region is `Пулы`, not `Pools`. Locate by
role+name only when the language is pinned; otherwise the `data-t` hook is
still the stable address.

**`/system` regions live on tabs.** Only the active tab's panel is in the
accessibility tree — `getByRole('region', { name: 'Security' })` is 0 until
that tab is selected, and 1 after. That is correct behaviour, not a defect.

**Board cards may be folded - but not for automation.** An agent row still floats its card on hover and pins on click. A folded cell
row navigates to `/machine?host=...&cell=...&tab=...`, where rack and legend picks show the same saved assembly in the launch block. There is
no cell-window overlay, and since issue #104 (stage 2) no window under the block either: the block itself is the assembly's —
`machine-build` with `data-t-id` = the cell id and `data-t-state` = `cell` — with its own path (`machine-build-path`, its state line
`machine-build-phase` read off its power switch: `running`, `starting`, `stopping`, `stopped`, `ready`, `nofit`, `error`, `broken`,
`unknown`) and stage (`machine-build-stage`, `data-t-id` = the node shown, `power` first — a click on any assembly opens its Power node, issue
#676). In `running`, the heading and `.launch-path-lamp.is-on` remain and `.launch-path-says` is absent (#738).
The link's `tab` opens a node: `talk` and `log` the Power node on that tab, `overview` and `power` the Power node on the tab it last showed,
`description`, `params` and `comment` the Model node, `settings` the Settings node, `engine` its own; a node's own name opens it.
The Power node (issue #676) is a row of facts over one card with two tabs. The row's `machine-build-fact`s have the `data-t-id` `state`, `speed`,
`prompt`, `context` (`window`, the length of sound it hears at once, for a speech assembly), `gpu`, `ram` and `slots`. An assembly that does not
run has `state` alone, and one that has no such figure at all — an embedding server's speed — has no fact for it. `data-t-state` is `known` or
`unknown`; a figure nobody has said yet is `hidden` in its place, its caption with it. What explains a value — the last answer's or this moment's,
held or measured, its limit — is in its `title`, and after the value in an `.sr-only` for a reader of the screen: assert the text of the `dd`
without it. Under the row, over the card, stands what is to be known whichever tab is open: why the last start failed, `on-demand-cell-start`, the
note, the warnings, the chips of the slots. The tabs are `machine-build-tab` (`data-t-id` = `talk` — the first — or `log`, `aria-selected` on the
open one) over `machine-build-tab-panel` (`data-t-id` = the tab shown); the other tab's panel is not in the page. `cell-details-panel` adds
`:talk` or `:log` in it, and `:settings` in the Settings node. The Talk tab is `machine-build-talk`: `data-t-state` = `now` for one that runs,
`write` for a standing one of a switched-on on-demand group (issue #746), `comes` for one on its way or not answering, `later` for one that stands
— with its start, `machine-build-talk-start` (the power switch's own press), withheld where it does not fit, the reason in numbers under
`machine-build-talk-fit` — and `none` for one that cannot be talked to.
In the Engine and the Quant node `machine-build-part` (`data-t-id` = `change`) says how the engine or the quant is changed. Beside its words stand
the two switches they name as their own presses, `machine-build-switch` (`data-t-id` = `power` or `fix`, `data-t-state` = the switch's own state; issue #279, the owner's variant 3): a press
allowed carries the rail toggle's action, one not allowed is `disabled` and says why in its title. The Engine node (issue #748) is the row
`machine-build-engine-facts` (`data-t-id` = the engine ID's number, "" while none is known) and the card `machine-build-engine-card`. The row's
`machine-build-fact`s have the `data-t-id` `engine`, `version`, `job` (the type), `host` (only where the machine lacks the version), `fit` (how the ID
did with the model) or, in its place, `model` (the engine picks its own), and `address`; `data-t-state` is `known`, `none` (nothing there: not
marked, no engine ID), `reading` or `unread`; at the row's end `machine-build-engine-params`, the link to /params. The card's parts are
`machine-build-part`s with the `data-t-id` `versions` — a `machine-build-version` per version of the engine on the machine (`data-t-id` = the ID's
number, `data-t-state` = `own` or `other`), there only for two or more — and `change`, how the engine is changed: its words are
`machine-build-change-words` (`data-t-state` = `releasable`, `only` — there is nothing to change to, a model of one quant, and no switch —, else the power switch's state) with the same two `machine-build-switch`es, `power` there only
where its press stops the assembly. Between them stands the note on the engine, `machine-build-engine-note` (`data-t-id` = the engine, `data-t-state` =
`said`, `default` — the engine's own description, by the word its runner's row names (issue #143, InferSSD's) —, `empty`, `reading`, and `editing` or
`saving` with its box), the text the engine editor keeps (issue #52), read from the one engine store, never a second copy. It is written here too (issue #279),
by an administrator: the presses and the box are the model's texts' own — `machine-build-text-add`, `machine-build-text-edit`, `machine-build-text-box` —, each
naming the engine and the field `engineNote` (`data-model-text-for`/`data-model-text-field`). The ⋯ at the foot of its path is `cell-details-more`, its menu `cell-details-menu`, its items
`cell-details-item` (`:boot`, `:copy`, `:detail`, `:note`, `:delete`); the foot's `machine-build-number` is its one number, the record's.
Memory has no node or duplicate editor. The node pressed, the tab of the Power node and pending input survive polling, each assembly's its own.
The Model node reads the assembly's own model, independently of the model selected for a new launch.
The model's one pair of jump links (`machine-model-jump-models`, `machine-model-jump-hf`) stands in the header of the cell's window, and in the
Model node's facts for the assembly being built (issues #41, #104), not in Description; `cell-details-link` is gone with the duplicate pair.
`cell-details-more` opens `cell-details-menu`, with `cell-details-item` ids `:boot`, `:copy` when an address exists, `:detail` and `:delete`.
Autostart retains `aria-checked`; disabled actions retain their reason. Command details open inside Settings. The original cell settings
editor, Apply/Discard, log and chat hooks remain in use.

Under the reported events, the Log tab of a cell with a process of its own (not
a port with no model, not a cell in an engine) shows the server's own log,
`cell-log` (1.3.623, `data-t-state` idle, loading, ok or error): it is read from
the machine when its tab comes onto the page (`cell-log-show` reads it, or again
after a refusal), `cell-log-run` picks a run — the present one or an earlier one the
scout kept — `cell-log-refresh` reads the chosen run again, and `cell-log-lines`
holds the lines. While the cell runs and its present run is shown, the poll
reads it again every five seconds. With the Talk tab open nothing asks for a log
(issue #676): a test counts no request to `/api/cell-log`. While the read a person
asked for is under way the section is `aria-busy`, and its presses stay live.
A chat cell (its runner answers a text chat and its job is a chat — not an
embedding server; a model in Ollama or LM Studio too since 1.3.643, while its
cell runs and has said it is a chat) has a text chat in its Talk tab, `cell-chat` (1.3.624,
`data-t-state` idle, busy while an answer is awaited, waiting while a message waits its
turn in the queue of an on-demand group, off while the cell cannot be written to): `cell-chat-draft` is the message box (Enter sends, Shift+Enter is a
new line), `cell-chat-send` and `cell-chat-clear` its buttons — off has no box, but for one that holds the person's words, files or cursor,
and its `cell-chat-send` is shut (issue #746) —, and each message
is a `cell-chat-turn` with `data-t-state` user, answer or error. The talk and
the typed draft survive the board's repaint. A file or picture pasted into the
box (issue #42) is attached, not sent yet: `cell-chat-attach` holds the preview
(a picture as a thumbnail, another file as its name and size), each with a
`cell-chat-attach-remove` to take it back out; a sent message's turn keeps what
was attached. The controller reads a picture only as the cell's modalities say
it reads pictures, and says so in words when it does not. The section says what
the model takes and gives (issue #179) in a `cell-chat-facts` line — pictures
named when the cell said it reads them, asked as «pictures?» when it said
nothing, refused in human words when it said it does not — and a model that may
take pictures gets `cell-chat-attach-pick`, a file picker beside the box.
An assembly of a switched-on on-demand group is written to stopped or not (issue #746). `cell-chat-over` holds the words over the box
(`data-t-state` = `free`, `busy`, `stuck` — too little memory even with everybody off the card, and the caravan takes nobody off —, `starting`, `loading`, `leaving`, `held`, `none`,
`failed`, `quiet` — the entry does not answer —, `silent` — the machine does not); a running one has none. A message that waits is `cell-chat-wait` (`data-t-id` = the assembly, `data-t-state` = `queue` while
it waits its turn, `loading` while its model comes onto the card), with `cell-chat-cancel` in it and either the strip `pb-swap`, the same as
Routing's, or the reason in words, `cell-chat-why`; both, where the model's last start failed: `cell-chat-why` says why under the strip. How a message without an answer ended is `cell-chat-refused`, over the box that holds its
text again: `data-t-state` = `cancelled`, `failed`, `limit`, `off`, `removed`, `deleted`, `left`, `unknown` (the caravan started again), `thrown`
(it was not taken at all), `nobody` (nor could it be: the model stands, and its group was switched off or lost it a moment before) or `answer` (the
model refused it). `cell-chat-status` is the page's one live region for all of it: it is told once that a
message waits, that its model comes, how it ended, and never the seconds.
The «Settings» step of a saved assembly (issue #752) is the room `cell-settings` (`data-t-id` = the assembly): `data-t-state` = `open` while the form
holds the assembly, `idle` while the settings are only read. The step takes the form by itself, whatever opened it — the node, a link with `tab=settings`, a
press on the board, a reload of the page. It stays `idle` in two cases: `cell-settings-shut` says why nothing may be changed now (`data-t-state` = the
key of its words), or the form holds another assembly with edits not applied, and then `cell-settings-open` «Edit here» stands beside the words.
Over the card stand a `machine-build-fact` each for `engine-id`, `set` and `advice` (no such fact where the model advises nothing), the search
`cell-settings-query`, the tabs `cell-settings-tab` (`:set` or `:all`, `aria-pressed`), and what may be done: `cell-settings-save-set`,
`cell-settings-add` (both an administrator's) and `cell-settings-fields`. The last puts the service fields, `cell-settings-fields-host` (`data-t-state` = `idle` or `open`),
in the table's place, and pressed again brings the table back. The engine ID in its fact is the press `cell-settings-engine-id` (`data-t-state` = `closed` or
`open`): it opens the list of engine IDs as the card's first part (`cell-settings-pick`, `cell-settings-trial`, `cell-settings-take`, issue #748).
The table is a `cell-settings-group` per group (`:main` is «Main», else the ID of a group of /params, `:off` the switches that are off, `:unplaced` the
advice no setting takes, with a `cell-settings-unplaced` a flag) and in it a `cell-settings-alias` per setting (`data-t-state` = `set`, `changed`, `empty`, `refused` — a value its
template or command does not take: Apply is shut, and the reason stands in the row and in the foot —, `draft` — the value an assembly still on its fields would
take on its move, not editable —, or `unheld` — the assembly keeps no values). A row has the star `cell-settings-star`, the control, the
explanation and the words the launch command has for it. The press that takes the model's advice is `cell-settings-advice`. A list, and a number, file or text with hints (#692), draw their field as a `value-combo`
(`data-vc-kind` list or free; the field is `role=combobox`, its list `role=listbox` with `role=option` rows, `value-combo-own` is the line «or type
your own»); the comment of the value chosen is the tip of the field, and each button of a list drawn as buttons has its variant's in its own. A row the search does not
find stays on the page, hidden (`.is-away`): the caret and the rows are the same ones while the words are typed.
A setting somebody else has saved while it is edited here (issue #750) has `cell-settings-saved-now` in the place of its explanation, `data-t-id` the build and the alias's ID, the
field's name or `engine-id`: «Currently saved: 2048» in the reader's words, tied to the field by `aria-describedby`. It goes when the two words are the same again, after
«Discard» and after «Apply». A setting nobody edits here takes the new word by itself and has no such line.
Under the table, in sight however it is scrolled, stands the launch command `cell-settings-line` (`data-t-state` = `asking`, `ready`, `none`, `refused` or `unavailable`; its name
is «Launch command», after a change «New command»). `cell-settings-details` at the table's end holds the details of the build (`data-t-state` = `folded` or `open`), and in them the line about
the set the values were taken from, `cell-settings-provenance` (`data-t-state` = `absent` when the config keeps no mark of a set, `named` when the mark's set
resolves by its ID; a mark whose set was deleted draws no line at all — issue #205).
What the model's own Python code asks of the build is `cell-settings-code` (`data-t-state` = `needs`, `trusted` or `unknown`), with `cell-settings-trust`, the press that turns the trust on: an edit, saved by Apply.
An assembly of an engine that starts from alias commands, still on its fields, shows `cell-settings-draft` (`data-t-state` = `asking`, `ready`, `failed` or
`taken`); `ready` carries `data-cell-settings-draft-take`, which puts the values in the form for Apply, `failed` carries `data-cell-settings-draft-retry`. An
assembly of an engine that starts from its fields says so in the same hook, state `engine`.
While something is not applied, the foot of the step is `cell-window-dirty` (`data-t-state` = `dirty`, or `busy` from the press on Apply to the end of the save)
with `cell-window-discard` and `cell-window-apply`. Edits not applied ask before the form is filled for another cell.
After «Apply» the foot is `cell-window-saved` instead (issues #652, #752): `role="status"`, no buttons, `data-t-state` the key of its words — `saved`, or `savedAfterRestart` while the process
runs on the former settings. It stands until the board's record names another process: the next start ends it. A change gives its place back to `cell-window-dirty`, and
«Discard» brings it again. A reload of the page may end it. On the machine's page the foot stands at the lower edge of what is seen of the block: check
that both buttons can be pressed without a scroll, and that the field with the keyboard is not under them.
A browser driven by automation (`navigator.webdriver`) sees every card in full
by default, so a suite written against full cards keeps working unchanged. To
test the folded view, click `board-density` (`data-t-id` = `cells` or
`clients`) — the choice sticks in that browser's `localStorage`. A folded agent
is pinned open with `fold-pin` and folded back with `fold-unpin` (a cell has
no pin: its window replaced it). A cell's line carries a switch — the card's
▶ and ⏹ in one: `cell-row-start` while it is parked, `cell-row-stop` while it
runs, disabled (and hook-less) when it can do neither. A cell's line and its card say the memory it holds in
two badges, `cell-ram` and `cell-gpu` (1.3.583, the owner: "how much on RAM and how much on the GPU, as separate badges, even if one is not
occupied"), each with `data-t-state`: `held` (what the cell holds now), `expected` (what it should hold when it runs, "≈"), `none` (a measured
zero, or a CPU cell's GPU), `unknown` (a running cell the scout or the cards did not tell: a dash), `idle` (a parked cell with nothing to
expect: a dash) or `loading` (issue #99: a cell on its way — what its process holds so far once it runs, dashed, or a dash while nothing is
measured and nothing is expected; the window's tiles then say what its start does, not that it does not run); a port with no model has neither.
Since #183 a cell that runs wears a third chip beside them, `cell-mem-limit`: what its own memory scope holds against the ceilings that scope
was given (`⇈ 38.0G/46.0G`), with `data-t-state` `room` (under the soft ceiling — the figures are shown before the slowdown, not after),
`squeezed` (over it: the kernel takes the cell's pages back while it works, the amber of «look here now») or `unknown` (a scout before 2.50,
or a cell in no scope of its own, as on macOS: a dash, never a silent absence, and its tip says which of them, #653). The same figures stand in a tile of the cell's window and in the machine's
warning line; the warning line says the whole of it — figures, what the squeeze does to the build, and the three moves that lift it — and the
chip's hover says the same two sentences (issue #204). Every word of it is cell-memory's, said beside its figures; the places that show a squeeze
show these and write none of their own. What a squeeze is is decided once, in cell-memory.js, and nothing else weighs them again. A cell that failed (its start
ended in an error, or its process lives around a dead engine) is a red line, not a
big card (2026-10-17): its `cell-row` carries `data-t-state="failed"` and a
`cell-row-failed` word with the reason on hover, its switch still starts (parked) or
stops (broken), and the reason in full is the first thing its window shows. A cell that is
being started stays a line too (2026-10-18, the owner: "when I start a cell, do not widen it by itself"):
while its model is copied, loaded or warmed up, a thin strip `cell-row-strip` stands under
the line's name — the bar and the card's own status words (the copy: the file without the
model's name, the whole model's gigabytes and the share) — and the full card waits in the
window. A start just asked for (the switch locked and spinning) has no strip. A machine's eye over its
list of cells is `node-hide-idle` (`data-t-id` = the machine's id; the choice
sticks in `localStorage`): pressed, its cells that are not running are replaced
by a hidden mark (`data-cell-hidden`, `data-cell-hidden-by="idle"`) and their
cables are put away with them. A machine that has an engine a cell can run in
also offers chips over its cells, `node-cell-filter` (`data-t-id` =
`<machine>:all`, `:caravan`, `:ollama`, `:lmstudio`; `aria-pressed` on the
chosen one, the choice sticks in `localStorage`): the cells another launcher
runs are marked `data-cell-hidden-by="launcher"` —
a cell in trouble or in motion, one just reserved and one whose window is open
are never hidden. A cell whose model runs inside an engine (Ollama, LM Studio)
names its model in `cell-engine-model` (`data-t-id` = the cell's id), and its
window says where its requests go in `cell-window-via` (the engine's
`127.0.0.1:<port>`). A card in trouble (crash, start in progress, an agent with no
route — that one also carries `agent-no-route`) never folds; a cell that failed is the
red line described above. On a machine with two cards or more, each GPU metric of its
panel (`gpu`, `vram`, `power`, not the token speed) carries a line per card: `node-gpu-cards`
(`data-t-id` = `<machine>:<metric>`) holds one `node-gpu-card` per card (`data-t-id` =
`<machine>:<metric>:<card number>`, the number the board gives the card), with its own value
and sparkline in `data-node-metric-val` / `data-node-metric-spark` under the same id.

## Repeated elements carry their own name

`cell-card` and `cell-configure` each expose the identity their `data-t-id`
carries, by the cell's name or else its id — `Cell Qwen3-Embedding-0.6B`, `Configure: c3f9a02b1`. Before this
they were announced identically 22 and 22 times over. (`board-cell-add`, the
Reserve-cell stub, did the same until it left in 1.3.393.)

## `login-*` and `setup-*` live on different pages

Each form has its own URL, and the server redirects to whichever matches the
controller's state:

| controller | `GET /login` | `GET /setup` |
|---|---|---|
| no accounts yet | 302 → `/setup` | the first-run wizard (`setup-*`) |
| accounts exist | the sign-in form (`login-*`) | 302 → `/login` |

Navigate to either URL and you land on the right page; the URL you end up on
tells you which mode the controller is in. Neither document ever contains the
other form — not hidden, absent — so every label on both pages is unique and
`getByLabel`/`getByRole` recipes resolve to one element without scoping.

History, since this bit the tests once: the two forms originally shared
`/login` with the inactive one `display:none`, which made `getByLabel`
ambiguous (`Username` × 2, `Password` × 3). Role locators were never affected —
`display:none` excludes an element from the accessibility tree — but the
form-scope workaround in the sign-in helper dates from that arrangement. It is
now harmless rather than load-bearing.

A test that wants the wizard still needs a controller with no accounts — the
URL does not conjure the state; `/setup` on an enabled controller just
redirects. After the account the page goes straight to `/board` (since 1.3.454);
the post-submit token box (`setup-token-box`, `setup-token`, `setup-go-board`) is gone —
the fleet token is in System → Security.

**`cell-remote-fields` is not a collapsed section.** It holds the llama.cpp flags and
is hidden whenever the runner is not `llama-server`:

```js
llamaFields.style.display = nonLlama ? "none" : "";
```

So on a whisper or vLLM cell every llama field reports hidden — correctly. There
is no expander to click; switching the runner is what changes the field set, and
`cell-remote-runner-tab` is how a test drives that.

## A machine's page: the map and the cell chosen on it

For #731, lock a new assembly as an administrator. Before moving the assembly, check
`[data-machine-train] [data-wagon="model"]` and the wagons identified by parameter ID.
A draft sends no `cellId` in `/api/cell-ram-plan`. Check the suggested card, a refused device and
a change in the RAM budget. Cancel must restore the previous proposal. Apply must leave the
save and service-action request counts at zero. Compare config, values and engine ID in the
accepted forecast, assembly match and confirmed save, including a reused record.
The right side of the panel (#704) is empty until a person changes something. `machine-train-reason` says why the change cannot be
applied yet (`data-t-state` = `weighing`, `unchecked`, `unplaced`, `saving`, or `refused` with the controller's words in an alert).
Enter checks a number in the lane its part lies in: with no such lane the state is `unplaced`. `machine-train-line`
is the line that stands; its `data-t-state` is the key of its words: `changeAfterRestart` over a start or a process that runs something
else, then `savedAfterRestart`, or `saved` where nothing waits for a restart. The buttons are `machine-train-discard`, `machine-train-apply` and `machine-train-retry`.
Beside a number with a unit stand «−» and «+» (#750): `[data-train-adjust="<alias ID>/-1"]` and `…/1`. Press «+» 5 times at once: the number grows by 5. At the
alias's `min` or `max` the button has `aria-disabled="true"` and says the bound in its name. Give the test the unit as the controller sends it, «ГиБ».
After Apply on a running assembly check that one `save-config` was sent, that the line outlives the next board record,
and that it is gone once the record names another `pid`. After Apply during a start check that the line stands when the model runs.
Run `scripts/test_js_machine_{train,plan,build,parts}.py` with Python 3 and Node. The forecast
case in `scripts/test_js_machine_rack.py` checks previous estimates, late responses and changes
in both directions in Chrome. The picker case checks hit targets at 1432 and 390 px.
Run `python3 scripts/test_js_main.py` for confirmation, refusal, reuse and eviction. A changed
process, an ongoing stop, a new shortfall or cancellation must leave the action and save logs empty.
From `rust/`, run `cargo test -p admin fleet::ram_plan` for the synthetic Basalt draft and viewer denial.

A machine's page (variant В «Карта памяти», 1.3.632) leads with `machine-head`; in its line stand `machine-band`
(`data-t-state` = `good`, `busy`, `idle`, `bad`, or `waiting` for a machine with no report since the controller started; `busy` while a cell
is on its way — issue #97: its words name the one cell, its name in `.machine-band-name`, or count several, and its `title` says the name whole
or which ones — and while a cell is being stopped, until its machine frees its memory, «Stopping …» the same way, issue #124), right after it
`machine-band-errors` when any cell is in error (issue #95: how many, their
names in its `title`; `data-t-id` = the cell a press opens — the first in error, or the one after the chosen cell; with none in error only an
empty hidden anchor stands there), and `machine-menu` (the `machine-add` button is gone,
issue #11). Under it is `machine-map`: a
`machine-map-lane` per card (`data-t-id` = `gpu-<index>`) and one for the RAM (`ram`). Each cell that holds memory is a
`machine-map-block` (`data-t-id` = its cell's id) on every lane it holds, `aria-pressed` saying whether it is the chosen one — on the RAM
lane, a cell's own piece of the RAM (on no card, or a runner that keeps weights in RAM: Strata, Basalt, InferSSD; issue #138), while one
whose RSS nobody said has no block and the lane says «RAM not measured: …» under it — a cell on its
way whose process holds memory already (starting, loading; issue #98) too, its block marked `is-loading` and its row showing
the measured figure as it starts; and a cell being stopped (issue #124), from the confirmed stop until the topology says it let go
AND its card says its memory is free, or tells of another run of the same cell (issue #652: another `pid`, or a start after the stop — `stopping`
then gives way to `starting` and `running` at that reading) (remote-cells.js `CellStopHold`, cell-stop.js `CellStop`): its blocks keep its colour, marked
`is-freeing`, sized by what its machine has not freed yet — never «other processes», also while its card says more than its process
does and while its process is one nvidia-smi cannot name (issue #142), and while its row names no process but the card's list still names
the process holding its memory — that named process is the cell's block too, never its program's name (issue #145) — its row keeps that
figure, where it lay when the stop was asked, and «stopping…», and its verdict says `stopping` — and
the corresponding row in the Assemblies panel selects the cell by `data-machine-pick` (`aria-pressed` for the selection).
Since #733 the drawer (`[data-machine-legend]`) starts with the machine's on-demand groups in controller order.
The `builds-search` field filters by name, author, quant and cell ID without fetching data.
Since #738 the drawer has one detailed list. A `data-build-fold` button keeps its group
header and its actions visible. Its count changes to matches/total while filtering.
`data-build-id` identifies the row across updates. Its `.build-line` carries `data-build-phase`. The pick button’s `aria-label` and `title` give the status and number.
No row says its state in visible words (#737): the dot says it, dotted for `unknown`, and only the memory stands at the right (`.build-data`). `[data-build-summary]` counts the whole machine even during search. `data-build-mixed` marks a mix of known
and uncertain states.
The `machine-map-group` caption with `data-t-id="outside"` follows them. It lists every other assembly of the machine once by cell ID,
independent of the model picked in Models. Running assemblies come first, then those starting or stopping, then the rest in machine order.
Stopped assemblies use `machine-map-config` with the model, quant, engine and any duplicate reference (#110). If membership is unavailable
or inconsistent, the caption is `membership-unknown` and transfers are disabled. A reservation is a message without a pick button.
The last caption, `other-processes`, appears only for other processes that reach the existing 1 GiB threshold on a card.
Their `machine-map-legend-other` rows have no pick button or grip. They do not count as assemblies.
A forecast has an ≈ mark even for a running assembly without measured pieces.
Every cell's row, of every group, wears the mark of its engine between its dot and its name (issue #156):
`machine-map-engine` (`data-t-id` = the cell's id; `data-engine` = the runner's registry id, the one its start sends; the engine's name in its
`title` and `aria-label`; `data-t-state` = `icon` where the registry gives the engine an icon — the one the Движки column and the engine step's
cards draw — and `neutral` where it wears the neutral ◌: an engine whose row has no icon, or that the registry does not name). The dot before it
keeps saying the row's state; another process's row (`machine-map-legend-other`) wears no mark. After its figure a configuration's row says
when it last stopped (issue #158): `machine-map-stopped` (`data-t-id` = the cell's id; `data-t-state` = `known` — its last run ended at
`data-at`, epoch seconds, as the controller heard it (the topology row's `lastStop`), said short in the page's language and whole in its
`title` —, `never` — the controller made it and heard no run of it —, or `unknown` — anything else. In both undated cases the row shows no date and the title explains why). The path of the
assembly chosen says the same after its «Stopped», in `machine-build-phase`. A configuration's row opens only when its own cell is chosen (issue #69),
with no hash — the cell's id is its one number, and its removal is the ⋯ of its block (issue #104: the × beside the number is
gone); a cell's start and stop are the launch block's power `launch-safety-toggle` (issue #87). The draft launch and placement previews do not add rows.
An empty on-demand group keeps its header and its empty state. The header `on-demand-list-group`
(`data-t-id` = the group's id, `data-t-state` = `on`, `off` or `unknown` — the controller did not say, and the card name's hint says so) names its card as the card's lane does, «On demand · GPU 1 · RTX 5090», and for an administrator carries the group's
`on-demand-list-menu` with `on-demand-list-figures` — which opens `on-demand-list-panel` under the head, its two fields `sliceMinutes` and
`waitSeconds`, `on-demand-list-cancel` and `on-demand-list-save` — and `on-demand-list-delete`, which asks first; a press the controller refused
stands under the head in `on-demand-list-refused`, in its words. Since #457 the head contains `on-demand-list-switch` (a native button with
`role="switch"` and `aria-checked`). The group switch is the regular way to turn a group on or off (#458). A refused press leaves it where it stood
and puts `on-demand-list-switch-refused` beside it (#737): an «!» with no words, whose `aria-label` and `title` are the reason; the switch's `title`
begins with the same reason. It stands until the next press, and goes when the group comes to stand where the refused press asked. The reason is said
aloud once, in `on-demand-list-voice` under the list (`role="alert"`, drawn empty). Nothing under the rows says a word of it: the two ways out of a
card held by an assembly outside the group, `data-od-list-press="take-and-switch"` and `"stop-and-switch"`, are built by
`OnDemandList.recover` for the card's tile on Routing (#754), and the drawer draws neither. The menu has the two lines named above and no other
(#737): an assembly is moved by its grip. The card caption takes the group colour while the group is on.
Under the head each assembly of the group has a row: a running one or one on its
way has the same row as outside the group (`machine-map-legend`, its figure, colour and call line), one that stands
`on-demand-list-row` (`aria-pressed`, `[data-machine-pick]`), and one the machine does not list `on-demand-list-row` with
`data-t-state` = `gone` (the fleet no longer has it, with `on-demand-list-leave`, `data-od-leave`) or `unlisted`, picking nothing; in the order
on the card, giving it up or coming onto it, waiting, failed, standing, gone. Under its row, `on-demand-list-why` (`data-t-id` = the
assembly's id) says what it does now, `data-t-state` = `card` (with what is left of its slice), `leaving`, `coming`, `waiting` (how many requests,
how long the oldest waited), `failed`, `stand` (hidden) or `gone`. The monitor updates the line in place. During an administrator's drag,
`on-demand-list-drop` (`data-t-id` = the target group's id) frames its section, from the header to the foot, including gaps,
empty or folded sections. The items retain their keys and heights. `data-t-state` shows the admission or transfer decision while dragging.
`data-od-over` marks the active frame and a status explains the outcome. A refusal remains in `.on-demand-drop-notice[role="alert"]` after release.
`on-demand-list-out` in Outside groups carries the source group's id and `data-t-state` `away` or `over`. It is available only
when dragging a member. The six-dot handle `.ui-legend-grip` starts a drag only. It has no tab stop or menu. The row carried
stands faint (`.is-carried`). The section ends with `on-demand-list-end` (`data-t-state` = `empty`, with the words that it has no assemblies,
`kept` otherwise). Then, for an administrator, `on-demand-list-add` per card no group holds (`data-t-id` = the
card's number), a group made there at once and with no window, its refusal in `on-demand-list-add-refused`. While the groups are not read the
list says so in `on-demand-list-note` (`data-t-state` = `reading`, or `silent` where the controller does not answer) on a machine with cards,
never the look of a machine with no group. Each row stands in an item that keeps its key (`data-legend-key`: `cell:<cell id>`, `cfg:<cell id>`,
`other:<name>`, `group:<key>`, and for the groups `od:<group id>:<slice>:<wait>:<sum>`, `od:<group id>:<cell id>:<run|stand|gone|unlisted>`, `od-end:<group id>:<empty|kept>`,
`od-add:<card>`, `od-note:<reading|silent>`), and the live patch keeps the items' elements: it moves them and
writes their rows anew, and writes a list whose keys changed though the lanes did not (an assembly of a group comes, goes or changes its place). Where the page has the launch block, a press on a row shows the
assembly in the block (`machine-build`, `data-t-state` = `cell`, issue #104) and the row opens nothing; a second press lets it go. The assembly shown
picks its model in Models (issue #152): its `machine-model-choose` says `aria-pressed="true"` and no other does, and its `machine-model` row comes
into the list's sight — whether shown by its row here, a `machine-map-block`, the `machine-band-errors` press or a link. A model the list has no row
for leaves no row pressed. Where it has none,
a row of a cell opens: its `aria-expanded` says so, and its `machine-map-more` (`data-t-id` = the cell's id, `[data-machine-more]`) lies over the page
under it, shown while the cell is chosen: its id, runner, quant and window, its settings, its `[data-machine-bench-size]` and
`[data-machine-bench-fit]`, its note (`machine-model-note`), a working cell's `machine-model-stop`, and its `machine-pick` line. A second press or
Escape closes it. A row of the list is the only place a cell is picked on this page. A cell that answers a request now (2026-11-08, cell-call.js): its
row says `data-t-state` = `calling` and its blocks `data-calls` = how many requests. Its `machine-map-call` (`data-t-id` = the cell's id,
`[data-legend-call]`) says «1 request · reading the prompt 8 t/s · ×4 2048/512». It gives the stage, its rate and the sizes used when reading.
The hover spells out the sizes (issue #182). For an assembly outside a group, the call appears under the row (`.is-on`, `aria-hidden="false"`)
while the cell answers. For an on-demand group (#473), `machine-map-call` is the name's status slot (`[data-od-list-words]`). The name clock
alternates the call and the name in one row. When the call ends, the slot shows the group status again. A pointer on a block or a row
lights that holder's pieces on every lane (`[data-machine-head]` says `is-lighting`, its blocks and row `is-lit`). The rack stands across the whole page, and at the end of each lane's row are its `machine-map-metric`s (`data-t-id` = `gpu-<index>:load`, `:memory`, `:power`, or `ram:load`, `ram:memory`): the value and little chart the monitor's tick writes under `data-node-metric-val` and `data-node-metric-spark` (`<machine>:gpu:<index>`, `mem`, `power`; `<machine>:cpu`, `ram`). `machine-map-total` (`data-t-id` = `gpu`, `vram`, `power`) is all the cards together, in the page's head after the map's legend; a press on either opens the machine's chart of it; which part of the cell a piece is, its layers and its
runner are in the hovers of its block and its row. A block or a row of the list can be dragged onto a lane: that lays a plan, and the lane under the
pointer says `data-machine-drop` = `ok` or `no`; a working cell dropped on `machine-models` stops. With a plan in hand the cell's `machine-pick`, the last line of its row opened, has `data-t-state` = `planned`, its buttons are
`machine-plan-start` and `machine-plan-cancel`, and a chosen llama.cpp cell has a `machine-map-grip` on each lane (`data-t-id` = the card's index, or
`ram`), `is-on` where it holds a piece: `data-machine-grip-holds` says how much, in GB. A cell is laid across cards by dragging it on the
map; the `machine-place` buttons that laid the same plan without a pointer are gone (issue #20). Nothing changes on the machine before `machine-plan-start`. While a cell is carried every lane
says `data-machine-target` = `ok` or `no`, whether it may lie there.

Under the map is the launch block, `machine-build` (`data-t-id` = the model it builds for; `data-t-state` = `building`, `whole`, or `none` when no
model is picked), drawn since issue #104 as the owner's form 2 «Путь сбоку» (2026-11-14): `machine-build-path` at the left (`data-t-state` = the
state line's phase) and `machine-build-stage` at the right (`data-t-id` = the node it shows), one height in every state (`--stage-height` is
its floor, the block reaches the window's bottom since issue #492; the ⤢ that made it taller is gone, issue #497). The path's state line is `machine-build-phase` (`data-t-state` = `none`, `absent`, `building`, `assembled`, `locked`,
`ready`, `nofit` or `starting`, launch-path-state.js PathPhase). `absent` answers a link `?cell=…` to an assembly this machine does not have
(issue #652): `.launch-path-says` names the assembly and the machine, the steps are those of `none`, and the first pick ends it for good. Its steps are `machine-build-step` buttons (`data-t-id` = `model`, `engine`,
`quant`, `params` or `place`; `aria-pressed` on the one the stage shows; `data-t-state` = `done`, `next` — the step still to choose,
framed, issue #88 — `bad` (a place too small) or `open`); with no model every step is shut (`disabled`) and the stage is `howto`: it holds
`machine-build-how` with three `machine-build-how-step`s (`data-t-id` = `1`, `2`, `3`: pick a model, engine and quant, onto a lane then the
power switch — named by the switch's own label, issue #86). The two switches stand among the steps, the power's the last of the path (issue #676):
its words with the ▸ beside them are one press, `machine-build-show-power`, which shows the `power` node, and the toggle outside that press turns
the power alone; the row of the switch the state line asks to turn says `data-build-waits` (= `fix` on
«Assembled», `power` on «Ready», issue #133), and the path's room brings it into sight. The stage of a step of the build holds its cards: `machine-build-card`s (`data-t-id` =
`engine:<number>` — the engine ID's, e.g. `engine:E2`, since issue #720 —, `quant:<file>` or `params:maker` / `params:set:<name>` / `params:cell:<cell id>` — `params:maker` is what the model's maker
stated once, first on its step; `data-t-state` = `ok`, `on` or `dim`, a dim one's reason in its hover; a
dim engine says `aria-disabled` and is not carried; a quant's bar (issue #749) — `quant:<file>`, or `quant:hf:<repository>:<name>` for a file the library lacks — is also
`absent`, or `failed` (its last load on this machine with the engine picked, issue #155: it is picked all the same); a dim one of which only some parts are here (issue #136), or
that is cut short, is looked at by a press as an absent one is, and one the engine ID does not read says `aria-disabled`; its hover and accessible name say all that is known of
the file); a
step with none says why by `machine-build-none` (`data-t-id` = the step). Over the cards a step that holds something has its
`machine-build-empty` («✕ Clear the pick», `data-t-id` = the step) while the assembly may be changed, and `machine-build-locked` once it
is locked. A card is put by a press or carried by a mouse onto the path, and the stage goes on to the next step. The Model node (issue #747) is
`machine-build-model` — a `machine-build-fact` per fact (`data-t-id` = `author`, `job`, `context` or `size`, `data-t-state` = `known` or what the
model's row of the list says of an unknown one; an author nobody knows is not there), the mark's two presses `machine-build-rate` (`data-t-id` =
`<model>:like` or `:dislike`, `aria-pressed`; none where the row of the list has no mark) and the jump links — and `machine-build-texts` with a
`machine-build-text` per text (`data-t-id` = `note`, `params` or `comment`, `data-t-state` = `said`, `empty`, `reading`, `unread`, `editing` with
its box and `saving` while the words are on their way). Where a text is empty its absence and the press `machine-build-text-add`
stand together; where it has words, the press `machine-build-text-edit` (the ✎) stands by its name; either opens `machine-build-text-box`
(`data-t-state` = `editing` or `saving`) with `machine-build-text-input` (the field, as long as the controller said that text may be) and its presses
`machine-build-text-save` and `machine-build-text-cancel`. In the parameters shown line by line `machine-build-text-command` is the command of a
line on its plate — its text is the command as it is kept — and `machine-build-text-copy` the press that copies it (`data-t-id` of both = the
line's number, from 1); `machine-build-text-more` (`data-t-id` = `params`, `aria-expanded`) shows a text of more than four lines whole or folds it;
`machine-build-text-link` (`data-t-id` = the address) is an address in any of the three texts. A box belongs to one model and one text — `data-model-text-for` and
`data-model-text-field` say which, and they are what the page's presses and its caret look for. The Engine node (issue #748) is the row
`machine-build-engine-facts` — the facts of the engine ID picked, as a saved assembly's node says them, or one that says none is picked — with
`machine-build-engine-params`, `machine-build-empty` and the menu `machine-build-engine-menu` (`data-t-id` = the number of the ID picked) at its end, over the card `machine-build-engine-card`,
which is not there while the aliases are not read. Its first part is one line high: `machine-build-engine-hint` (`data-t-state` = `said` — how to choose —,
`reading`, or `unread` with `machine-build-engine-retry`: the engines blocked for the model are not known, so none can be picked), or, once an engine
is picked, `machine-build-engine-note` as in a saved assembly's node, cut to the line with the press `machine-build-engine-note-open` (`aria-expanded`) that shows it
whole; `machine-build-locked` (`data-t-state` = `locked`) stands there once the launch is locked. Its second part is `fit-grid` (`data-t-id` =
`build`; issue #720, the owner's variant Б), every engine ID a build can run by: the search `fit-grid-search`, the filters
`fit-grid-filter` (`data-t-id` = `all`, `fit` — the IDs the model is marked for — or `host` — the IDs whose version is on this machine;
`aria-pressed` on the one that stands, each saying how many IDs it shows), and an `engine-tile` per engine (`data-t-id` = the engine's id, `data-t-state` = `open`,
`refused` — none of its IDs can be taken — or `blocked` — the owner's block of the engine for the model), in the order of the marks (seen working, then
said, then the IDs whose version is on the machine, then the rest; a tile stands where its first ID does). A tile has its name `engine-tile-name`, what is said of it `engine-tile-said`
(`data-t-state` = `kind`, `own` — it picks its model itself —, `why` or `blocked`), its menu `engine-tile-menu` with `engine-menu-params` and
`engine-menu-block`, and a `machine-build-card` per ID, the newest version first, whose accessible name says all of it: the number, the engine, the version, the type,
the mark or that there is none, that the machine lacks the version, why it cannot be taken. Each has its star `model-fit-star` beside it (an administrator's press: `data-t-id` =
`<model>:<number>`, `aria-pressed` = marked; it sets the mark or takes it off and picks nothing; a viewer sees a lit ★ and nothing to press).
`fit-grid-empty` stands where the grid shows nothing (`data-t-state` = `none` — no engine ID with an engine, with the link `fit-grid-engines` to
/engines —, `host` — none whose version is on this machine, with `fit-grid-reset` «Show all · N» and the link —, or `filter` — none under the
filter or found by the search, with `fit-grid-reset`; where the filter draws tiles it waits `hidden` for a search that finds none). No ID is
refused for the model's file any more: an ID is dim only for an engine the registry lacks, a line the controller refuses or the machine's trial gate, and `blocked` for the
owner's block of the engine for the model. The Settings node (issue #752) is the room `machine-build-settings`
(`data-t-state` = `open`, or `shut` once the assembly is locked or on its way), made of the same parts as a saved assembly's step. Over its card stand a `machine-build-fact` each for `set` (`data-t-state` = `none` while no set is taken),
`starts` — with how many values the launch starts, whose they are in the tip — and `ceiling`, the memory ceiling of the launch being built (issue #207; `data-t-state` = `asking` while the controller counts it, `known` with the whole sentence in the tip, `memory` where the machine has not told of its memory,
`none` while the engine or its file is not picked and where the engine weighs nothing in the machine's memory, `failed` where the question did not come through, `unread` while the aliases are not read — an absence is always said,
never a nought); then the search `machine-build-query`, the tabs `machine-build-settings-tab` (`data-t-id` = `set` or `all`) and `machine-build-save-set`, `machine-build-new-set` (an administrator's) and `machine-build-empty`, which is shut and never goes.
The card's first part are the lines about the whole step: `machine-build-none` (no engine is picked, with `machine-build-to-engine`; the saved sets are read or could not be, with `machine-build-retry`), `machine-build-locked`, and
what the model's config.json says of its own Python code (issue #154), `machine-build-model-code` (`data-t-state` = `needs` — the start is refused until the assembly trusts it, `role=alert` —, `trusted` or `unknown`; none for an engine that carries no trust or a model that names no code), with `machine-build-trust-code` in it, the press that turns the trust on.
`machine-build-sets` are the sets as tiles, a `machine-build-card` each (`data-t-id` = `params:<key>`, the draft's last), with the menu `machine-build-set-menu` on it, whose items are `machine-build-set-act` (`data-t-id` = `<key>:<act>`).
The table is a `machine-build-group` per group (`data-t-id` = `main`, `edit`, `set`, `caravan`, the ID of a group of /params on the tab `all`, `off`, `lost` — what the set has and the launch does not take —, or `unplaced`; the last two hold a `machine-build-missed` a value) and in it a
`machine-build-alias` per setting (`data-t-id` = the alias's ID, `data-t-state` = `changed`, `set`, `caravan`, `empty` or `refused`: whose value it is) with its star `machine-build-star` and its box `machine-build-setting`.
Under the table stands `machine-build-command`, the launch command (`data-t-state` = `none` while the engine or the quant is not picked, `asking`, `ready`, `refused` or `unavailable`), with `machine-build-flags` where the machine's engine does not know a flag of it, and a
`machine-build-not-sent` for each role or advice of the model's pick no setting takes. Under the card, after a change, `machine-build-dirty` (`data-t-state` = `dirty`, or `refused` while a value is not taken) with `machine-build-undo` and `machine-build-save-changed`; nothing stands there before one: the launch takes a change without saving it.
While a launch laid on its place wants that trust, the Place node and the Power node say it once as `machine-build-code-warning` (issue #703; `data-t-state` = `offered`, with the press `machine-build-trust-now` in it, or `no-holder`: no alias holds the trust on the engine ID, said in place of the press); the state line and the power switch say the few words, the switch in its state `trust`. The Place node holds the assembly as `machine-build-cargo`
(`data-t-id` = `new`: the cell is not made until its Start, which makes it and answers its id) — carried onto a lane as a cell's row is once
it is locked (`data-machine-pick`), shut before — the map's last line for it, `machine-build-place` while no plan lays it (`data-t-state` =
`unlocked` or `unplaced`), `machine-build-place-hint` (`data-t-id` = the hint's key) once one does, and `machine-build-estimate`
(`data-t-state` = `known`, `unknown` or `none`: what it takes on the cards and in RAM, issue #100). A saved assembly's Place node is one dense
card (issue #281, the owner's variant B): its parts `machine-build-place-parts`, the press that lays a RAM move `machine-build-place-move`
(`data-t-state` = `open` or `shut`, shut while it runs or its lock holds, the hover saying which switch releases it), the volume it holds
`machine-build-place-volume` (the map's line, which cards, the machine's RAM whole and free — a figure nobody said named as not said), and the
service line `machine-build-place-service` (where start and stop live, its id, the model's kind and file size, the card's own ⋯). The Quant node of a draft and of a saved
assembly alike (issue #749) is the row `machine-build-quant-facts` (`data-t-id` = the key of the file it speaks of, "" while there is none) over the card
`machine-build-quant-card`. The row's `machine-build-fact`s have the `data-t-id` `quant`, `size`, `bits`, `grade`, `share` (of the F16 file) and `file`, or, before a pick,
`quant`, `model` (how many quants the model has) and `here` (how many of its files are); `data-t-state` is `known`, `none`, `reading` or `unread`. At the row's end stand
`machine-build-quant-help`, the link to /quants, and in a draft `machine-build-empty`. The card's parts are `machine-build-part`s with the `data-t-id` `line`, `bars` and, in a
saved assembly, `change`. `line` has `machine-build-quant-line` (`data-t-state` = `hint` — how to choose —, the state of the file it speaks of, `foreign` — the engine ID does not
read it — or `blocked`), the press `launch-quant-load` that opens /hf with that quant ticked — nothing downloads by itself, issue #268 —, and `launch-quant-legend` (`data-t-state` =
`signs`, `asking` or `failed`: what the signs under the bars mean, or that Hugging Face has not answered). `bars` has `launch-quant-row`: its two `launch-quant-arrow`s
(`data-t-id` = `worse` or `better`; `hidden` where the row is whole, `aria-disabled` at its end), a `launch-quant-line` per line of the cards' memory (its `title` says it whole),
and a `launch-quant-band` per grade (`data-t-id` = `low`, `mid`, `high`, `top`, `ref` or `none`) with a bar per file, `machine-build-card`: a button in a draft (`aria-pressed` on the one
picked or looked at), a picture in a saved assembly (`role="img"`, `aria-current="true"` on its own), whose row is a stop of the keyboard itself (`launch-quant-viewport`). Under the bar of
a file that is not here, whole, stands `launch-quant-fetch` (`data-t-id` = the file's key), the same way to /hf. The Power node of an assembly not started is
`machine-build-checks` (`data-t-state` = `ready` or `waiting`) with a `machine-build-check` per condition (`data-t-id` = `parts`, `locked`,
`place`, `fits` or `admin`; `data-t-state` = `ok` or `missing`), with no tabs and no `machine-build-talk`. The plan's
`machine-plan-start` is the power switch's press, which makes the cell and starts it. While a saved assembly is shown the block is its own
(`data-t-state` = `cell`, `data-t-id` = the cell's id): its path and its stage (issue #104, stage 2), no window under it. Each switch says its state the same way for a draft and a cell (issue
#87, launch-switch-state.js): its `launch-safety-toggle` (`data-t-id` = `<key>:fix` or `<key>:power`, the key `new` or the cell's id) has
`data-t-state` = the state — the lock `missing`, `lockable` or `locked`; the power `lockFirst`, `place`, `trust`, `admin`, `room`, `ready`, `starting`,
`running`, `stopping`, `broken`, `failed`, `standing` or `unknown` — and its `launch-safety-state` (same `data-t-id`) is the line under its label, at
the right of its case, which is also the toggle's `title`. The label never changes («Lock assembly», «Power»). A confirmed stop reads `stopping` until the topology says the
cell let go and its card says its memory is free (issue #124): a test waits for `ready` (or the cell's row) after it, not for the switch to leave `running`. A toggle on its
way that takes no press (`stopping`) has `aria-disabled="true"` and not `disabled`: it keeps the keyboard for the next press (issue #676). The lock of a STOPPED ready configuration is releasable (issue #49):
its `launch-safety-toggle` (`data-t-id` = `<cell id>:fix`) is live, and a press puts the cell's saved configuration into the builder as an
editable draft — the model picked becomes the cell's, the steps take its engine, its file and its settings, and the path returns; the cell
itself keeps its configuration, and its row inspects locked again. A running cell's lock stays shut (`disabled`).

The block of the model picked that stood under the legend (2026-11-05/06) left the page with the owner's choice Б of 2026-11-08, and `machine-chosen`,
`machine-chosen-cells`, `machine-chosen-line`, `machine-chosen-none`, `machine-model-launch`, `machine-model-cell` and `machine-models-outside` with it: a
cell's row opened in the Assemblies list says and does what its row in the block did, and the new cell from the model is the launch block's.
The rail of three places and its shelf left with issue #104, and `machine-build-slots`, `machine-build-slot`, `machine-build-shelf`,
`machine-build-strip`, `machine-build-port`, `launch-text-tab` and `launch-text-panel` with them: the steps are the path's, their cards the
stage's, the model's three texts the Model node's rows (issue #276; its columns since issue #104, its tabs before that).
The machine's `machine-edge-drawer` contains three `machine-edge-tab` sections (#491, #671). In order, the sections and
their `machine-edge-panel` regions have `data-t-id` values `models`, `disk` and `builds`. Each section's `button.edge-label`
controls the region identified by `aria-controls`. All start with `aria-expanded="false"`. Hover or keyboard focus previews
a panel. Arrow Up and Down move between labels. Press a label to pin its panel. Press again, press `[data-drawer-close]`,
click outside or press Escape to dismiss it. A menu or drag handles Escape first.
The Assemblies panel contains the only `[data-machine-legend]`, including on-demand groups. The label's `.machine-running`
is visible when at least one assembly runs. While dragging from the map, pass over the Assemblies label to reach the groups.
The panel leaves the lanes exposed during a drag. The map and launch block keep their dimensions when a panel opens.
On a short phone screen with an empty builder, drag a row and check that the page can scroll the lanes to the top.
Hold the pointer at the list's bottom edge to scroll to a group. Check the drop with `elementFromPoint` and the
group's add or remove request. Both confirmation buttons leave a pinned panel open and return focus to the group switch.
Across a live update or redraw, check the focused menu item's `data-od-list-press` within the same group. If the item
disappears, focus returns to the menu button. The active number field keeps its caret.
The list inside the Models panel (under the map until #491; the bench of cards went on 2026-11-02, and `machine-bench`, `machine-bench-cell`, `machine-bench-ctx`,
`machine-bench-job`, `machine-bench-repo` and `machine-bench-rate` with it) is `machine-models` (`data-t-state` = `models`, or `empty` when neither the library nor a cell
names one): a `machine-model` per model's folder (`data-t-id` = the folder, `data-t-state` = `cells` or `none`), by name whatever the case (issue #121),
unless a head sorts them: since issue #92 the list is a table, a `machine-models-sort` head over each column (`data-t-id` = `name`, `job`, `engines`, `context`, `size`,
`rating`), `aria-pressed` on the one sorted by, its `data-t-state` `up` or `down` the way it runs — a press sorts by its column, again turns the
order round, a third time gives the usual order back, and a row that says nothing of its column (no context stated, no size measured, no mark) stays at the end either way;
and `machine-model-choose` (`aria-pressed`) is the press that picks the model the launch builder builds and the Assemblies list names the cells of — a press on it lets go of the assembly the launch block showed, `machine-build` back to the model's draft, and of its `machine-map-legend` choice (issue #152); a press on the one that says `aria-pressed="true"` lets the pick go, as a switch (issue #151): no `machine-model-choose` is pressed, `machine-build` says `data-t-state` = `none`, and its `title` said so before the press — `machine-model-open`, `aria-expanded`, is gone with the row that used to
open. A row of the list is a press and nothing else: a cell that stands has its row in Assemblies once its model is picked, or always when its model lies outside the library; what its makers said stands under the row that is picked, and a row that is not picked says nothing but its parts. Under the name, `machine-model-repo`
(`data-t-id` = the folder) is the repository on Hugging Face its first cell's path names (`author/repo`, the cell window's /hf link reads the same path); a model whose cells name
none has no such line. The 📦 column of stopped ready configurations is gone (issue #260, the owner: «удаляем столбец с коробками»): no `.machine-model-stopped`, no box and no count attribute on a row. `machine-model-rate` (`data-t-id` = `<model>:like` or `<model>:dislike`,
1.3.688) is the owner's mark on that model, counted since issue #180: `aria-pressed` says which kind stands, `model-mark-count` (`data-t-state`
= `like` or `dislike`, `data-t-score` the number the controller kept) says how deep it is — `×8` beside the buttons, kept `hidden` while a
model has no presses or only one. The box that holds both is `model-rate-box` (`data-t-id` = the model's folder); a press keeps the mark
(`POST /api/model-rating`, its `rating` the KIND pressed — the controller counts), shows at once and chooses nothing, and it works for a
model with no cell. `machine-model-fits` (`data-t-id` = the model's folder) is the row's column of the engine IDs the model is marked for (issue #720; the engine toggles of #23 stood there before): the chips `model-fit` as a folded row draws them — `data-t-id` = `<model>:<number>`, `data-t-state` = `auto` or `manual`, no engine's name and no × (the owner's mockup «#final-machine-models») —, and for an administrator `model-fit-add` («＋» beside the chips, «＋ Engine ID» where there are none; `aria-expanded`), which opens the picker `model-fit-pop` over the rows below; its `model-fit-pick` rows set a mark or take it off (`POST /api/model-fits`), and pick no model. The page is drawn anew after the answer with the list's sort, filters and pick kept, so the mark is seen at once under any filter. A file with no folder has nothing in the column, its place kept empty; a viewer sees the chips and nothing to press. A press on the rest of a row — its work, context or size — picks its model as `machine-model-choose` does. `machine-models-filter` (`data-t-id` = `all`, `cells`, `like`), the `machine-models-job` pills (`data-t-id` = the work; each counts the models of the list that do it, issue #103) and `machine-models-find` narrow the list
in place, together, and `machine-models-none` says nothing stayed; the Assemblies list is narrowed by none of them. The list's head is one row (issue #115): its
title, `machine-models-strip` — a strip that scrolls sideways (`data-ui-strip="machine-models"`) holding the filters, the pills of work and the hint, in that
order — and `machine-models-find` at its end, outside the strip, so a test finds the box in sight whatever the strip is scrolled to. A pill past the strip's
edge is reached by scrolling the strip (`scrollLeft`), or by the keyboard's focus; a drawing of the page puts the strip back where it was scrolled.
The cells stand in the order this machine gave them; no row says where its values came from (a model's default cell is the launch builder's maker's set since 2026-11-07). Its size is the
span `[data-machine-bench-size="<cell id>"]` (what a working cell holds, what another weighs), and its verdict the span `[data-machine-bench-fit="<cell id>"]`: a working cell's
`data-t-state` is `running`, `warming` or `broken`, `crashed` once its scout's watchdog had to bring it back (`unreachable`, when the controller did not reach its port, went 2026-11-08: it reaches every cell through the scout), `retry` while the watchdog owes it another start (issue #162 — the row says «перезапуск… · попытка N», and `failed` only once nothing is owed), one being stopped `stopping` until its machine frees its memory (issue #124), one on its way says its phase (`downloading`, `starting`, `loading`, `resolving`), and a standing one where it would go
now: `cards`, `card`, `free`, `spill`, `kvRam` (its layers on the cards, its cache in RAM), `ram`, `none`, `unknown` — or `failed` and `reserved`, which no estimate overwrites; a failed
cell's reason is in its `title`, and whole on its `machine-pick` line. A llama.cpp cell whose model the library knows is laid by the cell window's own plan (1.3.635), its size "with the cache"; any other by what its runner
takes, or by its files "without the cache". A token cell's row says its context with the line's own chip (1.3.648): `machine-model-ctx` (`data-t-id` = the cell's id), `data-t-state` `both`,
`set`, `max` or `over` as the line's `cell-row-ctx`; a cell whose context nobody said has none. `machine-model-window`, `machine-model-stop` and the power `launch-safety-toggle` carry the attributes of the card's own buttons: the same question, the same stop or start, and press them only on a cell the test made itself. They
do and choose nothing. `machine-model-said` lives in the Model node of the launch block, and in the window of a cell inspected. It is the selected
model's Description field from /models, with states `said`, `reading`, `unread` and `empty`. `machine-model-stated` was removed with the
automatic sampling banner (2026-11-09). `machine-model-context` (`data-t-id` = the model, `data-t-state` `known`, `unknown` or `none`) is the longest context it was trained for. A choice shows that
cell's row opened with its `machine-pick` line (`data-t-id` = the cell's id; the others are `hidden`), and with nothing chosen — or a cell the
machine does not have — none; a chosen cell that stands is drawn dashed on the lanes where it would go
(`ui-lane-blk--estimate`, and its cache and buffers in `ui-lane-blk--estimate-cache` where the plan tells them apart), hatched in the colour
its block will wear once it runs (`ui-lane-blk--s1`…`--s6`, the same rank `held()` gives, issue #185). The
machine's page draws no cell lines of its own: they stay in the page, hidden, so the windows open from there.

In the Disk panel, `machine-side` holds `machine-side-disk` (the model cache's `node-cache` or the missing report message)
and `machine-side-activity` (token speed and routes). The card's figures remain in its rack lane.

An assembly's page has no row of the group since issue #746: an assembly joins and leaves in the list. What is to be said of its start stands in
`on-demand-cell-start` (`data-t-id` = the assembly id), under the facts of its Power node and over the tabs, absent when there is nothing. `on-demand-cell-refusal` shows the
controller's last refused start. Its `data-t-state` is the refusal key or `plain` for the controller's own sentence. The note
stays visible until a fresh controller answer clears it. In a switched-off group an administrator has `on-demand-cell-enable`, which switches the
group on; a refusal of that press appears in `on-demand-cell-note`. An assembly of a switched-on group has no `machine-build-talk-start`:
`machine-build-talk` says `data-t-state` = `write`.

The new-cell wizard (1.3.638, `add-model.js`) and all its `add-model-*` hooks are gone (issue #11, the owner: "давай эту 'New cell' полностью уберем и окно это тоже уберем"); a stopped configuration's Start runs a model again, and the cell editor's form (remote-cells.js `CellForm`, the runner tabs of llama-edit.js) is where a runner is added and started. The launch builder's config of a cell to be is assembled from data (launch-config.js `LaunchConfig.of`, issue #198 — no form fill, no window, no hooks of its own). The cell window's editor of the settings draws a `cell-settings-star` on each row (`aria-pressed`; data-t-id `<cell>:<FIELD>`).

## /engines: the list and the card

Since issue #227 (variant А «Список и карточка», the owner's choice of 2026-11-21) `engines-page` holds `engine-catalog` — the list at the left
and the card of the chosen engine at the right. The list is `engines-list`: the search `engines-search` (it finds by the name, the id, the
notes and the jobs, every word), the jobs `engines-job-filter` (`data-t-id` = a job of `contract/model_jobs.json`, or `all`; `aria-pressed` on the
chosen one; a job no engine does is not offered, the chosen one stays), and the groups `engines-group` (`data-t-id` = `own` — the caravan's own
engines, `foreign` — the engines next to the cells the registry marks `engineCell`, `group` — a catalog group with no runner; a group the search
leaves empty is not drawn, and `engines-list-none` says when nothing is left). Each row is still `engine-catalog-row` (`data-t-id` = the engine's
id, `data-t-state` = `selected` on the one the card shows; since #499 the choice is written into the address as `?engine=<id>`, replaced and
not pushed): its name chooses the engine (`aria-current`), its jobs stand under it, at its right on how many machines it stands — since #499 a
mark per machine and the figure, «●○● 2/3» (● where it stands, ○ where not, the machines by their names; past six machines the figure alone),
the words «on 2 of 3 machines» and the machines' names in its hover; only once the machines are read: no figure is drawn where none is known
—, and for an admin the arrows move it past the neighbours of its group in the shared order, and it is dragged within its group.
`engine-catalog-add` adds a catalog group, as before.

The card is `engines-card` (`data-t-id` = the engine's id; `data-t-state` = `engine`, or `adding` while it is the form of a new group). Its
passport says the icon, the name, its jobs and its notes — `engines-card-note`, `data-t-state` = `said` (the owner's) or `default` (the engine's
own description), absent when it has none. Its band `engines-card-band` says where it stands (`data-t-state` = `reading`, `failed`, `none` —
no machine at all, `stands`, `absent` — on none of them, `unknown` — an engine no report of a machine says, `group` — a catalog group, which
runs nowhere); it has no main button yet. Its tabs are `engines-card-tab` (`data-t-id` = `machines`, `params`, `comments`, `about`) over one
`engines-card-panel` (`data-t-id` = the tab shown); the `comments` tab carries how many comments the engine has (`ui-tab-count`) once its feed
is read, and no figure before. Since #298 `machines` holds first the comments pinned on the engine, `comment-pinned-list` with a
`comment-pinned` each (`data-t-id` = the comment's id; the words, then «— author · day · about version …»; absent while none is pinned or the
feed is not read), then the table `engines-card-versions` (`data-t-state` = `reading`, `failed` or `read` — while the reading goes or failed,
its own words stand in its place, not an empty table; `no-package` — since #499 an engine of no package, Ollama, LM Studio, a typed command,
says so in one line instead of a table of «no package» on every machine): a body `engines-version-machine` per machine the controller asked (`data-t-id` = the
machine's id; since #306) with a row `engines-version-row` per version the machine holds (`data-t-id` = the machine's id, `data-t-state` =
that version's install state), or one row `absent` — asked, and the machine holds no package — or `silent` — its scout says nothing of its
packages —; under the table `engines-card-offer` (below), then `engines-machines` (machine-engines.js MachineEngines;
`data-t-state` = `reading`, `read` or `failed`; since #499 the card draws it only for an engine a machine's report says — llama.cpp, PrismML,
the engines next to the cells —, and of any other engine draws neither the block nor its `unknown` sentence: the table above says where it stands)
with a section `engines-machine` per machine of the fleet (`data-t-id` = the machine's id, `data-t-state` = `stands` or `absent`): the engine's
part of the block the board's card draws — the caravan's strip `node-caravan` for llama.cpp (without the board's ⇪: the build panel's
`llama-build-update` is the one update button there, #309) and under it, on a machine that holds a version of
llama.cpp's package whole (#229), the line `engine-package` (`data-t-id` = the machine's id, `data-t-state` = what its assemblies start on:
`chosen`, `pin`, `missing`, `none` or `unreadable`) and no panel; on the board the same machine's build chip is `llama-package-chip`
(`data-t-state` the same words) with no ⇪; on a machine of the build of before alone the build panel `llama-build-panel`
(`data-t-id` = the machine's id, `data-t-state` = `none`, `ok`, `building` or `failed`; rows `llama-build-now` and `llama-build-latest`
(`data-t-state` = `reading`, `read` or `failed`), the button `llama-build-update`, the job's words `llama-build-job` (`data-t-state` = the
panel's), the earlier builds `llama-build-archive` (`data-t-state` = `unread`, `reading`, `read` or `failed`) with a row
`llama-build-archive-row` each (`data-t-id` = the build's id, `data-t-state` = `now` for the build the machine runs, which says so instead of
a button, or `earlier`) and a button `llama-build-restore` on each earlier one (`data-t-id` = the build's id), and and the way to the package `llama-build-move`, its words only since #715: an agent installs the version), the strip `engines-runtime` of the runtime the
scout installed apart for PrismML (`data-t-id` = `<machine>:<engine>`, `data-t-state` = `installed`; its release beside the name — or that
the binary is one of the scout's own settings — and the archive it came from under it; never the server's `--version` output), under it
the way to the package `engines-runtime-move` (its words only since #715), and on a machine PrismML's package holds
the line `engine-package` instead of them (#229), an engine's
group `node-engine` with its shelf for Ollama and LM Studio — with the same levers, acts and reserves, and the engines' RAM/VRAM patched live
between redraws. `params` says how many parameters the engine carries (`engines-card-params`, `data-t-state` = `bound` or `none`; since #298
a `none` engine says it in a framed emptiness; since #651 the count is the commands of the aliases on the engine's IDs, and while the
list of IDs is on its way the state is `reading`, where it did not come `failed` with the controller's words, never a figure) and goes to
its parameters on /params, the list narrowed to the engine (`engines-card-params-open`); `comments` is the engine's comment feed (below); `about` is the passport
`engines-card-provenance` of where the engine came from (since #298), then the editor `engine-catalog-editor` of its name and notes, then the
danger zone `engines-card-danger` with the way out. The versions past the package's own (#306) are below; since #715 no «Update…» stands
there: an agent installs a version, by the words of «Install an engine» (#714).

Since #298 the passport `engines-card-provenance` (`data-t-state` = `said`) draws the licence, who added the engine and when, the link it was
read from with its tag and commit, each licence agreed to and how the engine came, as the rows of a `<dl>`; it emits no hooks of its own — the
values are words and one `<a>`. The zone `engines-card-danger` holds an admin's `engines-card-remove` («Remove from the caravan», it asks
first) and, of a catalog group the caravan made, `engine-catalog-delete`; a registered runner and a link package have none.

The copy of the version on the NAS (`engines-copy` and its parts, #225) went with the install in #715: the caravan keeps no copy.

Since #224 the list's groups (`engines-group`, `data-t-id`) are `stands` — added and on a machine by a report, an install of its package or a
saved assembly —, `nowhere` — added and on none, said only of a picture that came —, `added` — added, the machines not read yet —, `catalog` —
in the catalog, not added —, `foreign` and `group`; the list's head `engines-add-link` («＋ Add by link») went with #715. The band's `data-t-state` adds `catalog`,
`nowhere`, `stands` and `unreadable` (a package by link that no longer reads), and its one main button `engines-card-act` (`data-t-id` =
`add`, an admin's: «Add to the caravan…», which asks in the confirm window first, with the licence where the program says one). `machines` begins with `engines-card-versions`, an
`engines-version-row` per version of the engine's package a machine reports (`data-t-state` = the install's state). `about` begins with
`engines-card-provenance`: the licence, who added the engine and when (or that it stood on the caravan before), the link and commit, the
licences agreed to, and `engines-card-remove`. The states of an engine (#227, second round): the band's `data-t-state` adds `installing` and `trial-failed` (its button
`engines-card-trial`, `data-t-id` = machine:version), and `engines-card-band-note` (`data-t-state` = `newer`, `frozen`, `aside`) under the band of
where it stands, and no button: an agent installs a version (#714, #715). Under a version's row: a failed trial's `engines-version-trial-row` › `engines-trial-box`
with `engines-trial-stage` (`data-t-state` = `health`, `ask`, `answer`, `download`), `engines-trial-why`, `engines-trial-gate`, `engines-trial-lines`.
At a machine's foot: `engines-version-newer` (`data-t-id` = the version; with no state and no button since #715); the frozen package's
`engines-frozen` with `engines-frozen-why` heads the tab, said there once. The window «＋ Add by link» (`engine-add-*`) and its guide went with #715: an agent installs an engine.

Since #306 a version of the table marks where the machine's assemblies start on it, `engines-version-in-use` (`data-t-state` = `chosen` —
the version chosen for the machine — or `pin` — no choice, the package's version), and a failed install says its error in
`engines-version-error`. An admin's row has `engines-version-delete` (on
one not in use and not being installed, and since #481 on the version in use when the machine holds no other and keeps no assembly of the
engine; it asks in the danger window; since #649 it stands off, with why on it, where an engine ID takes the version), `data-t-id` =
`<machine>:<version>`. Since #649 an installed version says who takes it, `engines-version-takes` (`data-t-id` = `<machine>:<version>`,
`data-t-state` = `taken` — the IDs are named —, `none` — no ID takes it — or `unread` — the list of IDs was not read, so nobody is claimed
to take or not to take it), and there is no «Use» and no «Follow the package's version» any more: the version is the engine ID's choice.
Under the table `engines-version-ids-hint` says so, with `engines-version-ids-link` to the block «Engine IDs». A version whose trial failed has the removal in its box,
refused there too while assemblies of the engine stand on it. Under a machine's rows,
`engines-version-foot` (`data-t-id` = the machine's id) holds `engines-version-note` (`data-t-state` = `missing` — a chosen version the
machine does not have whole: its starts are refused — or `none` — the package's version is not installed there whole and no other is chosen: its starts are refused;
for an admin, why the version in use has no removal: `held` — assemblies on this machine start on it, named — or `asking` / `failed` — the
machines are being read, or could not be).
A refusal of an act stands above the table, `engines-version-refusal`, in the scout's words. Since #223 a version installed whole has its trial
on that machine in its row, `engines-version-trial` (`data-t-id` = `<machine>:<version>`, `data-t-state` = `running`, `passed`, `failed`,
`refused`, `none` — no trial run yet —, `cannot` — the machine's scout runs no trial —, `unreadable` — its record does not read), with
`engines-version-trial-figures` for what a trial weighed (a figure it did not weigh said as not weighed) and `engines-version-trial-caches`
for the caches it saw grow, in the scout's words — a model it downloaded by itself, or a growth allowed (a compiler's kernels, pip's
wheels); an admin's row has
`engines-version-trial-run` («Run the trial», «Run the trial again»; `data-t-id` = `<machine>:<version>`; off while a trial runs on the
machine or the machine is away). The form's runner tabs (`cell-remote-runner-tab`) of a machine hold back, disabled with the gate's words in
their tip, an engine whose version's trial failed there and an engine added by link not passed yet — the tab the form is on stays its own. `engines-card-offer` (`data-t-state` =
`frozen` — its reason in its words —, `tags`, `newer` — the versions the package names past its pin, with their days —, `catalog` — none
named) says what the package offers. The window «Update…» (`engine-update-*`) and its guide went with #715.

Over the table of the block «Engine IDs» stands the strip `engine-moves` (issue #760; for an administrator, once both are read). A line of it is
`engine-moves-line` (`data-t-id` = the engine's id; `data-t-state` = what it says: `move` — builds on old versions, `offers` — the same while an
agent's commands wait, `moved` and `failed` — what came of a move, `old` — old versions with no builds, `removing`, `removed`; `data-t-tone` = `warn`,
`good` or `bad`, its colour), its buttons and its ✕ are `engine-moves-act` (`data-t-id` = `<engine>:<act>`: `open`, `rest`, `offers`, `back`, `failed`,
`remove`, `retry`, `hide`, `close`; all off while a write is on its way or a version of the engine is being deleted), and what the last press was answered
with is `engine-moves-answer`. `engine-moves-hidden`, in the block's head, shows what was put away; `engine-moves-unread` says why the strip was not
read. Its two windows are `engine-move` (the version `engine-move-to`, the search `engine-move-find` from ten builds on, `engine-move-says` where there is
no list) and `engine-remove`. In both a row is `engine-ticks-row` (`data-t-id` = the cell, or the version; `data-t-state` = `sure`, `doubt` or `refused` of a
build, `free`, `absent`, `left`, `partial`, `builds`, `runs` or `named` of a version), the row that ticks all is `engine-ticks-all` (`all`, `some`, `none`),
a note is `engine-ticks-note`, a refusal `engine-ticks-refusal`, and the buttons are `engine-ticks-cancel` and `engine-ticks-do`.

The comment feed (comment-feed-view.js CommentFeedView, issue #226 — one view for every subject a feed is kept on, an engine's now) is
`comment-feed` (`data-t-id` = `<kind>:<subject>`, e.g. `engine:llama-server`; `data-t-state` = `reading`, `failed` — its words in it —, `empty`,
`some`). Since #298 (variant А «Лента первой, форма по кнопке») the comments come first, and where the account may add (the controller's
`mayAdd`) the way to write stands last: a button `comment-form-open`, and in its place once opened the form `comment-form` — `comment-text`
(its words, at most the controller's limit), `comment-version` and `comment-machine` (what it is about — both optional; the machine chosen
among the fleet's, by its id), `comment-submit` and the quiet `comment-form-close` that folds it away; the form stays open while it holds
words typed and not sent or answers a refusal. An empty feed names its emptiness `comment-none` and says under it what belongs there
(`comment-form-hint`, with the button). An account that may not add has no button — a viewer with no word of it, a full feed or a subject the
caravan no longer knows with `comment-closed` (`data-t-state` = `full` or `unknown`). `comment-refusal` says what the last write was refused
with, in the controller's
words (`data-t-state` = `said`; empty while there is none). Each comment is `comment-item` (`data-t-id` = its id, `data-t-state` = `pinned`
or `plain`; the pinned first, then the newest first) with its author, its moment (`<time datetime>`), «edited …» after an edit, its labels
`comment-label` (`data-t-id` = `version` or `machine`, the machine by its name) and — only where the controller says this reader may change
it (`mayChange`: its author or an admin) — `comment-pin` (Pin / Unpin), `comment-edit` and `comment-remove` (it asks first). An edit opens
`comment-edit-form` (`data-t-id` = the comment's id) in its place, with the same fields and `comment-cancel`. `comment-none` names a read feed
that has no comments, in the middle of the tab (#298).

Above the list and the card stands `engines-incidents` (engines-incidents.js EnginesIncidents): `engines-incidents-count` is the caravan's
incident counter (`data-t-state` = `some`, `none`, or `unknown` with a dash while the monitor has not answered), and `engines-incidents-open` opens
the incidents as the bar's "⚠" does — the board's own card and modal, whose list `board-incidents-list` this page keeps too, parked hidden until
the modal takes it.

## The hardware map: an array's panel

On `/hardware?host=<id>` the panel of a chosen array (issue #118, the owner's choice «3Б») says its reading large, `hardware-array-read`
(`data-t-state` = where the figure comes from: `measured`, `hand`, `table`, or `unknown`, said in words). A bar for each disk,
`hardware-array-bar` (`data-t-id` = the disk's part, `data-t-state` = where its figure comes from), and one for the whole array,
`hardware-array-total` (`data-t-id` = the rule: `striped` for RAID 0, `mirrored` for RAID 1, `unknown` for any other level and for LVM), stand in
`hardware-array-bars` over the axis `hardware-array-axis`. In a bar `hardware-array-frame` is what the link passes (`data-t-state` `known`, or
`unknown`: a dashed frame across the whole bar), `hardware-array-fill` what the disk gives (no fill when that is not known) and
`hardware-array-mark` the chipset's link that a disk behind a chipset shares (`data-t-id` = that link); the widths are the figures on the axis's
scale, in each element's `style`. `hardware-array-legend` says what the bars mean, and `hardware-array-rule` says the level's rule
(`data-t-state` = the rule, or why the reading is not known: `rule`, `unseen`, `member`, `link`). Under them `hardware-array-members` holds a
`hardware-array-member` button for each disk (`data-t-id` = its part): a press chooses that disk, as a press on the board does. Then
`hardware-array-write` (`data-t-state` = where the figure comes from) and `hardware-array-measured` (`measured`, or `none` while «Замерить» has
not read the array). An array that is a member of another (LVM over a RAID) has a `hardware-array-part-of` row (`data-t-id` = the holder) that
chooses it.

## `node-poweroff` is the one control that cannot be undone

`node-reboot` and `node-poweroff` are items of the "⋯" menu of a machine's page (`machine-menu`, 1.3.630: they
stood next to each other in the machine card's header until then), both carrying `data-t-id` with the host id — the
menu's list is `hidden` until its button opens it (`data-ui-menu-toggle`, ui-menus.js). They are not equivalent and
should not be treated as a pair in a test.

Reboot, power off and disconnect (`node-disconnect`) all ask the operator to TYPE the host's name
(1.3.545; before it only power off did): the dialog's `confirm-input` is shown and `confirm-accept` stays
`disabled` until the typed text is the name (trimmed, exactly). Nothing else gets past it — not Enter, not a
call of the dialog's settle. Power off is the heaviest of the three, because nothing on this board can switch a
machine back on — a wrong click there ends with someone walking to the rack.

Assert both are present. Press neither. `node-poweroff` belongs with
`cell-window-apply`, `system-gc-delete` and `hf-token-clear` — named so a test can see
them, not so it can use them. (The cell editor's dialog Apply, `cell-remote-apply`, went with the
dialog in issue #195; the Settings tab's foot carries Apply now.)

## Where the library lies: a prompt that waits for a path and asks the scout

Turn off… of a machine's model cache (`node-cache-off`) and the library's Change… (`node-cache-library-set`)
ask where the library lies on that machine (issue #119). `confirm-accept` stays `disabled` while `confirm-input`
is empty, and `confirm-input-why` says why beside it (`data-tone="needed"`). Its placeholder is an example for the
machine's system (`/Volumes/…`, `/mnt/…`, or none): Tab does not take it. The confirm asks the machine's scout to
look at the folder first (`GET /api/topology/client-llama/cache-library`): meanwhile `confirm-input` is read-only
and `data-tone="checking"`; a folder that is not there keeps the dialog open with the scout's answer
(`data-tone="refused"`). A machine whose scout knows no library and cannot read a model through the controller opens
no prompt at all: a confirm says so first, and only its confirm button ("Name the folder…") leads to the prompt.

## A rename inside one place: a prompt that sends it and keeps a refusal

`models-rename-open` — the ✎ beside a name on /models (`data-t-id` = the path; `data-rename-store` = the place it lies in,
`data-rename-scope` = `file` or `folder`) — opens the shared prompt (issue #238). `confirm-path` is the old path,
`confirm-text` says what lies there and what follows it (the assemblies that name it, the machines' copies — "not known"
where it is not), and `confirm-input` holds the path with its last name chosen (a file's ending left out of the choice).
`confirm-accept` sends the rename itself: meanwhile `confirm-input` is read-only and `confirm-input-why` says so
(`data-tone="checking"`); a refusal keeps the dialog open with its words beside the box (`data-tone="refused"`) and the
server's own sentence in that line's `title`. Afterwards the rows say it, each by its path in `data-t-id`:
`models-rename-progress` with `models-rename-stop` while it is on its way (on the old path and on the new one),
`models-rename-done` on the new path once it ended — a button that shows what followed, machine by machine —,
`models-rename-stayed` on the old path when it was left there, and `models-rename-dismiss` hides either note.

## `/hf` keeps its own words

It has the shared header, but not the shared dictionary: the page is six modules
(`static/js/hf-*.js`) that import only `utils.js` and `onboarding.js`, and its
words are the six-language table in `hf-text.js`. Expect a smaller
vocabulary, not a missing one.

Two columns and a dock, each a container that never changes: `hf-repo` holds
the repository, `hf-dock` the selection plan and the downloads, `hf-frontier`
the frontier panel. Clicks are delegated to them, so a hook inside is found
fresh after every redraw — never keep an element handle across one.

Repeated elements carry the identity the page already works in:

| hook | `data-t-id` |
|---|---|
| `hf-result`, `hf-star`, `hf-in-library`, `hf-shelf-copy` | the repository id, e.g. `unsloth/gemma-4-31B-it-GGUF` |
| `hf-tab` | `results`, `favorites` |
| `hf-size-filter` | `all`, `0-9`, `10-19`, `20-29`, `30-39`, `40-74`, `75+` |
| `hf-capability-filter` | the type as the API names it (`it`, `vision`, `audio`, `mmproj`, `mtp`, `uncensored`) |
| `hf-quant` | the quant, e.g. `Q4_K_M` — one row for all parts of a split quant |
| `hf-low-toggle` | the bit depth of the folded group, e.g. `2` |
| `hf-file`, `hf-file-check` | the file path in the repository (a quant row's check names its first part) |
| `hf-file-delete` | the file name on disk (a quant row's deletes all its parts) |
| `hf-fetch-new` | the first path whose copy differs from HF (the button fetches all the row's differing paths) |
| `hf-tree-repo` | the repository id the model tree points to |
| `hf-selection-remove` | the file path in the repository |
| `hf-download-job`, `hf-download-cancel`, `hf-download-open-page`, `hf-download-repo` | the job id from the server, falling back to the local uid before one is assigned |
| `hf-download-interrupted`, `hf-download-resume`, `hf-download-discard` | the name of the partial file |
| `hf-checkpoint` | the folder a row of a package's table of models downloads into, e.g. `Qwen4-35B-A3B-Strata/strata-engine/balanced` (issue #441); `safetensors` for the safetensors checkpoint |
| `hf-checkpoint-verified` | the folder of the copy, e.g. `Cosmos-Reason2-2B/nvidia/BF16` |
| `hf-repo-comment`, `hf-repo-comment-input` | the model the repository downloads into — the folder its files land in, e.g. `Qwen3.8-Flash-Next-GGUF` for `unsloth/Qwen3.8-Flash-Next-GGUF` |
| `hf-fits` | the model as `hf-repo-comment` names it |
| `model-fit`, `model-fit-off`, `model-fit-pick` | the model as `hf-repo-comment` names it, with the engine ID's number after a colon, e.g. `Qwen3.8-Flash-Next-GGUF:E2` |
| `hf-download-comment`, `hf-download-comment-input` | the job id, as `hf-download-job` |

The owner's comment on a model stands in two places, the repository's head
(`hf-repo-comment`) and the row of each download (`hf-download-comment`); it is
the one comment `/models` shows for that folder, whether the folder is there yet
or not. The box's `data-t-state` says where it stands: `reading` and `unknown`
(the comments were not read, or not yet — there is no input then, so nothing
can be written over a comment the page did not read), `empty`, `kept`,
`editing` (words typed, not sent), `saving`, `saved`, `removed` and `failed`
(the reason beside it, the words still in the input). The input
(`hf-repo-comment-input`, `hf-download-comment-input`) **writes when it is let
go** — a click elsewhere, Enter; Escape puts back what is kept — with no
question first, as the models page's comment does: read it, do not type into it
on a live controller.

The engine IDs a model is marked for (issue #720) stand in the repository's head
as `hf-fits`: the chips `model-fit` (`data-t-state` = `auto` or `manual`), each
with its × `model-fit-off`, and `model-fit-add` («＋ Engine ID ▾»), which opens
the picker `model-fit-pop` with a `model-fit-pick` row per engine ID a build can
run by (`aria-pressed` = marked). A press sets one mark or takes it off
(`POST /api/model-fits`), and the list row's chips follow — the marks as /models
shows them, one set kept by the model's folder. A mark the controller refuses
says why in the page's own toast. A model with none draws no chips; a page that
did not read the engine IDs (`GET /api/engine-ids`) offers no box; a viewer sees
the chips and nothing to press.

On the repository list row, ✓ N counts files on this controller's disk (no hook of its own).
`hf-shelf-copy` (🖥) names the machines that last reported copies of those files.
`hf-in-library` (📚 N) counts files a library holds. On a file row the ON DISK cell
carries this disk's mark and `hf-file-in-library` for a library's copy. Only
this disk's files have `hf-file-delete` and count for `hf-verify`: a GGUF file,
or a checkpoint folder (a repository with only safetensors weights has the
button too). The answer for a checkpoint is one `hf-checkpoint-verified` line
per copy under its `hf-checkpoint` row — counts, not a row per file.

The size buckets are the values the page filters on, not their labels — `0-9`
rather than `≤9B`, so a translated label cannot move them.

**Every destructive or writing control asks first** in the page's own dialog,
`hf-confirm`: deleting files (`hf-file-delete`), clearing the token
(`hf-token-clear`), writing over files already on disk, downloading more than
the disk holds, and a folder downloaded whole — a row of a package's table of models or a safetensors
checkpoint (`hf-checkpoint-download`).
`hf-confirm-cancel` always answers no and changes nothing, so a test may open
the question and cancel it. `hf-download-start`, `hf-download-cancel` and
`hf-download-resume` act without a question when there is nothing to warn
about — assert them present, do not press them.

## `routing-cable` endpoints are ports, not always nodes

One `routing-cable` per connection, `data-t-id` = `from->to`. On the live graph
that is 18 connections where counting `path` inside `routing-cables` returns 54 —
each edge draws an invisible hit-path, the visible cable and the ✕ puck's two
strokes, so the raw count was never a number about the graph.

The two ends are not all `routing-node` ids, and a test that assumes they are will
find nothing:

```
rule:nmrrahh3wbv1->rule:nmq6jdg3n31d      both ends are node ids
in:ctrl-host:proxy:8101->rule:nmrrahh3wbv1  left end is a PORT inside inputs:block
rule:nmq6jdg3n31d->out:cb:gpt-5-6-luna    the right end is a PORT inside outputs:block
```

Rules are nodes and appear as themselves. The inputs and outputs are each one
side panel (`inputs:block`, `outputs:block` — `<aside>` elements beside the
canvas, no longer nodes on it) holding many ports, and an edge attaches to a
**port** — which is the useful thing, since "some input reaches this rule" is
weaker than "port 8101 reaches it". To assert a path end to end, match the
prefix (`in:` / `out:`) rather than expecting a node id. A port of a panel is a
dot on the panel's border, and a row scrolled out of the panel's view keeps its
dot at the panel's edge (class `clamped`) with its cables.

Note the host segment in those port ids: it carries the controller's display
name, not its host id. See below.

## A cell has three lifecycle states, not two

A card offers `cell-start` **or** `cell-stop` — never both, and sometimes
neither. The third state is `reserved`: the cell is kept, nothing is configured
to run in it, so there is nothing to start. Such a card offers only
`cell-configure` and `cell-delete`.

```
running   → cell-stop
stopped   → cell-start
reserved  → neither; configure it first
```

A caravan cell used to begin at `node-caravan-add` («＋ Add model», one per machine): the editor opened on a new cell and Apply made it.
That button and the new-cell wizard are gone (issue #11); a stopped configuration's Start runs a model again, and the cell editor's form makes a new one. There is no reserved step
in between any more (the Reserve-cell stub, `board-cell-add`, left in 1.3.393,
the operator's call). A cell can still be reserved: an engine shelf's
`engine-model-reserve` holds a port for a model in an engine. So "a card offers
exactly one of start/stop" is the wrong assertion — it is right for the two
states a configured cell can be in, and reserved is neither of them.

## Host id and display name are different strings

Cards are addressed by **host id**: `controller:8005`, `<client-id>:8004`. The
board shows the **display name**, which is set per host and is usually not the
id — the controller and each client both render under a name of their own. Same
machine, two strings, and the models path shown on `/models` uses the display
name too.

They are joinable: a node carries `data-node-id` with the host id and its
header shows the name; `board-client-caption` and `board-agent-card` carry
`data-t-id` with the client id. Without that the lanes look unrelated to the
cards they own — a lane showing a display name beside cards prefixed with an id
reads as a lane with nothing in it.

A machine and a client are two records (since 2026-09-24). A machine with
caravan-scout is a node in `board-nodes-lane` — the controller is a node too,
without a scout. A client is the operator's record in `board-clients-lane`: a
caption and its agent cards, never a node, and nothing about hardware. One
computer can be both, under the same id. A fleet of the controller and two scout
machines, one of which also holds a client with two agents, renders three nodes,
one `board-client-caption` and two `board-agent-card`. A client with exactly one
agent has no caption: that agent's card carries the client's ＋. No hook deletes a whole client:
`agent-remove` removes one card, and the client goes with its last agent.

## A scout is added and let go on the board

`board-scout-add` sits under the Machines head — static markup next to the
lane, not in it, so a repaint does not wipe a typed address. It is closed
(`hidden`) until `scout-add-open` (＋ Add scout) or `scout-add-find` (🔍 Find,
which opens the scan too) in that head opens it; both say `aria-expanded`. Its
`data-t-state` reads `idle`, `working`, `ok` or `error`; `scout-add-status`
holds the words. Type into `scout-add-address` (the port in
`scout-add-port` is 8092 unless changed) and press `scout-add-connect`
(`POST /api/topology/scout/connect`): on `ok` the machine's node appears with
the next board refresh. Connecting a scout that is already here is the
connection test.

`node-disconnect` is the last item of a host's "⋯" menu (`machine-menu`; never on the controller's node), on the
machine's own page — the main board's `machine-glance` has none since 2026-10-12; until 1.3.630 it was the card's ✕. There the whole glance
opens the window, and `machine-open` is its name, a link to `/machine?host=<id>`:
`POST /api/topology/scout/disconnect` asks the scout to forget the controller
(`/api/unpair`) and forgets the machine; a silent scout's machine is only
forgotten, and returns with its scout's next heartbeat if it still holds the
controller's address. Neither touches a client or a cell.

`node-scout-silent` appears on a host's node only while its scout does not
answer, with the age of the last report. Assert it is absent on every live
node. Press `node-disconnect` only on a test machine added for the purpose.

`node-scout-waiting` stands in its place on a machine read from the controller's
file, with no report since the controller started (issue #105), and its glance
holds `node-compute-waiting` in place of the processor's row and the cards: none
of its figures is drawn until the report comes. The controller asks every scout
when it starts, so on a live fleet both are gone within a second; a machine that
is off keeps them.

## A part's slot is chosen on its board's schematic

On `/hardware`, the panel of a card or an NVMe disk on a board the reference knows (issue #118) holds `hardware-slot-scheme`:
one `hardware-slot` for each slot of the board, `data-t-id` the slot's name (`PCIEX16_1`, `M.2_4`) and `data-t-state` what
it is to the part — `mine`, `ok` (free, and it fits: an admin's has `data-slot-pick`, and a click saves it as the part's
note), `taken` (another part holds it) or `no` (it does not fit). `hardware-slot-status` under the drawing says the slot
under the pointer or the keyboard. `hardware-slot-value` is the slot chosen, `data-t-state` `hand` (written: an admin has
`hardware-slot-clear`), `table` (the only free slot that fits, named by the reference and saved nowhere) or `none`;
`hardware-slot-other` opens the note's own input (`hardware-note-input`). On the board each part with a slot carries
`hardware-slot-badge`, `data-t-id` the part, `data-t-state` `hand` or `table`. A board not in the reference keeps the
note's row (`hardware-note-edit`) and says why in `hardware-slot-unknown-board`; a Mac has no slot row at all.

## Not in scope

- `<canvas>` charts (`charts.js`, `topology-activity.js`). Canvas content is
  unreachable to a DOM test by construction; that the element rendered is all
  there is to assert, and that is enough.
- Markup restructuring. This contract adds attributes; it does not move
  anything.

No window stands under the launch block (issue #104): the Settings node of the assembly being built is `machine-build-settings`, and a saved
assembly's is `cell-settings` (issue #752; both above). The engine's inspector over the page is gone (issue #748): the engine's «⋯» is a menu, and so is a set's.
`launch-set-editor` is the machine page's. `/params` (issue #649, the owner's mockup a5) is a list and the editor of one alias, of aliases,
engine IDs and groups only. The strip of engine IDs: `params-strip` with `params-eid` each and `params-eid-link`. The list: `params-list`, its head
(`alias-search`, `alias-filter-all`, `alias-filter-system`, `alias-new`, `alias-group-add`), its groups (`alias-group`, `alias-group-head`,
`alias-group-fold`, `alias-group-new`, `alias-group-menu`) and its rows `alias-row` (`data-t-state` = `selected` on the chosen one) with
`alias-pick`, `alias-id-copy`, `alias-system-mark` and `alias-engines` (an `alias-engine-mark` each, and `alias-engines-more` for the rest beyond four places); the filter «System» draws `alias-role-free` with `alias-role-assign` and
`alias-role-new`. The editor: `alias-editor` (`data-t-state` = `new`, `clean`, `dirty` or `viewer`) with `alias-name`, `alias-id-frame`,
`alias-group-select`, `alias-comment`, `alias-role`, `alias-role-move`, the tiles `alias-type` (`data-t-state` = `on` or `off`), the settings of
a number or a file, the tabs `alias-tab` (`data-t-state` = `ok` or `todo`) and `alias-tab-add`, the panel `alias-panel` with its command fields
(`alias-command-line`, `alias-command-on`, `alias-command-off`), the notes beside the values (#692: `alias-values` with `alias-values-list` in the panel of a list, `alias-values-hints` of a number, a file or a text, `alias-values-switch` of a switch; a row `alias-value-row` with its `alias-note-choice`, `alias-note-choice-note`, `alias-note-hint`, `alias-note-hint-note`, `alias-note-switch`, the acts `alias-note-choice-add`, `alias-note-choice-remove`, `alias-note-hint-add`, `alias-note-hint-remove`, the marks `alias-note-shared` and `alias-note-lock`, and `alias-notes-problem`), `alias-insert-v`, `alias-notes`, `alias-example`,
`alias-copy-to` and `alias-tab-remove`, and the foot `alias-foot` with `alias-state`, `alias-undo`, `alias-save`, `alias-delete` or
`alias-delete-system`. A refusal stands in `alias-message`. The windows: `alias-role-window` (`alias-role-to`, `alias-role-preview`,
`alias-role-go-values`, `alias-role-go-role`) and `alias-engine-window` (`alias-slot`, `alias-engine-from`, `alias-engine-add`). The empty
caravan: `alias-empty` with `alias-ready`.

- `models-import` - opens the model import window on the Models page (`mdlImport`).

**The most a build's runs held of memory (#712).** On the machine's page the line of a build says it last: the span `machine-bench-peak` (`data-t-id` = the cell's id, `title` the
figures and the date of the peak) in `[data-machine-bench-peak="<cell id>"]`, with `data-t-state` `peak`, `stale` (an old peak: dim, with the word «outdated»), `below` (the memory's peak is above the figure the cell window calls «calculated» for the same build, which the controller puts in `ram.calcMiB` of the row: red, and the hover says so;
no figure, no red) or `unknown` (an engine with no rule of its own that was never measured: «consumption unknown»); no span where nothing is said, and the wrapper stays, `hidden`.
Beside it stands the button `machine-peak-forget` (`data-t-id` = the cell's id), only where a figure stands: it forgets the peak by `POST /api/topology/server-cell/forget-peak`, asks no
question, and the span is rewritten at once from the answer; a refusal is said as a message, and the button is free again. The cell window draws the same peak under the scales of the
memory: `[data-peak-line="ram"]` and `[data-peak-line="vram"]` (`data-t-state` as above) and a second tick beside the plan's one, and, where the controller says the peak may not fit
(`peak.warn`), `[data-peak-warn]` (`role="status"`) under both: a warning, never a refusal — the start stays. The start's own warning is a message (12 s) in the same words.
