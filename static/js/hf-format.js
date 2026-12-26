// The numbers /hf prints, one rule each. Sizes are binary gigabytes, the unit the models disk and the rest of the app speak.
import { hfT } from "./hf-text.js";
import { PaceRule } from "./pace-rule.js";

export class HfFormat {
  static count(n) {
    const v = Number(n) || 0;
    if (v >= 1e6) return `${(v / 1e6).toFixed(1)}M`;
    if (v >= 1e3) return `${(v / 1e3).toFixed(1)}k`;
    return String(v);
  }

  static bytes(b) {
    const v = Number(b) || 0;
    if (!v) return "—";
    if (v >= 1073741824) return `${(v / 1073741824).toFixed(1)} GB`;
    return `${Math.max(1, Math.round(v / 1048576))} MB`;
  }

  static gib(b, digits = 1) {
    return ((Number(b) || 0) / 1073741824).toFixed(digits);
  }

  // A time left in the page's words: the rule is the board's (pace-rule.js, which /models words through the shared
  // dictionary), the three phrases are the page table's copies of the shared ones (check_i18n_calls.py keeps them equal).
  static eta(seconds) {
    return PaceRule.eta(seconds, hfT);
  }
}
