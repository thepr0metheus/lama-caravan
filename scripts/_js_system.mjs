// A made-up caravan for the snapshots of the page /system (#768): what its controller answers to the page, and what the page asks of it. Every name in it is made up.
// `answers` holds an answer by its door — «/api/state», «POST /api/auth/users» —, a value or what makes one of the body and the query; `refuses` holds the refusals the
// same way, as the controller words them: `{ status, error, key, params }`. A door that is in neither is refused as a controller without it would.
export const NOW = 1798185600;   // 25.12.2026, 08:00 UTC
const MINUTE = 60, HOUR = 3600, DAY = 86400;

export const HOSTS = [
  { id: "dune", name: "dune", role: "host", online: true, waiting: false, lastSeen: NOW - 4, platform: "linux", scoutVersion: "2.24.0", gpus: [{ uuid: "GPU-a", name: "RTX 3090" }],
    servers: [{ cellId: "c1", modelPath: "Birch-70B/oakworks/Q4/birch.gguf", model: "Birch-70B/oakworks/Q4/birch.gguf", slotConfig: { RUNNER: "kiln" }, phase: "running" },
              { cellId: "c2", slotConfig: { RUNNER: "reed", VOICE: "es" }, phase: "stopped" }] },
  { id: "oasis", name: "oasis", role: "host", online: true, waiting: false, lastSeen: NOW - 7, platform: "darwin", scoutVersion: "2.24.0", gpus: [], servers: [{ cellId: "c3", slotConfig: { RUNNER: "clerk" }, phase: "stopped" }] },
];

/** The engines the caravan starts, as its registry says them: one reads files of the library, one takes a word of its own table, one takes no model. */
export const RUNNERS = [
  { id: "kiln", modelField: "MODEL_FILE", formats: ["gguf"], artifacts: ["llm-gguf"] },
  { id: "reed", modelField: "VOICE", formats: [], table: { name: "voices", default: "en", rows: [{ word: "en", label: "en", path: "" }, { word: "es", label: "es", path: "" }] } },
  { id: "clerk", modelField: "", formats: [] },
];

const GB = 2 ** 30;
const file = (path, gb, over = {}) => ({ path, sizeBytes: gb * GB, sizeGb: gb, ageDays: 3, referenced: false, referencedBy: [], readBy: [], group: path, ...over });
/** What lies on the models' disk: 60 GB no assembly needs, 340 GB they do, of a disk of 7 000 GB with 5 500 taken. */
export const FILES = [
  file("Cedar-8B/oakworks/Q4/cedar-1.gguf", 6, { ageDays: 9 }), file("Cedar-8B/oakworks/Q4/cedar-2.gguf", 4, { ageDays: 9 }),
  file("Fern-2B/pinelab/Q8/fern.gguf", 2, { ageDays: 0 }), file("Birch-70B/oakworks/Q2/birch.gguf", 48, { ageDays: 40 }),
  file("Birch-70B/oakworks/Q4/birch.gguf", 338, { referenced: true, referencedBy: ["dune:c1"], readBy: ["dune:c1"] }),
  file("Sprout-1B/oakworks/Q4/sprout.gguf", 2, { referenced: true, referencedBy: ["dune:c1"], readBy: ["dune:c1"] }),
];

/** The driver of the machine `dune` as its scout and the controller say it: one runs, two are offered. */
export const DRIVER = {
  ok: true, hostId: "dune", name: "dune", running: "615.71.09", runningError: "", installed: { package: "nvidia-driver-615-open", version: "615.71.09-0ubuntu1" }, cards: ["RTX 3090", "RTX 5090"],
  offers: [{ kind: "same", package: "nvidia-driver-615-open", version: "615.78.08-0ubuntu1" }, { kind: "new", package: "nvidia-driver-620-open", version: "620.73.04-0ubuntu1" }],
  rebootForDriver: false, rebootPending: false, rebootPendingPackages: [], secureBoot: true, moduleRejected: false, checkedAt: NOW - HOUR,
  nextBoot: { kernel: "7.0.0-44-generic", loader: "grub", kernelRunning: "7.0.0-44-generic", secureBoot: true, module: { version: "615.71.09", signer: "Canonical Ltd. Kernel Module Signing" }, warnings: [] },
  job: { running: false, startedAt: null, tag: null, done: false, rc: null, error: null }, auto: { check: false, install: false, lastCheckAt: null, lastInstall: null },
};

