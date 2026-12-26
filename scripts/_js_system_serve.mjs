// The page /system over HTTP with its made-up caravan (issue #768): what a real browser opens in the tests that look at the page and press it. The caravan is the one the pins of
// the rows ask (_js_system.mjs), so what is seen and what is checked by values is one. `/system?case=NAME` is a caravan made anew, in the state CASES names; `/then?case=NAME` is
// what happens to it while the page stands open; `/asked` tells what the page asked it to change since. It prints its address and serves until it is stopped.
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { DAY, FILES, HOUR, MadeUpCaravan, MINUTE, NOW } from "./_js_system.mjs";

const STATIC = fileURLToPath(new URL("../static/", import.meta.url));
const KINDS = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml", ".woff2": "font/woff2" };

/** What happened to the caravan before the page was opened, or while it stands open. */
const CASES = {
  "": () => {},
  viewer: (it) => { it.answers["/api/auth/me"].role = "viewer"; },
  // Everything a row can say red or yellow at once.
  trouble: (it) => {
    const own = it.answers["/api/controller-info"]; Object.assign(own.services[1], { active: "failed", sub: "dead", since: "" }); own.disk.freeGb = 38.2;
    it.host("dune", { online: false, lastSeen: NOW - 12 * MINUTE }); it.answers["/api/auth/agents"].accounts[0].tokenState = "expired"; it.answers["/api/auth/agents"].accounts[0].expiresAt = NOW - DAY;
    it.driver({ job: { running: false, startedAt: NOW - HOUR, tag: "driver", done: true, rc: 100, error: null } });
  },
  installing: (it) => { it.driver({ job: { running: true, startedAt: NOW - 2 * MINUTE, tag: "driver", done: false, rc: null, error: null } }); },
  empty: (it) => {
    it.answers["/api/topology"].nodes.splice(1); it.answers["/api/gpu-driver/machines"].machines = []; it.answers["/api/auth/agents"].accounts = [];
    it.answers["/api/models/unused"].files = []; it.answers["/api/auth/overview"].sessions.splice(1);
  },
  // Two files of the caravan's settings that it has not read: the main one, and one of the board's lists.
  "settings-unread": (it) => it.unreads(["admin-state", "cloud-providers"]),
  // One more variant of a model has come to the disk.
  grown: (it) => { const path = FILES[0].path.replace("/Q4/", "/Q8/"); it.answers["/api/models/unused"].files.push({ ...FILES[0], path, group: path }); },
  // More models nobody needs than a low window has lines for.
  heap: (it) => { it.answers["/api/models/unused"].files.push(...Array.from({ length: 12 }, (_, at) => ({ ...FILES[2], path: FILES[2].path.replace("Fern-2B", `Pine-${at + 1}B`) }))); },
  // Names as long as people give them, and many of each.
  long: (it) => {
    const host = "a-machine-with-a-name-as-long-as-people-give-them_in-the-far-corner", person = "a.person-with_a-very-long-name@made-up.example.org", rights = it.answers["/api/auth/agents"], people = it.answers["/api/auth/overview"];
    const model = "A-Model-With-A-Name-As-Long-As-People-Give-Them-Instruct-2507/an-author-with-a-long-name-too/UD-Q4_K_XL/a-model-with-a-name-as-long-as-people-give-them-instruct-2507-UD-Q4_K_XL.gguf";
    it.host("dune", { name: host, scoutVersion: "2.24.0-rc.1+a-build-of-somebody" }); it.carded({ name: host }); it.driver({ name: host }); rights.resources.hosts[0].name = host;
    it.answers["/api/controller-info"].disk.path = "/volume1/a-folder-of-a-share-with-a-long-name/models-of-the-caravan"; it.answers["/api/controller-info"].projectGit = { ok: true, baked: false, head: "abc1234de", branch: "feature/a-branch-with-a-name-that-tells-the-whole-story", dirtyCount: 214 };
    Object.assign(rights.accounts[1], { name: "an agent whose name says everything it does for its people here", tokenState: "expired", expiresAt: NOW - DAY });
    rights.accounts.push(...Array.from({ length: 5 }, (_, at) => ({ id: `agent-more-${at}`, name: `one more agent number ${at + 1}`, revision: 1, createdAt: NOW, tokenState: "active", expiresAt: NOW + 400 * DAY, grants: [] })));
    rights.resources.groups[1].label = "Speculative decoding by a draft model, and every threshold of it"; rights.resources.engines[0].name = "Kiln of a very long name, the build of somebody";
    people.users[1].username = person;
    for (const one of people.sessions) if (one.username === "otto") Object.assign(one, { username: person, ip: "2001:0db8:85a3:0000:0000:8a2e:0370:7334", device: { kind: "browser", name: "Android tablet of a maker with a long name" } });
    people.sessions.push(...Array.from({ length: 14 }, (_, at) => ({ id: `o${at}`, username: person, createdAt: NOW - (40 + at) * DAY, lastSeen: NOW - (20 + at) * DAY, ip: `10.0.1.${at}`, ua: "curl/8", device: { kind: "script", name: "curl" }, current: false, old: true })));
    const needed = { ...FILES[4], path: model, group: model }, spare = model.replace("UD-Q4_K_XL/", "UD-Q8_K_XL/");
    it.answers["/api/models/unused"].files.push(needed, { ...FILES[2], path: spare, group: spare }, { ...FILES[0], path: model.replace(/^A-Model/, "Another-Model"), group: "another" });
    it.host("dune", {}).servers[0] = { cellId: "c1", modelPath: model, model, slotConfig: { RUNNER: "kiln" }, phase: "running" }; it.answers["/api/state"].models.push({ path: model, name: model.split("/").at(-1), kind: "model", format: "gguf", size: 2 ** 38 });
    for (const grant of rights.accounts[0].grants) if (grant.target.modelId?.startsWith("Birch")) grant.target.modelId = model;
    rights.resources.assemblies[0].modelId = model;
    it.events.at(-1).at = NOW - 400 * DAY;   // an event of another year says its year
  },
  // Several machines with cards, each of its own state; an old scout, one never heard; the mode of before still on; a proxy that was started again.
  many: (it) => {
    const one = it.answers["/api/gpu-driver"], { nodes } = it.answers["/api/topology"], machine = (id, over) => ({ ...structuredClone(nodes[1]), id, name: id, servers: [], ...over });
    nodes.push(machine("mesa", { scoutVersion: "2.9.0" }), machine("gully", { online: false, lastSeen: NOW - 3 * HOUR }), machine("reef", { online: false, waiting: true, lastSeen: 0, scoutVersion: "" }));
    it.answers["/api/gpu-driver/machines"].machines.push(...["mesa", "gully", "reef"].map((id) => ({ hostId: id, name: id, online: id === "mesa", waiting: id === "reef", cards: ["RTX 4090"], auto: { check: true, install: true, lastCheckAt: NOW - HOUR, lastInstall: { at: NOW - DAY, version: "615.71.09", rc: 0 } } })));
    it.answers["/api/gpu-driver"] = ({ hostId }) => ({ ...one, hostId, name: hostId, ...(hostId === "mesa" ? { nextBoot: { ...one.nextBoot, kernel: "7.0.0-48-generic", module: null, warnings: [{ kind: "nextBootNoDriver", kernel: "7.0.0-48-generic", reason: "missing", package: "linux-modules-nvidia-615-open-7.0.0-48-generic" }] } } : {}) });
    Object.assign(it.answers["/api/state"].diagnostics, { legacyActive: true }); it.check("proxy child", { detail: "pid 9, respawns 3" });
  },
  unread: (it) => { for (const door of Object.keys(it.answers)) if (door.startsWith("/api/") && !door.endsWith("/me")) it.refuses[door] = { ok: false, status: 503, error: "the settings were not read: /data/admin.json" }; },
};

