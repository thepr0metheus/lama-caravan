// What the launch path of the machine page says beside its two switches (issue #104, the owner's form 2 «Путь сбоку» of 2026-11-14):
// the state line at the top of the path, the list of what a start still waits for, and the estimate of where a placed assembly lies.
// Decided here, apart from their drawing, as the switches are (launch-switch-state.js SwitchState): nothing in this module touches a page,
// so the path (launch-path.js) and its stage (launch-stage.js) draw what is decided here and decide nothing again.
//
// The facts are the builder's (machine-build.js `MachineBuild.draftFacts`), read once a drawing and handed to SwitchState too: the lock,
// the power, the state line and the list cannot tell four stories about one assembly. That the list is all ticked exactly when the power
// switch is ready to start is pinned against one table of cases (scripts/test_js_launch_path.py). A saved assembly's state line (issue #104,
// stage 2) is read off its power switch itself (`PathPhase.ofCell`), so the line and the switch are one decision there too.
import { MachineSize } from "./machine-size.js";
import { t } from "./i18n.js";

/** The state line: a lamp, a word, and an optional explanation. */
export class PathPhase {
  /** Each phase: its lamp — "" grey, "on" green, "moving" amber and blinking, "trouble" red, the switches' own vocabulary — and its word. */
  static LOOKS = {
    none: { lamp: "", word: "pathPhaseNone" },
    absent: { lamp: "", word: "pathPhaseAbsent" },
    building: { lamp: "", word: "pathPhaseBuilding" },
    assembled: { lamp: "", word: "pathPhaseAssembled" },
    locked: { lamp: "", word: "pathPhaseLocked" },
    ready: { lamp: "", word: "pathPhaseReady" },
    nofit: { lamp: "trouble", word: "pathPhaseNoFit" },
    starting: { lamp: "moving", word: "pathPhaseStarting" },
    // a saved assembly's own (`ofCell`)
    running: { lamp: "on", word: "pathPhaseRunning" },
    stopping: { lamp: "moving", word: "pathPhaseStopping" },
    stopped: { lamp: "", word: "pathPhaseStopped" },
    error: { lamp: "trouble", word: "pathPhaseError" },
    // the scout's watchdog brings a crashed assembly back (issue #162): not the operator's turn, and not over
    retry: { lamp: "moving", word: "pathPhaseRetry" },
    broken: { lamp: "trouble", word: "pathPhaseBroken" },
    unknown: { lamp: "", word: "pathPhaseUnknown" },
  };

  /** The power switch's state of a saved assembly (SwitchState.powerOfCell) → the phase its path says: the line and the switch are one
   *  decision, so they never tell two stories. A stopped assembly that may start, by whoever looks or by an administrator alone, reads stopped and
   *  not ready: ready is for a plan that lays it somewhere (`ofCell`). */
  static CELL = { running: "running", broken: "broken", starting: "starting", stopping: "stopping", ready: "ready", room: "nofit", failed: "error",
                  retry: "retry", standing: "stopped", admin: "ready", unknown: "unknown" };

  /** The three steps of a build, in order, and what each asks for in the state line. */
  static STEPS = { engine: "pathSayEngine", quant: "pathSayQuant", params: "pathSayParams" };

  /** The switch the line asks the operator to turn, by phase (issue #133: on «Ready» the «Power» switch stood below the path's room, and only
   *  one who thought of scrolling the path found it): the lock once the assembly is assembled, the power once a plan lays it where it fits —
   *  a saved assembly's too. The path marks it (launch-path.js `data-build-waits`) and brings it into sight in its room as it does the step
   *  still to choose (machine-build.js `reveal`). A phase that asks for no switch names none. */
  static WAITS = { assembled: "fix", ready: "power" };

  /** @param state a key of LOOKS; one it does not hold is no phase anybody named, and is said as building nothing ("none")
   *  @param says the sentence under the word, already in words */
  constructor(state, says = "") {
    const known = Object.hasOwn(PathPhase.LOOKS, state);
    this.state = known ? state : "none";
    const look = PathPhase.LOOKS[this.state];
    this.lamp = look.lamp;
    this.word = t(look.word);
    this.says = String(says || "");
    this.waits = PathPhase.WAITS[this.state] || "";
  }