/** Who may open the caravan, and where they are signed in: the one who looks, one more person, two sign-ins nobody came by for a week. */
export const PEOPLE = {
  enabled: true, user: "mira", role: "admin", fleetTokenSet: true,
  users: [{ username: "mira", createdAt: NOW - 79 * DAY, role: "admin" }, { username: "otto", createdAt: NOW - 5 * DAY, role: "viewer" }],
  sessions: [
    { id: "s1", username: "mira", createdAt: NOW - 25 * DAY, lastSeen: NOW - 20, ip: "10.0.0.7", ua: "Mozilla/5.0 (Macintosh)", device: { kind: "browser", name: "Mac" }, current: false, old: false },
    { id: "s2", username: "mira", createdAt: NOW - 7 * HOUR, lastSeen: NOW, ip: "10.0.0.8", ua: "Mozilla/5.0 (Macintosh)", device: { kind: "browser", name: "Mac" }, current: true, old: false },
    { id: "s3", username: "otto", createdAt: NOW - 4 * DAY, lastSeen: NOW - 15 * HOUR, ip: "10.0.0.9", ua: "Mozilla/5.0 (iPhone)", device: { kind: "browser", name: "iPhone" }, current: false, old: false },
    { id: "s4", username: "mira", createdAt: NOW - 28 * DAY, lastSeen: NOW - 25 * DAY, ip: "10.0.0.21", ua: "python-requests/2.33", device: { kind: "script", name: "Python" }, current: false, old: true },
    { id: "s5", username: "mira", createdAt: NOW - 9 * DAY, lastSeen: NOW - 9 * DAY, ip: "", ua: "", device: null, current: false, old: true },
  ],
};

const model = (cards, over = {}) => ({ hostId: "dune", engineId: "kiln", modelId: "Birch-70B/oakworks/Q4/birch.gguf", gpuUuids: cards, ...over }), voice = (word) => model([], { engineId: "reed", modelId: word });
const right = (action, target = {}) => ({ action, target }), GROUPS = Array.from({ length: 13 }, (_, at) => (at ? { id: `g${at + 1}`, label: `Group ${at + 1}`, labelKey: "" } : { id: "model", label: "", labelKey: "paramsGroupModel" }));
/** The rights as the controller lists them: each with the fields that limit it. */
export const ACTIONS = Object.entries({
  "catalog.read": "hostId", "params.read": "groupId", "aliases.write": "groupId", "sets.write": "engineId", "weightEndings.write": "", "engine_ids.write": "", "engine_ids.review": "", "model_fits.write": "",
  "drafts.prepare": "hostId engineId modelId gpuUuids", "assemblies.start": "hostId engineId modelId gpuUuids", "assemblies.startAssigned": "hostId engineId modelId gpuUuids cellId",
  "assemblies.stop": "hostId cellId", "assemblies.restart": "hostId cellId", "models.download": "storeId",
}).map(([id, fields]) => ({ id, fields: fields.split(" ").filter(Boolean) }));
/** Two agents: one works, with six rights of fourteen; the token of the other was taken back. */
export const AGENTS = {
  ok: true, actions: ACTIONS,
  accounts: [
    { id: "agent-one", name: "pathfinder", revision: 4, createdAt: NOW - 24 * DAY, tokenState: "active", expiresAt: NOW + 340 * DAY,
      grants: [right("catalog.read", { hostId: "dune" }), right("engine_ids.write"), right("models.download", { storeId: "local" }), right("drafts.prepare", model(["GPU-a"])), right("drafts.prepare", voice("en")),
               right("drafts.prepare", voice("es")), right("assemblies.start", model(["GPU-a"])), right("assemblies.stop", { hostId: "dune", cellId: "c1" })] },
    { id: "agent-two", name: "herald", revision: 2, createdAt: NOW - 2 * DAY, tokenState: "revoked", expiresAt: null, grants: GROUPS.map((one) => right("params.read", { groupId: one.id })) },
  ],
  resources: {
    hosts: [{ id: "dune", name: "dune", gpus: [{ id: "GPU-a", name: "NVIDIA GeForce RTX 3090" }, { id: "GPU-b", name: "NVIDIA GeForce RTX 5090" }] }, { id: "oasis", name: "oasis", gpus: [] }],
    engines: [{ id: "kiln", name: "Kiln" }, { id: "reed", name: "Reed" }, { id: "clerk", name: "Clerk" }], groups: GROUPS, stores: [{ id: "local", name: "local", role: "controller" }],
    assemblies: [{ cellId: "c1", ...model(["GPU-a"]) }, { cellId: "c2", ...voice("es") }, { cellId: "c3", hostId: "oasis" }],
  },
};
const event = (at, id, action, over = {}) => ({ operationId: id, kind: id ? "operation" : "refusal", actor: "pathfinder", actorKind: "agent", agentId: "agent-one", action, at: NOW - at, result: "ok", code: null, target: {}, ...over });
const byAdmin = (at, id, action, target = {}) => event(at, id, action, { actor: "mira", actorKind: "admin", target });
/** What the journal of the first agent holds, the newest first. */
export const EVENTS = [
  event(10 * MINUTE, "op-9", "engine_ids.write"), event(11 * MINUTE, "op-8", "engine_ids.write"),
  byAdmin(12 * MINUTE, "op-7", "set-grants", { before: [right("params.read", { groupId: "g2" })], after: [right("engine_ids.write"), right("assemblies.stop", { hostId: "dune", cellId: "c1" })] }),
  event(HOUR, null, "assemblies.startAssigned", { result: "refused", code: "insufficient_scope", target: { cellId: "c2" }, repeats: 3 }),
  event(DAY, "op-5", "models.download", { result: "accepted", target: { storeId: "local", repo: "oakworks/Cedar-8B" } }), event(2 * DAY, "op-4", "weightEndings.write", { result: "denied", code: "insufficient_scope" }),
  event(3 * DAY, "op-3", "assemblies.stop", { result: "accepted", target: { hostId: "dune", cellId: "c1" } }), byAdmin(4 * DAY, "op-2", "issue", { agentId: "agent-one" }), byAdmin(5 * DAY, "op-1", "create", { agentId: "agent-one" }),
];

