// The passport and the link draft submit the same optional override. The server validates the bytes.
import { EngineMark } from "./engine-mark.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class EngineIconField {
  constructor() {
    this.mode = "keep";
    this.emoji = "";
    this.file = null;
  }

  html(row, disabled = false) {
    const modes = [["keep", "engineIconKeep"], ["emoji", "engineIconEmoji"], ["image", "engineIconImage"]];
    if (row?.iconOverride) modes.push(["package", "engineIconPackage"]);
    const options = modes.map(([mode, key]) => `<option value="${mode}"${this.mode === mode ? " selected" : ""}>${escapeHtml(t(key))}</option>`).join("");
    return `<fieldset class="engine-icon-field" data-engine-icon-editor${disabled ? " disabled" : ""}>`
      + `<legend>${escapeHtml(t("engineIcon"))} ${EngineMark.from(row).html()}</legend>`
      + `<select data-engine-icon="mode" aria-label="${escapeHtml(t("engineIcon"))}">${options}</select>`
      + `<label${this.mode === "emoji" ? "" : " hidden"}>${escapeHtml(t("engineIconEmoji"))}<input data-engine-icon="emoji" maxlength="64" value="${escapeHtml(this.emoji)}"></label>`
      + `<label${this.mode === "image" ? "" : " hidden"}>${escapeHtml(t("engineIconImage"))}<input data-engine-icon="file" type="file" accept="image/png,image/webp,image/svg+xml,.png,.webp,.svg"><small data-engine-icon-file>${escapeHtml(this.file?.name || "")}</small><small>${escapeHtml(t("engineIconHint"))}</small></label></fieldset>`;
  }

  input(target) {
    const field = target?.dataset?.engineIcon;
    if (!field) return false;
    if (field === "file") {
      this.file = target.files?.[0] || null;
      const name = target.closest("[data-engine-icon-editor]").querySelector("[data-engine-icon-file]");
      if (name) name.textContent = this.file?.name || "";
    } else {
      this[field] = target.value;
    }
    if (field === "mode") {
      const editor = target.closest("[data-engine-icon-editor]");
      for (const [key, mode] of [["emoji", "emoji"], ["file", "image"]]) {
        editor.querySelector(`[data-engine-icon="${key}"]`).closest("label").hidden = this.mode !== mode;
      }
    }
    return true;
  }

  async payload() {
    if (this.mode === "keep") return {};
    if (this.mode === "package") return { icon: null };
    if (this.mode === "emoji" && this.emoji.trim()) return { icon: this.emoji.trim() };
    if (this.mode !== "image" || !this.file?.size || this.file.size > 64 * 1024) throw new Error(t("engineIconInvalid"));
    const file = this.file;
    const data = await new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result).split(",")[1]);
      reader.onerror = () => reject(new Error(t("engineIconInvalid")));
      reader.readAsDataURL(file);
    });
    return { icon: { data } };
  }
}
