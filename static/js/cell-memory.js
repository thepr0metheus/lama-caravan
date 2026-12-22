import { MachineSize } from "./machine-size.js";
import { CaravanIcon } from "./caravan-icons.js";
// What a cell holds in the machine's memory, said as two badges — RAM and GPU — on its line and on its card (1.3.583). The owner, 2026-10-18,
// looking at the thin rows of a machine's cells, where only the video memory a cell holds was written: "for each model show two badges, how
// much it holds in RAM and how much on the GPU, as separate badges, even if one of them is not occupied".
//
// Four things a badge can say, and they look different: what the cell HOLDS now (solid), what it is EXPECTED to hold when it runs (dashed, "≈"),
// that it holds NOTHING (a zero, plain), and that the caravan is NOT TOLD (a dash). A zero and a dash are not the same fact — "0" says the cell
// holds none, "—" says nobody measured — and drawing the second as the first is the defect this project keeps meeting.
//
// The RAM is the scout's (2.35: `ramBytes`, the RSS of the cell's processes): an older scout does not say it, and its running cells show a dash.
// The GPU is the controller's own, summed from the compute apps by pid (`gpuMem`): a machine whose cards were not read (no NVIDIA driver, macOS)
// has none to sum, and a running cell shows a dash there too, not a zero.
//
// What a running cell holds moves while it runs — a model can load after its server answers — and the board draws a card again only when
// its structure changes. So the card's builder draws the figures and the board's live patch (topology-render.js syncTopologyLive) writes
// them again on every tick, both from this class and from one reading of the cell's report (`measured`). Until then the patch did not
// touch them: a voice cell's badge said "GPU 0.3G", what its process held in the first seconds of its start, for minutes while it held
// 2.4, and only a tab opened later said so (2026-11-07).
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

const GIB = 2 ** 30;

export class CellMemory {
  /** The hook a test finds each badge by (docs/testability.md), and the word its text begins with. One place for both. */
  static HOOKS = { ram: "cell-ram", gpu: "cell-gpu" };
  /** The phases in which a cell's process holds memory now: running, warming up (its model still loading), broken (the process
   *  is up, its engine is not). The card's badges and the machine's map of its memory (machine-head.js) read the same list. */
  static HOLDING = ["running", "warming", "broken"];

  static holds(phase) {
    return CellMemory.HOLDING.includes(String(phase || ""));
  }

  /** Whether machine `node` keeps no memory limit of a build's own: the scout draws one with a Linux scope, and macOS has none. */
  static unlimited(node) {
    return node?.platform === "darwin";
  }

  /** The first scout that says what limits a build runs under (#183). */
  static SCOPE_SCOUT = "2.50";

  /** Why the report of machine `node` says no memory limit of a build, as the key of the words (#653): macOS gives a build none, whatever its
   *  scout, a scout before `SCOPE_SCOUT` does not say it, and of any other machine it is only not known. The words used to blame an old scout
   *  on every machine. Versions are compared by their numbers — 2.8 is before 2.50 —, and a machine that says none blames nobody. */
  static limitWhy(node) {
    if (CellMemory.unlimited(node)) return "cellMemLimitMac";
    const scout = String(node?.scoutVersion || "").trim();
    return scout && scout.localeCompare(CellMemory.SCOPE_SCOUT, "en", { numeric: true }) < 0 ? "cellMemLimitOldScout" : "cellMemLimitUnknown";
  }

  /** The phases of a cell on its way, each with the words its window says it in where it would say it runs (issue #99: its Speed and RAM
   *  said "the cell is not running" beside "loading model · 46.0/105.4 GB"): its model copied, its start under way, its model read. A cell
   *  warming up holds memory already (HOLDING), and its speed is still to come. */
  static ON_ITS_WAY = { resolving: "cwWayStarting", downloading: "cwWayCopying", starting: "cwWayStarting", loading: "cwWayLoading", warming: "cwWayLoading" };