/** What the settings file of the caravan has in each of its sections; the host has no launch file of the former server. */
const some = (n, made = () => ({})) => Object.fromEntries(Array.from({ length: n }, (_, at) => [`one-${at}`, made(at)]));
export const SETTINGS = {
  "controller-config": null, "admin-state": { topology: { hosts: some(2), serverSlots: some(3), onDemandGroups: some(2), modelNotes: some(5) }, paramEntries: some(7), launchSets: some(1), engineIds: { next: 4, ids: [{}, {}, {}] }, hfToken: "__redacted__" },
  "agent-proxies": { routes: Array.from({ length: 11 }, (_, at) => ({ id: `route-${at}` })), policy: {} }, "cloud-providers": { accounts: [{}], pools: [{}, {}, {}, {}, {}] }, "model-catalog": { endpoints: {} },
};
const KEYS = { "provider-secrets": { made: "up" }, "auth-db": { users: [{}] } };

export class MadeUpCaravan {
  constructor() {
    this.calls = [];
    this.refuses = {};
    this.leaves = {};   // what a load of a settings file leaves undone, as the controller says it: `emptied`, `stillUnread`
    this.shut = [];     // the sections of the settings it has not read (`unreads`)
    this.events = structuredClone(EVENTS);
    this.settings = structuredClone(SETTINGS);
    this.answers = {
      "/api/auth/me": { enabled: true, authenticated: true, user: "mira", role: "admin" },
      "/api/controller-info": {
        ok: true, appVersion: "2.3.1", container: true, projectGit: { ok: true, baked: true, head: "abc1234de", branch: "", dirtyCount: 0 },
        services: [{ unit: "lama-caravan (container)", ok: true, active: "active", sub: "running", pid: "7", since: "Fri 2026-12-25 06:55:00" },
                   { unit: "agent-proxies (child)", ok: true, active: "active", sub: "running", pid: "9", since: "Fri 2026-12-25 06:56:00" }],
        disk: { path: "/data/models", totalGb: 7000, freeGb: 1500, usedGb: 5500 }, models: { count: 12, totalGb: 3000 }, time: NOW,
      },
      "/api/state": {
        appVersion: "2.3.1", projectGit: { ok: true, baked: true, head: "abc1234de", branch: "", dirtyCount: 0 }, container: true, settingsPassphrase: true, paths: { service: "llamacpp-current.service" }, service: {},
        diagnostics: { summary: "", fix: "", legacyActive: false, checks: [
          { kind: "good", title: "container mode", detail: "data dir /data" }, { kind: "good", title: "data dir writable", detail: "ok" },
          { kind: "good", title: "proxy child", detail: "pid 9, respawns 0" }] },
        runners: structuredClone(RUNNERS), models: FILES.map((one) => ({ path: one.path, name: one.path.split("/").at(-1), kind: "model", format: "gguf", size: one.sizeBytes })), artifacts: [],
      },
      "/api/topology": { time: NOW, nodes: [{ id: "controller", role: "controller", name: "shelf", online: true }, ...structuredClone(HOSTS)], proxies: Array.from({ length: 11 }, (_, at) => ({ id: `route-${at}` })) },
      "/api/fleet/scout-release": () => ({ release: { commit: "r2" }, running: "r2", sameScout: true, platform: "linux-x86_64", platforms: ["linux-x86_64"] }),
      "/api/gpu-driver/machines": { ok: true, machines: [{ hostId: "dune", name: "dune", online: true, waiting: false, cards: ["RTX 3090", "RTX 5090"], auto: structuredClone(DRIVER.auto) },
        { hostId: "oasis", name: "oasis", online: true, waiting: false, cards: [], auto: structuredClone(DRIVER.auto) }] },
      "/api/gpu-driver": structuredClone(DRIVER),
      "/api/gpu-driver/update-status": { running: true, done: false, rc: null, error: null, startedAt: NOW - 2 * MINUTE, tag: "driver", lines: ["Reading package lists...", "Unpacking nvidia-driver-615-open"] },
      "POST /api/gpu-driver/update": { running: true, done: false, rc: null, error: null, startedAt: NOW, tag: "driver", lines: [] },
      "POST /api/gpu-driver/auto": ({ hostId, check, install }) => Object.assign(this.answers["/api/gpu-driver/machines"].machines.find((one) => one.hostId === hostId).auto, { check: check || install, install }),
      "/api/auth/overview": structuredClone(PEOPLE),
      "POST /api/auth/users": (body) => this.account(body),
      "POST /api/auth/sessions/revoke": (body) => this.closed(body),
      "/api/auth/agents": structuredClone(AGENTS),
      "POST /api/auth/agents": (body) => this.agent(body),
      "/api/auth/agent-audit": ({ agentId, operationId }) => ({ ok: true, events: this.events.filter((one) => one.agentId === agentId && (!operationId || one.operationId === operationId)) }),
      "/api/models/unused": { ok: true, path: "/data/models", files: structuredClone(FILES), unusedCount: 4, unusedGb: 60 },
      "POST /api/models/gc": ({ files }) => { this.gone(files); return { deleted: files, freedGb: 41.5, cells: [], kept: [], stopped: [], strata: [] }; },
      "POST /api/auth/fleet-token": (body) => ({ fleetToken: body.regenerate ? "made-up-new-token" : "made-up-token" }),
      "/api/settings/export": ({ secrets }) => ({ ok: true, bundle: this.exported(secrets === "1") }),
      "POST /api/settings/export": ({ secrets, passphrase }) => ({ ok: true, bundle: this.exported(secrets, passphrase) }),
      "POST /api/settings/import": (body) => this.taken(body),
      "POST /api/repair/user-service": { state: {} },
      "POST /api/auth/logout": { ok: true },
    };
  }

