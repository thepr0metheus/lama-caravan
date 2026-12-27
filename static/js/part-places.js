// The parts of a saved assembly's model that the caravan can place apart from the assembly (issue #504, points 3 and 4 of the owner's epic
// #500; the mock-ups the coordinator took on 2026-12-06, docs/mockups/504-parts-placement.html, variant Б of both points): where each part
// lies now, whether each lane of the rack takes it before it is dropped there, what the drop writes, and where the caravan advises it, in
// one word why. A part is taken by its row in «Части сборки» and carried onto a lane by the rack's own drag (machine-plan.js MachineDrag).
//
// Every one of those is the controller's word: `parts` of POST /api/cell-ram-plan, each {kind, fileField, bytes, now, places, recommend}
// (docs/http-api.md) — the same verdict shape an on-demand group's `admits` has. Nothing here works a place out. What is the page's own:
//  - which lane of the rack is «the disk its file lies on»: the shelf whose copy the engine reads, by the scout's word on its shelves
//    (assembly-parts.js `whereOf`). Another shelf holds no copy of the file, and says so; a drop there sends nothing;
//  - which file of a split GGUF holds a class of tensors: the library's own figures of each file (`splitParts`, the controller's too);
//  - the words.
// A part the controller says nothing of — no `places`; no runner names one since #515 — moves with its assembly: its row has no grip and says
// so, never a guess. Kept as classes: a part, a row, a carry and an asking each own their facts, and the drag and the stage
// read them, never a second copy.
import { MachineSize } from "./machine-size.js";
import { AliasRoles } from "./alias-roles.js";
import { errorWords, t } from "./i18n.js";
import { RamPlanAsk } from "./ram-plan.js";

/** A place of a part as the controller says it — "ram", "disk", "card" with its number — in the page's words. */
export class PartPlace {
  /** The words of a place: the RAM, the disk by the shelves the part's file lies on (the disk itself where no shelf is said), a card by its number. */
  static words(place, card = null, shelves = []) {
    if (place === "ram") return t("partPlaceRam");
    if (place === "card") return `GPU ${card}`;
    return shelves.length ? shelves.map((shelf) => PartPlace.shelf(shelf)).join(" + ") : t("partPlaceDisk");
  }

  /** A shelf by its word (`cache`, `work`), as its lane is named. */
  static shelf(which) {
    return t(which === "work" ? "machineShelfWork" : "machineShelfCache");
  }

  /** A lane of the rack as a place: a card by its index, the RAM, a shelf (`shelf:<which>`, a lane of the disk); null for none of them. The
   *  advice's and a press's places are the controller's words already ("disk", "ram", a card's number), and read the same way. */
  static ofLane(id) {
    const lane = String(id ?? "");
    if (/^\d+$/.test(lane)) return { place: "card", card: Number(lane), shelf: "" };
    if (lane === "ram") return { place: "ram", card: null, shelf: "" };
    if (lane === "disk") return { place: "disk", card: null, shelf: "" };
    const shelf = lane.match(/^shelf:(\w+)$/);
    return shelf ? { place: "disk", card: null, shelf: shelf[1] } : null;
  }
}

/** One part of an assembly's model as the controller says it (`parts[]` of POST /api/cell-ram-plan). */
export class PlanPart {
  static WHY = { ramShort: "partWhyRamShort", diskOnly: "partWhyDiskOnly", alreadyThere: "partWhyThere" };

