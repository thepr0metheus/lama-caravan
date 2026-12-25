// The last copy of a model: what a page says of it before copies are deleted on a machine, and after. A scout deletes by itself only what the library has and
// says so in its report (`keepsLastCopies`); a scout of before deletes any copy, and then the window says that. A copy a person names goes by their word, the last
// one too: its window asks the machine first what the library has of it.
import { CopyReasons } from "./copy-reasons.js";
import { t } from "./i18n.js";
import { api, toast } from "./utils.js";

export class LastCopy {
  /** The controller's way to the question a machine asks the library about one model of its SSD cache. */
  static LOOK = "/api/topology/client-llama/cache-work-pair";

  /** The most names in one line. */
  static NAMED = 8;

  /** The sentence of a window on the copies the library lacks. `facts`: the machine's word on its cache; `key`: what the window says where its scout keeps such copies. */
  static before(facts, key) {
    return t(facts?.keepsLastCopies === true ? key : "modelLastCopiesGo");
  }

  /** What stayed after a clearing, by the reason, by name, each with its size as `size` writes it. "" when nothing stayed, and for a scout of before, which says nothing of it. */
  static stayed(result, size) {
    const kept = Array.isArray(result?.kept) ? result.kept : [];
    const names = Object.fromEntries(Object.keys(CopyReasons.KEYS).map((word) => {
      const rows = kept.filter((row) => CopyReasons.word(row.pair) === word);
      const named = rows.slice(0, LastCopy.NAMED).map((row) => `${row.name} (${size(row.sizeBytes)})`);
      return [word, [...named, ...(rows.length > LastCopy.NAMED ? [`+${rows.length - LastCopy.NAMED}`] : [])].join(", ")];
    }));
    const why = CopyReasons.said(names, t);
    return why && t("modelCopiesStayed", { why });
  }

  /** The line after a clearing: `words`, and then what stayed. */
  static after(words, result, size) {
    const stayed = LastCopy.stayed(result, size);
    return stayed ? `${words}. ${stayed}` : words;
  }

  /** That line in the toast. */
  static say(words, result, size, icon = "") {
    toast(LastCopy.after(words, result, size), icon);
  }

  /** What the library has for the model `name` on the SSD cache of machine `hostId`: "there", or why the copy would stay (CopyReasons); null when nothing of the copy came whole, so
   *  there is none to lose. A scout of before, and a machine that does not answer, leave it unknown. */
  static async look(hostId, name) {
    try {
      const answer = await api(`${LastCopy.LOOK}?hostId=${encodeURIComponent(hostId)}&name=${encodeURIComponent(name)}`);
      const pair = answer?.look?.pair;
      return pair === null || pair === "there" ? pair : CopyReasons.word(pair);
    } catch {
      return "unknown";
    }
  }

  /** Each file's measured size, or null when the report cannot account for every file exactly once. */
  static sizes(row) {
    const files = new Set(row.files);
    if (!files.size || !Array.isArray(row.fileFacts) || files.size !== row.files.length || files.size !== row.fileFacts.length) return null;
    const sizes = new Map();
    for (const fact of row.fileFacts) {
      if (!files.delete(fact?.file) || !Number.isSafeInteger(fact.bytes) || fact.bytes < 0) return null;
      sizes.set(fact.file, fact.bytes);
    }
    return sizes;
  }

  /** Other machines whose SSD cache reports the same complete set of files and sizes. An empty list means no match by name either.
   *  Null means the name was seen but no copy could be confirmed: the ordinary cache lists paths even for empty files. */
  static elsewhere(nodes, hostId, row) {
    const places = [];
    const sizes = LastCopy.sizes(row);
    const paths = new Set([row.name, ...row.files]);
    let seen = false;
    for (const node of nodes || []) {
      const cache = node?.modelCache;
      if (cache?.copies?.files?.some(file => paths.has(file)) || cache?.inventory?.some(one => one.name === row.name)) seen = true;
      if (String(node?.id) === String(hostId) || cache?.work?.chosen !== true) continue;
      const other = cache.work.inventory?.find(one => one.name === row.name);
      if (!other) continue;
      seen = true;
      if (!sizes || other.complete !== true) continue;
      const there = LastCopy.sizes(other);
      if (there?.size === sizes.size && row.files.every(file => there.get(file) === sizes.get(file))) places.push(String(node.name || node.id));
    }
    return seen && !places.length ? null : places;
  }

  /** What the window of one copy says of the library, by the word for it, and whether that leaves this copy the last one for certain. */
  static OF_ONE = { none: ["modelCopyNotThere", true], itself: ["modelCopyItself", true], other: ["modelCopyOther", true], written: ["modelCopyWritten", false], unknown: ["modelCopyUntold", false] };

  /** What the window of one copy says of it: `pair` as `look` gives it, `places` as `elsewhere` does. */
  static ofOne(pair, places) {
    if (pair === null) return "";
    if (pair === "there") return t("modelCopyInLibrary");
    const [has, isLast] = LastCopy.OF_ONE[pair];
    const others = places?.length ? t("modelCopyElsewhere", { hosts: places.join(", ") }) : t(isLast && places !== null ? "modelCopyLast" : "modelCopyMaybeLast");
    return `${t(has)} ${others}`;
  }
}
