// What the launch path's two switches show, decided apart from their drawing (issue #87, 2026-11-14): the lock of the assembly and the power
// of the model. Nothing here touches a page — the drawing (launch-safety.js LaunchSafety) and any later look of the block read a SwitchState
// and draw it, so a redesign keeps every state as it is decided here (the owner, 2026-11-14: the block is to be redrawn last, "keeping every
// state"). It was redrawn on 2026-12-27 (issue #753), and nothing here but what only the old drawing asked changed.
//
// Before it, the switch's own word was what it would do or what it was, by turns: "Lock assembly" became "Locked" (a state), "Start"
// became "Stop" (an action); a press that was not allowed looked as one that was, with a hover that spoke of something else; a cell that
// loaded looked as one that ran; and a confirmed stop flipped the switch off, back on for some seconds while the topology still said
// "running", and off again. Now the label of each switch never changes, what is happening is the line under it, starting and stopping are told
// apart from running, a press that is not allowed says why, and a stop holds "stopping…" until the topology says the cell let go
// (remote-cells.js CellStopHold keeps the board's word until then).
import { t } from "./i18n.js";
import { CellMemory } from "./cell-memory.js";

export class SwitchState {
  /** The two switches, by kind, and the label each one keeps in every state. */
  static LABELS = { fix: "launchSafetyFix", power: "launchSafetyPower" };

  /** Each state: whether the switch is on (`on`), how it goes (`lamp`, in the words of the state line's own lamp, launch-path-state.js PathPhase:
   *  "" at rest, "on" it works, "moving" on its way, "trouble" it failed), and the words of the line under the switch, by key. One table for both
   *  switches, so a state looks the same however it is reached. "standing" is a stopped cell the board gives no start: its words are the board's
   *  reason, these only when it gives none. The words are the switch's own, not the list's: they are measured to two lines beside the switch in
   *  each of the six languages (scripts/test_js_launch_path.py PathWords), where the list's «останавливается…» or «fehlgeschlagen» would not
   *  fit a line. */
  static LOOKS = {
    // the lock
    missing: { on: false, lamp: "", words: "launchSafetyMissing" },
    lockable: { on: false, lamp: "", words: "launchLockReady" },
    locked: { on: true, lamp: "", words: "launchSafetyFixed" },
    // the power
    lockFirst: { on: false, lamp: "", words: "launchSafetyFrozenFirst" },
    place: { on: false, lamp: "", words: "launchSafetyPickPlace" },
    trust: { on: false, lamp: "", words: "launchTrustFirst" },
    admin: { on: false, lamp: "", words: "launchSafetyReadOnly" },
    room: { on: false, lamp: "", words: "launchSafetyNoRoom" },
    ready: { on: false, lamp: "", words: "launchPowerReady" },
    failed: { on: false, lamp: "trouble", words: "launchPowerFailed" },
    // the scout's watchdog brings a cell that died back (issue #162): off — nothing runs — and on its way, because a start is coming. A failed
    // one says «не запустилась» with a Start on it; this one says it is not the operator's turn yet.
    retry: { on: false, lamp: "moving", words: "launchPowerRetry" },
    starting: { on: true, lamp: "moving", words: "launchPowerStarting" },
    running: { on: true, lamp: "on", words: "launchPowerRunning" },
    broken: { on: true, lamp: "trouble", words: "launchPowerBroken" },
    stopping: { on: false, lamp: "moving", words: "launchPowerStopping" },
    standing: { on: false, lamp: "", words: "launchPowerCannot" },
    unknown: { on: false, lamp: "", words: "launchPowerUnknown" },
  };

