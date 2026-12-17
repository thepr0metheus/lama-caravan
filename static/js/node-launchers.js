import { CaravanIcon } from "./caravan-icons.js";
import { EngineStrip } from "./card-rows.js";
import { CellMemory } from "./cell-memory.js";
import { ClientLlamaUpdate } from "./client-llama-update.js";
import { t } from "./i18n.js";
import { state } from "./state.js";
import { EngineStanding } from "./engine-standing.js";
import { LlamaBuild } from "./llama-build.js";
import { PackageStanding } from "./package-standing.js";
import { ModelCacheLine } from "./model-cache.js";
import { escapeHtml } from "./utils.js";
import { CellName } from "./cell-name.js";
import { NodeEngines } from "./node-engines.js";

// What the machine's next boot does to its NVIDIA card, said before the reboot
// (2026-09-26: a kernel the automatic updates had installed came up without its
// signed driver, and nothing had said so). The controller draws the conclusion
// from the scout's facts (rust/crates/admin/src/domain/driver_outlook.rs); here it is only
// worded — at the head of the Compute column, where the card would be missed.
const DRIVER_NEXT_BOOT = { missing: "driverNextBootMissing", unsigned: "driverNextBootUnsigned",
                           "untrusted-key": "driverNextBootUntrusted" };

/**
 * What the board says of a machine's launchers: the llama.cpp build chip, the group of caravan models, the driver warnings and the squeeze of memory.
 */
export class NodeLaunchers {
  // The caravan's own models with no cell on this machine: the ones the cell
  // editor offers — this controller's and its libraries' (state.models): any
  // machine runs any of them, its scout fetches the file — less the ones a cell
  // of this machine already names. Newest first. None when the list has not
  // come yet; a list that came empty is said so. "+ Add model" counts them.
  static caravanModelsWithoutCell(n, servers = [], models = state.models) {
    if (!Array.isArray(models)) return null;
    const named = new Set(servers.map((srv) => String(srv?.slotConfig?.MODEL_FILE || "").trim()).filter(Boolean));
    return models.filter((m) => m && m.kind === "model" && m.path && !named.has(String(m.path)))
      .sort((a, b) => (Number(b.mtime) || 0) - (Number(a.mtime) || 0) || String(a.path).localeCompare(String(b.path)));
  }

