import { CaravanIcon } from "./caravan-icons.js";
import { api, escapeHtml, fmtGb, toast } from "./utils.js";
import { appConfirm } from "./dialogs.js";
import { t } from "./i18n.js";

/** One resumable browser upload. The caller owns the selected Files; only its receipt is persisted. */
export class ModelUpload {
  static KEY = "caravan.modelImport";

  constructor({ send = api, encode = ModelUpload.base64, save = (receipt) => {
    if (receipt) localStorage.setItem(ModelUpload.KEY, JSON.stringify(receipt));
    else localStorage.removeItem(ModelUpload.KEY);
  } } = {}) {
    Object.assign(this, { send, encode, save });
    this.receipt = null;
  }

  static metadata(files) {
    return [...files].map(({ name, size, lastModified }) => ({ name, size, lastModified }));
  }

  static base64(blob) {
    return new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result).split(",").slice(1).join(","));
      reader.onerror = () => reject(reader.error || new Error(t("modelImportReadFailed")));
      reader.readAsDataURL(blob);
    });
  }

  async post(action, body, signal) {
    return this.send(`/api/models/import/${action}`, { method: "POST", body, signal });
  }

  async run(files, destination, { receipt = null, signal, progress = () => {} } = {}) {
    const metadata = ModelUpload.metadata(files);
    if (receipt && (JSON.stringify(receipt.files) !== JSON.stringify(metadata) || JSON.stringify(receipt.destination) !== JSON.stringify(destination))) {
      throw new Error(t("modelImportSameFiles"));
    }
    if (!receipt) {
      const started = await this.post("begin", { ...destination, files: metadata }, signal);
      receipt = { id: started.jobId, files: metadata, destination };
    }
    this.receipt = receipt;
    this.save(receipt);
    const state = await this.send(`/api/models/import/status?jobId=${encodeURIComponent(receipt.id)}`, { signal });
    if (!Array.isArray(state.files) || state.files.length !== files.length) throw new Error(t("modelImportSameFiles"));
    const chunkBytes = state.chunkBytes;
    if (!Number.isInteger(chunkBytes) || chunkBytes <= 0) throw new Error(t("modelImportOffset"));
    const total = metadata.reduce((sum, file) => sum + file.size, 0);
    let done = state.files.reduce((sum, file) => sum + file.offset, 0);
    progress({ done, total });
    for (let index = 0; index < files.length; index++) {
      const file = files[index];
      if (state.files[index].name !== file.name || state.files[index].size !== file.size) throw new Error(t("modelImportSameFiles"));
      let offset = state.files[index].offset;
      let retries = 0;
      while (offset < file.size) {
        if (signal?.aborted) throw new DOMException("Aborted", "AbortError");
        const data = await this.encode(file.slice(offset, Math.min(file.size, offset + chunkBytes)));
        let next;
        try {
          next = (await this.post("chunk", { jobId: receipt.id, index, offset, data }, signal)).offset;
          retries = 0;
        } catch (error) {
          if (signal?.aborted || ++retries > 2) throw error;
          const now = await this.send(`/api/models/import/status?jobId=${encodeURIComponent(receipt.id)}`, { signal });
          next = now.files?.[index]?.offset;
        }
        if (!Number.isInteger(next) || next <= offset || next > file.size) throw new Error(t("modelImportOffset"));
        done += next - offset;
        offset = next;
        progress({ done, total, name: file.name });
      }
    }
    const result = await this.post("finish", { jobId: receipt.id }, signal);
    this.save(null);
    this.receipt = null;
    return result;
  }
}

/** The destination preview and the two import sources on the Models page. */
export class ModelImportUI {
  constructor({ root = () => "", changed = async () => {} } = {}) {
    Object.assign(this, { root, changed });
    this.mode = "computer";
    this.upload = new ModelUpload();
    this.receipt = null;
    this.controller = null;
    this.busy = false;
    this.dialog = null;
  }

  static urls(text) {
    return String(text).split(/\n/).map((word) => word.trim()).filter(Boolean).map((url) => {
      const address = new URL(url);
      if (!["http:", "https:"].includes(address.protocol) || address.username || address.password) throw new Error(t("modelImportBadUrl"));
      return { url, name: decodeURIComponent(address.pathname.split("/").pop() || "model.gguf") };
    });
  }