class Served {
  constructor() { this.caravan = new MadeUpCaravan(); }

  /** The answer to one question: its code, its kind and its body. */
  async answer(method, url, body) {
    const { pathname, search, searchParams } = new URL(url, "http://made.up");
    if (pathname === "/then") { CASES[searchParams.get("case")](this.caravan); return [200, KINDS[".js"], "{}"]; }
    if (pathname === "/asked") return [200, KINDS[".js"], JSON.stringify(this.caravan.asked)];
    if (pathname === "/health") return [200, "application/json", JSON.stringify({ ok: true, version: "2.3.1" })];
    if (pathname.startsWith("/api/")) return this.said(method, `${pathname}${search}`, body);
    if (pathname === "/system") { this.caravan = new MadeUpCaravan(); CASES[searchParams.get("case") || ""](this.caravan); }
    const file = resolve(STATIC, pathname === "/system" ? "system.html" : `.${pathname}`);
    try { return file.startsWith(STATIC) ? [200, KINDS[extname(file)] || "application/octet-stream", await readFile(file)] : [404, "text/plain", ""]; } catch { return [404, "text/plain", ""]; }
  }

  async said(method, path, body) {
    try { return [200, "application/json", JSON.stringify(await this.caravan.call(path, { method, body: body || undefined }))]; }
    catch (error) { return [error.status || 500, "application/json", JSON.stringify(error.data || { ok: false, error: error.message })]; }
  }
}

const served = new Served();
const server = createServer(async (asked, answer) => {
  const parts = [];
  for await (const part of asked) parts.push(part);
  const [code, kind, body] = await served.answer(asked.method, asked.url, Buffer.concat(parts).toString());
  answer.writeHead(code, { "Content-Type": kind }).end(body);
});
server.listen(0, "127.0.0.1", () => console.log(`http://127.0.0.1:${server.address().port}/system`));