  constructor(said = {}) {
    this.kind = String(said.kind || "");
    this.role = said.role || AliasRoles.legacyPartRole(this.kind);
    this.aliasId = said.aliasId || "";
    this.name = said.name || "";
    this.unit = said.part?.unit || "";
    this.field = String(said.fileField || "");
    this.bytes = PlanPart.size(said.bytes);
    const now = said.now && typeof said.now === "object" && said.now.place ? said.now : null;
    // Where it lies now, by the start's own rule; null where nobody can say — the scout measures each file a cell maps (`mappedFiles`,
    // #516), never a class of tensors inside a file, and this page does not read it yet.
    this.now = now ? { place: String(now.place), card: PlanPart.card(now.card), by: String(now.by || ""), field: now.field ? String(now.field) : null } : null;
    // The verdict of each lane, or null where the caravan has no word for what moves the part apart from its assembly.
    this.places = Array.isArray(said.places) ? said.places.filter((one) => one && typeof one === "object" && one.place).map((one) => PlanPart.verdictOf(one)) : null;
    const advice = said.recommend && typeof said.recommend === "object" && said.recommend.place && said.recommend.why ? said.recommend : null;
    this.recommend = advice ? { place: String(advice.place), card: PlanPart.card(advice.card), why: String(advice.why),
                                params: advice.params && typeof advice.params === "object" ? advice.params : {} } : null;
  }

  /** A size the answer said, or null: a part nobody weighed is no part of nought. */
  static size(value) {
    return typeof value === "number" && Number.isFinite(value) && value >= 0 ? value : null;
  }

  static card(value) {
    return value === null || value === undefined || value === "" || !Number.isFinite(Number(value)) ? null : Number(value);
  }

  static verdictOf(said) {
    return { ...(typeof said.takesValue === "boolean" ? { takesValue: said.takesValue } : {}), place: String(said.place), card: PlanPart.card(said.card), may: said.may === true, error: String(said.error || ""), key: said.key ? String(said.key) : "",
             params: said.params && typeof said.params === "object" ? said.params : {}, fields: said.fields && typeof said.fields === "object" ? said.fields : null };
  }

  /** The parts an answer of POST /api/cell-ram-plan says; null where it says none at all — no answer, or a controller of before #504. */
  static list(answer) {
    if (!Array.isArray(answer?.parts)) return null;
    return answer.parts.filter((said) => said && typeof said === "object" && typeof said.kind === "string" && said.kind).map((said) => new PlanPart(said));
  }

  get words() {
    if (this.name) return this.name;
    if (this.kind === "model") return t("model");
    if (this.kind === "draft") return t("partDraft");
    if (this.kind === "projector" || this.kind === "mmproj") return t("partProjector");
    if (this.kind === "engram") return t("partEngram");
    if (this.kind === "meta") return t("partMeta");
    // Only the old Place table still receives unlabelled tensor kinds.
    const role = this.role;
    if (role === AliasRoles.LAZY_MODE) return t("partTable");
    return role === AliasRoles.EXPERT_LAYERS_IN_RAM ? t("partExperts") : this.kind;
  }

  get whole() {
    return Boolean(this.field) && this.field !== "MODEL_FILE";
  }

  /** Whether some lane takes it. A part every lane refuses — its engine lays it by a rule of its own — stays where it lies, and says why. */
  get movable() {
    if (["engram", "meta"].includes(this.kind)) return false;
    if (["model", "projector", "draft"].includes(this.kind) || this.aliasId) return true;
    return !!this.places?.some((one) => one.may);
  }

  /** The verdict of a place ({place, card} of PartPlace.ofLane); null where the answer has none for it. */
  verdict(at) {
    if (!at) return null;
    return (this.places || []).find((one) => one.place === at.place && (at.place !== "card" || one.card === at.card)) || null;
  }

  get missingCommand() {
    return this.places?.find((one) => one.key === "trainNoPlaces");
  }

  /** Why the row of a part that moves with nothing says so: its engine's own rule where every lane refuses it, else no field moves it apart. */
  stillWords() {
    const fixed = this.missingCommand || this.places?.find((one) => one.key === "partMoveFixed");
    return fixed ? errorWords(fixed) : t("partMovesWithAssembly");
  }
}