  /** The phases of a start whose process runs already: what it holds so far is its own. Before them — its files resolved, its model copied —
   *  there is no process, and a figure its report still carries is no one's: the estimate stays. */
  static UP = ["starting", "loading"];

  /** The words key of a cell on its way in `phase`, "" for any other phase: what its window says instead of "not running". */
  static wayWords(phase) {
    return CellMemory.ON_ITS_WAY[String(phase || "")] || "";
  }

  /** Whether a cell is on its way: its model copied, its start under way, its weights read. Read from the same list its window's words come
   *  from, so a place that sorts cells into groups cannot call one arrived while another says its speed is still to come (issue #174, the
   *  owner, 2026-11-18: «в "запущенных" уже та модель что слева видна как запускающаяся» — the rack's list asked a different question,
   *  "does it hold memory", and to that a warming cell answers yes. The machine's band and the power switch wrote these five phases out
   *  again; they read this one now). */
  static onItsWay(phase) {
    return CellMemory.wayWords(phase) !== "";
  }

  /** The hook a test and the live patch find the memory-ceiling chip by, and the marks of the window's tile of it. */
  static SCOPE_HOOK = "cell-mem-limit";
  static SCOPE_TILE_HOOKS = { value: "data-live-cwscope", sub: "data-live-cwscopesub" };
  /** The word the chip and the tile of the cell's charge begin with — the icon of a thing pressed against a line. */
  static SCOPE_ICON = CaravanIcon.html("limit");
  static LABELS = { ram: "RAM", gpu: "GPU" };
  /** What the figure of the cell window's Overview tile is, in words under it: one per kind of badge. A badge of a cell on its way
   *  (`loading`) says the words of its phase instead (`words`). */
  static WORDS = { held: "cwMemHeld", expected: "cwMemExpected", none: "cwMemNone", unknown: "cwMemUnknown", idle: "cwMemIdle" };
  /** The marks the live patch finds the window's two tiles by: the figure, and the words under it. */
  static TILE_HOOKS = { ram: { value: "data-live-cwram", sub: "data-live-cwramsub" }, gpu: { value: "data-live-cwgpu", sub: "data-live-cwgpusub" } };
  /** The mark of a card's figure in the window's Memory tab; its value is the card's index. */
  static CARD_HOOK = "data-live-cwcard";

  /** The cards a cell's processes hold memory on, as its entry in the topology says: their indexes (`gpuIndexes`) and what is held on
   *  each, in MiB (`gpuMem`, the controller's sum of the compute apps by pid). A card listed with no figure holds 0 there. */
  static cards(server) {
    const s = server || {};
    const mem = s.gpuMem || {};
    return (Array.isArray(s.gpuIndexes) ? s.gpuIndexes : []).map((i) => ({ i, mib: Number(mem[String(i)] || 0) }));
  }

  /** What a cell's own processes hold now, read off its entry and its machine as the badges take it: the RSS its scout measured, the
   *  video memory summed over its cards and split by card for the tip, the cards themselves, whether the machine's cards were read
   *  at all, and why it says no memory limit where it says none. The card's builder and the live patch both read the report here, so they cannot read it two ways. */
  static measured(server, node) {
    const cards = CellMemory.cards(server);
    return {
      gpuKnown: (node?.gpus || []).length > 0,
      ramBytes: server?.ramBytes,
      scope: server?.memory || null,
      limitWhy: CellMemory.limitWhy(node),
      vramBytes: cards.reduce((sum, c) => sum + c.mib, 0) * 2 ** 20,
      split: cards.filter((c) => c.mib).map((c) => `GPU${c.i}: ${(c.mib / 1024).toFixed(1)} GiB`).join(" · "),
      cards,
    };
  }

  /** A figure the scout measured: a number of nothing less, `null` where it did not say one. One rule, read by the badges and
   *  by the cell's memory scope alike. */
  static bytes(value) {
    return typeof value !== "boolean" && value !== null && value !== "" && Number.isFinite(Number(value)) && Number(value) >= 0
      ? Number(value) : null;
  }

