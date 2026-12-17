// Only a deliberate press can ask the scout for a preview. Opening the drawer,
// searching and live reports use the already published inventory.
import { appConfirm } from "./dialogs.js";
import { t } from "./i18n.js";
import { api, escapeHtml as esc, toast } from "./utils.js";
import { DiskPlan } from "./disk-plan.js";
import { DiskShelf } from "./disk-shelf.js";

export class DiskActions {
  static page = null;

  constructor(doc, deps) {
    this.doc = doc;
    this.deps = deps;
    this.pending = null;
  }

  static bind(doc, deps) {
    const page = new DiskActions(doc, deps);
    DiskActions.page = page;
    doc.addEventListener("click", (event) => page.press(event.target));
    doc.addEventListener("input", (event) => {
      if (event.target.matches("[data-disk-search]")) {
        const shelf = page.shelf();
        if (shelf) {
          shelf.state.query = event.target.value;
          page.list(shelf);
        }
      } else page.schedule();
    });
    doc.addEventListener("change", (event) => {
      if (event.target.matches("[data-disk-mount]") && event.target.value) page.choose(event.target);
      else page.schedule();
    });
    doc.addEventListener("toggle", (event) => {
      const key = event.target.dataset?.diskPart;
      if (!key || !event.target.isConnected) return;
      page.shelf()?.remember(event.target);
    }, true);
    for (const event of ["focusin", "pointerover"]) doc.addEventListener(event, (e) => {
      if (e.target.closest?.("#machine-edge-disk > .edge-label")) page.schedule();
    });
  }

  static patch(node, disk) {
    const page = DiskActions.page;
    if (!page || !node?.querySelector?.("[data-disk-host]")) return;
    const shelf = new DiskShelf(disk);
    const volumes = page.root?.querySelector("[data-disk-volumes]");
    if (!volumes || page.root.dataset.diskHost !== disk.line.id) return;
    volumes.innerHTML = shelf.volumes().map((group) => shelf.space(group)).join("");
    if (page.pending || page.root.closest("[data-open]")) page.sync(true);
    else page.lastRoot = null;
  }

  get root() {
    return this.doc.querySelector("[data-disk-host]");
  }

  shelf() {
    const owner = this.deps.disk();
    return owner?.line.shared && owner.line.id === this.root?.dataset.diskHost ? new DiskShelf(owner) : null;
  }

  schedule() {
    if (this.pending || this.root?.closest("[data-open]")) queueMicrotask(() => this.sync());
  }

  current() {
    const shelf = this.shelf();
    if (!shelf?.owner.admin) return null;
    const source = this.deps.source(shelf.line.id);
    if (!source?.file) return null;
    const key = JSON.stringify([shelf.line.id, shelf.owner.picked, source, shelf.cache]);
    return { shelf, key, source };
  }

  list(shelf) {
    const el = this.root.querySelector("[data-work-inventory]");
    const focus = this.doc.activeElement;
    const part = el.contains(focus) && focus.closest("[data-disk-part]");
    // A report can reorder copies before the browser delivers the summary's toggle.
    if (part) shelf.remember(part);
    const list = shelf.list(this.pending?.answer);
    if (this.lastList !== list.body || this.lastElement !== el) {
      el.innerHTML = list.body;
      this.lastList = list.body;
      this.lastElement = el;
      if (part) {
        const item = [...el.querySelectorAll("[data-disk-part]")].find(row => row.dataset.diskPart === part.dataset.diskPart);
        if (item) {
          const action = ["[data-machine-model-choose]", "[data-work-quant-delete]"].find(selector => focus.matches(selector));
          const next = action && item.querySelector(action);
          (next || item.querySelector("summary")).focus({ preventScroll:true });
        }
      }
    }
    this.root.querySelector("[data-disk-count]").textContent = list.count;
  }

  // The selection may keep its name while the model table, a size or a
  // companion changes. Compare the actual request again, without any I/O.
  matches(state) {
    if (this.pending.key !== state?.key) return false;
    if (!this.pending.settings) return true;
    const plan = new DiskPlan({ ...this.pending.settings, line: state.shelf.line, ...this.deps.library() });
    return this.pending.request === JSON.stringify(plan.request());
  }