/** A row of the table «Части сборки»: a part the controller names, what a file holds past the parts named in it, or a file it names no part in. */
export class PartRow {
  /** @param kind "part", "rest" or "file"; @param part the controller's part of a "part" row; @param file the file of a "file" row as
   *  assembly-parts.js lists it; @param words what it is; @param small where among the files, or the file's name; @param bytes its size, null
   *  where it is not known; @param where where its file lies on the machine (AssemblyParts.whereOf); @param path the file's path, for its hover */
  constructor({ key, kind, part = null, file = null, words = "", small = "", bytes = null, where = { state: "unknown" }, path = "" }) {
    Object.assign(this, { key: String(key), kind, part, file, words: String(words), small: String(small), bytes, where, path: String(path) });
  }

  get movable() {
    return !!this.part?.movable;
  }

  /** The shelves its file lies on, by the scout's word; none where it said none. */
  get shelves() {
    return this.where?.state === "shelves" ? this.where.shelves : [];
  }

  /** Where it lies now, in words: {place, by} — «ОЗУ» and «по правилу · LAZY_MODE=off»; null where nobody said it. `config` is the assembly's
   *  saved config, whose field the rule read. */
  nowWords(config = {}) {
    const now = this.part?.now;
    if (!now) return null;
    const field = now.field ? (String(config?.[now.field] ?? "") ? `${now.field}=${config[now.field]}` : t("partFieldEmpty", { field: now.field })) : "";
    const by = [now.by === "rule" ? t("partByRule") : "", field].filter(Boolean).join(" · ");
    return { place: PartPlace.words(now.place, now.card, this.shelves), by };
  }

  /** The caravan's advice, in words: {place, why, title, press} — `press` the place a press lays it on, "" where it lies there already or no lane
   *  there takes it; null where the controller advises nothing. */
  advice() {
    const said = this.part?.recommend;
    if (!said) return null;
    const at = { place: said.place, card: said.card, shelf: "" };
    // Advised onto the disk away from the RAM, the place says how it is kept there («Кэш, с диска»); a part that lies there already, or that its
    // engine reads only from the disk, says the shelf alone — «только с диска» is its reason.
    const place = said.place === "disk" && said.why === "ramShort" && this.shelves.length ? `${PartPlace.words("disk", null, this.shelves)}, ${t("partToDisk")}`
      : PartPlace.words(said.place, said.card, this.shelves);
    const key = PlanPart.WHY[said.why];
    const short = said.why === "ramShort" && Number(said.params?.shortMiB) > 0 ? MachineSize.bytes(Number(said.params.shortMiB) * 2 ** 20) : "";
    const verdict = this.part.verdict(at);
    return { place, why: key ? t(key) : said.why, title: short ? t("partWhyRamShortTitle", { size: short }) : "",
             press: said.why !== "alreadyThere" && verdict?.may ? (said.place === "card" ? String(said.card) : said.place) : "" };
  }
}

/** The rows of «Части сборки»: the files the engine reads (assembly-parts.js) with the parts the controller names in them. */
export class PartRows {
  /** The train groups split files into one model. A mask is a view of that model, never another file to add to its size. */
  static train(answer, files = [], aliases = []) {
    const { layout, memory, values, engineId } = answer.train;
    const now = layout.cards.length ? { place: "card", card: layout.primary } : { place: "ram" };
    const model = new PlanPart({ kind: "model", bytes: memory.modelBytes, now });
    const parts = [model, ...(PlanPart.list(answer) || [])];
    // A file kept as a scalar has no place yet. Offer its first move without writing a placement on read.
    for (const alias of aliases) {
      const value = values?.[alias.id];
      if (alias.template?.type !== "file" || !alias.commands?.[engineId]?.places || !value || typeof value !== "string") continue;
      if (!parts.some((part) => part.aliasId === alias.id)) parts.push(new PlanPart({ kind: "file", aliasId: alias.id, name: alias.name }));
    }
    const own = files || [];
    return parts.map((part) => {
      const stored = values?.[part.aliasId];
      const path = part === model ? own[0]?.file : part.kind === "file" ? stored?.value ?? stored : own.find((file) => file.field === part.field)?.file;
      const group = part.kind === "file" ? own.filter((file) => file.file === path)
        : own.filter((file) => file.field === (part.field || own[0]?.field));
      return new PartRow({ key: part.aliasId || part.kind, kind: part.kind, part, words: part.words, bytes: part.bytes,
        path: path || "", where: PartRows.whereOf(group) });
    });
  }

