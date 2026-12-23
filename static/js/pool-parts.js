// The small parts Routing draws its cards, its models and its pools' rows of, each in one place (issue #754): the grip a card is carried by, the
// socket a cable lands on, the handle a model is carried by, who is blocked for it, that no pool names it, what it or a pool does, the row a new cable
// starts from — and by what key a model is known, how a local output is called and where it stands. Cut out of pool-board.js, which may only shrink:
// the tiles (pool-tiles.js) and the pools' rows (pool-rows.js) draw with the same ones.
import { CaravanIcon } from "./caravan-icons.js";
import { t } from "./i18n.js";
import { JOB_LABELS, JOB_MARKS } from "./model-jobs.js";
import { ModelQueue } from "./model-queue.js";
import { escapeHtml } from "./utils.js";

export class PoolParts {
  /** The key a target is known by on the board: an account's model, or a local output. "" for a row with no cable — no key, no cable. */
  static key(target) {
    if (target?.output) return ModelQueue.outputKey(target.output);
    return target?.accountId && target?.model ? `acc:${target.accountId}/${target.model}` : "";
  }

  /** A card's grip, in its head (the owner, 2026-10-12: "the order of the blocks in Clients, Sets and Pools changed by dragging"). */
  static gripHtml() {
    return `<span class="pb-card-grip" data-pb-card-grip tabindex="0" role="button" title="${escapeHtml(t("pbCardGrip"))}" aria-label="${escapeHtml(t("pbCardGrip"))}">${CaravanIcon.html("grip")}</span>`;
  }

  /** The input dot of a card is a handle too (1.3.587; the owner, 2026-10-18: "from the right block pull a link to the left block, even onto the part a
   *  link already leaves from — a new link, a new row"): every card has the end that is always there. A click on it does nothing. */
  static PULL = { model: ["pb-pull-model", "pbPullModel"] };

  static pullHtml(of) {
    const [hook, hint] = PoolParts.PULL[of];
    return `<span class="pb-dot in" data-pb-in data-t="${hook}" title="${escapeHtml(t(hint))}"></span>`;
  }

  /** A model's handle (1.3.503, the owner, 2026-10-12: "a model carried onto Pools makes a pool of it"): carried onto the Pools column it makes a pool
   *  of the model, named after it; onto a pool, a row of that pool. A click lists the same places. */
  static modelGrabHtml() {
    return `<span class="pb-model-grab" data-pb-out="model" data-t="pb-model-grab" title="${escapeHtml(t("pbModelGrab"))}" aria-label="${escapeHtml(t("pbModelGrab"))}">${CaravanIcon.html("grip")}</span>`;
  }

  /** "⊘ SpiderMonkey, hermes" on a model or a source blocked for those clients; nothing when none is blocked for it. */
  static closedHtml(names) {
    if (!names?.length) return "";
    const said = names.join(", ");
    return `<span class="pb-chip pb-closed" data-t="pb-model-closed" title="${escapeHtml(t("pbClosedTitle", { names: said }))}">${CaravanIcon.html("blocked")} ${escapeHtml(said)}</span>`;
  }

  /** The one thing a model's card says of its pools: that none uses it. Which pools do stands in the strip, in the route of the model; a model in a
   *  pool says nothing here (the owner, 2026-10-13: "crowded and motley"). */
  static unusedHtml() {
    return `<span class="pb-use none" data-t="pb-model-unused">${escapeHtml(t("pbInNoPool"))}</span>`;
  }

  /** What a local model does: the first job's mark in the slot before the name, every job in its hover. One whose job cannot be named has an empty
   *  slot, so the names stand in one line. */
  static jobHtml(jobs) {
    const said = jobs.filter((job) => Object.hasOwn(JOB_MARKS, job));
    return `<span class="pb-model-mark" aria-hidden="true"${said.length ? ` title="${escapeHtml(said.map((job) => t(JOB_LABELS[job])).join(", "))}"` : ""}>${said.length ? JOB_MARKS[said[0]] : ""}</span>`;
  }