  /** The step a build stands at: the first of the engine and the quant still missing, else the settings. An engine that stands there but
   *  makes no launch (its engine refused for the model, or gone from the registry) is the engine's step again. */
  static stepOf({ whole = false, picked = {} } = {}) {
    if (!picked.engine || (picked.quant && !whole)) return "engine";
    return picked.quant ? "params" : "quant";
  }

  // A complete but unweighed layout can still start. A calculation in flight cannot.
  static forecast(plan) {
    const waiting = plan && (plan.checking || (!plan.forecast && !plan.unsupported));
    const unknown = plan && (plan.unsupported || plan.trainPlace?.()?.verdict === "unknown");
    return { waiting, uncertainty: waiting ? t("trainUnconfirmed") : unknown ? t("machineSizeUnknown") : "" };
  }

  /** The state line of the assembly being built.
   *  @param absent the assembly the page's link names and its machine does not have, {cell, host} in the page's words (issue #652): said while
   *  no model is picked
   *  @param model a model is picked; @param whole an engine and a quant stand there and make a launch; @param picked what stands in each step
   *  @param fixed it is locked; @param planned a plan lays it on the machine; @param canStart the plan's place holds it
   *  @param admin the operator may start models; @param busy its start is being made
   *  @param trust what its model wants trusted first (LaunchTrust.wanted, issue #703): the line says the switch's few words, the warning
   *  with its press stands in the stage; @param refused why the controller refuses the start wherever there is room, in its words (issue #753); @param where where the plan lays it, in the map's words; @param estimate what it takes there, in
   *  words (PlaceEstimate) */
  static ofDraft({ absent = null, uncertainty = "", trust = null, group = null, refused = "", model = false, whole = false, picked = {}, fixed = false, planned = false, canStart = false, admin = false, busy = false,
                   where = "", estimate = "" } = {}) {
    if (!model) return absent ? new PathPhase("absent", t("pathSayAbsent", absent)) : new PathPhase("none");
    if (busy) return new PathPhase("starting", t("pathSayStarting"));
    if (!fixed) {
      const step = PathPhase.stepOf({ whole, picked });
      if (!whole || !picked.params) {
        const n = String(Object.keys(PathPhase.STEPS).indexOf(step) + 1);
        return new PathPhase("building", t("pathSayStep", { n, what: t(PathPhase.STEPS[step]) }));
      }
      return new PathPhase("assembled", t("pathSayAssembled"));
    }
    // a viewer is offered no press that lays it (issue #753), and reads of the drag alone
    if (!planned) return new PathPhase("locked", t(admin ? "pathSayLocked" : "pathSayLockedDrag"));
    if (trust) return new PathPhase("locked", t("launchTrustFirst"));
    if (group) return new PathPhase("locked", group.words);
    if (refused) return new PathPhase("locked", refused);
    if (uncertainty) return new PathPhase("unknown", uncertainty);
    if (!canStart) return new PathPhase("nofit", t("pathSayNoFit", { where }));
    if (!admin) return new PathPhase("ready", t("pathSayViewer"));
    return new PathPhase("ready", [t("pathSayReady", { where }), estimate].filter(Boolean).join(" · "));
  }