  /** The driver of the machine `dune` with what is said here of it, and that machine in the list of those with cards. */
  driver(over) { return Object.assign(this.answers["/api/gpu-driver"], over); }
  carded(over, at = 0) { return Object.assign(this.answers["/api/gpu-driver/machines"].machines[at], over); }

  /** A refusal of a change that something of now stands against. */
  static clash(error) { return Object.assign(new Error(error), { status: 409, data: { ok: false, error } }); }

  /** A change of the accounts, as the controller makes it: the next reading says it. */
  account({ action, username, role }) {
    const said = this.answers["/api/auth/overview"], known = said.users.find((one) => one.username === username);
    if (action === "create" && known) throw MadeUpCaravan.clash(`user ${username} already exists`);
    if (action === "create") said.users.push({ username, createdAt: NOW, role });
    if (action === "set-role") known.role = role;
    if (action === "delete") { said.users = said.users.filter((one) => one !== known); said.sessions = said.sessions.filter((one) => one.username !== username); }
    return { ok: true };
  }

  /** The sign-ins closed: one, the old ones named, or all but the caller's. `used`: the old ones somebody came by since the page looked. */
  closed({ id, old, others }) {
    const said = this.answers["/api/auth/overview"], before = said.sessions.length, used = this.used || [];
    said.sessions = said.sessions.filter((one) => (others ? one.current : old ? !old.includes(one.id) || used.includes(one.id) : one.id !== id));
    const revoked = before - said.sessions.length;
    return old ? { ok: true, revoked, kept: old.filter((one) => used.includes(one)) } : others ? { ok: true, revoked } : { ok: true };
  }

