// What a build that takes all the memory its card has free is said to take while nothing of it is measured (issue #653): the figure of its row
// in the drawer «Builds» of a machine's page and the lines of the row's hover (machine-head.js MachineRack, machine-builds-row.js).
//
// Such an engine (Basalt, Strata) is sized by no file and no plan: it takes what the card has free at its start and keeps the rest of its weights
// in RAM. The row used to say the room the card had free that minute — «≈6.7 GiB» of a build that holds 71 — which is the forecast of a start
// now, and its place is the step «4 · Place» and the dashes on the lanes. The row says the build: the most its runs held, cards and RAM, as the
// controller keeps it (`server.peak`, PeakMark). A build of any other engine keeps the figure it is weighed by: the RAM of a peak is the kernel's
// `memory.peak`, which counts the pages of the model file too, and would count a model on a card twice.
import { t } from "./i18n.js";
import { MachineSize } from "./machine-size.js";
import { PeakMark } from "./peak-mark.js";

export class BuildUsage {
  /** The usage of the build whose facts are `fit` (CellFit.facts) and whose peak the controller says as `peak`; null for a build that is weighed
   *  by its engine, its file or its plan. */
  static of(fit, peak) {
    return fit?.how === "free" ? new BuildUsage(PeakMark.of(peak)) : null;
  }

  /** @param mark the build's peak, or null where the controller says none. One of nought is no measurement: a model held something. */
  constructor(mark) {
    this.cards = (mark?.cards ?? []).filter((card) => card.mib > 0).sort((a, b) => a.card - b.card);
    this.ram = mark?.ram?.mib > 0 ? mark.ram : null;
    this.mib = this.cards.reduce((sum, card) => sum + card.mib, this.ram?.mib ?? 0);
    this.mark = ["peak", "stale"].includes(mark?.kind) && this.mib > 0 ? mark : null;
  }

  /** Whether both of its places were read. A run of which the scout read one took more than the figure says. */
  get whole() {
    return this.cards.length > 0 && this.ram !== null;
  }

  /** The figure of the row: the MiB of every place added and rounded once, «≈71.2 GiB»; «≥» where a place was not read, as a running build says
   *  it; "" while nobody measured the build. */
  get figure() {
    return this.mark ? `${this.whole ? "≈" : "≥"}${MachineSize.tenth(this.mib / 1024)} ${MachineSize.unit}` : "";
  }

  /** What the hover says of it, a line each: where the memory was, when it was seen, that the settings changed since; or that nobody measured it. */
  get lines() {
    if (!this.mark) return [t("buildUseUnknown")];
    const size = ({ mib }) => PeakMark.size(PeakMark.tenths(mib));
    const parts = [...this.cards.map((card) => `GPU ${card.card} — ${size(card)}`),
                   ...(this.ram ? [t("buildUseRam", { size: size(this.ram) })] : [])];
    const when = PeakMark.when(this.mark.at);
    return [parts.join(", "), this.whole ? "" : t("buildsPartial"), when ? t("buildUseWhen", { when }) : "",
            this.mark.kind === "stale" ? t("buildUseStale") : ""].filter(Boolean);
  }
}