  /** @param files the files of the assembly (AssemblyParts.list), null where they are not known; @param parts the controller's parts
   *  (PlanPart.list), null where it said none — the files are the rows then, as they were before the controller said anything. A file that holds
   *  parts the controller names is drawn as those parts, and what it holds past them is one row more at the end («слои и прочее»): a sum of
   *  rows is the files' sum, never a part counted twice. Null where the files are not known. */
  static of(files, parts) {
    if (!files) return null;
    if (!parts) return files.map((file) => PartRows.fileRow(file));
    const rows = [];
    const rests = [];
    const fields = [...new Set(files.map((file) => file.field))];
    for (const field of fields) {
      const own = files.filter((file) => file.field === field);
      const named = parts.filter((part) => part.field === field);
      if (!named.length) {
        rows.push(...own.map((file) => PartRows.fileRow(file)));
        continue;
      }
      for (const part of named.filter((one) => one.whole)) rows.push(PartRows.wholeRow(part, own));
      const inside = named.filter((one) => !one.whole);
      if (!inside.length) continue;
      rows.push(...inside.map((part) => PartRows.innerRow(part, own)));
      const rest = PartRows.restRow(inside, own);
      if (rest) rests.push(rest);
    }
    // A part in a field the files do not name (its file not in the library): its row all the same, with nothing said of where its file lies.
    for (const part of parts.filter((one) => !fields.includes(one.field))) {
      rows.push(new PartRow({ key: `${part.field}:${part.kind}`, kind: "part", part, words: part.words, bytes: part.bytes }));
    }
    return [...rows, ...rests];
  }

  /** A file as its own row, as the table drew it before the controller named parts. */
  static fileRow(file) {
    return new PartRow({ key: file.key, kind: "file", file, bytes: file.bytes, where: file.where, path: file.file });
  }

  /** A part that is a whole file of its own (Strata · DeepSeek's Engram and meta file): its row is the file's, named by what it is. */
  static wholeRow(part, own) {
    const first = own[0];
    return new PartRow({ key: `${part.field}:${part.kind}`, kind: "part", part, words: part.words, small: first ? PartRows.name(first.file) : "",
                         bytes: part.bytes ?? (own.length === 1 ? first.bytes : null), where: PartRows.whereOf(own), path: first?.file || "" });
  }

  /** A class of tensors inside the model's file(s): where it lies among a split GGUF's files, by their figures, and where those files lie. */
  static innerRow(part, own) {
    const files = PartRows.holding(part, own);
    return new PartRow({ key: `${part.field}:${part.kind}`, kind: "part", part, words: part.words, small: PartRows.among(files, own),
                         bytes: part.bytes, where: PartRows.whereOf(files || own), path: (files || own)[0]?.file || "" });
  }

  /** The files of a split GGUF that hold the class `part`, by the library's figures; null where a file's figure is not known. A file of its own
   *  holds every class named in it. */
  static holding(part, own) {
    if (own.length === 1 && own[0].kind !== "split") return own;
    const key = part.role;
    if (!key || own.some((file) => typeof AliasRoles.partBytes(file.figures, key) !== "number")) return null;
    return own.filter((file) => AliasRoles.partBytes(file.figures, key) > 0);
  }

  /** What a file holds past the classes named in it, as one row: each file's size less its figures of those classes. Null where nothing is left;
   *  a size nobody can say is said as not known, never left out — the row still says that the layers and the rest go with the assembly. */
  static restRow(inside, own) {
    const single = own.length === 1 && own[0].kind !== "split";
    const left = own.map((file) => {
      const named = inside.map((part) => (single ? part.bytes : AliasRoles.partBytes(file.figures, part.role)));
      return file.bytes === null || named.some((bytes) => typeof bytes !== "number") ? null : file.bytes - named.reduce((sum, bytes) => sum + bytes, 0);
    });
    const known = left.every((bytes) => bytes !== null);
    const files = known ? own.filter((_, i) => left[i] > 0) : null;
    if (known && !files.length) return null;
    const field = own[0].field;
    return new PartRow({ key: `${field}:rest`, kind: "rest", words: t("partRest"), small: PartRows.among(files, own),
                         bytes: known ? left.filter((bytes) => bytes > 0).reduce((sum, bytes) => sum + bytes, 0) : null,
                         where: PartRows.whereOf(files || own), path: (files || own)[0]?.file || "" });
  }

