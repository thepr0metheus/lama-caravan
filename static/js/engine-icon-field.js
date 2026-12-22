// The engine's editor (its passport) submits an optional override of its icon. The server validates the bytes. The window «＋ Add by
// link», which drew the same field, went in #715.
import { EngineMark } from "./engine-mark.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class EngineIconField {
  /** How an icon is said, in the order the choice lists it: the mode, its word, and the box the mode opens,
   *  named as the property of the field it writes (no box where the mode asks for nothing). Two modes stand
   *  aside until someone asks: `package` belongs to a row whose icon was overridden already; `address`
   *  belongs to whoever draws the field and wants a picture by address — the engine's editor does (#723); a
   *  field drawn without the word offers none. */
  static WAYS = [
    { mode: "keep", key: "engineIconKeep" },
    { mode: "emoji", key: "engineIconEmoji", box: "emoji" },
    { mode: "image", key: "engineIconImage", box: "file" },
    { mode: "address", key: "engineIconAddress", box: "address", byAddress: true },
    { mode: "package", key: "engineIconPackage", byOverride: true },
  ];

  /** What each box asks for, and what the caravan says of what arrives: the file's ceiling is the file's own,
   *  the address's words name the ceiling of a download and the cropping and shrinking the caravan does. */
  static BOXES = {
    emoji: (field) => `<input data-engine-icon="emoji" maxlength="64" value="${escapeHtml(field.emoji)}">`,
    // A text box with the address keyboard, never a `url` box: the browser checks a `url` box by itself, and its
    // check would stop this page's save with a word in the system's language, not in the caravan's — and would stop
    // it in silence while the box hides under another way, for the browser sees a box a label hides (#723, a reader).
    // The field's own rule is `HTTP` below, and the stand keeps this whole field free of what the browser validates.
    address: (field) => `<input type="text" inputmode="url" data-engine-icon="address" dir="ltr" spellcheck="false" autocomplete="off" value="${escapeHtml(field.address)}">`
      + `<small>${escapeHtml(t("engineIconAddressHint"))}</small>`,
    file: (field) => `<input data-engine-icon="file" type="file" accept="image/png,image/webp,image/svg+xml,.png,.webp,.svg">`
      + `<small data-engine-icon-file>${escapeHtml(field.file?.name || "")}</small><small>${escapeHtml(t("engineIconHint"))}</small>`,
  };

  /** A picture the caravan may be asked to fetch stands at `http` or `https`, in whatever case. The field
   *  checks only this much, and checks it before anybody waits on a download; the whole rule of an address
   *  is the controller's, and it says its refusal by the key this field repeats. */
  static HTTP = /^https?:\/\//i;

  constructor() {
    this.mode = "keep";
    this.emoji = "";
    this.address = "";
    this.file = null;
  }

  /** The field. `row` is the engine it speaks of; `disabled` holds the whole field while a write is on its
   *  way; `address` is the one who draws the field saying they want a picture by address. Not said — the
   *  address mode is absent, not hidden: neither its word nor its box is drawn at all (#723). */
  html(row, { disabled = false, address = false } = {}) {
    const ways = EngineIconField.offered(row, address);
    const options = ways.map((way) => `<option value="${way.mode}"${this.mode === way.mode ? " selected" : ""}>${escapeHtml(t(way.key))}</option>`).join("");
    return `<fieldset class="engine-icon-field" data-engine-icon-editor${disabled ? " disabled" : ""}>`
      + `<legend>${escapeHtml(t("engineIcon"))} ${EngineMark.from(row).html()}</legend>`
      + `<select data-engine-icon="mode" aria-label="${escapeHtml(t("engineIcon"))}">${options}</select>`
      + ways.filter((way) => way.box).map((way) => this.boxHtml(way)).join("")
      + `</fieldset>`;
  }

  /** The ways this field is drawn with: an address where the one who draws it asked for one, the package's
   *  own icon of a row whose icon was changed. */
  static offered(row, address) {
    return EngineIconField.WAYS.filter((way) => (!way.byAddress || address) && (!way.byOverride || row?.iconOverride));
  }

  /** One box: its word over it, hidden while the person stands on another mode. */
  boxHtml(way) {
    return `<label${this.mode === way.mode ? "" : " hidden"}>${escapeHtml(t(way.key))}${EngineIconField.BOXES[way.box](this)}</label>`;
  }

  input(target) {
    const box = target?.dataset?.engineIcon;
    if (!box) return false;
    if (box === "file") {
      this.file = target.files?.[0] || null;
      const name = target.closest("[data-engine-icon-editor]").querySelector("[data-engine-icon-file]");
      if (name) name.textContent = this.file?.name || "";
    } else {
      this[box] = target.value;
    }
    if (box === "mode") {
      const editor = target.closest("[data-engine-icon-editor]");
      for (const way of EngineIconField.WAYS) {
        if (!way.box) continue;
        // A box this field was not drawn with is nothing to hide: where no address was asked for, there is none here.
        const label = editor.querySelector(`[data-engine-icon="${way.box}"]`)?.closest("label");
        if (label) label.hidden = this.mode !== way.mode;
      }
    }
    return true;
  }

  async payload() {
    if (this.mode === "keep") return {};
    if (this.mode === "package") return { icon: null };
    if (this.mode === "emoji" && this.emoji.trim()) return { icon: this.emoji.trim() };
    if (this.mode === "address") {
      // An address of nothing is not «keep the icon I have»: it is a mistake, and the field says so rather than send it.
      const address = this.address.trim();
      if (!EngineIconField.HTTP.test(address)) throw new Error(t("engineIconUrlHttp"));
      return { icon: { url: address } };
    }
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