  // A machine's llama.cpp build, as the caravan's strip shows it (2026-09-27:
  // the operator moved it there from the machine's header): the build and its
  // date, ⬆ when it is not the controller's commit, ⇪ that converges it (⏳
  // while the scout builds), and ⟳ when a running cell started before the binary
  // on disk was rebuilt. Nothing when the machine reports no build. A machine
  // that holds a version of llama.cpp's package says that instead
  // (llamaPackageChipHtml, #229).
  //
  // ⇪ is the board's. /engines draws the same strip with `updateButton: false` (issue #309): llama.cpp's card there has the build panel,
  // whose «Update…» is its one update button. A second one on the same route, an icon every machine with a build wore, up to date or not,
  // was read as «there is an update» on a machine already on the newest release. ⏳ stays on both pages: it says a build runs, and is no button.
  static llamaBuildChipHtml(n, { updateButton = true } = {}) {
    const pkg = PackageStanding.of(n, EngineStanding.BUILD_RUNNER);
    if (pkg) return NodeLaunchers.llamaPackageChipHtml(pkg);
    // The controller's llama.cpp build is the fleet's reference: a machine on
    // another commit is "outdated", and its ⇪ converges it onto this one.
    const ctrlBuild = LlamaBuild.of(state.llamaCpp?.version || "");
    const nodeVerStr = n.llamaBinaryVersion || "";
    const nodeMtime = n.llamaBinaryMtime || "";
    const nodeBuild = LlamaBuild.of(nodeVerStr);
    const verLabel = LlamaBuild.tag(nodeVerStr);
    // Build date: keep only the date part (first 10 ISO characters, no time)
    const verDate = nodeMtime ? nodeMtime.slice(0, 10) : "";
    // Outdated = different commit hash (most reliable) OR lower build number when
    // commits are unavailable. Same commit hash → in sync regardless of build number
    // (happens when one clone is shallow and the other is full). Hashes are short
    // git abbrevs whose LENGTH varies per clone (7 vs 9 chars for the same commit),
    // so equality is prefix-based — strict !== flagged in-sync fleets as outdated.
    const sameCommit = (a, b) => !!a && !!b && (a.startsWith(b) || b.startsWith(a));
    const verOutdated = nodeBuild && ctrlBuild && (
      (nodeBuild.commit && ctrlBuild.commit)
        ? !sameCommit(nodeBuild.commit, ctrlBuild.commit)
        : nodeBuild.build < ctrlBuild.build       // fallback: numeric comparison
    );
    const verChipTitle = [nodeVerStr, nodeMtime].filter(Boolean).join(" · ");
    // One-click llama.cpp update (converges the machine onto the controller's
    // commit via its scout's background job — or onto the latest release when
    // the controller has no commit, and then the words on the button say so:
    // client-llama-update.js); while the scout reports a running job the button
    // gives way to a building indicator. No button until the controller has said
    // what it runs.
    const upd = n.llamaUpdate || {};
    const update = ClientLlamaUpdate.of(state.llamaCpp);
    const updateTitle = escapeHtml(t(update.titleKey));
    const updateBtn = nodeVerStr
      ? (upd.running
        ? `<span class="llama-ver-building" title="${escapeHtml(String(upd.lastLine || ""))}">${CaravanIcon.html("queue")} ${escapeHtml(t("clientLlamaBuilding"))}</span>`
        : updateButton && update.offered
          ? `<button class="llama-ver-refresh" type="button" data-update-client-llama="${escapeHtml(String(n.id))}" title="${updateTitle}" aria-label="${updateTitle}">${CaravanIcon.html("update")}</button>`
          : "")
      : "";
    // Stale binary: a server that started BEFORE the binary on disk was last
    // rebuilt still runs the old build — restart it to apply.
    const nodeMtimeEpoch = nodeMtime ? Date.parse(nodeMtime) / 1000 : 0;
    // A run says when it started (`startedAt`, the controller's clock; issue #85: an uptime moved the picture every report).
    const staleBinary = nodeMtimeEpoch > 0 && (n.servers || []).some((s) => {
      const started = Number(s.startedAt);
      return s.startedAt != null && Number.isFinite(started) && started > 0 && started < nodeMtimeEpoch;
    });
    const staleBadge = staleBinary
      ? `<span class="llama-ver-stale" title="${escapeHtml(t("staleBinaryTitle"))}">${CaravanIcon.html("stale")} ${escapeHtml(t("staleBinaryBadge"))}</span>`
      : "";
    return verLabel
      ? `<span class="llama-ver-chip${verOutdated ? " outdated" : ""}" title="${escapeHtml(verChipTitle)}">${escapeHtml(verLabel)}`
        + `${verDate ? `<span class="llama-ver-date"> ${escapeHtml(verDate)}</span>` : ""}${verOutdated ? ` ${CaravanIcon.html("newer")}` : ""}</span>${updateBtn}${staleBadge}`
      : "";
  }

  // llama.cpp on a machine its package holds (#229): the version its assemblies start on, as the controller says it (package-standing.js),
  // and in its hover how that version came to be in use. Where a start is refused (#424), ⚠ and the version it does not find: the chosen one
  // the machine lost, or the package's with none in use; a choice that does not read is «?». Each is said in its words in the hover — never
  // drawn as a version in use. No ⇪, ⬆ or ⟳: those act on and compare the build of before, whose update and archive refuse on such a
  // machine (the scout's builds.rs), and its versions are installed, chosen and deleted on /engines.
  static llamaPackageChipHtml(pkg) {
    const label = pkg.inUse ? pkg.version
      : pkg.state === "missing" ? pkg.chosen || "—"
        : pkg.state === "none" ? pkg.pin || "—" : "?";
    return `<span class="llama-ver-chip${pkg.inUse ? "" : " outdated"}" data-t="llama-package-chip" data-t-state="${escapeHtml(pkg.state)}"`
      + ` title="${escapeHtml(pkg.words(t))}">${!pkg.inUse && label !== "?" ? CaravanIcon.html("warn") + " " : ""}${escapeHtml(label)}</span>`;
  }