  /** What the cell's own memory scope says, weighed once for the whole board: the charge it holds, the ceilings it was given,
   *  and whether the charge is over the soft one. The scout carries numbers only, because this answer is read by four places —
   *  the card and the thin line of a machine, the cell's window, the row of running cells — and decided twice, it drifts.
   *  `null` where the scout says no scope: a cell that runs in none has no charge and no ceiling, and a dash there would send
   *  the operator looking for a limit that does not exist.
   *
   *  Over the soft ceiling the kernel reclaims the group's pages while it works. A cell of 42.4 GiB under a 42.3 GiB ceiling
   *  paid for that with generation from 240 to 11 tokens a second, for an evening, and nothing on the board said a word
   *  (issue #183, 2026-11-18). */
  static scopeOf(said) {
    const charge = CellMemory.bytes(said?.chargeBytes);
    if (charge === null) return null;
    const soft = CellMemory.bytes(said.highBytes);
    const hard = CellMemory.bytes(said.maxBytes);
    return {
      charge,
      soft,
      hard,
      // The soft ceiling is the one that squeezes; where a cell was given only the hard one, it is weighed against that.
      ceiling: soft !== null ? soft : hard,
      kind: soft !== null && charge > soft ? "squeezed" : "room",
      // Whose figure the soft ceiling is: true where the cell's MEMORY_CEILING_GB wrote it, false where the scout sized it at the
      // start (issue #192). An absence says the rule's too, and says it truly: a scout that names no author cannot have had a field
      // that named one, so the ceiling on its scope is the arithmetic's, which is the fact rather than a guess of one.
      named: said?.highSaid === "operator",
      crossings: CellMemory.bytes(said.highEvents),
      stalled: CellMemory.bytes(said.stallMicros),
    };
  }

  /** The verdict, but only while the charge is over the soft ceiling: null says there is no squeeze to explain. The one
   *  question every place asks before it says a word about one, so none of them asks it its own way — and none warns
   *  of a squeeze that is not there (absence drawn as a fact is the defect this project keeps meeting). */
  static squeezed(scope) {
    return scope && scope.kind === "squeezed" ? scope : null;
  }

  /** Why a running cell is slow, said where a list has room for one line: the charge and the ceiling it passed, when its own
   *  scope is what presses it. "" when nothing presses it — there is nothing to say. */
  static squeezeWords(scope) {
    const s = CellMemory.squeezed(scope);
    return s ? t("machineDoingSqueezed", { charge: CellMemory.gb(s.charge), ceiling: CellMemory.gb(s.ceiling) }) : "";
  }

  /** What a squeeze does to the build, in words. The figures of the charge say neither what happens above the ceiling nor
   *  its price; the owner, reading «44.3G of 42.3G», asked exactly that (issue #204, 2026-11-20: «кроме текущей подписи
   *  пиши там "что это значит", ну типа часть выгружается на диск что ли»). Above the soft ceiling the kernel takes back
   *  the pages a disk can hand over again — the engine's own code among them — and every step waits for them: the build
   *  slows in reading and in generation together. Neither «the build is dying» nor «the memory is over»: it is neither.
   *  Said once here, beside the figures; the four places that show a squeeze show these words and write none of their own. */
  static squeezeMeans(scope) {
    return CellMemory.squeezed(scope) ? t("cwScopeSqueezedMeans") : "";
  }

  /** The way out, in the three moves the board actually has: lift the ceiling, make the window smaller, start again with a
   *  need that covers what the engine keeps. Figures without a way out are read and put down (issue #204). */
  static squeezeFix(scope) {
    return CellMemory.squeezed(scope) ? t("cwScopeSqueezedFix") : "";
  }

