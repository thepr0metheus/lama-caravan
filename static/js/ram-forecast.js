// #697. Only the controller weighs resident experts. Neither the editor's budget
// nor the measured process size can complete an incomplete preview.
import { Counting } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { RackFace } from "./rack-face.js";

export class RamForecast {
  constructor(memory, bound) {
    this.memory = memory;
    this.bound = bound;
  }

  static size(bytes) {
    if (!Number.isFinite(bytes)) return t("trainUnknown");
    const gib = bytes / 2 ** 30;
    if (gib && Math.abs(gib) < 1) return RackFace.amount(bytes);
    return t("trainGib", { n: Counting.of(lang).figure(Math.round(gib * 100) / 100) });
  }

  get margin() {
    const { boundMiB, needMiB, roomMiB, said } = this.bound || {};
    if (this.conflict || ![boundMiB, needMiB, roomMiB].every(n => Number.isFinite(n) && n >= 0)) return null;
    const left = boundMiB - needMiB - roomMiB;
    if (said !== (left < 0 ? "above" : "fits")) return null;
    return left;
  }

  get conflict() {
    const { ramWeightsBytes: total, residentExpertsBytes: experts, ramDenseBytes: rest } = this.memory;
    const known = value => Number.isFinite(value) && value >= 0;
    return [total, experts, rest].some(n => n != null && !known(n))
      || (known(total) && (experts > total || rest > total || (known(experts) && known(rest) && experts + rest !== total)));
  }

  get weights() {
    const m = this.memory;
    if (!("residentExpertsBytes" in m || "ramDenseBytes" in m)) return "";
    if (this.conflict) return t("trainWeightConflict");
    const { ramWeightsBytes: total, residentExpertsBytes: experts, ramDenseBytes: rest } = m;
    const size = RamForecast.size;
    return [t("trainWeights", { size: Number.isFinite(total) ? "≈" + size(total) : t("trainUnknown") }), t("trainExperts", { size: size(experts) }),
      t("trainRest", { size: size(rest) })].join(" · ");
  }

  words(detail = false) {
    const weights = this.weights;
    if (!weights) return "";
    const margin = this.margin;
    const left = t("trainMargin", { size: margin == null ? t("rackNoPlan") : RamForecast.size(margin * 2 ** 20) });
    if (!detail || margin == null) return [weights, left].join(" · ");
    const mib = n => t("ramSizeMiB", { value: Counting.of(lang).figure(n) });
    const { boundMiB, needMiB, roomMiB } = this.bound;
    const sum = t("trainCost", { limit: mib(boundMiB), need: mib(needMiB), room: mib(roomMiB) });
    return [weights, left, sum + " = " + mib(margin)].join(" · ");
  }
}