  destination() {
    return Object.fromEntries(["model", "author", "quant"].map((key) => [key, this.dialog.querySelector(`[name="${key}"]`).value.trim()]));
  }

  sources() {
    return this.mode === "computer" ? [...this.dialog.querySelector('[name="files"]').files]
      : ModelImportUI.urls(this.dialog.querySelector('[name="urls"]').value).map((file, index) => ({ ...file, name: this.dialog.querySelector(`[data-import-name="${index}"]`)?.value.trim() || file.name }));
  }

  open() {
    if (!this.dialog) this.mount();
    try { this.receipt = JSON.parse(localStorage.getItem(ModelUpload.KEY) || "null"); } catch { this.receipt = null; }
    if (this.receipt) {
      for (const [key, value] of Object.entries(this.receipt.destination)) this.dialog.querySelector(`[name="${key}"]`).value = value;
      this.message(t("modelImportSameFiles"));
    }
    this.dialog.showModal();
    this.preview();
  }

  mount() {
    const dialog = document.createElement("dialog");
    dialog.className = "model-import-dialog";
    const field = (key, value = "") => `<label>${escapeHtml(t(`modelImport${key[0].toUpperCase() + key.slice(1)}`))}<input name="${key}" value="${escapeHtml(value)}" required autocomplete="off"></label>`;
    dialog.innerHTML = `<form><header><h2>${escapeHtml(t("modelImportTitle"))}</h2><button type="button" data-import-close class="ui-btn ui-btn--icon" aria-label="${escapeHtml(t("close"))}">${CaravanIcon.html("close")}</button></header>`
      + `<nav class="model-import-tabs"><button type="button" data-import-mode="computer" aria-pressed="true" class="ui-btn">${escapeHtml(t("modelImportComputer"))}</button><button type="button" data-import-mode="url" aria-pressed="false" class="ui-btn">${escapeHtml(t("modelImportUrl"))}</button></nav>`
      + `<div class="model-import-destination">${field("model")}${field("author", "local")}${field("quant", "default")}</div>`
      + `<section data-import-computer><label>${escapeHtml(t("modelImportFiles"))}<input name="files" type="file" multiple></label></section>`
      + `<section data-import-url hidden><label>${escapeHtml(t("modelImportUrls"))}<textarea name="urls" rows="3" placeholder="https://…/model.gguf"></textarea></label><div data-import-url-names></div></section>`
      + `<section class="model-import-preview"><strong>${escapeHtml(t("modelImportDestination"))}</strong><code data-import-path></code><div data-import-files></div></section>`
      + `<p class="model-import-message" role="status"></p><progress data-import-progress hidden max="100"></progress>`
      + `<footer><button type="button" data-import-discard class="ui-btn ui-btn--quiet">${escapeHtml(t("modelImportDiscard"))}</button><span></span><button type="button" data-import-pause class="ui-btn" hidden>${escapeHtml(t("modelImportPause"))}</button><button type="submit" class="ui-btn ui-btn--main">${escapeHtml(t("modelImportStart"))}</button></footer></form>`;
    document.body.appendChild(dialog);
    this.dialog = dialog;
    dialog.querySelector("form").onsubmit = (event) => { event.preventDefault(); this.submit(); };
    dialog.oncancel = (event) => { event.preventDefault(); this.close(); };
    dialog.querySelector("[data-import-close]").onclick = () => this.close();
    dialog.querySelector("[data-import-pause]").onclick = () => this.controller?.abort();
    dialog.querySelector("[data-import-discard]").onclick = () => this.discard();
    dialog.querySelectorAll("[data-import-mode]").forEach((button) => button.onclick = () => this.chooseMode(button.dataset.importMode));
    dialog.querySelectorAll("input,textarea").forEach((input) => input.addEventListener("input", () => this.preview(input.name === "urls")));
  }

