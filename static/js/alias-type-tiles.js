// The five tiles of «Value type» in the alias editor (#649, mockup a5): each says what the type is for, the chosen one stands out, and a
// tile a role has closed is drawn dim and cannot be pressed. A role fixes the type, so only its own tile stays open; the page decides
// nothing here — it passes the type chosen and whether a role closes the others.
import { ParamsList } from "./params-list.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class AliasTypeTiles {
  /** What each type is for, as the key of its words (literal, so the registry of texts sees them). */
  static ABOUT = { number: "paramsTypeAboutNumber", boolean: "paramsTypeAboutBoolean", file: "paramsTypeAboutFile", list: "paramsTypeAboutList", text: "paramsTypeAboutText" };

  /** `type`: the type chosen (or null); `locked`: a role fixes it; `admin`: whether the person may change anything. */
  constructor({ type, locked, admin }) { Object.assign(this, { type, locked: !!locked, admin: !!admin }); }

  html() {
    const tiles = ParamsList.TYPES.map(([id, glyph, key]) => {
      const on = this.type === id, closed = !this.admin || (this.locked && !on);
      return `<button type="button" class="alias-tile${on ? " is-on" : ""}${closed ? " is-closed" : ""}" aria-pressed="${on}" data-alias-type="${id}" data-t="alias-type"`
        + ` data-t-state="${on ? "on" : "off"}"${closed ? " disabled" : ""}>`
        + `<span class="alias-tile-name"><b>${glyph}</b> ${escapeHtml(t(key))}</span><small>${escapeHtml(t(AliasTypeTiles.ABOUT[id]))}</small></button>`;
    }).join("");
    return `<div class="alias-tiles" role="group" aria-label="${escapeHtml(t("paramsFieldType"))}" data-t="alias-types">${tiles}</div>`;
  }
}