  // The caravan on a machine's card (2026-09-27, round 10: the operator chose
  // A): its strip (its two model pages left its second line for the header of every page, 2026-10-24), under it the
  // model cache's line (model-cache.js, 1.3.576: how many of the last
  // models the machine's disk keeps). The "+ Add model" line that used to stand here opened the new-cell wizard; both are
  // gone (issue #11, the owner: "давай эту 'New cell' полностью уберем и окно это тоже уберем") — a stopped configuration's
  // Start runs a model again. What remains says, under the cache's line, the models with no cell here; none at all, or none
  // left without a cell, is said too.
  static nodeCaravanGroupHtml(n, servers = [], models = state.models) {
    const strip = NodeLaunchers.nodeCaravanStripHtml(n);
    const rows = NodeLaunchers.caravanModelsWithoutCell(n, servers, models);
    const said = rows === null ? ""
      : !models.some((m) => m && m.kind === "model")
        ? `<div class="node-engine-state topology-muted">${t("shelfCaravanNoModels", {}, true)}</div>`
        : (!rows.length ? `<div class="node-engine-state topology-muted">${t("shelfCaravanAllHaveCells", {}, true)}</div>` : "");
    return `<div class="node-launcher-group">${strip}${ModelCacheLine.of(n).html()}${said}</div>`;
  }

  // The caravan's strip on a machine: llama.cpp's build there and, on the board, the update that converges it (llamaBuildChipHtml) — at the
  // head of the caravan's group on the board's card, and in llama.cpp's card on /engines, a machine at a time (machine-engines.js
  // MachineEngines), which draws it with `{ updateButton: false }`: its build panel's «Update…» is the update there (issue #309).
  static nodeCaravanStripHtml(n, options = {}) {
    const build = NodeLaunchers.llamaBuildChipHtml(n, options);
    return new EngineStrip({ key: `${n.id}:caravan`, engine: "caravan", hook: "node-caravan", state: "ok",
                             label: t("launcherCaravan"), version: build ? "llama.cpp" : "", build }).html();
  }

  // What the lane shows right over a machine's chips, whichever chip is pressed:
  // a group for each launcher of its cells — the caravan first, then the engines.
  static nodeLaunchersHtml(n, servers, models = state.models) {
    const groups = NodeLaunchers.nodeCaravanGroupHtml(n, servers, models) + NodeEngines.nodeEngineGroupsHtml(n, servers);
    return `<div class="node-launchers">${groups}</div>`;
  }

  static nodeDriverWarningsHtml(n) {
    const list = Array.isArray(n?.driverWarnings) ? n.driverWarnings : [];
    return list.map((w) => {
      let text = "";
      if (w?.kind === "nextBootNoDriver" && DRIVER_NEXT_BOOT[w.reason]) {
        const fix = w.package ? t("driverInstallPackage", { package: String(w.package) }) : t("driverInstallGeneric");
        text = `${t(DRIVER_NEXT_BOOT[w.reason], { kernel: String(w.kernel || "") })} ${fix}`;
      } else if (w?.kind === "rebootForDriver") {
        text = t("driverRebootNeeded", { installed: String(w.installed || ""), loaded: String(w.loaded || "") });
      }
      if (!text) return "";
      return `<div class="node-driver-warning" role="status" data-t="node-driver-warning"`
        + ` data-t-id="${escapeHtml(`${n.id}:${w.kind}`)}"><span aria-hidden="true">${CaravanIcon.html("warn")}</span> ${escapeHtml(text)}</div>`;
    }).join("");
  }

  // What the memory ceilings of this machine's cells do to them: the cells whose charge has passed the soft ceiling of their own
  // scope, which the kernel answers by taking their pages back while they work (#183). The machine's own warning line, beside the
  // driver's: a squeezed cell is slow, and nothing else on the board says why. Named as every place that must name a cell names it
  // (`CellName.title`), so this line and the card under it cannot call the same cell by two names (issue #102).
  // The line is the place with room, so it prints the whole of the squeeze: the figures, what they do to the build, and the way out
  // (#204, the owner reading «44.3G of 42.3G» and asking what it means). Every word of it is CellMemory's, said beside its figures
  // and written nowhere else — a line that made up its own sentence would be the second place a squeeze is explained.
  static nodeMemorySqueezeHtml(servers = []) {
    return (Array.isArray(servers) ? servers : []).map((s) => {
      const words = CellMemory.squeezeLine(CellMemory.scopeOf(s?.memory));
      if (!words) return "";
      return `<div class="node-driver-warning" role="status" data-t="node-memory-squeeze" data-t-id="${escapeHtml(String(s?.cellId || ""))}">`
        + `<span aria-hidden="true">${CellMemory.SCOPE_ICON}</span> ${escapeHtml(`${new CellName(s).title}: ${words}`)}</div>`;
    }).join("");
  }
}