  /**
   * @param kind "fix" or "power"
   * @param state a key of LOOKS; one it does not hold is "unknown", never a state guessed from its name
   * @param attrs what a press does (the attributes of the action the board or the builder already binds); none, the switch may not be
   *   pressed
   * @param words the line under the switch when the state's own words are not the whole of it (where a start puts the cell, how far a
   *   start has got, the board's reason)
   * @param action what a press does, in words, for the hover of a switch that may be pressed
   * @param reason why a press is not allowed, for the hover, when the line does not say it already
   * @param stops whether a press of the power stops the model; a power that may start is pressed as well, so whoever draws a press called
   *   «Stop» asks this and not whether the switch may be pressed (issue #748)
   * @param kept the engine beside the build keeps its settings (Ollama, LM Studio): no step of the page changes them (#772)
   */
  constructor(kind, state, { attrs = "", words = "", action = "", reason = "", retry = null, note = "", stops = false, kept = false } = {}) {
    const known = Object.hasOwn(SwitchState.LOOKS, state);
    const look = SwitchState.LOOKS[known ? state : "unknown"];
    this.kind = kind;
    this.state = known ? state : "unknown";
    this.label = t(SwitchState.LABELS[kind]);
    this.on = look.on;
    this.lamp = look.lamp;
    this.attrs = String(attrs || "");
    this.live = this.attrs !== "";
    this.stops = stops && this.live;
    this.kept = kept;
    this.about = String((this.live ? action : reason) || "");
    this.words = String(words || t(look.words));
    // Which start the scout's watchdog is making, while it owes the cell one (issue #162). The number is the scout's — `retryOf` reads it
    // off its note — and it goes where there is room for it: in the line of a switch that waits, in the hover (`note`) of one that is
    // loading, in the path's sentence and the card's ⚠.
    this.retryTry = Number(retry?.try) > 0 ? Number(retry.try) : null;
    this.why = [this.words, this.about, note].filter(Boolean).join("\n");
  }

  /** Whether a press starts the model. The switch may be pressed over one that is on its way or does not answer as well: there the press stops it. */
  get starts() { return this.live && ["ready", "failed"].includes(this.state); }

  /** The states of a power whose model stands: it may be started, by an administrator alone, has no room, or is given no start. */
  static STANDS = ["ready", "admin", "room", "standing"];

  /** What a build does now, in a word: the state's own, with none of what the switch's line adds — how far a start has come, where it goes, why
   *  none may be made. */
  get short() {
    return t(SwitchState.STANDS.includes(this.state) ? "launchPowerStopped" : SwitchState.LOOKS[this.state].words);
  }

  /** The line of a power that may start: "ready to start", and where the start puts the cell when that is known ("· GPU 1"). */
  static readyWords(where = "") {
    return [t("launchPowerReady"), String(where || "")].filter(Boolean).join(" · ");
  }

  /** What the scout's watchdog owes this cell: `{try}` — which start it is bringing — or null while it owes nothing: the cell came back on
   *  its own, the scout gave up on it, or the operator stopped it. The scout knows this and the board cannot (issue #162): between a death
   *  and the restart it scheduled the cell is simply `error`, and a page that reads only that offers «Запустить сервер» over a start
   *  already on its way, and leaves the operator no Stop to take the attempts away. How soon the start is stays with the scout: a countdown
   *  read from a report goes stale between two of them, and the phase says whether the start has begun.
   *
   *  The watchdog looks every 2 s, and till then the scout says of a fall only that it was (`justFell`, #787): the start is owed all the same, and
   *  `try` is null, for its number is not said yet. One place for the board, the machine's page and Routing (model-state.js). */
  static retryOf(server) {
    const start = Number(server?.crash?.retryTry) || 0;
    if (start > 0) return { try: start };
    return server?.justFell ? { try: null } : null;
  }

  /** Which start that is, "try 2"; "" while the scout has not said it. */
  static tryWords(retry) { return retry?.try ? t("launchRetryTry", { n: String(retry.try) }) : ""; }

  /** `words` of that start with its number after them, where it is said: "restarting… · try 2". */
  static withTry(words, retry) { return [words, SwitchState.tryWords(retry)].filter(Boolean).join(" · "); }

  /** The line of a cell the watchdog is between a death and its restart. */
  static retryWords(retry) { return SwitchState.withTry(t("launchPowerRetry"), retry); }

