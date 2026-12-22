// An engine ID as a person reads it: its number and its name, «E2 · probe», or only «E1» when it has no name (#649, the owner's
// rule of 2026-12-09). The page and the engines block draw the same words from here, so the number never stands alone where a name exists.
import { escapeHtml } from "./utils.js";

export class EngineIdLabel {
  /** `row`: one of `engineIds` of `GET /api/aliases` or `/api/engine-ids`. */
  constructor(row) {
    this.number = String(row?.number ?? "");
    this.name = String(row?.name ?? "").trim();
    if (!this.number) throw new Error("EngineIdLabel: an engine ID has a number");
  }

  /** What an engine is called that neither the registry nor the engines' catalog knows (issue #748): only its ID has a name then, and the name
   *  without the version it ends with is the engine's — «PolyStrata v0.2.20-poly.15» is PolyStrata. An ID with no name leaves the engine's id. */
  static engineOf(row) {
    const name = String(row?.name ?? "").trim(), version = String(row?.resolvedVersion ?? "").trim();
    return (version && name.endsWith(version) ? name.slice(0, -version.length).trim() : name) || String(row?.engine ?? "");
  }

  /** Plain words: «E2 · probe» or «E1». */
  get text() { return this.name ? `${this.number} · ${this.name}` : this.number; }

  /** The same, as markup: the number in bold, the name after it. */
  html() {
    return `<b class="eid-number">${escapeHtml(this.number)}</b>${this.name ? ` <span class="eid-name">· ${escapeHtml(this.name)}</span>` : ""}`;
  }
}