  chooseMode(mode) {
    if (this.busy) return;
    this.mode = mode;
    this.message(this.receipt && mode === "computer" ? t("modelImportSameFiles") : "");
    this.dialog.querySelector("[data-import-progress]").hidden = true;
    this.dialog.querySelector("[data-import-computer]").hidden = mode !== "computer";
    this.dialog.querySelector("[data-import-url]").hidden = mode !== "url";
    this.dialog.querySelectorAll("[data-import-mode]").forEach((button) => button.setAttribute("aria-pressed", String(button.dataset.importMode === mode)));
    this.preview();
  }

  preview(urlChanged = false) {
    const destination = this.destination();
    const path = [this.root() || t("modelImportMainStore"), ...Object.values(destination)].join("/");
    this.dialog.querySelector("[data-import-path]").textContent = path;
    try {
      if (urlChanged) {
        this.dialog.querySelector("[data-import-url-names]").innerHTML = ModelImportUI.urls(this.dialog.querySelector('[name="urls"]').value).map((file, index) =>
          `<label>${escapeHtml(t("modelImportFileName"))}<input data-import-name="${index}" value="${escapeHtml(file.name)}"></label>`).join("");
        this.dialog.querySelectorAll("[data-import-name]").forEach((input) => input.oninput = () => this.preview());
      }
      const files = this.sources();
      this.dialog.querySelector("[data-import-files]").innerHTML = files.map((file) => `<code>${escapeHtml(file.name)}${Number.isFinite(file.size) ? ` · ${escapeHtml(fmtGb(file.size))}` : ""}</code>`).join("");
    } catch { this.dialog.querySelector("[data-import-files]").textContent = t("modelImportBadUrl"); }
    this.dialog.querySelector("[data-import-discard]").hidden = !this.receipt || this.busy;
  }

  message(words) { this.dialog.querySelector(".model-import-message").textContent = words; }

  setBusy(on) {
    this.busy = on;
    this.dialog.querySelectorAll("input,textarea,[data-import-mode],[type=submit]").forEach((input) => input.disabled = on);
    this.dialog.querySelector("[data-import-pause]").hidden = !on || this.mode !== "computer";
    this.dialog.querySelector("[data-import-discard]").hidden = !this.receipt || on;
  }

  async submit() {
    if (this.busy) return;
    let files;
    try { files = this.sources(); } catch (error) { this.message(error.message); return; }
    if (!files.length) { this.message(t("modelImportChooseFiles")); return; }
    this.controller = new AbortController();
    this.setBusy(true);
    try {
      const destination = this.destination();
      if (this.mode === "url") {
        await api("/api/models/import/url", { method: "POST", body: { ...destination, files }, signal: this.controller.signal });
        this.message(t("modelImportQueued"));
      } else {
        const bar = this.dialog.querySelector("[data-import-progress]");
        bar.hidden = false;
        await this.upload.run(files, destination, { receipt: this.receipt, signal: this.controller.signal, progress: ({ done, total, name = "" }) => {
          this.receipt = this.upload.receipt;
          bar.value = total ? Math.min(100, done / total * 100) : 0;
          this.message(`${name} · ${fmtGb(done)} / ${fmtGb(total)}`);
        } });
        this.receipt = null;
        this.message(t("modelImportDone"));
        bar.hidden = true;
      }
      await this.changed();
      toast(t(this.mode === "url" ? "modelImportQueued" : "modelImportDone"));
    } catch (error) {
      this.receipt = this.upload.receipt || this.receipt;
      this.message(error.name === "AbortError" ? t("modelImportPaused") : error.message);
    } finally { this.setBusy(false); }
  }

  async discard() {
    if (!this.receipt || this.busy || !await appConfirm(t("modelImportDiscardConfirm"), { confirmLabel: t("deleteAction") })) return;
    try {
      await api("/api/models/import/cancel", { method: "POST", body: { jobId: this.receipt.id } });
      localStorage.removeItem(ModelUpload.KEY);
      this.receipt = null;
      this.upload.receipt = null;
      this.message("");
      this.preview();
    } catch (error) { this.message(error.message); }
  }

  close() { if (this.mode === "computer") this.controller?.abort(); this.dialog.close(); }
}