  /** The line of a start on its way: "starting…", with how far it has read its model and the time left while its scout measures them
   *  (`load`: {pct, left}, machine-build.js reads them from ModelLoad), and nothing of them while nobody does — never a "0 %". */
  static startingWords(load = null) {
    const pct = Number.isFinite(load?.pct) ? `${load.pct}%` : "";
    return [[t("launchPowerStarting"), pct].filter(Boolean).join(" "), String(load?.left || "")].filter(Boolean).join(" · ");
  }

  /** The lock of the launch being built. `whole`: an engine and a quant stand there; `fixed`: it is locked; `busy`: its start is being
   *  made, and it stays as it was asked. */
  static lockOfDraft({ whole = false, fixed = false, busy = false } = {}) {
    const press = busy ? { reason: t("launchSafetyBusy") } : null;
    if (fixed) return new SwitchState("fix", "locked", press || { attrs: "data-build-fix", action: t("launchSafetyRelease") });
    if (!whole) return new SwitchState("fix", "missing");
    return new SwitchState("fix", "lockable", press || { attrs: "data-build-fix" });
  }

  /** The lock of an inspected cell: its assembly is saved, so it is locked; a stopped one's may be released into a draft (issue #49), a
   *  working one's stays shut and says where its settings are edited, or that its engine keeps them (`kept`). `busy`: an action of its own is
   *  being made. */
  static lockOfCell({ releasable = false, busy = false, kept = false } = {}) {
    return new SwitchState("fix", "locked", releasable ? { attrs: "data-build-fix", action: t("launchSafetyRelease"), kept }
      : { reason: t(busy ? "launchSafetyBusy" : kept ? "bvShutEngine" : "launchSafetyCellFixed"), kept });
  }

  /** The power of the launch being built: it starts only locked, laid on a lane by a plan whose place holds it, by an administrator.
   *  `start`: the attributes of the plan's start; `where`: the plan's place in words; `busy`: its start is being made; `trust`: what the
   *  launch's model wants trusted first (LaunchTrust.wanted, issue #703), null for nothing; `refused`: why the controller refuses the start
   *  wherever there is room for it, in its words (issue #753), "" while it does not. */
  static powerOfDraft({ uncertainty = "", trust = null, group = null, refused = "", admin = false, fixed = false, planned = false, canStart = false, busy = false, start = "", where = "" } = {}) {
    if (busy) return new SwitchState("power", "starting", { words: SwitchState.startingWords() });
    if (!admin) return new SwitchState("power", "admin");
    if (!fixed) return new SwitchState("power", "lockFirst");
    if (!planned) return new SwitchState("power", "place");
    if (trust) return new SwitchState("power", "trust");
    if (group) return new SwitchState("power", "unknown", { attrs: group.off || group.retry ? start : "", words: group.label, action: group.label });
    if (refused) return SwitchState.shutBy(refused);
    if (uncertainty) return new SwitchState("power", "unknown", { attrs: canStart ? start : "", words: uncertainty, action: canStart ? t("start") : "" });
    if (!canStart) return new SwitchState("power", "room");
    return new SwitchState("power", "ready", { attrs: start, words: SwitchState.readyWords(where), action: t("start") });
  }

  /** A power whose start would be refused (issue #753): `why` in words, "" where there is no room for it. `failed`: its last start failed, and it stays a failure. */
  static shutBy(why, failed = false) {
    return why || failed ? new SwitchState("power", failed ? "failed" : "standing", { words: why || t(SwitchState.LOOKS.room.words) }) : new SwitchState("power", "room");
  }