  /** Where a row lies among its field's files: the file's name for one of its own, the parts of a split GGUF it is in («часть 2 из 2», «части
   *  1–3, 5 из 5»), "" where that is not known. */
  static among(files, own) {
    if (own.length === 1 && own[0].kind !== "split") return PartRows.name(own[0].file);
    if (!files?.length) return "";
    const n = own[0].count;
    if (files.length === 1) return t("partSplit", { i: files[0].index, n });
    return t("partSplits", { list: PartRows.runs(files.map((file) => file.index)), n });
  }

  /** Numbers as runs: 1, 2, 3, 5 → «1–3, 5». */
  static runs(numbers) {
    const sorted = [...numbers].sort((a, b) => a - b);
    const runs = [];
    for (const n of sorted) {
      const last = runs[runs.length - 1];
      if (last && n === last[1] + 1) last[1] = n;
      else runs.push([n, n]);
    }
    return runs.map(([a, b]) => (a === b ? String(a) : `${a}–${b}`)).join(", ");
  }

  static name(file) {
    return String(file || "").split("/").pop();
  }

  /** Where files lie, said once for all of them: the shelves any of them is on where all are on shelves, a state they all share, else not known. */
  static whereOf(files) {
    const states = [...new Set(files.map((file) => file.where?.state || "unknown"))];
    if (states.length === 1 && states[0] === "shelves") return { state: "shelves", shelves: [...new Set(files.flatMap((file) => file.where.shelves))] };
    return states.length === 1 ? { state: states[0] } : { state: "unknown" };
  }

  /** The rows' bytes in all, or null while any row's size is not known. */
  static total(rows) {
    if (!rows?.length || rows.some((row) => row.bytes === null)) return null;
    return rows.reduce((sum, row) => sum + row.bytes, 0);
  }
}

/**
 * A part in hand: what the rack's drag carries when a row of «Части сборки» is taken (machine-plan.js MachineDrag), and what a press of the
 * advice lays. Each lane says before the drop whether it takes the part and why not — the controller's verdict, its refusal in the page's
 * words where it keyed them —, the lane of the advice wears a ★, and a drop the controller allows writes its fields: the plan the drop lays is
 * the assembly's own plan with those fields, so its Start or Restart saves them and starts it, as a move of the assembly does.
 */
export class PartCarry {
  /** The lanes a rack may draw beside its cards: the RAM and the two shelves (machine-head.js ShelfLanes). */
  static LANES = ["ram", "shelf:cache", "shelf:work"];

  /** @param cellId the assembly; @param row the PartRow taken */
  constructor({ cellId, row }) {
    this.cellId = String(cellId);
    this.row = row;
    this.part = row.part;
  }

  get movable() {
    return this.part?.movable === true;
  }

  /** What the tag under the pointer says: the part and its size. */
  get tag() {
    return this.part.bytes === null ? this.part.words : `${this.part.words} · ${MachineSize.bytes(this.part.bytes)}`;
  }

  /** The ids of the lanes of machine `node`: its cards by their index, then the RAM and the shelves. */
  static lanesOf(node) {
    return [...(node?.gpus || []).map((gpu) => String(gpu?.index ?? "")).filter(Boolean), ...PartCarry.LANES];
  }

