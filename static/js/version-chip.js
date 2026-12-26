// The chip beside the caravan's name in the bar of a page: which version the controller runs, and in its hover which build of it. A page that never reads the controller's
// state fills the chip from /health (utils.js, `fillVersionChipFromHealth`); where the state comes, this fuller answer takes its place.
import { t } from "./i18n.js";
import { state } from "./state.js";
import { $ } from "./utils.js";

export class VersionChip {
  /** `said`: the controller's state, of which `appVersion` and `projectGit` are read. */
  constructor(said) {
    this.git = said.projectGit || {};
    this.version = said.appVersion ? `v${said.appVersion}` : "";
  }

  get branch() { return this.git.branch || "n/a"; }

  /** How many files of the checkout differ from its commit. An image has no checkout. */
  get changed() { return this.git.baked ? 0 : Number(this.git.dirtyCount || 0); }

  /** What the build is besides its version: an image's commit (the one /healthz names), or a checkout's branch and its changed files. */
  get build() { return this.git.baked ? this.git.head || "n/a" : `git: ${this.branch}${this.changed ? ` +${this.changed}` : ""}`; }

  get about() {
    const { baked, ok, error, head } = this.git, n = this.changed;
    if (baked) return t("gitBakedTitle", { head: head || "n/a" });
    if (ok === false) return `Project git branch unavailable: ${error || "unknown error"}`;
    return `Project branch ${this.branch}${head ? ` @ ${head}` : ""}${n ? `, ${n} dirty file${n === 1 ? "" : "s"}` : ""}`;
  }

  /** The version whole, and the build in the hover (issue #89: in a full bar a machine's page cut "v2.1.7 · b460eaa3" to "v2.1.7 · b460eaa…" and wrapped the brand onto two
   *  lines). The version changes with every delivery, so it names the build by itself; with no version known the chip says the build. */
  get text() { return this.version || this.build; }
  get title() { return this.version ? `${this.version} · ${this.build}\n${this.about}` : this.about; }

  /** Draws the chip of the page from the controller's state. */
  static show(el = $("projectGitBranch")) {
    if (!el) return;
    const chip = new VersionChip(state);
    el.dataset.fromState = "1";   // the answer of /health, late, does not take its place
    el.textContent = chip.text;
    el.title = chip.title;
    el.classList.toggle("dirty", chip.changed > 0);
  }
}