  /** A change of an agent's account, as the controller makes it: at the revision the caller read, and no other, with its line in the journal. */
  agent({ action, id, revision, name, expiresAt, grants }) {
    const said = this.answers["/api/auth/agents"], account = action === "create" ? { id: `agent-${name}`, name, revision: 0, createdAt: NOW, tokenState: "unissued", expiresAt: null, grants: [] } : said.accounts.find((one) => one.id === id);
    if (action === "create" && said.accounts.some((one) => one.name === name)) throw MadeUpCaravan.clash("agent account name already exists");
    if (action !== "create" && account.revision !== revision) throw MadeUpCaravan.clash("the account changed: read it again");
    const target = action === "set-grants" ? { before: account.grants, after: grants } : action === "delete" ? { agentId: id, name: account.name, grants: account.grants } : { agentId: account.id };
    this.events.unshift(byAdmin(0, `op-${this.events.length + 1}`, action === "issue" && ["active", "expired"].includes(account.tokenState) ? "rotate" : action, target));
    this.events[0].agentId = account.id;
    account.revision += 1;
    if (action === "create") said.accounts.push(account);
    if (action === "issue") Object.assign(account, { tokenState: "active", expiresAt });
    if (action === "revoke") Object.assign(account, { tokenState: "revoked", expiresAt: null });
    if (action === "set-grants") account.grants = grants;
    if (action === "delete") { said.accounts = said.accounts.filter((one) => one !== account); return { ok: true }; }
    return { ok: true, account, ...(action === "issue" ? { token: "made-up-agent-token" } : {}) };
  }

  /** The settings as one file, as the controller makes it: the keys and the accounts asked for or left out, and shut with a password where one was said. */
  bundle(secrets, passphrase = "") {
    const files = Object.fromEntries(Object.entries({ ...this.settings, ...(secrets ? KEYS : some(0)) }).map(([name, content]) => [name, { kind: "json", content: passphrase && KEYS[name] ? { enc: "aes-256-gcm/scrypt", data: "made up" } : content }]));
    for (const name of Object.keys(KEYS)) files[name] ??= { kind: "json", content: null, omitted: "secrets not requested" };
    return { format: 1, kind: "lama-caravan-settings", exportedAt: NOW, includesSecrets: secrets, files };
  }

  /** What the controller says of a file of its settings it has not read: to who asks for a change of it, and in the answers that need it. */
  static unread(file) {
    const why = "expected value at line 1";
    return { ok: false, error: `the caravan did not read its settings file ${file} (${why}). Nothing is changed.`, key: "settingsUnread", params: { file, why } };
  }

  /** The files of the settings by the sections of the bundle, in the order the controller looks at them, each with the list of the board that is in it. */
  static LISTS = { "admin-state": "", "agent-proxies": "clients", "cloud-providers": "pools", "provider-secrets": "keys" };

  /** The controller has not read these sections of its settings, and has read the others: none named, it has read them all. The main one is said with the models' files, whose
   *  owners nobody knows then, and with no machine but the controller's own, for the machines are in it; the lists of the board with its picture. `known`: whether a list was read
   *  before, and that is in force. */
  unreads(sections, { known = false } = {}) {
    const unused = this.answers["/api/models/unused"], picture = this.answers["/api/topology"], carded = this.answers["/api/gpu-driver/machines"], { resources } = this.answers["/api/auth/agents"], lists = sections.filter((one) => MadeUpCaravan.LISTS[one]);
    this.shut = sections;
    this.fleet ??= { nodes: picture.nodes, machines: carded.machines, held: { hosts: resources.hosts, assemblies: resources.assemblies } };
    picture.nodes = this.fleet.nodes.filter((one) => one.role === "controller" || !sections.includes("admin-state"));
    carded.machines = sections.includes("admin-state") ? [] : this.fleet.machines;
    Object.assign(resources, sections.includes("admin-state") ? { hosts: [], assemblies: [] } : this.fleet.held);
    if (sections.includes("admin-state")) Object.assign(unused, { ownersUnknown: MadeUpCaravan.unread("admin.json"), unusedCount: null, unusedGb: null }); else delete unused.ownersUnknown;
    if (lists.length) picture.unreadLists = Object.fromEntries(lists.map((one) => [MadeUpCaravan.LISTS[one], { ...MadeUpCaravan.unread(`${one}.json`), known }])); else delete picture.unreadLists;
  }

