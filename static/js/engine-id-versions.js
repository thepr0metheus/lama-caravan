// The versions of an engine in an opened row of the table «Engine IDs» of /engines (issue #760): each with its engine IDs, the builds on it and the size of its
// folder, and «Delete version…» where a machine keeps the folder and nobody needs it. A version is shown without an engine ID too: a folder an install left half
// done is seen and deleted here. What is out of order on a machine is said under the version, by the machine's name. The strip over the table offers old
// versions alone, this part any. Who needs a version is EngineVersionNeed's to say, and the controller's before it deletes one.
import { EngineAges } from "./engine-ages.js";
import { EngineMovesWords } from "./engine-moves-words.js";
import { EngineRowPart } from "./engine-row-part.js";
import { EngineVersionNeed } from "./engine-version-need.js";
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class EngineIdVersions {
  /** How a folder that is not whole stands, by the scout's word. */
  static STATES = { installing: "enginesInstallInstalling", failed: "enginesInstallFailed", interrupted: "enginesInstallInterrupted", unreadable: "enginesInstallUnreadable" };
  /** What is said of a version that the figures of its line do not say. */
  static SAID = ["runs", "named", "left"];

  /** `moves`: EngineMoves — the versions and what stands on them; `installed`: EngineInstalled — what the machines say of their folders; `strip`: EngineMovesView, which says
   *  what a press was answered with. */
  constructor({ moves, installed, strip }) { Object.assign(this, { moves, installed, strip }); }

  /** The part of row `row`. "" where it has nothing to add to the line of the row: an engine of no version, or of the one its builds stand on. */
  html(row) {
    const ages = this.moves.of(row.engine), said = row.resolvedVersion || ages ? this.said(ages) : [];
    if (!ages) return said.length ? this.part([], "", said) : "";
    const need = new EngineVersionNeed(ages), versions = ages.versions.map((one) => ({ one, ...need.state(one), notes: this.notes(ages, one) }));
    if (versions.length === 1 && versions[0].off && !versions[0].notes.length && !said.length) return "";
    return this.part(ages.versions, `<ul class="engine-versions">${versions.map((version) => this.versionHtml(row, ages, version)).join("")}</ul>`, said);
  }

  /** What the version of the row takes on the machines, for a row whose part is not there to say it. */
  bytes(row) {
    const one = this.moves.of(row.engine)?.of(row.resolvedVersion);
    return one ? EngineAges.bytes([one]) : 0;
  }

  part(versions, list, said) {
    const machines = EngineVersionNeed.machines(versions);
    const title = machines.length ? IsolatedWords.html(versions.length > 1 ? "engineRowVersions" : "engineRowVersion", { machines }) : escapeHtml(t("engineIdsColVersion"));
    return EngineRowPart.html({ id: "versions", title, body: list + said.map((words) => `<p class="engine-row-said" role="status" dir="auto" data-t="engine-versions-said">${words}</p>`).join("") });
  }

  /** What is not known of the versions, and a refusal no line of the strip is there to say. */
  said(ages) {
    const { moves, installed } = this, said = [];
    if (moves.error) said.push(IsolatedWords.html("engineMovesUnread", { why: this.strip.words.why(moves.error) }));
    if (installed.state === "failed") said.push(escapeHtml(`${t("enginesMachinesUnread")} ${installed.error}`));
    const silent = installed.machines.filter((machine) => machine.cells !== false && !Array.isArray(machine.installed)).map((machine) => machine.name || machine.hostId);
    if (silent.length) said.push(IsolatedWords.html("engineMovesNamed", { names: silent, why: t("enginesVerSilent") }));
    const answer = ages && !ages.kind ? this.strip.answer(ages) : "";
    return answer ? [...said, answer] : said;
  }

  /** What stands under version `one`: how its deletion goes, and each of its folders where the machine is to be named. */
  notes(ages, one) {
    const left = ages.left.find((each) => each.version === one.version), notes = [];
    if (left) notes.push(["now", "waits"].includes(left.state) ? IsolatedWords.html("engineMovesRemoving", { engine: this.strip.engineName(ages.engine), version: one.version })
      : escapeHtml(left.state === "stopped" ? t("engineMovesStopped") : this.strip.words.why(left.why)));
    const several = EngineVersionNeed.machines(ages.versions).length > 1, folders = this.installed.folders(ages.engine);
    for (const folder of one.folders) {
      const state = EngineIdVersions.STATES[folder.state];
      if (!several && !state && folder.online) continue;
      const error = folders.find((each) => each.hostId === folder.hostId && each.version === one.version)?.error;
      const words = [(state || several) && t(state || "enginesInstallInstalled"), several && folder.bytes && EngineMovesWords.size(folder.bytes), !folder.online && t("vllmOffline"), error].filter(Boolean);
      notes.push(IsolatedWords.html("engineMovesNamed", { names: folder.name, why: words.map((word) => IsolatedWords.mark(word)).join(" · ") }));
    }
    return notes;
  }

  versionHtml(row, ages, { one, state, off, why, notes }) {
    const version = escapeHtml(one.version), n = one.builds.length, bytes = EngineAges.bytes([one]), under = [...(EngineIdVersions.SAID.includes(state) ? why : []), ...notes];
    const goes = this.moves.admin() && one.folders.length && !off && !one.folders.some((folder) => folder.state === "installing");
    const button = goes ? new Button({ kind: "danger", text: t("engineRowRemove"), label: `${t("engineRowRemove")} ${one.version}`, disabled: this.moves.busy || !!ages.going,
      attrs: `data-engine-ids-act="version" data-engine-ids-id="${escapeHtml(row.number)}" data-engine-ids-version="${version}" data-engines-focus="engine-ids-version:${escapeHtml(row.number)}:${version}" data-t="engine-version-remove" data-t-id="${version}"` }).html() : "";
    return `<li class="engine-version${one.version === row.resolvedVersion ? " is-me" : ""}" data-in-place="${version}" data-t="engine-version" data-t-id="${version}" data-t-state="${state}"><code>${version}</code>`
      + `<span class="engine-version-ids">${escapeHtml(one.ids.map((id) => id.number).join(", ") || t("engineRemoveWinNoId"))}</span><span class="engine-version-builds">${escapeHtml(n ? t("engineRowBuilds", { n }) : t("engineRowNoBuilds"))}</span>`
      + `<span class="engine-version-size" dir="auto">${one.folders.length ? (bytes ? escapeHtml(EngineMovesWords.size(bytes)) : "—") : escapeHtml(t("engineRowNoFolder"))}</span>${button}`
      + `${under.map((words) => `<span class="engine-version-why" dir="auto">${words}</span>`).join("")}</li>`;
  }
}
