# Security: accounts, sessions and the fleet token

A fresh caravan is **not** open. Until its first account exists it answers
only its public routes: every page leads to the first-run page `/setup`, and
every other API call answers 401 naming it. (Until 2026-10-07 a fresh caravan
let anyone in until somebody made an account — on a NAS that meant anyone on
the home network could take its subscriptions and give out its keys first,
and the first user was never asked to make one.) A client of the entry needs its
key; a cell answers on its own port with no key, so keep the cells' ports closed to
all but the controller ([operations.md](operations.md)).

## The first account

**`/setup`**: every page of a fresh controller leads here — create the
account; you are signed in and taken straight to the board. The **fleet
token** is made with the account and waits in System → Scouts: adding a
scout from the board hands it over, so it is copied only for a scout set up
by hand. (Once an account exists, `/setup` redirects to `/login` — the page
works exactly once.) Further accounts, their roles and their passwords are
in System → People and sign-ins (`POST /api/auth/users`).

There is no command line any more. A lost password of the only admin: stop the
controller and take `state/auth.json` away, with an `auth.db` left beside it. The next
`/setup` makes a new first account and a new fleet token, so add each scout again.

Controller routes require a session except the public routes, the machine endpoints and the agent endpoint described below. One more thing passes with no
session: a cell's own page (2026-11-08, `fleet/cell_page.rs`). A request that came
over https through a reverse proxy (`X-Forwarded-Proto: https`) whose `Host` is the
name of a cell's page (the host of its `PAGE_URL`) goes to the running cell of that
name, as the page was open while the proxy led its name to the cell's own port. The
name is known from the last finished change of the settings, and the cell is the one
whose config names it when the request is read: a cell that lost the name gets nothing,
and two running cells of one name get nothing either (409, issue #735), even when one's
machine has not said its scout's address. Whether a cell's engine serves a page at all
is read from the same settings, its package added by link included: an import that
takes a package's page away closes the page at once. It
reaches that cell's server alone, through its machine's scout with the fleet token,
which the browser never sees; through the reverse proxy the board answers
nothing by that name, and its host-only cookie is not sent there. A save refuses a page named as the board it
came by.
`/openapi.json` is open for the reason `/health` is: it describes the API —
paths, what each does, who may call it — and holds nothing about the fleet. Accounts have two roles:
**admin** and **viewer**. The auth guard enforces the viewer's read-only access.
A viewer can only POST to `/api/auth/logout`. Previewing or saving a parameter change requires an administrator.
A viewer reads no key and nothing that may hold one ([below](#who-reads-a-key)).
Run monitors and test suites as a viewer. Accounts and sessions live in
one JSON document (`state/auth.json` next to `state/admin.json`, chmod 0600) — no external
database. An `auth.db` of the Python controller beside it is read once, at the first start,
and stays as it was.

- Passwords: PBKDF2-HMAC-SHA256, 200k iterations, per-user salt.
- Sessions: HttpOnly SameSite=Lax cookie, 30-day TTL, revocable in
  System → People and sign-ins; 5 failed logins from one IP → 60 s lockout.
- The list of sign-ins (`GET /api/auth/overview`) marks the one the request came
  from, names the device of each by its browser's own word, and says which are
  old: nobody came by for 7 days (#768). `POST /api/auth/sessions/revoke` with
  `old` closes the ones a page showed as old, but for those somebody came by
  since. The last visit is kept in memory, and the file takes it with the next
  write of the accounts, when the controller stops, and once it is a day ahead
  of what the file holds of that sign-in: a controller that lost its power
  forgets a day of visits at most, and tells no sign-in old for it that was
  used in the last six days.
- The last admin is neither demoted nor deleted, whoever else has an account:
  there is no other way back in (#768; the deletion was refused only for the
  last account of all before).
- The IP is the sender's (`rust/crates/rules/src/client_address.rs`): behind a proxy on
  this same host — the DSM's nginx on the NAS, which connects from 127.0.0.1 — the
  address that proxy names (the last `X-Forwarded-For` entry, which it appended,
  else `X-Real-IP`); from any other peer, the peer itself, whatever its headers
  say. Read from the connection alone, everyone behind the DSM was 127.0.0.1, and
  five wrong passwords from anyone locked out everyone (until 2026-10-11). The
  proxy's journal names a request's client by the same rule.

## Agent access tokens

An administrator manages accounts in System → Agents. They can
create an account, issue a token with an expiration time, replace it, revoke it,
grant or remove permissions for named resources, and delete the account. The screen uses
`GET /api/auth/agents` and `POST /api/auth/agents`. A write uses the account's
current revision. The `issue` action replaces the current token.
The `revoke` action ends it. The `set-grants` action replaces the account's grant list.
The `delete` action removes the account with its token and rights; what it did stays in the journal (#768).

The controller returns a new token once, with `Cache-Control: no-store`. Use it
over HTTPS in the `Authorization: Bearer` header for `GET /api/agent/me`. That route
returns the authenticated account, its grants and the API operations deployed for agents.
`POST /api/agent/access-check` checks the action and target against the account's current grants.
A valid token with no matching grant gets 403. A token grants access only to the agent API.
The agent uses the same token to preview and save [scoped parameter changes](params.md#scoped-agent-token),
to read its catalog and keep [assembly drafts](agent-access.md#catalog-and-drafts), and to start, stop and restart
assemblies by separate rights ([starts and operations](agent-access.md#start-and-operations)).
The controller checks the current grant while applying the write.

Agent tokens are separate from operator sessions, fleet credentials and entry keys.
The controller stores token digests and the management journal in
`state/agent-access.json` with permissions `0600`. The portable settings export
omits that file. The administrator finds an event by account or operation ID, in
System → Agents or through `GET /api/auth/agent-audit`. The journal keeps account and permission changes
with the write. The 512 most recent permission checks and delegated save results share a separate retention limit.
The controller saves them in batches after two minutes, or during a graceful stop.
An abrupt stop can lose the current batch. [Agent access design](agent-access.md)

## The fleet token (machines)

Scouts can't type passwords. Machine-to-machine calls authenticate with a
shared **fleet token** instead (generated when the first account is created):

| Direction | What carries the token |
|---|---|
| scout → controller | heartbeats (`POST /api/topology/client-heartbeat`), model downloads (`GET /api/models/download`) and folder models' listings (`GET /api/models/folder`) send `X-Caravan-Token` |
| controller → scout | every cell/routing/monitor call sends the same header |

Nobody copies it to a scout by hand: adding the scout on the board (Machines
→ ＋ Add scout) hands it over, together with the controller's address
(`POST /api/controller-url` on the scout, `controllerToken` in its
`config.json`). A scout nobody has added yet is open on the LAN, like a fresh
install; once it holds the token, its own API requires the same header too
(its page, `/api/pairing` and `/api/health` stay open), including letting go
(`/api/unpair`, the ✕ on its node) — only its controller can do that.

Regenerating (System → Scouts) invalidates the old token immediately: every
scout's heartbeats are rejected (401) and its machine shows silent. Add each
scout again on the board — the scout takes the new token once the controller
accepts a heartbeat carrying it.

## Prometheus

`GET /metrics` works with the fleet token when sign-in is on:

```yaml
scrape_configs:
  - job_name: caravan
    static_configs: [{ targets: ["controller:7990"] }]
    authorization: { type: Bearer, credentials: "<fleet token>" }
```

## Data-plane API keys

A client of the entry always has a key (see the next section), and the entry is the one
way in: a proxy port of the older kind no longer listens, and the key of such a route
gets a 403 (`entry:not-a-consumer`). The proxy reads a changed key at the next request; no
restart is needed.

## Client keys of the entry

A client of the entry (＋ in the board's clients column, operations.md "One entry
with keys") gets its own key, `lcv1_` and 48 hex characters from the system's
randomness. The key is answered once, when it is made or replaced: the board
gets only its last four characters, a save from the page keeps the stored key,
and a lost key is replaced, not shown again — the old one stops working in the
same write. A key opens every pool and every model that runs, but what is blocked for its
client: a pool or a model blocked for it answers 403 `model_not_allowed`. Nothing behind a pool reaches the client: not
the provider's headers (its organisation, its limits, its cookies), not its
words about the caravan's own sign-in (a 502, never a 401 — the client's own key
is fine), not the steps or accounts of a pool at its limit.

No other answer carries a key. Until 2026-10-11 the system monitor did: every
second, to every open page, it sent the routes' config and the proxy's state
with every key in them, the entry's clients' too, though no page read them. The
monitor now sends neither the config nor a key — the proxy's state goes out with
`keyTail` in each key's place (`KeyEntry.public_route`) — and the routes' file as
stored (`GET /api/agent-proxies/raw`, the raw editor) answers an admin only.

A port of the old kind keeps its key in its route, and an administrator reads that
key there in full. That key opens nothing any more: make
each old agent a client of the entry, and delete its route.

## Who reads a key

The settings of a build may hold a key: in `API_KEY`, in a variable of `ENV`, in a command of its own, in the value of an
alias. So may the launch line of an engine ID, a line an engine wrote and the text of a request. One place says who reads
what (`rust/crates/admin/src/config/shown/`, #772).

- **An administrator** reads and changes a form's fields as they are. A line that is shown has dots (`••••`) in the place of each
  key, and so has the copy the page makes of it: the launch line and the commands a build was saved with before.
- **A viewer** gets the mark `‹hidden›` in the answer, and the page says it as «hidden» in the reader's language. Of `ENV` it reads the
  names, and the values of the three variables that say a build's card (`CUDA_VISIBLE_DEVICES`, `TTS_DEVICE`, `DEVICE`). Of a command it
  reads the name of the program. The path an engine is asked for its health at is hidden. It reads the value of an alias unless a command
  of that alias gives it to a key. What a person wrote freely of a build, a model, an alias or an engine keeps its words, but for a key that is known by its
  first letters. A setting of a build the caravan does not know is hidden, so a new one is, until `ViewerSight` lets it. Any other new field of an answer is
  told as it is, and a test stops it: the fields a viewer reads words in are a list (`rust/crates/admin/tests/tables/viewer_fields.txt`), and the test does not pass until each
  new one is decided on. What an engine wrote is hidden whole, and the text of a request is not
  sent at all. So is hidden what another server said of a request, a provider, an engine or an engine beside the caravan's own: it may repeat whatever it was sent, in no spelling
  that could be told. The status of its answer, the moment, the account and the model stay, and the refusals the caravan writes itself are read as they
  are (`OwnRefusal`). The two addresses that ask a provider for its models answer an administrator only. Of a server's address, a cloud account's or a
  repository's an engine was installed from, it reads the scheme, the host and the port: a name, a password and a key may stand in the rest. An address
  that does not read is hidden whole, and why a request to it came to nothing is said without it, to an administrator too. The lines an installation prints keep all but the keys in them. A build's log, the launch line under the form, the files of an
  adapter, a cloud account's sign-in and the `btop` snapshot answer an administrator only, and the page says so. Of a command that only starts, a machine says
  the first letters of its line in the place of a model. A build the caravan keeps is named by its record. Of a cell with no record a viewer reads the model where
  it is a path for sure, and of its past runs no name.
- **What is shown in the place of a key is not taken back as a value.** A save, a person's or an agent's, with `‹hidden›` or `••••` anywhere in it is
  refused whole and names the field (`hiddenSentBack`): the key that is kept stays. The page types nothing into a field that shows the word for a hidden value.
  A machine's report, a password and a file of the settings are no such saves (`SentBack`, `RouteAccess::saves`).
- **An agent** reads whole what it may change, and has dots in the place of the keys in the rest: the launch lines go by `engine_ids.write`, the commands of an
  alias and those offered for it by `aliases.write` in the alias's group. A key known by its first letters is dots in the words of an alias too. Of a launch line
  an agent with `engine_ids.review` reads all but the keys in it, and any other the name of the program, as a viewer does. The text of an adapter is a program, and where a key stands in one cannot be told: it goes whole
  to an agent with `engine_ids.write` or `engine_ids.review`, and any other is told the file's name, language and size and which right opens it.

A key is told by where it stands: after an option or a variable whose name says one (`key`, `token`, `secret`, `password`, `auth`, `cookie` and
the like, `SecretSigns`), in an address (`//name:password@host`, `?token=…`), in a header, or by its first letters (`hf_`, `sk-`, `ghp_`, `glpat-`,
`lcv1_`). A line inside a line (`bash -c "…"`) is read by the same rule, and a line no shell would split is hidden whole. A key under a
name that says nothing (`--pw`, `curl -u name:secret`) cannot be told in the line an administrator is shown; a viewer gets no such line.

## The models' answers

What a model answered to a task of /benchmarks is kept shut (#778, `rust/crates/admin/src/nominations/answers.rs`). The caravan can shut a text and cannot
open one. The key that opens stands in `state/nomination-answers.json` under a password the owner makes up on the page, and that password is in no file.

- **An administrator** opens an answer with the password. The page remembers it for 15 minutes in the memory of its tab, then asks again. The page is of
  one account: under another name it is loaded anew and remembers nothing. The password goes to the controller in the body of a request. It is in no
  address, no log, no refusal and no storage of the browser.
- **A viewer and an agent** see the marks and how many models solved a task. They get no text, no shut line and no list of the answers that are kept. The
  addresses `/api/nominations/answers/…` let an administrator alone in.
- **A forgotten password cannot be restored.** Without it the texts are lost, and the marks stay.
- **A password is no shorter than an account's**, 8 characters. Whoever takes the file away can try passwords on it: a laptop of 2025 tries 97 in a second
  with all its cores. A list of 100 000 common words takes it 17 minutes, so a word from a dictionary protects nothing. Eight random letters and digits
  take it centuries. A video card is faster than a laptop, and by how much was not measured here.
- **The file says in the open** whose each answer is, to which task, about how long it is, and whether its mark was changed since. Its text alone is shut.
- **Whoever can write the file** can put an open key of their own in place of ours, and read what is shut after that. The next password shows it: the
  caravan says that the two keys are not a pair, and opens nothing. Where the whole lock was changed for another, it cannot tell that from a mistyped
  password: it says that the password does not open the answers.
- An answer stands in the memory of the program while it is shut and while it is shown. Nothing here keeps it from somebody who reads that memory.

## The judges' keys

A judge of /benchmarks (#779, `rust/crates/admin/src/nominations/judging/`) is an agent the owner gives a text to. It has no account. The text holds a key of
its own, `judge-…`, 256 random bits, and nothing but that key lets a judge in (`Access::Judge`).

- **The key opens `/api/judge/…` alone.** It stands in a header and never in an address, so it is in no log. The controller tells it once, and the file holds
  its fingerprint.
- **It goes out** with the judge's last score, after 24 hours by the caravan's clock, when the owner takes the keys back, and with the fifth model it names that
  is refused. A restart does not prolong the day. A dead key, an unknown one and somebody else's get the same 401.
- **A judge reads its own answers only**, under numbers dealt by the system's chance. The names of the models are cut out of them. It is told neither how long
  an answer took nor on which engine, and it is not told that some answers were spoiled on purpose, nor what was done to them.
- **Until the last judge is done nobody reads a score, a reason or whose a number is**, on the page or in the file: all three are shut with the lock of the
  answers. In the open stand who the judges are, on which models, and how many answers each has scored. A viewer is told how many of them are done. An agent is
  told nothing. After that it reads which answers passed and no mean. Its rows go by the solved and then by the time: an order by the mean would tell it the mean. For
  the same reason it is told no place (#792), neither beside a score nor at `GET /api/nominations/places`.
- **The texts of a round are closed whatever the mark** until its names are open, with the password too. A round of one more judge closes none: its names
  stay open.
- **A reason is somebody else's text**, and it may retell an answer. The page shows it to the owner alone, as plain text.
- **Whoever holds the text is the judge.** The caravan cannot tell whose hands the key is in, nor on which model the agent runs: it writes down what the judge
  says of itself. A model may be known by its manner of writing, too. Several judges and the spoiled answers are there against that, and neither is a proof.

## What this does NOT cover

- **Cells' own ports** answer with no key: keep them closed to all but the controller
  (firewall), and the data plane LAN-only.
- **TLS**: the controller speaks plain HTTP. If you expose it beyond the LAN, put
  a reverse proxy with TLS in front (the session cookie is not marked Secure,
  so terminate TLS before the browser).