  /** Whether the lane `id` takes the part, and the words it says: {may, tone, words, title, star, fields}. `tone` is "ok", "here" — where it
   *  lies now — or "no". A shelf the file is not on is the page's refusal: the controller's disk is the one its file lies on. */
  at(id) {
    const at = PartPlace.ofLane(id);
    const star = this.starred(at);
    if (at?.shelf && !this.row.shelves.includes(at.shelf)) {
      const words = this.row.shelves.length ? t("partMoveOtherShelf", { shelf: PartPlace.words("disk", null, this.row.shelves) }) : t("partMoveNoShelf");
      return { may: false, tone: "no", words, title: words, star, fields: null };
    }
    const verdict = this.part.verdict(at);
    if (!verdict) return { may: false, tone: "no", words: t("partMoveUnsaid"), title: "", star, fields: null };
    if (!verdict.may) return { may: false, tone: verdict.key === "partMoveHere" ? "here" : "no", words: errorWords(verdict), title: verdict.error, star, fields: null };
    return { may: true, tone: "ok", words: this.goesWords(at), title: "", star, fields: verdict.fields || {} };
  }

  /** What a drop on a place does, said on the lane: read from the disk or kept in the RAM, and what the RAM gains or gives — the part's own size,
   *  where the controller said where it lies now. */
  goesWords(at) {
    const size = this.part.bytes === null ? "" : MachineSize.bytes(this.part.bytes);
    const from = this.part.now?.place || "";
    if (at.place === "disk") return [t("partToDisk"), size && from === "ram" ? t("partRamLess", { size }) : ""].filter(Boolean).join(" · ");
    if (at.place === "ram") return [t("partToRam"), size && from === "disk" ? t("partRamMore", { size }) : ""].filter(Boolean).join(" · ");
    return t("partToCard", { card: at.card });
  }

  /** Whether the lane is where the controller advises the part: the disk is every shelf its file lies on. */
  starred(at) {
    const said = this.part.recommend;
    if (!said || !at) return false;
    if (said.place === "disk") return at.place === "disk" && (!at.shelf || this.row.shelves.includes(at.shelf));
    return said.place === at.place && (said.place !== "card" || said.card === at.card);
  }

  /** Whether each lane of `node` takes the part: lit or stepped back from the moment it is taken, as an assembly's lanes are. */
  targets(node) {
    return Object.fromEntries(PartCarry.lanesOf(node).map((id) => [id, this.at(id).may]));
  }

  /** What each lane of `node` says while the part is carried. */
  says(node) {
    return Object.fromEntries(PartCarry.lanesOf(node).map((id) => {
      const { tone, words, title, star } = this.at(id);
      return [id, { tone, words, title, star }];
    }));
  }

  /** The plan a drop on `id` lays (MachinePlan.set): the fields the controller says the drop writes; null where the lane refuses it. */
  lay(id) {
    const verdict = this.at(id);
    return verdict.may ? { how: "", fields: { ...verdict.fields } } : null;
  }

  /** What the plan says of the part, for its line in the Place node and its row: {kind, target, where, to, goes, words} — `to` how it is
   *  kept there (read from the disk, in the RAM), `goes` that with what the RAM gains or gives. */
  planned(id) {
    const at = PartPlace.ofLane(id);
    const shelves = at?.shelf ? [at.shelf] : this.row.shelves;
    const where = at ? PartPlace.words(at.place, at.card, at.place === "disk" ? shelves : []) : "";
    const goes = at ? this.goesWords(at) : "";
    const to = !at ? "" : at.place === "disk" ? t("partToDisk") : at.place === "ram" ? t("partToRam") : t("partToCard", { card: at.card });
    return { kind: this.part.kind, target: String(id), where, to, goes, words: `${this.part.words} ${goes}`.trim() };
  }
}

/** The asking of the parts of the assembly shown, one question per config on its machine: the answer of POST /api/cell-ram-plan, through the
 *  asking the Settings step and the on-demand groups use (ram-plan.js RamPlanAsk), so the question has one shape and one way to the wire. */
export class PartPlanAsk {
  /** A page that may not ask (a viewer: the question is an administrator's) says nothing of the parts. */
  static UNASKED = Object.freeze({ state: "unasked", parts: null });

