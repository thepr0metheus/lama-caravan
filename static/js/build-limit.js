// The RAM limit a build that stands will be held to once it starts, in the hover of its row in the drawer «Builds» (issue #653). The figure is the
// soft one, `MemoryHigh`: past it the kernel takes the build's pages back while it works, and the model slows down.
//
// Its own figure, MEMORY_CEILING_GB, is read off its settings. Any other is the controller's to size — by what the start needs, which is the rules'
// to weigh — and is asked when the pointer or the focus comes to the row (OnDemandCeilings.line): once for a build and its settings, never for the
// whole drawer. Where nobody said a limit there is no word of one: a viewer may not ask, an answer may hold no figure, and macOS keeps no such limit.
import { CellMemory } from "./cell-memory.js";
import { MEMORY_CEILING_FIELD } from "./constants.js";
import { Counting } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { PeakMark } from "./peak-mark.js";

export class BuildLimit {
  /** The mark of a row whose limit the page may ask of the controller. */
  static ASK = "data-build-ask-limit";

  /** @param server the build's row of the topology; @param node its machine; @param ceilings the page's asking (OnDemandCeilings), or null */
  constructor(server, node, ceilings) {
    Object.assign(this, { server, node, ceilings });
  }

  /** The limit written in the build's settings, GiB; null where there is none — empty, nought or no number is «no figure of mine» (the rule of
   *  `ScopeCeiling::named_high_mib`). */
  get own() {
    const gib = Number(String(this.server?.slotConfig?.[MEMORY_CEILING_FIELD] ?? "").trim());
    return Number.isFinite(gib) && gib > 0 ? gib : null;
  }

  /** What the question about this build is asked of: its machine, its number, its settings, and its values where it stands on them (#712). */
  get question() {
    const { cellId, slotConfig, slotValues, engineId } = this.server;
    return [String(this.node?.id ?? ""), String(cellId), slotConfig, { values: slotValues, engineId }];
  }

  /** Whether the controller has to be asked: no figure of its own, on a machine that keeps limits. */
  get open() {
    return !CellMemory.unlimited(this.node) && this.own === null && !!this.server?.slotConfig;
  }

  /** The sentence of the hover, "" where no limit is known. */
  words() {
    if (CellMemory.unlimited(this.node)) return "";
    if (this.own !== null) return BuildLimit.said(this.own);
    const plan = this.open ? this.ceilings?.said(...this.question) : null;
    const words = plan?.ceilingWords();
    // Drawn at the start out of what is free then, it has no figure before it: the page's own words for that (RamPlan.ceilingWords).
    return !words ? "" : words.whose === "free" ? words.sized : BuildLimit.said(plan.ceiling.high / 1024);
  }

  static said(gib) { return t("buildRamLimit", { size: BuildLimit.size(gib) }); }

  /** A limit in words, to a tenth where it has one: «46 ГиБ», «41,2 ГиБ». The step of a new build says its own the same way (launch-line.js). */
  static size(gib) { return PeakMark.size(Counting.of(lang).figure(Math.round(gib * 10) / 10)); }

  /** The pointer or the focus come to a row marked `ASK`: its limit is asked, and `patch` writes the page's rows again with the answer. `node` () →
   *  the machine on the page, `ceilings` () → the page's asking. */
  static bind(doc, { node, ceilings, patch }) {
    const ask = (event) => {
      const id = event.target?.closest?.(`[${BuildLimit.ASK}]`)?.dataset.buildId;
      const machine = id && node();
      const server = machine && (machine.servers || []).find((one) => String(one.cellId) === id);
      if (!server) return;
      const limit = new BuildLimit(server, machine, ceilings());
      if (limit.open) limit.ceilings.line(...limit.question, patch);
    };
    doc.addEventListener("mouseover", ask);
    doc.addEventListener("focusin", ask);
  }
}