  /** All the squeeze's words in one line — its figures, what they cost, and the way out — for the places with room: the
   *  board's badge and the machine's warning line. A hover, which has no room, takes `squeezeMeans` alone. */
  static squeezeLine(scope) {
    return [CellMemory.squeezeWords(scope), CellMemory.squeezeMeans(scope), CellMemory.squeezeFix(scope)].filter(Boolean).join(". ");
  }

  /** Seconds the kernel held the cell waiting on memory, as the line says it: a whole minute in minutes, less in seconds. The
   *  count is a number, not text: the language's own plural form comes from it (Counting, issue #135). */
  static stallWords(micros) {
    const seconds = Math.round(Number(micros) / 1e6);
    if (!Number.isFinite(seconds) || seconds <= 0) return "";
    if (seconds < 90) return t("cwScopeStallSeconds", { s: seconds });
    const minutes = Math.round(seconds / 60);
    if (minutes < 120) return t("cwScopeStallMinutes", { m: minutes });
    return t("cwScopeStallHours", { h: Math.round(minutes / 60) });
  }

  /** A card's figure in the window's Memory tab: what the cell's processes hold on it ("2.4 GB"), a dash where they hold none. */
  static cardFigure(mib) {
    const n = Number(mib);
    return Number.isFinite(n) && n > 0 ? `${(n / 1024).toFixed(1)} ${MachineSize.pageUnit}` : "—";
  }

  /** What a runner that sizes itself by free memory says it takes: its card, or every card of the machine (the registry's `everyCard`).
   *  The words live here once, because two readers need them: this badge's tip and the row's size line (machine-head.js). They had
   *  drifted — a cell that takes every card still read "its card's free memory" on its badge (the owner, 2026-11-04). */
  static freeWords(everyCard, devices) {
    return t(devices ? "machineSizeFreeSelected" : everyCard ? "machineSizeFreeEvery" : "machineSizeFree");
  }

  /** The size line and the badge describe the same start reserve, never a running process's RSS. */
  static reserveWords(mib) {
    return t("machineRamReserved", { gb: (mib / 1024).toFixed(1) });
  }

  /** A size in bytes as the badge says it: gigabytes with one place, "0" for nothing, "<0.1G" for what one place would round to nothing. */
  static gb(bytes) {
    if (bytes === null || bytes === undefined || bytes === "" || typeof bytes === "boolean") return "";
    const n = Number(bytes);
    if (!Number.isFinite(n) || n < 0) return "";
    if (n === 0) return "0";
    const gb = n / GIB;
    return `${gb < 0.05 ? "<0.1" : gb.toFixed(1)}${MachineSize.suffix}`;
  }