  /**
   * The power of an inspected cell, by what the topology says of it and what the board and the plan give. It is an administrator's to press, as the power of
   * the launch being built (issue #753): a viewer reads what the cell does, and «administrator only» where an administrator would be given a start.
   * @param admin whether an administrator looks; not said, a viewer does
   * @param phase the cell's phase as the topology says it
   * @param stopping a stop of it was asked and the topology does not say yet that it let go (the board's word, held by CellStopHold)
   * @param starting a start of it was asked and the topology does not say it yet (the board's word)
   * @param busy the plan's start of it is being made
   * @param planned a plan lays it; @param canStart the plan's place holds it; @param planStart the attributes of the plan's start
   * @param stop / @param launch the board's own Stop and Start of it, "" where the board gives none, and their words (stopWhy, playWhy)
   * @param where where a start puts it, in words
   * @param load how far its start has read its model ({pct, left}), null while nobody measures it
   * @param retry what the scout's watchdog owes the cell (SwitchState.retryOf), null while it owes nothing
   * @param lacks why the library cannot give it its model (issue #149: machine-models.js MachineModels.lack, in its words), "" while it can:
   *   then no start is offered — the board's, a plan's or a retry of a failed one — and the line says why
   * @param code why the engine will not load its model until the assembly trusts its own code (issue #167: ModelCode.ofConfig, in its
   *   words), "" while it will: the same no start offered and the same line saying why, the model's lack of a file having the first word
   * @param shut why the start would be refused, by the controller's answer on the plan or, while the step «Place» is open, on the cell as it stands
   *   (issue #753: place-now.js `shut`): "" for want of room, else in words; null while nobody says that it would
   */
  static powerOfCell({ phase = "", stopping = false, starting = false, busy = false, planned = false, canStart = false, planStart = "",
                       stop = "", launch = "", stopWhy = "", playWhy = "", where = "", load = null, lacks = "", code = "", line = "", shut = null, retry = null, admin = false } = {}) {
    // A press that is there and not the viewer's says whose it is, in the hover; one nobody is given says nothing of the role.
    const press = (attrs, action, stops = false) => (admin ? { attrs, action, stops } : { reason: attrs && t("launchSafetyReadOnly") });
    const stopIt = press(stop, stopWhy || t("stop"), true);
    const start = (attrs, action) => new SwitchState("power", admin ? "ready" : "admin", admin ? { attrs, action, words: SwitchState.readyWords(where) } : {});
    if (stopping || phase === "stopping") return new SwitchState("power", "stopping");
    if (phase === "running") return new SwitchState("power", "running", stopIt);
    if (phase === "broken") return new SwitchState("power", "broken", stopIt);
    if (starting || busy || CellMemory.onItsWay(phase)) {
      // The attempt the watchdog brought is a start like any other — its look and its figures are the start's — and the number of it rides
      // the hover, where there is room for it beside the load's figures (issue #162).
      return new SwitchState("power", "starting", { ...stopIt, retry, words: SwitchState.startingWords(load), note: SwitchState.tryWords(retry) });
    }
    // A cell the watchdog has scheduled and not started yet: an error to everything else, and a start on its way to this module. Stop is
    // the press that is true here — it is the one that takes the attempts away (issue #162, the owner: «остановить повторные попытки тем
    // же Стопом»). No start is offered over the one that is coming, whatever the library or a plan would say of it.
    if (retry && phase === "error")
      return new SwitchState("power", "retry", { ...stopIt, retry, words: SwitchState.retryWords(retry) });
    // A start that failed stays a failure; neither it nor a stopped one is offered a start the library cannot feed, nor one the
    // engine will not load until the assembly trusts the model's own code (issue #167: it came back as the controller's refusal in English).
    const withheld = lacks || code || line;
    if (withheld) return new SwitchState("power", phase === "error" ? "failed" : "standing", { words: withheld });
    if (planned && canStart) return start(planStart, t("start"));
    if (planned || (shut !== null && ["stopped", "reserved", "error"].includes(phase))) return SwitchState.shutBy(shut || "", !planned && phase === "error");
    if (phase === "error") return new SwitchState("power", "failed", press(launch, playWhy || t("start")));
    if (phase === "stopped" && launch) return start(launch, playWhy || t("start"));
    if (phase === "stopped" || phase === "reserved") return new SwitchState("power", "standing", { words: playWhy });
    // A phase nobody named: its Stop where the board gives one — the one press that cannot do harm — and the words that it is not known.
    return new SwitchState("power", "unknown", stopIt);
  }
}