  /** The state line of a saved assembly, read off its power switch (`CELL`): running, on its way in or out, failed, not answering, stopped,
   *  or laid somewhere by a plan. A stopped one says since when, first (issue #158), then how it is started, or that only an administrator can
   *  start it (issue #753); one the board gives no start, and one whose start would be refused where it stands (#753), says why, the switch's own words;
   *  a failed one says nothing under its word (#737).
   *  @param power its power switch (SwitchState.powerOfCell); @param planned a plan lays it; @param reason the board's words of its failure
   *  @param where where the plan lays it, in the map's words; @param since since when a stopped one stands, in words (machine-head.js
   *  MachineMap.lastStopOf, LastStop.since) — "" for none said
   *  @param check what a check of the nominations does with it (CheckRun.words, issue #778) — "" for none: a person sees whose run it is */
  static ofCell({ power = null, planned = false, reason = "", where = "", since = "", check = "" } = {}) {
    const kind = ["ready", "admin", "room"].includes(power?.state) && !planned ? "stopped" : PathPhase.CELL[power?.state] || "unknown";
    const starts = power?.state === "admin" ? t("pathSayViewer") : planned ? t("pathSayReady", { where }) : t("pathSayStopped", { power: t("launchSafetyPower") });
    const says = {
      running: () => check,
      // Issue #162: while the watchdog's own attempt is being made, the line names it — the count of attempts is the fact the owner
      // asked to see, and the switch's line has no room for it beside the load's figures.
      starting: () => [check || t("pathSayStarting"), power?.retryTry ? t("launchRetryTry", { n: String(power.retryTry) }) : ""].filter(Boolean).join(" · "),
      stopping: () => t("pathSayStopping"),
      ready: () => starts,
      nofit: () => t("pathSayNoFit", { where }),
      stopped: () => [String(since || "").trim(), ["standing", "room"].includes(power.state) ? power.words : starts].filter(Boolean).join(" · "),
      // The owner asked for nothing under «Failed» (#737): the reason is in the log and on the board's card.
      error: () => "",
      // Issue #162: the scout brings it back by itself, and the line says which start that is — the operator's own was the first.
      retry: () => [t("pathSayRetry"), power.retryTry ? t("launchRetryTry", { n: String(power.retryTry) }) : ""].filter(Boolean).join(" · "),
      broken: () => String(reason || "").trim() || t("pathSayBroken"),
      unknown: () => t("pathSayUnknown"),
    }[kind];
    return new PathPhase(kind, says());
  }
}

/** What a start of the assembly being built still waits for, a line a condition, with the reason of each one not met (the mockup's
 *  «Not started yet»): the conditions of SwitchState.powerOfDraft, said one by one where the switch says only the first one missing. */
export class PowerChecks {
  /** The conditions, in the order they are met, and the words of each. */
  static ROWS = [
    { id: "parts", words: "pathCheckParts", why: "pathCheckPartsWhy" },
    { id: "locked", words: "pathCheckLocked", why: "pathCheckLockedWhy" },
    { id: "place", words: "pathCheckPlace", why: "pathCheckPlaceWhy" },
    { id: "fits", words: "pathCheckFits", why: "pathCheckFitsWhy" },
    { id: "admin", words: "pathCheckAdmin", why: "pathCheckAdminWhy" },
  ];

  /** @param rows [{id, ok, words, why}] — `why` is "" for a row that is met */
  constructor(rows) {
    this.rows = rows;
    this.ready = rows.every((row) => row.ok);
  }

  /** The list for the assembly being built, from the facts the switches are drawn from (PathPhase.ofDraft has the same). The fit is not
   *  known before a place is chosen: then it says so, never "it fits". What stands beside the list and not in it — the model's code to be
   *  trusted, the kept copy's group — keeps it from being ready. */
  static ofDraft({ uncertainty = "", trust = null, group = null, refused = "", whole = false, fixed = false, planned = false, canStart = false, admin = false, where = "" } = {}) {
    const ok = { parts: whole, locked: fixed, place: planned, fits: planned && canStart && !uncertainty, admin };
    const fix = t("launchSafetyFix");
    const why = {
      parts: t("pathCheckPartsWhy"), locked: t("pathCheckLockedWhy", { fix }), place: t("pathCheckPlaceWhy"),
      fits: refused || uncertainty || (planned ? t("pathCheckFitsNo", { where }) : t("pathCheckFitsWhy")), admin: t("pathCheckAdminWhy"),
    };
    const checks = new PowerChecks(PowerChecks.ROWS.map((row) => ({ id: row.id, ok: ok[row.id], words: t(row.words), why: ok[row.id] ? "" : why[row.id] })));
    if (trust || group) checks.ready = false;
    return checks;
  }
}

/** What a placed assembly takes where its place lays it, in words (issue #100: the plan said ≈31 GB on the card where the cell held 31
 *  on the card and 41 in RAM): what lies on the cards, then what lies in RAM, and a share of RAM nobody weighs before it runs said as such —
 *  never left out, never a zero. A share its launcher takes by a rule says the rule, and a start the launcher would refuse for want of RAM
 *  says what is free and what it needs (issue #144). A place that knows no size says that, not a figure. */
