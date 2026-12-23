import { BuildLineSources } from "./build-values.js";
import { t } from "./i18n.js";
import { Icon } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

// The launch command under the table of the «Settings» step (issue #752): the last part of the card, in sight wherever the table is scrolled. Folded it
// is one line of the settings' own words; unfolded, the whole of it, each word in the colour of where it comes from. A row under the hand lights its
// words here (settings-hands.js): they are named by the setting they are of.
export class SettingsCommand {
  /** The word before what is not shown of a folded command. */
  static CUT = "…";
  /** A variable set for the command, `NAME=…` or `export NAME=…`: no word of it is of a setting, and a folded command has no room for it. */
  static VARIABLE = /^(?:export )?[A-Z_][A-Z0-9_]*=/;

  /** `said`: `{ state, words, command }` as BuildLineSources says it, a word with the setting it is of; `open`: unfolded; `fresh`: the command is of a change not
   *  applied; `gap`: the words in its place while there is none; `warnings`: lines under it, `{ words, state }`; `aside`: what stands at the end of the
   *  legend; `hooks`: the host's. */
  constructor({ said, open = false, fresh = false, gap = "", warnings = [], aside = "", hooks }) {
    Object.assign(this, { said, open: open && said.words.length > 0, fresh, gap, warnings, aside, hooks });
  }

  /** The words one after another that are of one setting, or of one source, together: `{ kind, alias, words }`. A variable stands alone. */
  static runs(words) {
    const runs = [], alone = (word) => SettingsCommand.VARIABLE.test(word);
    for (const { word, kind, alias = "" } of words) {
      const last = runs.at(-1);
      if (last && last.kind === kind && last.alias === alias && !alone(word) && !alone(last.words[0])) last.words.push(word);
      else runs.push({ kind, alias, words: [word] });
    }
    return runs;
  }

  /** What a folded command shows: the words of the settings and the build's own ones; the service part where there are none. */
  static brief(runs) {
    const own = runs.filter((run) => run.kind === "alias" || run.kind === "own");
    return own.length ? own : runs.filter((run) => !SettingsCommand.VARIABLE.test(run.words[0]));
  }

  html() {
    const { said, open, hooks } = this, runs = SettingsCommand.runs(said.words), shown = open ? runs : SettingsCommand.brief(runs);
    const words = shown.map((run) => `<span class="bv-src-${run.kind}"${run.alias ? ` data-setting-words="${escapeHtml(run.alias)}"` : ""}>${escapeHtml(run.words.join(" "))}</span>`).join(" ");
    const name = t(this.fresh ? "bvCommandNew" : "bvCommand");
    const code = runs.length ? `<code class="setting-command-words" dir="ltr"${open ? ' tabindex="0" data-setting-line' : ""} aria-label="${escapeHtml(name)}">${shown.length < runs.length ? `${SettingsCommand.CUT} ` : ""}${words}</code>`
      : `<span class="setting-command-gap" role="status">${escapeHtml(this.gap)}</span>`;
    // What is copied is the command of now: while a new one is built, the words of the former stand here and are nothing to take.
    const copy = open ? `<button type="button" class="setting-mark" data-setting-copy="${escapeHtml(said.command || "")}"${said.state === "asking" ? ' aria-disabled="true"' : ""} title="${escapeHtml(t("copyCommand"))}" aria-label="${escapeHtml(t("copyCommand"))}">${Icon.svg("copy", 14)}</button>` : "";
    const fold = runs.length ? `<button type="button" class="setting-press" data-setting-command aria-expanded="${open}">${escapeHtml(t(open ? "bvCommandFold" : "bvCommandWhole"))}</button>` : "";
    return `<section class="setting-command${open ? " is-open" : ""}${said.state === "asking" ? " is-asking" : ""}" data-in-place="command" ${hooks.line(said.state)}>`
      + `<div class="setting-command-row"><b title="${escapeHtml(name)}">${escapeHtml(name)}</b>${code}${copy}${fold}</div>`
      + this.warnings.map(({ words: warned, state }) => `<p class="setting-command-warning" ${hooks.warning?.(state) || ""}>${Icon.svg("warn", 13)}<span>${escapeHtml(warned)}</span></p>`).join("")
      + (open ? this.legendHtml(runs) : "") + `</section>`;
  }

  /** The colours by name. The build's own words are named only where it has some. */
  legendHtml(runs) {
    const kinds = Object.entries(BuildLineSources.WORDS).filter(([kind]) => kind !== "own" || runs.some((run) => run.kind === "own"));
    return `<p class="setting-command-legend">${kinds.map(([kind, key]) => `<span class="bv-src-${kind}">${escapeHtml(t(key))}</span>`).join("")}${this.aside ? `<span class="is-aside">${escapeHtml(this.aside)}</span>` : ""}</p>`;
  }
}
