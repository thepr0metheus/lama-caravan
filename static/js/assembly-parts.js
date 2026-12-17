// The parts of a saved assembly, as the Place node of the machine page lists them (issue #504, the owner's epic #500: «строка сборки показывает
// не одну глыбу „23.4 GB“, а части»). The node said one size for the whole model; the engine reads files, and a split GGUF, a Strata · DeepSeek
// set with its Engram and its meta file, a Basalt pack of thirteen sections are not one lump.
//
// What a part is comes from the controller, never from a rule of this page:
//  - which fields of a config the engine reads files from — the runner's row (`modelFiles`, the package's `models.model_files`). A file a
//    config keeps in a field its engine never reads (an MMPROJ_FILE left in a Basalt cell) is no part of it;
//  - how big each file is — the library's rows (`/api/models/rows`): a part of a split GGUF past the first is a row of its own with its own
//    size, and the first part's row says each file's own size in `splitParts` (its own `size` is the whole set's);
//  - a pack's sections — the pack row's `sections`, its own table (models/basalt_header.rs);
//  - where the file lies on the machine — the scout's word on its shelves: the names its cache holds (`copies`) and its SSD cache's inventory.
// Where a part lies in memory (a card, the RAM, read from the disk) no engine tells the caravan yet (#502): the node says so once, not a
// column of guesses. A size or a place nobody said is `null` / "unknown" here, and the node names it — never a 0 or a "library".
import { ModelCopy } from "./model-copy.js";

export class AssemblyParts {
  /** @param config the cell's config; @param runner its engine's row in the registry; @param rows, artifacts the library's rows;
   *  @param cache the machine's cache as ModelCacheLine reads it */
  constructor({ config = {}, runner = null, rows = null, artifacts = null, cache = null } = {}) {
    this.config = config || {};
    this.runner = runner;
    this.rows = [...(Array.isArray(rows) ? rows : []), ...(Array.isArray(artifacts) ? artifacts : [])];
    this.libraryRead = Array.isArray(rows);
    this.cache = cache;
  }

  static of(facts) {
    return new AssemblyParts(facts);
  }

  /** The fields whose files the engine reads, as its row says them; null when the row names none (vLLM's folder, a command): its parts are not known. */
  get fields() {
    const said = this.runner?.modelFiles;
    return Array.isArray(said) && said.length ? said.map(String) : null;
  }

  /** The library's row of a file, or null when the library has none of that name. */
  rowOf(file) {
    return this.rows.find((row) => row?.path === file) || null;
  }

  /** A file's size in bytes as the library's row says it, or null when no row says one. */
  static bytesOf(row) {
    const bytes = Number(row?.size);
    return row && Number.isFinite(bytes) && bytes >= 0 ? bytes : null;
  }

  /**
   * The parts, in the order the engine's fields name them: [{key, field, file, kind, index?, count?, section?, bytes, where}].
   * `kind` is "split" (a part of a split GGUF), "section" (a section of a pack) or "file"; `bytes` null when nobody said it.
   * Null when the parts are not known: no row of the engine, or the library not read.
   */
  list() {
    const fields = this.fields;
    if (!fields || !this.libraryRead) return null;
    const out = [];
    for (const field of fields) {
      const file = String(this.config?.[field] ?? "").trim();
      if (!file) continue;
      const row = this.rowOf(file);
      const where = this.whereOf(file);
      const split = ModelCopy.part(file);
      if (split) {
        out.push(...this.splitParts(field, split, row));
        continue;
      }
      // The heaviest section first: a pack's table is ordered by name, and its 13 sections read by what they weigh.
      const sections = row?.sections && typeof row.sections === "object"
        ? Object.entries(row.sections).sort(([, a], [, b]) => Number(b) - Number(a)) : null;
      if (sections?.length) {
        out.push(...sections.map(([section, bytes]) => ({ key: `${field}:${section}`, field, file, kind: "section", section,
                                                          bytes: Number.isFinite(Number(bytes)) ? Number(bytes) : null, where })));
        continue;
      }
      out.push({ key: field, field, file, kind: "file", bytes: AssemblyParts.bytesOf(row), where });
    }
    return out;
  }

  /** The parts of a split GGUF: as many as its start brings (the library's `parts`, the runner's rule — issue #213: a set naming six parts
   *  brings five), else the name's count; each its own size, and a part the library lacks named with no size. The first part's row speaks for
   *  the whole set — its `size` is the set's, the sum of the parts found (models/listing.rs) —, so a part's own size is the library's figure of
   *  that file (`splitParts`, each file's `bytes` with the tensors it holds by class: `figures`), else the part's own row; the first part with no
   *  figure has no size of its own: its row's would count every other part twice. */
  splitParts(field, split, row) {
    const first = this.rowOf(split.first) || row;
    const count = Number(first?.parts) > 0 ? Number(first.parts) : split.count;
    const figures = Array.isArray(first?.splitParts) ? first.splitParts : [];
    return Array.from({ length: count }, (_, i) => {
      const index = i + 1;
      const file = split.first.replace(/-00001-of-(\d{5})\.gguf$/i, `-${String(index).padStart(5, "0")}-of-$1.gguf`);
      const own = figures.find((said) => Number(said?.index) === index) || null;
      const bytes = own ? (typeof own.bytes === "number" && own.bytes >= 0 ? own.bytes : null) : index === 1 ? null : AssemblyParts.bytesOf(this.rowOf(file));
      return { key: `${field}:${index}`, field, file, kind: "split", index, count, bytes, figures: own, where: this.whereOf(file) };
    });
  }

  /**
   * Where a file lies on the machine: {state: "shelves", shelves: ["cache", "work"]} — the copies the scout holds of it; {state: "library"} — no
   *  copy, and every list the scout sent was whole, so the engine reads it from the library; {state: "outside"} — a path outside the library;
   *  {state: "unknown"} — the scout did not say, or said a list cut short that does not name it.
   */
  whereOf(file) {
    if (file.startsWith("/")) return { state: "outside" };
    const cache = this.cache;
    if (!cache?.drawn) return { state: "unknown" };
    const copies = cache.off ? null : cache.copies;
    const shelves = [];
    if (copies && copies.files.some((name) => file === name || file.startsWith(`${name}/`))) shelves.push("cache");
    const inventory = cache.work ? cache.workInventory : [];
    if (inventory && inventory.some((row) => row.files.includes(file))) shelves.push("work");
    if (shelves.length) return { state: "shelves", shelves };
    const cacheWhole = cache.off || (copies !== null && !copies.more);
    return cacheWhole && inventory !== null ? { state: "library" } : { state: "unknown" };
  }

  /** The parts' bytes in all, or null while any part's size is not known: a sum of what was said is no size of the whole. */
  static total(parts) {
    if (!parts?.length || parts.some((part) => part.bytes === null)) return null;
    return parts.reduce((sum, part) => sum + part.bytes, 0);
  }
}