  constructor({ asking = () => new RamPlanAsk() } = {}) {
    this.asking = asking;
    this.cellId = "";
    this.ask = null;
  }

  /** What the controller says of the parts of assembly `cellId`, saved with `config`, on machine `hostId`: {state, parts} — "asking" until it
   *  answers, "said" with its parts (null where the answer named none), "failed" where the question did not come through. `again` is called
   *  when it answered, whatever it said. */
  of(cellId, config, hostId, again) {
    if (String(cellId) !== this.cellId || !this.ask) {
      this.cellId = String(cellId);
      this.ask = this.asking();
    }
    this.ask.planFor(config || {}, again, String(hostId || ""), this.cellId);
    const said = this.ask.said;
    if (said === "plan" || said === "none") return { state: "said", parts: PlanPart.list(this.ask.answer) };
    return { state: said === "failed" ? "failed" : "asking", parts: null };
  }
}

/** What a drop changes in the start line (the mock-up's 3Б·2: «в строке запуска: --lazy-mode off → --lazy-mode on»): the words the plan
 *  changes in the line of the build, before and after, as POST /api/llama-command-preview says the line. The build is the one the plan's Start
 *  saves (build-values.js PlannedBuild): asked as it is — its config, its values by alias ID, its engine ID — and as the plan lays it, its
 *  roles placed in the values of their holders (`laid`) — not its config with the plan's fields over it: a build on values starts from its
 *  values, and after #651 step 5.5 a line of a moved engine asked without them is refused (the review's point 3 on !1149). The words of an
 *  alias are the plan's where it changes that alias's value (`aliases`, the alias of each word); any other word is the plan's where one of
 *  its fields made it (`owners`). Asked once per build, engine ID and fields; the page draws «asking» until both lines came. A build the
 *  plan cannot be laid over is refused in its words and asks nothing, as the Start refuses it; a line the controller refuses says why
 *  (`refusal`, its key in the reader's language: build-values.js BuildLineSources.refusalWords). */
export class PartLine {
  /** @param preview ({ config, values, engineId }) → the controller's answer of POST /api/llama-command-preview, `values` null for a build
   *  that keeps none */
  constructor({ preview = async () => null } = {}) {
    this.preview = preview;
    this.key = "";
    this.said = PartLine.ASKING;
  }

  static get ASKING() { return { state: "asking", before: [], after: [] }; }

  /** The change the plan's fields `fields` make to the start line of build `build` on engine ID `engineId` ("" where its record names
   *  none): {state, before, after} — the words the plan changes in each line —, or {state: "refused", refusal} where the build or the
   *  controller refuses it. `build` null while the page's aliases are being read: «asking», and nothing is asked. */
  of(build, engineId, fields, again = () => {}) {
    if (!build) {
      this.key = "";
      return PartLine.ASKING;
    }
    let laid;
    try {
      laid = build.laid({ ...(fields || {}) });
    } catch (error) {
      this.key = "";
      return { state: "refused", before: [], after: [], refusal: { error: String(error?.message || error) } };
    }
    const id = String(engineId || "");
    const before = { config: build.config || {}, values: build.values || null, engineId: id };
    const after = { config: laid.config || {}, values: laid.values || null, engineId: id };
    const key = JSON.stringify([before, after, fields || {}]);
    if (key === this.key) return this.said;
    this.key = key;
    this.said = PartLine.ASKING;
    const keys = Object.keys(fields || {});
    const changed = PartLine.changed(before.values, after.values);
    Promise.all([this.preview(before), this.preview(after)]).then(([was, now]) => {
      if (key !== this.key) return;
      const refused = [was, now].find((said) => said?.ok === false);
      this.said = refused ? { state: "refused", before: [], after: [], refusal: refused }
        : !Array.isArray(was?.tokens) || !Array.isArray(now?.tokens) ? { state: "failed", before: [], after: [] }
        : { state: "said", before: PartLine.owned(was, keys, changed), after: PartLine.owned(now, keys, changed) };
      again();
    }, () => {
      if (key !== this.key) return;
      this.said = { state: "failed", before: [], after: [] };
      again();
    });
    return this.said;
  }