  /**
   * @param {object} f what the card knows of the cell
   *   live       a process holds memory now (running, warming up, broken)
   *   reserved   a port with no model yet: there is nothing to say
   *   cpu        the cell computes on the CPU
   *   gpuKnown   the machine's cards were read, so a cell that is on none holds zero there and not "unknown"
   *   ramBytes   the RSS of its processes, null when the scout does not say
   *   vramBytes  the video memory its processes hold, summed over the cards
   *   split      the same per card, for the tip ("GPU0: 31.0 GiB")
   *   cards      the same per card as figures, [{ i, mib }] (`cards`): the window's Memory tab says each
   *   plannedGb  the runner's own measured figure for the card, in GiB (0: none)
   *   ramReserveMiB  the start's RAM reserve, if the plan names one
   *   plannedTitle  whose that figure is, in words, where it is not a row's measured one: a Qwen4 build's, the controller's (#574)
   *   fileBytes  the model file's size, for the estimate (0: not known)
   *   takesFree  its start takes its card's free memory (a Strata Flash-Next pack): what it is expected to hold is `freeBytes` — that room less its
   *              reserve, as a machine's page lays it (CellFit "free") — null where its card or the card's room is not known, or the card
   *              lacks its floor. Its files are no measure of it: it keeps its weights in RAM, and an 87 GB pack read "≈87.2G" of
   *              video memory on a 32 GB card (2026-10-26)
   *   everyCard  the same, asked of every card of the machine (the registry's `everyCard`: Strata's DeepSeek engine). Only the words
   *              change — the figure comes in as `freeBytes`, summed by `FreeVramEvery`.
   *   heldTitle  the tip of a badge that says what is held, where the cell's own words are not the machine's: an engine's cell says it is the
   *              engine that reports it
   *   limitWhy   why its machine says no memory limit of it, as the key of the words (`limitWhy`); not known where nobody says
   *   phase      the cell's phase: one on its way (ON_ITS_WAY) and not `live` is `loading` where its process has a figure already, and where
   *              there is nothing to expect either; its estimate, where it has one, stays
   */
  constructor(f = {}) {
    this.reserved = !!f.reserved;
    const live = !!f.live;
    // Only figures a process holds now are written again by the live patch (`patch`), a start's too as it grows; an estimate is the config's,
    // drawn with the card.
    this.live = live;
    this.way = live ? "" : CellMemory.wayWords(f.phase);
    // A start whose process runs already (UP): what it holds so far is its own, and the patch writes it as it grows.
    this.up = !!this.way && CellMemory.UP.includes(String(f.phase || ""));
    this.cards = (live || this.up) && Array.isArray(f.cards) ? f.cards : [];
    // What the cell's own scope says of the machine's memory, weighed once here for every place that shows it (#183).
    this.scope = CellMemory.scopeOf(f.scope);
    this.limitWhy = f.limitWhy || "cellMemLimitUnknown";
    const number = CellMemory.bytes;
    const ram = number(f.ramBytes);
    const vram = number(f.vramBytes);
    const plan = Number(f.plannedGb) > 0 ? Number(f.plannedGb) * GIB : 0;
    const file = Number(f.fileBytes) > 0 ? Number(f.fileBytes) : 0;
    const free = number(f.freeBytes);
    const split = String(f.split || "");
    const held = String(f.heldTitle || "");
    if (live) {
      this.ram = ram === null ? { kind: "unknown", title: t("cellMemUnknownTitle") }
        : { kind: ram === 0 ? "none" : "held", bytes: ram, title: held || t("cellRamTitle") };
      this.gpu = !f.gpuKnown || vram === null ? { kind: "unknown", title: t("cellMemUnknownTitle") }
        : { kind: vram === 0 ? "none" : "held", bytes: vram, title: held || `${t("vramChipTitle")}${split ? ` — ${split}` : ""}` };
    } else {
      const reserve = number(f.ramReserveMiB);
      this.ram = f.cpu && file ? { kind: "expected", bytes: file, title: t("cellRamEstChipTitle") }
        : !f.cpu && !this.way && reserve > 0 ? { kind: "expected", bytes: reserve * 2 ** 20, title: CellMemory.reserveWords(reserve) }
          : { kind: "idle", title: t("cellMemIdleTitle") };
      this.gpu = f.cpu ? { kind: "none", bytes: 0, title: t("topologyCpuCellsHint") }
        : f.takesFree ? (free ? { kind: "expected", bytes: free, title: CellMemory.freeWords(f.everyCard, f.devices) }
          : { kind: "idle", title: CellMemory.freeWords(f.everyCard, f.devices) })
        : plan ? { kind: "expected", bytes: plan, title: f.plannedTitle || t("vramPlanChipTitle") }
          : file ? { kind: "expected", bytes: file, title: t("vramEstChipTitle") }
            : { kind: "idle", title: t("cellMemIdleTitle") };
    }
    // On its way (issue #99): what its process holds so far is said as it grows, and nothing to expect is said as a start under way — the
    // window said "the cell is not running" beside "loading model · 46.0/105.4 GB". An estimate it has stays one: nothing is measured yet.
    if (this.way) {
      const title = t("cellMemLoadingTitle");
      const loading = (part, bytes, tip = title) => (this.up && bytes > 0 ? { kind: "loading", bytes, title: tip }
        : part.kind === "idle" ? { kind: "loading", title: tip } : part);
      this.ram = loading(this.ram, ram);
      this.gpu = this.gpu.kind === "none" ? this.gpu : loading(this.gpu, f.gpuKnown ? vram : null, `${title}${split ? ` — ${split}` : ""}`);
    }
  }

