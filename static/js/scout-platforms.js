// The kinds of machine a release carries a scout for, by the words the controller says them in (GET /api/fleet/scout-release, `platform`
// and `platforms`; the program's table is contract/scout_platforms.json): their names on the board.

/**
 * Product names, the same in every language. A word this page has no name for is shown as the controller said it: a new kind of machine
 * reads as its word until it is named here, and is never taken for another.
 */
export class ScoutPlatformNames {
  static NAMES = { "linux-x86_64": "Linux x86_64", "darwin-arm64": "macOS · Apple Silicon" };

  static of(word) {
    const said = String(word || "");
    return Object.hasOwn(ScoutPlatformNames.NAMES, said) ? ScoutPlatformNames.NAMES[said] : said;
  }

  /** The names of `words`, for a sentence; none when the answer gives no list. */
  static list(words) {
    return (Array.isArray(words) ? words : []).map((word) => ScoutPlatformNames.of(word)).join(", ");
  }
}