  /** What a pool does, as the controller says its rows do together (`pool.kind`, rust/crates/admin/src/common/model_kinds.rs; 1.3.502 — what GET
   *  /v1/models tells the clients): the jobs' marks, a 🖼 for a chat that takes pictures, the languages in the hint; ⚠ when the rows do different work,
   *  said because the list says nothing of such a pool. Unknown — nothing. */
  static kindHtml(kind) {
    if (!kind) return "";
    if (kind.mixed) return `<span class="pb-kind mixed" data-t="pb-kind" data-t-state="mixed" title="${escapeHtml(t("pbKindMixed"))}">${CaravanIcon.html("warn")}</span>`;
    const jobs = (kind.jobs || []).filter((job) => Object.hasOwn(JOB_MARKS, job));
    if (!jobs.length) return "";
    const pictures = (kind.inputs || []).includes("image");
    const said = [jobs.map((job) => t(JOB_LABELS[job])).join(", "), pictures ? t("pbKindPictures") : "",
      (kind.languages || []).length ? kind.languages.join(", ") : ""].filter(Boolean).join(" · ");
    return `<span class="pb-kind" data-t="pb-kind" data-t-state="known" title="${escapeHtml(said)}">`
      + `${jobs.map((job) => JOB_MARKS[job]).join("") + (pictures ? CaravanIcon.html("image") : "")}</span>`;
  }

  /** A "＋" row that starts a new cable — a pool's onto a model: a dashed row with a dashed dot, carried by any point of it (the owner, 2026-10-12: "drag
   *  not only by the circle but by the whole row"). It does nothing on a click: what it adds needs the place the cable lands on. */
  static newOutHtml(kind, testName, label, hint) {
    return `<div class="pb-new-out" data-pb-grab data-t="${escapeHtml(testName)}" title="${escapeHtml(hint)}"><span>${CaravanIcon.html("add")} ${escapeHtml(label)}</span>`
      + `<span class="pb-dot out open" data-pb-out="${escapeHtml(kind)}" title="${escapeHtml(hint)}"></span></div>`;
  }

  /** The video cards by their numbers, «GPU 1» or «GPU 0 + 1»: one of them has its own colour on the whole page, by its number. */
  static gpuHtml(cards) {
    return `<b class="pb-gpu"${cards.length === 1 ? ` data-gpu="${cards[0] % 4}"` : ""}>GPU ${cards.join(" + ")}</b>`;
  }

  /** A machine's mark in its card's head: a line drawing as grey as the text beside it — an emoji is the loudest colour on a card. */
  static MONITOR = CaravanIcon.html("machines", 14);

  /** A model's board key (`key`) → the key a refusal names it by: a machine's model by its output, an account's as it is. */
  static denyKey(key) {
    const k = String(key || "");
    return k.startsWith("out:") ? `model:${k.slice(4)}` : k.startsWith("acc:") ? `model:${k}` : "";
  }

  /** The machines a card's outputs say they stand on (`hostId`, the key a refusal of a machine names): one, as a rule. */
  static hostsOf(group) {
    return [...new Set((group?.outs || []).map((o) => String(o.hostId || "")).filter(Boolean))];
  }

  /** The port a local output's row says: an engine's own (Ollama's 11434, LM Studio's 1234), or null. A model of a machine's entry has none of its own —
   *  its port is the machine's entry, every model's (1.3.506) — and a cell holds one only while it runs, so no port names a cell (Papyrus
   *  caravan-scout-port-lease, 2026-11-07). */
  static enginePort(out) {
    const port = Number(out?.upstreamPort);
    return String(out?.upstreamType || "") === "engine" && Number.isInteger(port) && port > 0 ? port : null;
  }

  /** A local output as rows and lists name it: by its name, an engine's model with its engine's port after it. */
  static outLabel(out, cells) {
    const port = PoolParts.enginePort(out);
    return port ? `${cells.name(out)} :${port}` : cells.name(out);
  }

  /** Where a local output stands, as a row's target and the chooser say it: its machine, and an engine's port. */
  static where(out, group) {
    const port = PoolParts.enginePort(out);
    const machine = group?.name || "";
    return port ? `${machine} :${port}` : machine;
  }
}