  sync(report = false) {
    const state = this.current();
    const invalid = this.pending && !this.matches(state);
    if (invalid) this.pending = null;
    const root = this.root;
    if (!root) return;
    const button = root.querySelector("[data-disk-check]");
    const shelf = state?.shelf || this.shelf();
    if (!shelf) return;
    if (report || invalid || this.lastRoot !== root) this.list(shelf);
    this.lastRoot = root;
    if (!button) return;
    const result = root.querySelector("[data-disk-result]");
    const check = this.pending;
    const text = !state ? t("diskPick") : check?.message || t("diskPolicy");
    const target = check?.answer && shelf.sources.length > 1 ? " · " + DiskShelf.label(check.shelf) + " · " + check.answer.disk.mount : "";
    const icon = check?.busy ? "refresh" : check?.message ? "warn" : "info";
    const body = (state ? `<strong dir="ltr">${esc(state.source.file + target)}</strong>` : "") + (check?.answer ? this.outcome(check.answer, shelf) : DiskShelf.message(icon, text));
    if (this.result !== result || this.body !== body) {
      result.innerHTML = body;
      this.result = result;
      this.body = body;
    }
    result.classList.toggle("mdisk-warn", check?.answer?.possible === false || !!check?.failed);
    button.disabled = !state || !!check?.busy;
    button.textContent = t(check?.failed ? "diskRetry" : "diskCheck");
  }

  outcome(answer, shelf) {
    const size = DiskShelf.size;
    const words = t(answer.possible ? "diskFits" : "diskShort", {size:size(answer.needBytes), required:size(answer.requiredBytes),
      left:size(answer.possible ? answer.remainingBytes : answer.missingBytes)});
    const rows = answer.candidates.map((row) => `<li><bdi dir="ltr">${esc(row.file)}</bdi> · ${esc(DiskShelf.label(row.shelf))} · ${esc(size(row.bytes))}</li>`).join("");
    return DiskShelf.message(answer.possible ? "done" : "warn", words) + (rows ? shelf.details("order", esc(t(answer.possible ? "diskRemoval" : "diskCounted")), `<ol>${rows}</ol>`) : "");
  }

  async check() {
    const state = this.current();
    if (!state || (this.pending?.busy && this.pending.key === state.key)) return;
    const { key, source, shelf } = state;
    const check = { key, busy:true, message:t("diskChecking") };
    this.pending = check;
    this.sync(true);
    try {
      const filled = source.launch ? await this.deps.config(source.launch) : source;
      if (check !== this.pending || key !== this.current()?.key) return;
      const plan = new DiskPlan({ ...source, ...filled, ...this.deps.library(), line:shelf.line });
      const request = plan.request();
      if (!request || filled?.skipped?.length) {
        check.message = t(request ? "diskUnknownParts" : plan.reason);
        return;
      }
      check.settings = { ...source, config:filled.config, cacheModels:filled.cacheModels };
      check.shelf = request.shelf;
      check.request = JSON.stringify(request);
      const answer = await this.send(request);
      if (!plan.accepts(answer, request)) throw new Error(t("diskPartial"));
      check.answer = answer;
    } catch (err) {
      check.message = err.status === 409 ? t("diskBusy") : err.message || t("diskPartial");
      check.failed = true;
    } finally {
      check.busy = false;
      this.sync(true);
    }
  }

  send(body) {
    return api("/api/topology/client-llama/cache-work", { method:"POST", body:JSON.stringify(body) });
  }

  press(target) {
    if (target.closest?.("[data-disk-check]")) return this.check();
    if (target.closest?.("[data-disk-choose]")) return this.options();
    this.schedule();
  }

  async options() {
    const shelf = this.shelf();
    if (!shelf?.owner.admin) return;
    const box = this.root.querySelector("[data-disk-options]");
    const host = shelf.line.id;
    const paths = new Set(shelf.sources.map(([, source]) => source.disk?.mount).filter((path) => path?.startsWith("/")));
    try {
      const answer = await api("/api/fleet/hardware?hostId=" + encodeURIComponent(host));
      if (answer.hostId === host && answer.hardware?.ok) {
        for (const mount of answer.hardware.storage?.mounts || []) if (mount.path?.startsWith("/")) paths.add(mount.path);
      }
    } catch (err) { toast(err.message); }
    if (!box.isConnected || this.shelf()?.line.id !== host || !this.shelf()?.owner.admin) return;
    const options = [...paths].map((path) => `<option value="${esc(path)}">${esc(path)}</option>`).join("");
    box.innerHTML = options ? `<select dir="ltr" data-disk-mount aria-label="${esc(t("diskChoose"))}"><option value="">${esc(t("diskChoose"))}</option>${options}</select>` : DiskShelf.message("warn", t("diskNoTarget"));
    box.querySelector("select")?.focus();
  }

  async choose(input) {
    const path = input.value;
    input.value = "";
    const shelf = this.shelf();
    if (!shelf?.owner.admin || !path.startsWith("/")) return;
    const hostId = shelf.line.id;
    if (!await appConfirm(t("diskConfirm", { path, host:shelf.line.name }), {title:t("diskChoose")})) return;
    const now = this.shelf();
    if (!now?.owner.admin || now.line.id !== hostId || !input.isConnected) return;
    this.pending = null;
    this.sync(true);
    try {
      await this.send({ hostId, how:"disk", path });
      await this.deps.refresh();
    } catch (err) { toast(err.message); }
  }
}
