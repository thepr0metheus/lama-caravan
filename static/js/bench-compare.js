// The benchmarks page's comparison rule — pure: values in, verdicts out, no document and no
// fetch, so the same rule is pinned by value in node (scripts/test_js_benchmarks_page.py).
//
// The owner's rule: numbers are comparable ONLY within one source and one version. Terminal-Bench
// 4.0 is not 4.1; AA's own Terminal-Bench run is not the registry's; an Elo is not a percent.
// Two values that differ in source or version get NO verdict — the cell shows its number and
// nothing else, never a green/red that would claim a comparison the data does not support.
//
// Absence: a model a source has not measured has no value, and the cell is blank. Never 0, never
// «—» drawn as if it were a measurement (the owner: «нет данных — пусто, не ноль»).

export class BenchCompare {
  /** Whether two values of one benchmark may be compared: both there, one source, one version. */
  static comparable(a, b) {
    if (!a || !b || typeof a.value !== "number" || typeof b.value !== "number") return false;
    return String(a.source || "") === String(b.source || "") && String(a.version || "") === String(b.version || "");
  }

  /** `other` against `center`: "better" | "worse" | "equal", or "" when not comparable. */
  static verdict(center, other) {
    if (!BenchCompare.comparable(center, other)) return "";
    if (other.value > center.value) return "better";
    if (other.value < center.value) return "worse";
    return "equal";
  }

  /** A cell's text: the number as the source's unit asks, or "" for an absence. */
  static cellText(value, unit) {
    if (!value || typeof value.value !== "number") return "";
    const n = value.value;
    if (unit === "Elo") return String(Math.round(n));
    return String(Math.round(n * 100) / 100);
  }

  /**
   * Per model of a group: how many of the group's benchmarks it wins/loses against the center,
   * counting ONLY comparable pairs. `models` is [{id, values}], `keys` the group's benchmark keys.
   * The center itself gets no counts — it is the measure, not a contestant.
   */
  static groupSummary(models, centerId, keys) {
    const center = models.find((m) => m.id === centerId);
    const out = new Map();
    for (const model of models) {
      const tally = { better: 0, worse: 0, equal: 0, measured: 0 };
      for (const key of keys) {
        const value = model.values ? model.values[key] : undefined;
        if (value && typeof value.value === "number") tally.measured += 1;
        if (!center || model.id === centerId) continue;
        const verdict = BenchCompare.verdict(center.values ? center.values[key] : undefined, value);
        if (verdict) tally[verdict] += 1;
      }
      out.set(model.id, tally);
    }
    return out;
  }

  /**
   * The models' order for the comparison: the center first, then the ones with more wins over it,
   * then by name. A model with no comparable pair stands after the compared ones — its place is
   * not known, and the order says so rather than guessing it to the bottom by a zero.
   */
  static ordered(models, centerId, keys) {
    const summary = BenchCompare.groupSummary(models, centerId, keys);
    const score = (m) => {
      const t = summary.get(m.id) || { better: 0, worse: 0 };
      return t.better - t.worse;
    };
    return [...models].sort((a, b) => {
      if (a.id === centerId) return -1;
      if (b.id === centerId) return 1;
      const compared = (m) => {
        const t = summary.get(m.id) || { better: 0, worse: 0, equal: 0 };
        return t.better + t.worse + t.equal > 0;
      };
      if (compared(a) !== compared(b)) return compared(a) ? -1 : 1;
      return score(b) - score(a) || String(a.name).localeCompare(String(b.name));
    });
  }
}
