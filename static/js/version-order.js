// Which version of an engine is the newer one (issue #748): the build window's tiles and the engine's step of a saved build stand the newest
// first. The versions are the engines' own words — «0.10.0», «v0.2.20-poly.15», «prism-b12232-f702476», «n1.7-release-19-gd2b7e75» —, so what
// is compared is the numbers in them, one after another: 0.10.0 is newer than 0.8.0, b12232 newer than b10743. The hash of a commit is no
// number, whatever digits it begins with. Where the numbers do not tell two apart, or there are none, the ID made later is the first.
export class VersionOrder {
  /** A part of a version that is a commit's hash: seven hex signs or more with a letter and a digit among them, git's own «g» before them or
   *  not. A build's number, «b10743», is none: it is a «b» and nothing but digits. */
  static HASH = /^(?!b\d+$)(?:g[0-9a-f]{7,40}|(?=.*[a-f])(?=.*\d)[0-9a-f]{7,40})$/i;

  /** The numbers of `version` in their order, without the ones of a hash; none of an ID with no version. */
  static numbers(version) {
    return String(version ?? "").split(/[^0-9a-z]+/i).filter((part) => !VersionOrder.HASH.test(part)).flatMap((part) => part.match(/\d+/g) || []).map(Number);
  }

  /** Below zero where engine ID `a` stands before `b`; each is `{ key, version }` — a card of engine-id-grid.js, its number and its version. */
  static compare(a, b) {
    const [mine, other] = [a, b].map((one) => VersionOrder.numbers(one.version));
    for (let at = 0; at < Math.max(mine.length, other.length); at++) {
      const by = (other[at] ?? 0) - (mine[at] ?? 0);
      if (by) return by;
    }
    const [made] = VersionOrder.numbers(a.key), [then] = VersionOrder.numbers(b.key);
    return then - made;
  }

  /** `cards` with the newest version first, a new array. */
  static newestFirst(cards) {
    return [...cards].sort(VersionOrder.compare);
  }
}