  /** The bundle as a person gets it: with a section that did not read there is none, and the keys are looked at only for a bundle that holds them. */
  exported(secrets, passphrase) {
    const left = Object.keys(MadeUpCaravan.LISTS).find((one) => this.shut.includes(one) && (secrets || one !== "provider-secrets")), said = left && MadeUpCaravan.unread(left === "admin-state" ? "admin.json" : `${left}.json`);
    if (said) throw Object.assign(new Error(said.error), { status: 409, data: said });
    return this.bundle(secrets, passphrase);
  }

  /** A file taken back: tried first, or written over the settings. A refusal comes with a code of 200, and what is shut opens with the word "open" alone. */
  taken({ bundle, dryRun, passphrase }) {
    if (bundle.kind !== "lama-caravan-settings") return { ok: false, error: "this file is not a Lama Caravan settings export", key: "settingsForeignFile", params: {} };
    const at = (name) => bundle.files[name]?.content ?? null, own = Object.keys(this.settings), locked = (name) => !!at(name)?.enc;
    if (dryRun) {
      const said = own.map((name) => (at(name) === null ? { name, action: "skip", note: "not in the file" } : { name, action: JSON.stringify(at(name)) === JSON.stringify(this.settings[name]) ? "same" : "replace" }));
      const keys = Object.keys(KEYS).map((name) => (at(name) === null ? { name, action: "skip", note: "secrets not requested" } : { name, action: locked(name) ? "locked" : "replace", note: "" }));
      const retired = at("client-labels") ? [{ name: "client-labels", action: "skip", note: "nothing reads them" }] : [];
      return { ok: true, dryRun: true, changes: [...said, ...keys, ...retired], includesSecrets: bundle.includesSecrets, exportedAt: bundle.exportedAt, ...this.leaves };
    }
    if (passphrase && passphrase !== "open") return { ok: false, error: "wrong passphrase for the credentials in this settings file", key: "settingsWrongPassword", params: {} };
    const names = [...own, ...Object.keys(KEYS)].filter((name) => at(name) !== null), left = names.filter((name) => locked(name) && !passphrase);
    for (const name of own) if (at(name) !== null) this.settings[name] = at(name);
    this.unreads(this.shut.filter((one) => !names.includes(one) || left.includes(one)));   // a file that was written reads again
    return { ok: true, written: names.filter((name) => !left.includes(name)), skipped: [...left, ...(at("client-labels") ? ["client-labels"] : [])], backup: "/data/state/settings-backups/20261225-080000-000001-before-import.json", ...this.leaves };
  }

  /** The files `paths` are off the disk, as the next listing says it. */
  gone(paths) { const said = this.answers["/api/models/unused"]; said.files = said.files.filter((one) => !paths.includes(one.path)); }

  /** The machine `id` as the board's picture has it, with what is said here of it. */
  host(id, over) { return Object.assign(this.answers["/api/topology"].nodes.find((one) => one.id === id), over); }

  check(title, over) { return Object.assign(this.answers["/api/state"].diagnostics.checks.find((one) => one.title === title), over); }

  async call(path, { method = "GET", body } = {}) {
    const sent = typeof body === "string" ? JSON.parse(body) : body, [door, query = ""] = path.split("?");
    this.calls.push([method, path, sent]);
    const at = method === "GET" ? door : `${method} ${door}`, refusal = this.refuses[at];
    if (refusal) throw Object.assign(new Error(refusal.error), { status: refusal.status ?? 500, data: refusal });
    if (!Object.hasOwn(this.answers, at)) throw Object.assign(new Error("not found"), { status: 404, data: { ok: false, error: "not found" } });
    const said = this.answers[at];
    return structuredClone(typeof said === "function" ? said(method === "GET" ? Object.fromEntries(new URLSearchParams(query)) : sent) : said);
  }

  /** What the page asked to be changed: every question but the readings, by its door and its body. */
  get asked() { return this.calls.filter(([method]) => method !== "GET").map(([, path, body]) => [path.replace("/api/", ""), body]); }
}

export { MINUTE, HOUR, DAY };