  static of(facts) {
    return new CellMemory(facts);
  }

  /** The class a badge wears: solid where the cell holds something, dashed where it is expected to, plain for a zero, muted for a dash. */
  static classOf(which, kind) {
    if (kind === "held") return which === "ram" ? "mbadge-ram" : "mbadge-vram";
    // What a start holds so far is dashed as an estimate is: it is not what the cell will hold.
    if (kind === "expected" || kind === "loading") return which === "ram" ? "mbadge-ram-est" : "mbadge-vram-est";
    return kind === "none" ? "mbadge-mem-zero" : "mbadge-mem-unknown";
  }

  /** The figure of a part: "≈" before an estimate, "—" where nothing is told. The badge and the window's tile say it alike. */
  static figure(part) {
    if (part.kind === "unknown" || part.kind === "idle" || (part.kind === "loading" && !(part.bytes > 0))) return "—";
    if (part.kind === "loading") return CellMemory.gb(part.bytes);
    return `${part.kind === "expected" ? "≈" : ""}${CellMemory.gb(part.bytes)}`;
  }

  /** What a badge says: the label, then the figure. */
  static textOf(label, part) {
    return `${label} ${CellMemory.figure(part)}`;
  }

  /** The class attribute of a badge: every badge's, and its kind's. The badge is drawn with it and written again with it. */
  static classes(which, kind) {
    return `mbadge ${CellMemory.classOf(which, kind)}`;
  }

  /** The kind whose look a part wears: its own, but a start with nothing measured yet is a dash, and looks like one (issue #99). */
  static look(part) {
    return part.kind === "loading" && !(part.bytes > 0) ? "idle" : part.kind;
  }

  badge(which) {
    const part = this[which];
    return `<span class="${CellMemory.classes(which, CellMemory.look(part))}" data-t="${CellMemory.HOOKS[which]}" data-t-state="${part.kind}"`
      + ` title="${escapeHtml(part.title)}">${escapeHtml(CellMemory.textOf(CellMemory.LABELS[which], part))}</span>`;
  }

  /** Both badges, RAM first; nothing for a port with no model yet. While a process holds memory its charge against the cell's
   *  own ceiling rides with them (#183). */
  html() {
    return this.reserved ? "" : `${this.badge("ram")}${this.badge("gpu")}${this.live || this.up ? this.scopeChip() : ""}`;
  }

  /** The chip of the cell's charge against its ceiling: drawn while a process holds memory, however near the ceiling is — the
   *  approach is what the operator has to see before the slowdown, not after it — and amber, with words, while the charge has
   *  passed the soft ceiling. A cell whose scout says nothing of its scope wears a dash: not told, and not nothing. */
  scopeChip() {
    if (this.reserved) return "";
    const kind = this.scope ? this.scope.kind : "unknown";
    return `<span class="${CellMemory.scopeClasses(kind)}" data-t="${CellMemory.SCOPE_HOOK}" data-t-state="${kind}"`
      + ` title="${escapeHtml(this.scopeTitle())}">${CellMemory.SCOPE_ICON} <span>${escapeHtml(CellMemory.scopeText(this.scope))}</span></span>`;
  }

  /** The same chip where only a squeeze belongs — the window's «worth knowing» line: a cell with room under its ceiling has
   *  nothing worth knowing there. */
  squeezeChip() {
    return CellMemory.squeezed(this.scope) ? this.scopeChip() : "";
  }

  static scopeClasses(kind) {
    return `mbadge mbadge-mem-limit${kind === "squeezed" ? " mbadge-mem-squeezed" : ""}`;
  }