export class PlaceEstimate {
  /** @param place where the map lays it (machine-head.js CellFit place: {verdict, cards: [{index, gb}], ramGb, needGb}, with `ramRule`,
   *  `ramShort` or `ramUnknown` where its launcher's rule laid its RAM, CellFit.withRam, and `share` where its figure is the engine's share
   *  of its cards, AsksFit `shared`), null before it is locked; @param unweighed it keeps a share of its weights in RAM that nothing here
   *  weighs (MachineMap.ramUnweighed);
   *  @param gb a figure in GB as the map writes it (MachineMap.gb) */
  constructor(place, { unweighed = false, gb = MachineSize.tenth } = {}) {
    this.place = place || null;
    this.unweighed = !!unweighed;
    this.gb = gb;
  }

  /** "known" — figures; "unknown" — a place that knows no size; "none" — no place asked yet. */
  get state() {
    if (!this.place) return "none";
    return ["unknown", "unsized"].includes(this.place.verdict) ? "unknown" : "known";
  }

  /** What a figure that is the engine's share of its cards is (issue #147: a 1.1 GB model read «needs ≈21.6 GB», vLLM's 90% of a 24 GB card,
   *  and «does not fit» on either card): the share, whatever the model weighs, and what the model itself weighs, or that nobody knows. */
  static REASONS = { room: "pathEstimateShareRoom", over: "pathEstimateShareOver", ram: "machineFitNone" };

  shareWords(share, gb) {
    const model = share.weightsGb ? t("pathEstimateModelWeighs", { gb: this.gb(share.weightsGb) }) : t("pathEstimateModelUnweighed");
    const field = share.field;
    const figures = { pct: String(share.pct), model, field: field ? ` (${field})` : "" };
    if (!share.short) return t("pathEstimateShare", figures);
    const reason = t(PlaceEstimate.REASONS[share.short] || "machineFitNone");
    const advice = { room: "pathEstimateShareLower", over: "pathEstimateShareRaise" }[share.short];
    return [t("pathEstimateShareNone", { gb: this.gb(gb), ...figures }), reason + (field && advice ? t(advice, { field }) : "")].join(" · ");
  }

  /** The words; "" before a place is asked. */
  words(forecast = "") {
    return [this.placement(!!forecast), forecast].filter(Boolean).join(" · ");
  }

  placement(weighed) {
    const place = this.place;
    if (!place) return "";
    if (place.verdict === "unknown") return t("machineSizeUnknown");
    if (place.verdict === "unsized") return t("machineFitUnsized", { index: String(place.cards?.[0]?.index ?? "") });
    if (place.verdict === "none" && place.share) return this.shareWords(place.share, Number(place.needGb) || 0);
    // Its launcher would refuse for want of RAM (issue #144): what was free, and what it needs — not a figure of the cards.
    if (place.verdict === "none" && place.ramShort) return t("pathEstimateRamShort", { free: this.gb(place.ramShort.freeGb), need: this.gb(place.ramShort.needGb) });
    if (place.verdict === "none") return Number(place.needGb) > 0 ? t("pathEstimateNeeds", { gb: this.gb(Number(place.needGb)) }) : t("machineFitNone");
    const cards = (place.cards || []).filter((card) => Number(card.gb) > 0);
    const onCards = cards.reduce((sum, card) => sum + Number(card.gb), 0);
    const figures = [
      cards.length === 1 ? t("pathEstimateCard", { gb: this.gb(onCards), index: String(cards[0].index) }) : "",
      cards.length > 1 ? t("pathEstimateCards", { gb: this.gb(onCards) }) : "",
      Number(place.ramGb) > 0 ? t("pathEstimateRam", { gb: this.gb(Number(place.ramGb)) }) : "",
    ].filter(Boolean).join(" + ");
    const share = figures && place.share ? this.shareWords(place.share, onCards) : "";
    // A share of RAM laid by its launcher's rule says the rule — the start decides what it takes; one nobody can weigh says that.
    const rule = place.ramRule ? t("machineRamTakesFree", { gb: this.gb(place.ramRule.reserveGb) }) : "";
    const unknown = !weighed && (this.unweighed || place.ramUnknown) ? t("machineNoteRamUnknown") : "";
    return [figures, share, rule, unknown].filter(Boolean).join(" · ") || t("machineSizeUnknown");
  }
}