  /** The IDs of the aliases whose values `before` and `after` (by alias ID, null for a build that keeps none) say differently. */
  static changed(before, after) {
    const was = before || {}, now = after || {};
    return [...new Set([...Object.keys(was), ...Object.keys(now)])].filter((id) => String(was[id] ?? "") !== String(now[id] ?? ""));
  }

  /** The words of a line the plan changes, in their order: an alias's words where `changed` names its alias, any other word where its
   *  field is one of `keys`. */
  static owned(answer, keys, changed = []) {
    const owners = Array.isArray(answer?.owners) ? answer.owners : [];
    const aliases = Array.isArray(answer?.aliases) ? answer.aliases : [];
    return answer.tokens.filter((_, i) => (aliases[i] ? changed.includes(aliases[i]) : keys.includes(owners[i]))).map(String);
  }
}

export class TrainCarry extends PartCarry {
  constructor(train, row) {
    super({ cellId: train.inspection.id, row });
    this.train = train;
    this.owner = train.address;
  }

  get valid() { return this.owner === this.train.address && (!this.train.local || this.train.local.active); }

  hold(drag) {
    const held = () => drag.drag?.part === this || drag.press?.part === this;
    this.train.holding = held;
    this.train.release = () => { if (held()) drag.cancel(); };
  }

  at(id) {
    const at = PartPlace.ofLane(id);
    const place = at?.place === "disk" ? "ssd" : at?.place;
    const verdict = this.part.verdict({ place, card: at?.card });
    const input = this.train.inputs[this.row.key];
    if (at?.shelf === "work") return { may: false, words: t("partMoveOtherShelf", { shelf: t("trainCache") }), tone: "no" };
    if (at?.shelf && this.row.shelves.length && !this.row.shelves.includes(at.shelf)) return super.at(id);
    if (verdict && !verdict.may && !(input && (!this.train.local || verdict.takesValue))) return { may: false, words: errorWords(verdict), refusal: verdict, tone: "no" };
    return { may: true, words: PartPlace.words(place, at?.card, at?.shelf ? [at.shelf] : []), tone: "ok", star: this.part.recommend?.place === place };
  }

  /** A companion has no per-lane verdict until preview. Do not paint all devices green while waiting. */
  targets(node) { return this.part.places ? super.targets(node) : {}; }
  says(node) { return this.part.places ? super.says(node) : {}; }

  async over(id, drag) {
    if (!this.valid) return;
    const pending = this.hover(id);
    if (!id) return;
    const serial = this.train.serial;
    await pending;
    if (!this.valid || drag.drag?.part !== this || this.train.serial !== serial) return;
    const reason = this.train.failure;
    drag.plan.drop = id;
    drag.plan.dropOk = !reason;
    drag.plan.targets[id] = !reason;
    drag.plan.says[id] = { tone: reason ? "no" : "ok", words: reason || this.at(id).words, title: reason, star: false };
    drag.tag?.classList?.toggle?.("is-refused", !!reason);
    drag.patch();
  }

  hover(id) {
    if (!this.valid) return;
    this.train.dropped = false;
    const at = PartPlace.ofLane(id);
    if (!at) return this.train.clearHover();
    const verdict = this.at(id);
    if (!verdict.may) return this.train.reject(verdict.refusal || verdict.words, id);
    const change = { kind: this.row.kind, place: at.place === "disk" ? "ssd" : at.place };
    if (at.place === "card") change.card = at.card;
    if (this.part.aliasId) {
      change.aliasId = this.part.aliasId;
      const value = this.train.inputs[this.row.key];
      if (value && this.train.view().takesValue(this.row, change)) change.value = value;
    }
    return this.train.preview(change, id);
  }

  drop() { if (this.valid) this.train.acceptHover(); }
  abort() {
    if (!this.valid) return;
    this.train.asked = false;
    this.train.clearHover();
  }
}