  /** The chip's figures: what the cell holds, over the ceiling that would squeeze it. */
  static scopeText(scope) {
    const charge = scope ? CellMemory.gb(scope.charge) || "—" : "—";
    const ceiling = scope && scope.ceiling !== null ? CellMemory.gb(scope.ceiling) : "—";
    return `${charge}/${ceiling}`;
  }

  /** Why the chip is the colour it is: the charge, both ceilings, and how far the cell was already pushed under them.
   *  A squeezed chip says the price and the way out, not the price alone — the operator who reads «46.0G over 45.0G»
   *  in a hover asks what to do next, and the hover is where he asks it (issue #204). */
  scopeTitle() {
    const s = this.scope;
    if (!s) return t(this.limitWhy);
    const said = [s.kind === "squeezed"
      // absent-ok: the hard ceiling is not said when the scout did not tell one.
      ? t("cellMemSqueezedTip", { charge: CellMemory.gb(s.charge), ceiling: CellMemory.gb(s.ceiling) })
      : t("cellMemLimitTip", {
          charge: CellMemory.gb(s.charge),
          ceiling: s.ceiling === null ? t("cellMemLimitNone") : CellMemory.gb(s.ceiling),
        })];
    if (s.kind === "squeezed") said.push(CellMemory.squeezeMeans(s), CellMemory.squeezeFix(s));
    if (s.hard !== null) said.push(t("cellMemLimitHard", { hard: CellMemory.gb(s.hard) }));
    // absent-ok: a counter the system does not keep is not said.
    // A number, not a string: the language's own figures and its plural form come from the count itself (Counting, issue #135).
    if (s.crossings !== null) said.push(t("cellMemLimitCrossings", { n: s.crossings }));
    const stalled = CellMemory.stallWords(s.stalled);
    if (stalled) said.push(t("cellMemLimitStall", { stall: stalled }));
    return said.join(" ");
  }

  /** The figure of the cell's charge: what it holds, a dash where nobody said. */
  static scopeFigure(scope) {
    return scope ? CellMemory.gb(scope.charge) || "—" : "—";
  }

  /** The cell window's tile of the same figures: the charge, and under it what it means against the ceiling. Marked for the
   *  live patch, as the Speed, GPU and RAM tiles are. */
  scopeTile(label) {
    return { id: "scope", label, value: CellMemory.scopeFigure(this.scope), sub: this.scopeWords(),
             live: CellMemory.SCOPE_TILE_HOOKS.value, liveSub: CellMemory.SCOPE_TILE_HOOKS.sub };
  }

  /** The words under that tile's figure: how near the ceiling is, that the cell is over it, that the cell stands, that its start
   *  is on its way, or why nothing is said of its scope. */
  scopeWords() {
    const s = this.scope;
    if (!s) {
      // A cell on its way has no process yet to hold a charge: its tile says the start, as its Speed and RAM tiles do (issue #99).
      if (this.way) return t(this.way);
      return t(this.live || this.up ? this.limitWhy : "cwMemIdle");
    }
    // The ceiling's author is said with its figure: the same squeeze under a number the operator wrote is their own decision,
    // and the way out of it is the field they wrote (issue #192).
    return t(s.kind === "squeezed" ? (s.named ? "cwScopeSqueezedOperator" : "cwScopeSqueezed")
      : (s.named ? "cwScopeRoomOperator" : "cwScopeRoom"), {
      ceiling: s.ceiling === null ? t("cellMemLimitNone") : CellMemory.gb(s.ceiling),
    });
  }

  /** The cell window's Overview tile of one part: the figure its badge says and, under it, what kind of figure that is — marked for
   *  the live patch. */
  tile(which, label) {
    const part = this[which];
    const hooks = CellMemory.TILE_HOOKS[which];
    return { id: which, label, value: CellMemory.figure(part), sub: this.words(which), live: hooks.value, liveSub: hooks.sub };
  }

