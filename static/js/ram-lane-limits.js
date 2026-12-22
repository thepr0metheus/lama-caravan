// The memory limits of the builds that run, on the RAM lane of a machine's page (machine-head.js MachineMap.ram). Cut out of the head, which may
// only shrink (#677). They show while their build is under the pointer (lane-light.js), with their words under the bar (#653).
import { CellMemory } from "./cell-memory.js";
import { t } from "./i18n.js";
import { MachineSize } from "./machine-size.js";
import { RackScale } from "./rack-scale.js";
import { Meter } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

const GIB = 2 ** 30;

/** Scope readings and their marks on the RAM lane. The marks are an overlay so they cannot claim any of the machine's RAM. */
export class RamLaneLimits {
  // The words a limit is said in under its line: what the build meets there. Their names and room are in the hover (`words`).
  static MEANS = { soft: "machineRamLimitSoft", hard: "machineRamLimitHard" };

  constructor(memory) {
    this.scope = CellMemory.scopeOf(memory);
  }

  words() {
    const scope = this.scope;
    if (!scope) return t("machineRamScopeUnknown");
    return [
      t("machineRamScopeCharge", { charge: CellMemory.gb(scope.charge) }),
      this.limitWords("MemoryHigh", scope.soft, "machineRamScopeSoft"),
      this.limitWords("MemoryMax", scope.hard, "machineRamScopeHard"),
      scope.ceiling === null ? "" : t("machineRamScopeShared"),
    ].filter(Boolean).join(" ");
  }

  limitWords(name, bytes, meaning) {
    if (bytes === null) return t("machineRamScopeLimitUnknown", { name });
    const delta = bytes - this.scope.charge;
    const gb = CellMemory.gb(Math.abs(delta));
    const room = delta < 0 ? t("machineRamScopeOver", { gb }) : t("machineRamScopeRoom", { gb });
    return t(meaning, { gb: CellMemory.gb(bytes), room });
  }

  /** The limits a block that starts at `start` % of the lane shows, in the lane's percent: each {kind, bytes, from, to, off}. Equal ones are one, and
   *  one the scout did not say is none. A line that would begin past the lane has no length: its words alone say the limit. */
  drawn(start, totalBytes) {
    const scope = this.scope;
    if (!scope) return [];
    return [["soft", scope.soft], ["hard", scope.hard === scope.soft ? null : scope.hard]].filter(([, bytes]) => bytes !== null).map(([kind, bytes]) => {
      const end = start + bytes / totalBytes * 100;
      return { kind, bytes, from: Math.min(100, start + Math.min(scope.charge, bytes) / totalBytes * 100), to: Math.min(100, end), off: end > 100 };
    });
  }

  static line(limit, owner) {
    return `<span class="ui-lane-limit ui-lane-limit--${limit.kind}${limit.off ? " is-off-scale" : ""}"`
      + ` style="--limit-from: ${RackScale.two(limit.from)}%; --limit-to: ${RackScale.two(limit.to)}%" data-lane-owner="${owner}"></span>`;
  }

  /** The words under the bar, in the order their lines end (ui.css `.ui-lane-limit-words`). */
  static said(limits, owner) {
    if (!limits.length) return "";
    const inOrder = [...limits].sort((a, b) => a.to - b.to);
    const ends = inOrder.map((limit, i) => `--limit-${"ab"[i]}: ${RackScale.two(limit.to)}%`).join("; ");
    return `<div class="ui-lane-limit-words" data-t="machine-ram-limit-words" data-t-id="${owner}" data-lane-owner="${owner}" style="${ends}">`
      + inOrder.map(({ kind, bytes }) => `<span>${escapeHtml(t(RamLaneLimits.MEANS[kind], { gb: MachineSize.tenth(bytes / GIB) }))}</span>`).join("") + "</div>";
  }

  /** What the lane of RAM wears of its blocks' limits: the lines over the bar (`overlay`) and their words under it (`under`). */
  static layers(total, blocks) {
    let start = 0;
    const lines = [], words = [];
    // The same cut that positions the filled blocks also sets each scope's origin, including the system's share before it.
    for (const { part, width } of Meter.cut(total, blocks) || []) {
      const limits = part.ramLimits?.drawn(start, total * GIB) || [], owner = escapeHtml(part.cellId);
      lines.push(...limits.map((limit) => RamLaneLimits.line(limit, owner)));
      words.push(RamLaneLimits.said(limits, owner));
      start += width;
    }
    return { overlay: lines.join(""), under: words.join("") };
  }
}