  /** The words under a tile's figure: what kind of figure it is, or — for a cell on its way — what its start is doing. */
  words(which) {
    const kind = this[which].kind;
    return t(kind === "loading" ? this.way : CellMemory.WORDS[kind]);
  }

  /** Words written again in place, only where they changed: a tick that moves nothing writes nothing. */
  static say(el, words) {
    if (el && el.textContent !== words) el.textContent = words;
  }

  /** One badge drawn earlier, written again from this memory — its class, its state, its tip and its words — where it says otherwise. */
  write(el, which) {
    if (!el) return;
    const part = this[which];
    const cls = CellMemory.classes(which, CellMemory.look(part));
    if (el.className !== cls) el.className = cls;
    if (el.getAttribute("data-t-state") !== part.kind) el.setAttribute("data-t-state", part.kind);
    if (el.getAttribute("title") !== part.title) el.setAttribute("title", part.title);
    CellMemory.say(el, CellMemory.textOf(CellMemory.LABELS[which], part));
  }

  /** The memory-ceiling chip of a cell drawn earlier, written again from this reading: its colour, its state, its tip, its
   *  figures. A squeeze comes and goes while the card stands, so the live patch carries it as it carries the figures. */
  writeScope(el) {
    if (!el) return;
    const kind = this.scope ? this.scope.kind : "unknown";
    const cls = CellMemory.scopeClasses(kind);
    if (el.className !== cls) el.className = cls;
    if (el.getAttribute("data-t-state") !== kind) el.setAttribute("data-t-state", kind);
    const title = this.scopeTitle();
    if (el.getAttribute("title") !== title) el.setAttribute("title", title);
    CellMemory.say(el.lastElementChild, CellMemory.scopeText(this.scope));
  }

  /** What this memory says, written into a cell's line, card or window drawn earlier: its two badges and the chip of its charge
   *  against its ceiling, the window's tiles and the figure of each card it lists. Only what a process holds now is written, a
   *  cell on its way's as it grows (issue #99): a parked cell keeps the estimate it was drawn with — its phase is structure, and
   *  a start or a stop draws the card anew. */
  patch(root) {
    if (!(this.live || this.up) || this.reserved || !root?.querySelector) return;
    // A start's estimate and its dash are the card's, drawn with it from its config, which this reading does not know: only a figure its
    // process holds so far is written over them.
    for (const which of ["ram", "gpu"].filter((part) => this.live || (this[part].kind === "loading" && this[part].bytes > 0))) {
      this.write(root.querySelector(`[data-t="${CellMemory.HOOKS[which]}"]`), which);
      const hooks = CellMemory.TILE_HOOKS[which];
      CellMemory.say(root.querySelector(`[${hooks.value}]`), CellMemory.figure(this[which]));
      CellMemory.say(root.querySelector(`[${hooks.sub}]`), this.words(which));
    }
    for (const el of root.querySelectorAll?.(`[${CellMemory.CARD_HOOK}]`) || []) {
      const card = this.cards.find((c) => String(c.i) === el.getAttribute(CellMemory.CARD_HOOK));
      CellMemory.say(el, CellMemory.cardFigure(card?.mib));
    }
    // The cell's charge against its ceiling: a squeeze comes and goes while the card stands, and the board must not go on
    // saying «room» a minute after the cell passed its ceiling (#183). Its chip is drawn twice — on the cell's chips and in the
    // window's «worth knowing» line — so every copy is written, not the first one only.
    for (const el of root.querySelectorAll?.(`[data-t="${CellMemory.SCOPE_HOOK}"]`) || []) this.writeScope(el);
    CellMemory.say(root.querySelector(`[${CellMemory.SCOPE_TILE_HOOKS.value}]`), this.scopeTile("").value);
    CellMemory.say(root.querySelector(`[${CellMemory.SCOPE_TILE_HOOKS.sub}]`), this.scopeWords());
  }
}
