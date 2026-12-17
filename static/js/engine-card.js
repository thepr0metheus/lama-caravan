import { CaravanIcon } from "./caravan-icons.js";
// The card of the engine chosen in /engines' list (issue #227, variant А «Список и карточка», the owner's choice of 2026-11-21): the
// frame every object of the caravan wears (ui-parts.js Frame) — the passport (the engine's icon, its name, what it does in the jobs'
// words, its notes), the band (where it stands on the fleet, by the one rule the list counts by: EngineStanding) and four tabs:
// «Machines and versions» (variant В «Таблица и полоса NAS», the owner's choice of 2026-11-28, issue #298) — the comments pinned on the
// engine first, in a place that stands empty while none is, then `versionsHtml`: a row of «Machine · Version · State» for EVERY machine the
// controller asked (EngineInstalled.fleet), so a machine that holds no package says so instead of going missing and a scout that keeps
// silent about its installs is named, which is another absence — and, since #306, a row for every version a machine holds, the one its
// assemblies start on marked, with the IDs that take it («Taken by: E5 · experts», #649) and an admin's «Delete version», and on the
// machine «Update…» (engine-version-acts.js, the update window engine-update.js), and since #307 the guide of how both work, under «How it works»
// (engine-update-guide.js), and since #223 the version's trial on that machine — how its last one went,
// or that it has none, with an admin's «Run the trial» (engine-trial-view.js); under the table what the package offers beside its version, the copy on
// the NAS (#225, engine-copy-view.js) in its own strip, and under it the machines' block, drawn for this engine with its levers and acts
// (machine-engines.js). «Parameters»
// (variant А «Пустота по центру») — how many parameters it carries, or, when it carries none, that emptiness named in a framed place of
// its own with the way to /params in it; «Comments · N» — the engine's feed (engine-comments.js, the shared view of issue #226), its
// count only once the feed is read; «Description» (variant А) — the passport: licence, who added it and when, the link with its tag and
// commit, each licence agreed to, how the engine came to the caravan (#224) — the word of a row never inside its value; then the editor
// of its name and notes (EngineCatalogPage.editor); then `dangerHtml`: the way out of the caravan, the last thing on the tab.
//
// The band's one main button is what the engine's state asks for (#224): an engine of the catalog not added is added — its licence agreed
// to —, an added one whose package says a source is installed on a machine; both open «＋ Add by link» at that step (engine-add.js). The
// copy on the NAS is kept or not, with its pieces and the last check of their hashes, and an admin's save, check and delete; an added
// engine leaves the caravan from the danger zone of its description. «Update…» stands only where the package offers a version to install
// (EngineCard.updates), and a frozen package says its reason instead: a button that does nothing is an absence drawn as a function.
//
// The states of an engine (the second round of mockups of #227, the owner's choice of 2026-11-30) are EngineState's, the one rule the
// list's note reads too: the band says the most pressing — a version installing (its live log under its row, engine-install-log.js), a
// version whose trial failed (its box under its row: where it stopped, the scout's words, what it means for assemblies, its last lines),
// a version past the pin («Update…» in the band and a line of it at each machine that lacks it), a frozen package (its reason at the top
// of the tab, «no update» where «Update…» stands for others), a machine on a version of its own.
import { EngineGroups } from "./engine-groups.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { EngineInstaller } from "./engine-installer.js";
import { EngineMark } from "./engine-mark.js";
import { EngineNote } from "./engine-note.js";
import { EngineState } from "./engine-state.js";
import { EngineTrialView } from "./engine-trial-view.js";
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { Badge, Band, Button, Frame, Tabs } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";
export class EngineCard {
  /** The tabs, in their order. */
  static TABS = ["machines", "params", "comments", "about"];
  static TAB_WORDS = { machines: "enginesTabMachines", params: "enginesTabParams", comments: "enginesTabComments", about: "enginesTabAbout" };
  /** How a version's install stands, in words, by the scout's word for it (InstalledEngines::STATES). */
  static INSTALL_WORDS = { installed: "enginesInstallInstalled", installing: "enginesInstallInstalling", failed: "enginesInstallFailed",
                           interrupted: "enginesInstallInterrupted", unreadable: "enginesInstallUnreadable" };
  /** How the engine came to the caravan, in words, by what the controller says (`EngineAdds::FROM`). `before` stands here empty on
   *  purpose (issue #298): the passport already says it in the «added by» row, and a second row saying the same is a fact with two homes. */
  static SOURCE_WORDS = { catalog: "enginesSourceCatalog", link: "enginesSourceLink", before: "" };
  /** The hook of each act on the versions (#306), by the act a press names (`data-engines-version-act`). */
  static VERSION_HOOKS = { delete: "engines-version-delete", update: "engines-version-update", trial: "engines-version-trial-run" };

  /** `catalog`: the owner of the selection and the editor (EngineCatalogPage); `standing`: an engine's id → where it stands on the fleet
   *  (EngineStanding); `machines`: an engine's id → the machines' drawing of it (MachineEngines.show); `failure`: the words the machines'
   *  reading failed with; `comments`: the engines' feeds (EngineComments: `count(id)`, `feedHtml(id)`, `pinnedHtml(id)`); `anywhere`: an
   *  engine's id → whether it stands on any machine, null while that is not read (EngineStanding.anywhere); `installs`: an engine's id →
   *  `{n, m}`, the machines that report a version of its package installed and the machines asked, null while they are not read;
   *  `assemblies`: an engine's id → how many assemblies of it the machines keep; `held`: (engine, hostId) → the assemblies of it on that
   *  machine by their names, `{read, names}` — `read` "read", or why they are not known (EngineStanding.standingOn, #481); `fleet`: an
   *  engine's id → every machine the controller asked, each with what it says of its package (EngineInstalled.fleet); `fleetState` /
   *  `fleetWords`: how far that reading got, and the words it failed with; `copy`: an engine's row → the block of its copy on the NAS (EngineCopyView.html); `versionActs`: the acts
   *  on the versions (EngineVersionActs: `busy()` while a write is on its way, `refusal(id)` the words the last one on engine `id` was
   *  refused in, `trialOn(hostId)` the trial this page follows on a machine, #223); `need`: the version of the scout a thing takes, as
   *  the controller says it (`trials`: a version's trial); `updateGuide`: the guide of an update (EngineUpdateGuide: `open()` whether its
   *  block stands, `html()` the block; #307) — the tab of machines and versions asks with it, and a card given none has nothing to ask;
   *  `ids`: the engine IDs (EngineIds: `known` once read, `takers(engine, version)`), who takes a version — a card given none says nobody
   *  does only where the list is read, never where it is not; `installLog`: the installs the page follows (InstallLog: `rowHtml(engine, machine, version, cols)`, #227), none for a card given
   *  none; `journal`: the journal of an agent's installs under the table (EngineJournalView: `html(row)`, an administrator's, #330), none for a card
   *  given none; `now`: the moment, ms (a test's own). */
  constructor({ catalog, standing = () => null, machines = () => "", failure = () => "", comments, anywhere = () => null,
                installs = () => null, assemblies = () => 0, fleet = () => [], fleetState = () => "asking", fleetWords = () => "",
                copy = () => "", versionActs = { busy: () => false, refusal: () => "", trialOn: () => null }, need = () => null,
                held = () => ({ read: "asking", names: [] }),
                updateGuide = null, installLog = null, journal = { html: () => "" }, ids = { known: false, takers: () => [] },
                now = () => Date.now() } = {}) {
    if (!comments) throw new Error("EngineCard: needs the engines' comments");
    Object.assign(this, { catalog, standing, machines, failure, comments, anywhere, installs, assemblies, fleet, fleetState, fleetWords, copy,
                          held, versionActs, need, updateGuide, installLog, journal, ids, now });
    this.tab = "machines";
  }

  /** The versions of the engine's package (issue #298, variant В «Таблица и полоса NAS»; issue #306): a machine's rows for EVERY machine
   *  the controller asked, so a machine that was asked and holds no package says «no package» instead of going missing — which is what
   *  made a reader count the fleet's machines by what the list showed, and read a silent machine as a machine that was never asked. A
   *  machine that holds versions has a row for each, the one its assemblies start on marked, with an admin's acts on the row and on the
   *  machine (`machineVersionsHtml`). While the reading goes or failed, its own words stand instead of the table: an empty table would be
   *  read as «nowhere installed». Under the table, what the package offers beside its version (`offerHtml`). */
  versionsHtml(row) {
    const state = this.fleetState();
    const note = (words, stateWord) => `<p class="engines-card-hint" data-t="engines-card-versions" data-t-state="${stateWord}">${escapeHtml(words)}</p>`;
    // An engine of no package — the user's own (Ollama, LM Studio), a typed command — has no version of one on any machine: a table that
    // said «no package» on every machine stood under a band that said where it stands, and read as a contradiction (#499).
    if (!EngineCard.packaged(row)) return note(t("enginesVerNoPackage"), "no-package");
    if (state === "asking") return note(t("enginesMachinesReading"), "reading");
    if (state === "failed") return note(this.fleetWords() || t("enginesMachinesUnread"), "failed");
    const machines = this.fleet(row.id) || [];
    if (!machines.length) return note(t("headerMachinesNone"), "none");
    const admin = this.catalog.admin();
    const head = [t("enginesVerMachine"), t("enginesVerVersion"), t("enginesVerState"), t("enginesVerTrial"), ...(admin ? [t("enginesVerActs")] : [])]
      .map((word) => `<th scope="col">${escapeHtml(word)}</th>`).join("");
    const refusal = this.versionActs.refusal(row.id);
    const said = refusal ? `<p class="engines-card-hint is-refused" role="alert" data-t="engines-version-refusal">${escapeHtml(refusal)}</p>` : "";
    return `${said}<table class="engines-versions" data-t="engines-card-versions" data-t-state="read">`
      + `<caption class="engines-versions-title">${escapeHtml(t("enginesVersionsTitle"))}</caption>`
      + `<thead><tr>${head}</tr></thead>${machines.map((one) => this.machineVersionsHtml(row, one, admin)).join("")}</table>`
      + this.idsHintHtml() + this.offerHtml(row) + this.journal.html(row);
  }

  /** One machine's rows of that table, in a body of their own: a row per version it holds, or one row that says it holds none or that its
   *  scout says nothing of its packages; under them the machine's foot — what its assemblies start on when that is not one of the rows
   *  (a chosen version it lost, the package's version it lacks), and an admin's «Update…» and «Follow the package's version». */
  machineVersionsHtml(row, one, admin) {
    const host = escapeHtml(String(one.hostId));
    const rows = one.versions.length ? one.versions.map((version) => this.versionRowHtml(row, one, version, admin))
      : [this.versionRowHtml(row, one, null, admin)];
    return `<tbody data-t="engines-version-machine" data-t-id="${host}">${rows.join("")}${this.machineFootHtml(row, one, admin)}</tbody>`;
  }

  /** One version of a machine (`version` null: the machine holds none, or says nothing): the machine's name, the version in mono (an em
   *  dash where there is none — a said nothing, not a blank) with its mark when assemblies start on it, how its install stands in words —
   *  a failed one with its error —, and an admin's acts: «Use» on a version installed and not in use, «Delete version» where `removal`
   *  offers it. */
  versionRowHtml(row, one, version, admin) {
    const state = !one.said ? "silent" : !version ? "absent" : version.state || "unreadable";
    const words = !one.said ? t("enginesVerSilent") : !version ? t("enginesVerAbsent")
      : EngineCard.INSTALL_WORDS[version.state] ? t(EngineCard.INSTALL_WORDS[version.state]) : t("enginesInstallUnreadable");
    const error = version?.error && version.state !== "installed"
      ? `<span class="engines-version-error" data-t="engines-version-error">${escapeHtml(version.error)}</span>` : "";
    const inUse = EngineCard.inUse(one, version);
    const mark = inUse ? ` ${new Badge({ tone: "good", text: t(one.use.state === "chosen" ? "enginesVerInUseChosen" : "enginesVerInUsePin"),
      attrs: `data-t="engines-version-in-use" data-t-state="${escapeHtml(one.use.state)}"` }).html()}` : "";
    const followed = this.versionActs.trialOn?.(one.hostId) || null;
    const tried = version && version.state === "installed" ? EngineTrialView.of(one, row.id, version.version, followed) : null;
    // A failed trial is told in its own box under the row (#227): the row keeps its badge and its day, the box the rest and the acts.
    const boxed = tried?.state === "failed";
    const trial = tried ? EngineTrialView.cellHtml(one, row.id, version.version, followed, this.need("trials"), { brief: boxed }) : "—";
    // Who installed this version through the controller (#330): a line under the version where the controller names an author, none where it does not.
    const by = version ? EngineInstaller.html(EngineInstaller.read(one.installers, row.id, version.version)) : "";
    const takes = version?.state === "installed" ? this.takesHtml(row, one, version) : "";
    const acts = admin ? `<td class="engines-version-acts">${version ? this.versionActsHtml(row, one, version, inUse, { boxed }) : ""}</td>` : "";
    const since = version?.state === "installing" ? EngineState.started(one, row.id, version.version) : null;
    const when = since !== null ? ` · ${t("enginesInstallSince", { time: Dating.of(lang).time(since) })}` : "";
    const cols = admin ? 5 : 4;
    const box = boxed ? `<tr class="engines-version-sub" data-t="engines-version-trial-row" data-t-id="${escapeHtml(`${one.hostId}:${version.version}`)}">`
      + `<td colspan="${cols}">${EngineTrialView.boxHtml(one, row.id, version.version, tried.record, admin ? this.trialActsHtml(row, one, version) : "")}</td></tr>` : "";
    const log = version?.state === "installing" && this.installLog ? this.installLog.rowHtml(row.id, one, version.version, cols) : "";
    return `<tr data-t="engines-version-row" data-t-id="${escapeHtml(String(one.hostId))}" data-t-state="${escapeHtml(state)}">`
      + `<td><span class="engines-version-dot" aria-hidden="true"></span>${escapeHtml(String(one.machine))}</td>`
      + `<td>${version ? `<code>${escapeHtml(version.version)}</code>${mark}${by}${takes}` : "—"}</td>`
      + `<td>${escapeHtml(words + when)}${error}</td><td>${trial}</td>${acts}</tr>${box}${log}`;
  }

  /** Whether the assemblies of machine `one` start on `version`, as the controller says it. */
  static inUse(one, version) {
    return !!version && one.use?.version === version.version && ["chosen", "pin"].includes(one.use?.state);
  }

  /** Whether the card removes `version` from machine `one`: `{offered}`, and where only the machine's assemblies are in the way, `state`
   *  and `why` in words. A version being installed is not removed; one not in use is. The version in use is removed only when no assembly
   *  of the engine stands on it there, and only where there is no other version to use first (#481: the machine holds this one alone, and
   *  the caravan keeps the engine while a version of it stands) or its trial failed (`boxed`). */
  removal(row, one, version, { boxed = false } = {}) {
    if (version.state === "installing") return { offered: false };
    if (this.taken(row, version)) return { offered: false, state: "taken" };
    if (!EngineCard.inUse(one, version)) return { offered: true };
    if (!boxed && one.versions.length > 1) return { offered: false };
    const { read, names } = this.held(row.id, one.hostId);
    if (read !== "read") return { offered: false, state: read, why: t(read === "failed" ? "enginesMachinesUnread" : "enginesMachinesReading") };
    if (names.length) return { offered: false, state: "held", why: t("enginesVerDeleteHeld", { names: names.join(", ") }) };
    return { offered: true };
  }

  /** Whether an engine ID takes `version` of engine `row` (#649): a version an ID stands on is not deleted from a machine — the assemblies
   *  of the ID would be refused at their start there. Only an installed version is taken: the folder of a failed install is cleaned
   *  away. False where the IDs were not read: that is said in the row (`takesHtml`). */
  taken(row, version) {
    return this.ids.known === true && version.state === "installed" && this.ids.takers(row.id, version.version).length > 0;
  }

  /** The IDs that take `version` as the row's second line (#649): «Taken by: E5 · experts» with the reason the version stays, that none does, or that the IDs are not
   *  read — a list not read never says «none». */
  takesHtml(row, one, version) {
    const key = escapeHtml(`${one.hostId}:${version.version}`);
    const line = (state, words) => `<div class="engines-version-takes is-${state}" data-t="engines-version-takes" data-t-id="${key}" data-t-state="${state}">${words}</div>`;
    if (this.ids.known !== true) return line("unread", escapeHtml(t("enginesVerTakesUnread")));
    const takers = this.ids.takers(row.id, version.version);
    if (!takers.length) return line("none", escapeHtml(t("enginesVerTakesNone")));
    const ids = takers.map((one) => one.number).join(", ");
    return line("taken", `${escapeHtml(t("enginesVerTakes"))} ${takers.map((one) => `<span class="engines-version-taker">${new EngineIdLabel(one).html()}</span>`).join(" ")}`
      + `<span class="engines-version-why" data-t="engines-version-why">${escapeHtml(t("enginesVerTakenWhy", { ids }))}</span>`);
  }

  /** The hint under the table (#649): the version is the ID's choice, not the machine's, and where that choice is made. */
  idsHintHtml() {
    return `<div class="engines-version-hint" data-t="engines-version-ids-hint"><span>${escapeHtml(t("enginesVerHint"))}</span>`
      + new Button({ kind: "quiet", icon: "move-up", text: t("enginesVerHintLink"), attrs: 'data-engine-ids-act="goto" data-t="engines-version-ids-link"' }).html() + `</div>`;
  }

  /** Whether the last trial of `version` on machine `one` failed: its row then gives its acts to the box under it. */
  failedTrial(row, one, version) {
    return version.state === "installed" && EngineTrialView.of(one, row.id, version.version, this.versionActs.trialOn?.(one.hostId) || null).state === "failed";
  }

  /** The acts of one version of a machine, an admin's: «Run the trial», «Delete version» — drawn off, with why, where an engine ID takes the
   *  version. A write on its way holds them all. A version whose trial failed (`boxed`) has its trial and its removal in its box
   *  (`trialActsHtml`), not twice. */
  versionActsHtml(row, one, version, inUse, { boxed = false } = {}) {
    const busy = this.versionActs.busy();
    const attrs = (act) => this.versionAttrs(row, one, version, act);
    const acts = [];
    if (!boxed) acts.push(this.trialButtonHtml(row, one, version, "quiet"));
    const removal = this.removal(row, one, version);
    if (!boxed && removal.offered) {
      acts.push(new Button({ kind: "danger", text: t("enginesVerDelete"), attrs: attrs("delete"), disabled: busy }).html());
    } else if (!boxed && removal.state === "taken") {
      acts.push(new Button({ kind: "danger", text: t("enginesVerDelete"), title: t("enginesVerTakenKeep"), attrs: `data-t="engines-version-delete" data-t-id="${escapeHtml(`${one.hostId}:${version.version}`)}"`, disabled: true }).html());
    }
    return acts.join("");
  }

  /** What a press on act `act` of `version` on machine `one` names, with its hook (`hook`: the test's name for the place it stands). */
  versionAttrs(row, one, version, act, hook = EngineCard.VERSION_HOOKS[act]) {
    const key = `${one.hostId}:${version.version}`;
    return `data-engines-version-act="${act}" data-engines-version-engine="${escapeHtml(row.id)}"`
      + ` data-engines-version-host="${escapeHtml(String(one.hostId))}" data-engines-version-id="${escapeHtml(version.version)}"`
      + ` data-engines-focus="${escapeHtml(hook)}:${escapeHtml(key)}" data-t="${hook}" data-t-id="${escapeHtml(key)}"`;
  }

  /** A version's trial (#223), an admin's: on a machine whose scout runs one, the version installed, held while the machine is off the
   *  network, a trial runs there or a write is on its way; "" where the machine runs none. `kind` is the button's look. */
  trialButtonHtml(row, one, version, kind, hook = EngineCard.VERSION_HOOKS.trial) {
    if (version.state !== "installed" || !one.tries) return "";
    const followed = this.versionActs.trialOn?.(one.hostId) || null;
    const trial = EngineTrialView.of(one, row.id, version.version, followed);
    const running = trial.state === "running" || followed?.job?.running === true || one.trial?.running === true;
    const words = trial.state === "none" ? t("enginesTrialRun") : t("enginesTrialAgain");
    return new Button({ kind, text: words, attrs: this.versionAttrs(row, one, version, "trial", hook),
                        disabled: this.versionActs.busy() || running || !one.online }).html();
  }

  /** The acts in a failed trial's box: the trial again, the main one, and the version's removal where `removal` offers it. */
  trialActsHtml(row, one, version) {
    const remove = this.removal(row, one, version, { boxed: true }).offered
      ? new Button({ kind: "danger", text: t("enginesVerDelete"), attrs: this.versionAttrs(row, one, version, "delete"),
                     disabled: this.versionActs.busy() }).html()
      : "";
    return this.trialButtonHtml(row, one, version, "main") + remove;
  }

  /** The foot of a machine that holds versions: what its assemblies start on when it is none of its rows — a chosen version it does not
   *  have whole, or the package's version it lacks with no other chosen (a start is refused either way) —, why an admin cannot remove the
   *  version in use where only its assemblies are in the way (`removal`), and an admin's «Update…» (where the package offers a version to
   *  install: `EngineCard.updates`). None for a machine that holds no version: its first install is the band's. */
  machineFootHtml(row, one, admin) {
    if (!one.versions.length) return "";
    const host = escapeHtml(String(one.hostId));
    const parts = [];
    if (one.use?.state === "missing") {
      parts.push(`<p class="engines-card-hint is-refused" data-t="engines-version-note" data-t-id="${host}" data-t-state="missing">`
        + `${escapeHtml(t("enginesVerMissing", { version: one.use.chosen || "—" }))}</p>`);
    } else if (one.use?.state === "none") {
      parts.push(`<p class="engines-card-hint is-refused" data-t="engines-version-note" data-t-id="${host}" data-t-state="none">`
        + `${escapeHtml(t("enginesVerNone", { version: row.version || "—" }))}</p>`);
    }
    const used = admin ? one.versions.find((version) => EngineCard.inUse(one, version)) : null;
    const kept = used ? this.removal(row, one, used, { boxed: this.failedTrial(row, one, used) }) : null;
    if (kept?.why) {
      parts.push(`<p class="engines-card-hint" data-t="engines-version-note" data-t-id="${host}" data-t-state="${kept.state}">${escapeHtml(kept.why)}</p>`);
    }
    const busy = this.versionActs.busy();
    const attrs = (act) => `data-engines-version-act="${act}" data-engines-version-engine="${escapeHtml(row.id)}" data-engines-version-host="${host}"`
      + ` data-engines-focus="version-${act}:${host}" data-t="${EngineCard.VERSION_HOOKS[act]}" data-t-id="${host}"`;
    const update = (kind) => new Button({ kind, text: t("enginesVerUpdate"), attrs: attrs("update"), disabled: busy }).html();
    // The versions past the pin this machine lacks (#227), each in a line of its own: its day, the package's words of it, and «Update…»
    // on the first the caravan installs — or that its archive is not pinned yet. A frozen package names none, and says so where the
    // button stands for others.
    const newer = this.newerFor(row, one);
    const offered = newer.find((version) => version.installs) || null;
    parts.push(...newer.map((version) => this.newerHtml(version, admin && version === offered ? update("main") : "")));
    if (row.versions?.from === "frozen") {
      parts.push(`<p class="engines-card-hint engines-version-frozen" data-t="engines-version-frozen" data-t-id="${host}">${escapeHtml(t("enginesVerFrozen"))}</p>`);
    }
    const acts = [];
    if (admin && EngineCard.updates(row) && !offered) acts.push(update("plain"));
    if (acts.length) parts.push(`<span class="engines-version-machine-acts">${acts.join("")}</span>`);
    if (!parts.length) return "";
    return `<tr class="engines-version-foot" data-t="engines-version-foot" data-t-id="${host}"><td colspan="${admin ? 5 : 4}">${parts.join("")}</td></tr>`;
  }

  /** Whether engine `row` comes as a package of the caravan: its row names where the package comes from (`package`: the catalog, a link)
   *  or the version it pins. A runner of none — an engine the user installs himself, a typed command — names neither. */
  static packaged(row) {
    return !!row?.package || !!row?.version;
  }

  /** Whether the package of engine `row` offers a version to install beside its own, as its row says it (`versions`, VersionOffer): the
   *  tags of its repository, or a version past its pin that the caravan installs. An engine not added installs nothing; a frozen package
   *  offers none, and says why (`offerHtml`). */
  static updates(row) {
    const offer = row?.versions;
    if (!row?.added || typeof row.added !== "object" || !offer) return false;
    if (offer.from === "tags") return true;
    return offer.from === "newer" && (offer.newer || []).some((one) => one?.installs === true);
  }

  /** What the package offers beside its version, in one line under the table: that the tags of its repository are listed by «Update…»,
   *  or that its versions come from the caravan's catalog and none is named past its own. The versions it names past its pin stand at the
   *  machines that lack them and in the band, and a frozen package's reason at the top of the tab (#227): one fact, one place. Nothing
   *  for a package that says no source. */
  offerHtml(row) {
    const offer = row.versions;
    if (!offer || typeof offer !== "object" || !row.version) return "";
    const line = (state, words) => `<p class="engines-card-hint engines-offer" data-t="engines-card-offer" data-t-state="${state}">${escapeHtml(words)}</p>`;
    if (offer.from === "tags") return line("tags", t("enginesOfferTags", { version: row.version }));
    const newer = Array.isArray(offer.newer) ? offer.newer : [];
    if (offer.from === "newer" && !newer.length) return line("catalog", t("enginesOfferCatalog", { version: row.version }));
    return "";
  }

  /** The versions the package of `row` names past its pin that machine `one` holds neither installed nor installing, as EngineState says
   *  them; none for a package that names none (tags, frozen) or an engine not added. */
  newerFor(row, one) {
    if (!row?.added || typeof row.added !== "object" || row.versions?.from !== "newer") return [];
    const held = new Set(one.versions.filter((version) => ["installed", "installing"].includes(version.state)).map((version) => version.version));
    return (Array.isArray(row.versions.newer) ? row.versions.newer : []).filter((version) => version?.version && !held.has(String(version.version)))
      .map((version) => ({ version: String(version.version), released: String(version.released || ""), notes: String(version.notes || ""),
                           installs: version.installs === true }));
  }

  /** A day as a package writes it (`2026-11-26`) in the page's language; other words as they are. */
  static day(released) {
    return /^\d{4}-\d{2}-\d{2}$/.test(released) ? Dating.of(lang).date(new Date(`${released}T12:00:00Z`)) : released;
  }

  /** One version past the pin at a machine (#227): its mark, its version, its day, the package's words of it, and `act` — «Update…», or
   *  that the caravan does not install it yet. */
  newerHtml(version, act) {
    const tail = act || (version.installs ? "" : `<span class="engines-version-newer-why">${escapeHtml(t("enginesVerNewerUnpinned"))}</span>`);
    return `<div class="engines-version-newer" data-t="engines-version-newer" data-t-id="${escapeHtml(version.version)}" data-t-state="${version.installs ? "installs" : "unpinned"}">`
      + `${new Badge({ tone: "act", icon: "newer", text: t("enginesVerNewer") }).html()}<code>${escapeHtml(version.version)}</code>`
      + `${version.released ? `<span class="engines-version-newer-day">${escapeHtml(EngineCard.day(version.released))}</span>` : ""}`
      + `${version.notes ? `<span class="engines-version-newer-notes">${escapeHtml(version.notes)}</span>` : ""}`
      + `${tail ? `<span class="engines-version-machine-acts">${tail}</span>` : ""}</div>`;
  }

  /** A frozen package's reason (#227, the owner's choice of 2026-11-30), at the top of the tab of machines and versions: on which version
   *  it stays, why in its own words (`frozen.why`), and that no other version installs. "" for a package that is not frozen. */
  frozenHtml(row) {
    if (row.versions?.from !== "frozen") return "";
    const why = row.versions.why ? `<p class="engines-frozen-why"><span class="engines-frozen-label">${escapeHtml(t("enginesFrozenWhy"))}</span>`
      + `<span data-t="engines-frozen-why">${escapeHtml(row.versions.why)}</span></p>` : "";
    return `<div class="engines-frozen" data-t="engines-frozen" data-t-state="frozen"><div class="engines-frozen-head">`
      + `<span class="engines-frozen-mark" aria-hidden="true">${CaravanIcon.html("frozen")}</span><strong>${escapeHtml(t("enginesFrozenTitle", { version: row.version || "—" }))}</strong></div>`
      + why + `<p class="engines-card-hint">${escapeHtml(t("enginesFrozenNoUpdate"))}</p></div>`;
  }

  /** Shows tab `tab`; a word that names no tab is refused (false), never guessed into one. */
  choose(tab) {
    if (!EngineCard.TABS.includes(tab)) return false;
    this.tab = tab;
    return true;
  }

  html() {
    if (this.catalog.adding) {
      return new Frame({ title: t("engineCatalogAdd"), label: t("engineCatalogAdd"), body: this.catalog.editor(null),
                         attrs: 'data-t="engines-card" data-t-state="adding"' }).html();
    }
    const row = this.catalog.current();
    if (!row) return "";
    const name = EngineGroups.label(row);
    return new Frame({
      title: name, markHtml: EngineMark.from(row).html(), facts: EngineGroups.jobsSaid(row), about: this.aboutHtml(row),
      band: this.bandHtml(row), tabs: this.tabsHtml(row), body: this.panelHtml(row), label: t("enginesCardLabel", { engine: name }),
      attrs: `data-t="engines-card" data-t-id="${escapeHtml(row.id)}" data-t-state="engine"`,
    }).html();
  }

  /** The notes under the name, by the one rule of every place an engine is shown (EngineNote.of): the owner's, else the engine's own
   *  description; with none there is nothing — no empty line, no drawn «no description». */
  aboutHtml(row) {
    const said = EngineNote.of(row, t, lang);
    if (!EngineNote.isNote(said)) return "";
    const own = EngineNote.isNote(row.note);
    return `<span class="engines-card-note" data-t="engines-card-note" data-t-state="${own ? "said" : "default"}">`
      + `${own ? `<span class="engines-card-note-label">${escapeHtml(t("engineGroupNote"))}</span>` : ""}`
      + `<span class="engines-card-note-text">${escapeHtml(said)}</span></span>`;
  }

  /** Where the engine stands, in one line: not added (and the assemblies that wait for it), on how many machines — or that this page does
   *  not show it, that the machines are being read or could not be, that there are none, that it is added and stands on none. A catalog
   *  group runs nowhere, and says that; a package that no longer reads says why. The one main button (an admin's) is what its state asks
   *  for: added, or installed on a machine — the latter only for a package that says where the engine comes from.
   *
   *  Over the fleet the band says the most pressing state of the engine (EngineState.main, #227): a version installing takes the band —
   *  which version, where, how long, what its assemblies run on meanwhile, and no button: waiting is no act —; a failed trial takes it
   *  too, with «Run the trial again»; a version past the pin, a frozen package and a machine aside keep the band of where it stands and
   *  add their line under it, «Update…» first where one machine holds the engine. */
  bandHtml(row) {
    const band = (tone, title, state, sub = "", action = "") =>
      new Band({ tone, title, sub, action, attrs: `data-t="engines-card-band" data-t-state="${state}"` }).html();
    if (row.unreadable) return band("bad", t("enginesBandUnreadable", { error: row.unreadable }), "unreadable");
    if (!EngineGroups.engine(row)) return band("idle", t("engineGroupNoLaunch"), "group");
    const admin = this.catalog.admin();
    if (row.added === false) {
      const n = this.assemblies(row.id);
      const sub = n ? escapeHtml(t("enginesAssembliesNotAdded", { n })) : "";
      return band("idle", t("enginesBandNotAdded"), "catalog", sub, admin ? this.actHtml(row, "add", "enginesAddToCaravan") : "");
    }
    const main = EngineState.read(row, this.fleet(row.id), this.fleetState())?.main() || null;
    if (main?.kind === "installing") {
      const minutes = main.startedAt !== null ? Math.max(0, Math.floor((this.now() / 1000 - main.startedAt) / 60)) : null;
      const title = t("enginesBandInstalling", { version: main.version, machine: main.machine })
        + (minutes !== null ? ` · ${t("enginesBandInstallingFor", { min: minutes })}` : "");
      const use = this.fleet(row.id).find((one) => one.hostId === main.hostId)?.use;
      const keeps = use?.version && ["chosen", "pin"].includes(use.state) ? escapeHtml(t("enginesBandInstallingKeeps", { version: use.version })) : "";
      return band("busy", title, "installing", keeps);
    }
    if (main?.kind === "failed") {
      const one = this.fleet(row.id).find((machine) => machine.hostId === main.hostId);
      const stage = EngineTrialView.stage(main.record);
      const sub = escapeHtml(`${t(EngineTrialView.STAGES[stage])}. ${t("enginesTrialGateShort")}.`);
      const again = admin && one ? this.trialButtonHtml(row, one, { version: main.version, state: "installed" }, "main", "engines-card-trial") : "";
      return band("bad", t("enginesBandTrialFailed", { version: main.version, machine: main.machine }), "trial-failed", sub, again);
    }
    const where = this.whereHtml(row);
    const note = main ? this.bandNoteHtml(row, main) : "";
    const update = admin && main?.kind === "newer" && where.install ? this.bandUpdateHtml(row) : "";
    const install = admin && where.install && row.version && !row.unreadable
      ? this.actHtml(row, "install", "enginesInstallOn", update ? "plain" : "main") : "";
    return band(where.tone, where.title, where.state, note, update + install);
  }

  /** Where the added engine stands on the fleet, `{tone, title, state, install}` — `install` whether the band offers to install it: not
   *  while the machines are read, could not be, or are none. */
  whereHtml(row) {
    const standing = this.standing(row.id);
    if (standing?.known) {
      if (standing.read === "asking") return { tone: "idle", title: t("enginesMachinesReading"), state: "reading", install: false };
      if (standing.read === "failed") return { tone: "bad", title: this.failure() || t("enginesMachinesUnread"), state: "failed", install: false };
      if (!standing.total) return { tone: "idle", title: t("headerMachinesNone"), state: "none", install: false };
      return { tone: standing.count ? "good" : "idle", title: t("enginesBandStands", { n: standing.count, m: standing.total }),
               state: standing.count ? "stands" : "absent", install: true };
    }
    const installs = this.installs(row.id);
    if (installs?.n) return { tone: "good", title: t("enginesBandStands", { n: installs.n, m: installs.m }), state: "stands", install: true };
    const anywhere = this.anywhere(row.id);
    if (anywhere === false) return { tone: "idle", title: t("enginesBandAddedNowhere"), state: "nowhere", install: true };
    return { tone: "idle", title: t("enginesBandNotShown"), state: "unknown", install: true };
  }

  /** The line a state adds under the band (#227): the version past the pin and its day, the frozen package, the machine aside. */
  bandNoteHtml(row, main) {
    const words = {
      newer: () => t("enginesBandNewer", { version: main.versions?.[0]?.version || "—", date: EngineCard.day(main.versions?.[0]?.released || "") || "—" }),
      frozen: () => t("enginesBandFrozen", { version: row.version || "—" }),
      aside: () => t(main.newer ? "enginesBandAsideNewer" : "enginesBandAside", { machine: main.machine, version: main.version, pin: row.version || "—" }),
    }[main.kind];
    return words ? `<span class="engines-band-note" data-t="engines-card-band-note" data-t-state="${main.kind}">${["frozen", "newer"].includes(main.kind) ? CaravanIcon.html(main.kind) + " " : ""}${escapeHtml(words())}</span>` : "";
  }

  /** «Update…» in the band (#227): where exactly one machine holds a version of the engine, the window opens on it; where several do,
   *  each machine's line carries its own, and the band does not pick one for the person. */
  bandUpdateHtml(row) {
    if (!EngineCard.updates(row)) return "";
    const holders = this.fleet(row.id).filter((one) => one.versions.some((version) => version.state === "installed"));
    if (holders.length !== 1) return "";
    const host = escapeHtml(String(holders[0].hostId));
    return new Button({ kind: "main", text: t("enginesVerUpdate"), disabled: this.versionActs.busy(),
      attrs: `data-engines-version-act="update" data-engines-version-engine="${escapeHtml(row.id)}" data-engines-version-host="${host}"`
        + ` data-engines-focus="act:update" data-t="engines-card-act" data-t-id="update"` }).html();
  }

  /** The band's button: `act` (add | install) for engine `row`, in the words `key`; the main one unless another is (`kind`). */
  actHtml(row, act, key, kind = "main") {
    return new Button({ kind, text: t(key),
      attrs: `data-engines-act="${act}" data-engines-act-id="${escapeHtml(row.id)}" data-engines-focus="act:${act}" data-t="engines-card-act" data-t-id="${act}"` }).html();
  }

  /** Where the engine came from, as a passport (issue #298, variant А): a row of «what it is — what was said», and no row for what was
   *  not said. The licence, who added the engine and when — or that it stood on the caravan before the caravan kept its engines —, the
   *  link and commit it was read from, each licence agreed to, and how it came. An engine not added, or a group, says none of it.
   *  The label of a row lives in the row, not inside its value: the flat lines the tab drew before carried «Licence:» in the sentence,
   *  and moving that sentence under a «Licence» heading was to say it twice. */
  passportHtml(row) {
    const added = row.added;
    if (!EngineGroups.engine(row) || !added || typeof added !== "object") return "";
    const day = (at) => (Number.isFinite(at) ? Dating.of(lang).date(at) : "");
    const said = (key, value, words = {}) => `<dt>${escapeHtml(t(key, words))}</dt><dd>${value}</dd>`;
    const dash = "—";
    const rows = [];
    if (row.license) rows.push(said("enginesPassLicense", escapeHtml(row.license)));
    rows.push(said("enginesPassAdded", escapeHtml(added.from === "before" ? t("enginesAddedBefore")
      : t("enginesPassAddedValue", { by: added.by || dash, day: day(added.at) || dash }))));
    if (added.link?.url) rows.push(said("enginesPassLink", this.linkHtml(added.link)));
    const agreed = Array.isArray(added.agreed) ? added.agreed : [];
    if (row.license) {
      // A row per licence agreed to: the word of the row names the licence, the value says of which version, by whom and when. A part
      // nobody said stands as a dash — the row is about this licence, and an absent part is named, not hidden.
      const consents = agreed.length ? agreed : [{ spdx: row.license }];
      rows.push(...consents.map((one) => (agreed.length
        ? said("enginesPassConsent", escapeHtml(t("enginesPassConsentValue",
            { version: one.version || dash, by: one.by || dash, day: day(one.at) || dash })), { license: one.spdx })
        : said("enginesPassConsent", escapeHtml(t("enginesNoConsent")), { license: one.spdx }))));
    }
    // `before` has no source row on purpose: the row above already says it, and a passport that says one fact twice gives it two homes.
    if (EngineCard.SOURCE_WORDS[added.from]) rows.push(said("enginesPassSource", escapeHtml(t(EngineCard.SOURCE_WORDS[added.from]))));
    return `<dl class="engines-pass" data-t="engines-card-provenance" data-t-state="said">${rows.join("")}</dl>`;
  }

  /** The repository the engine's package was read from: its address as a link — only where it really is an address; anything else is
   *  drawn as words, the page inventing no scheme —, with the tag and the commit it was read at. */
  linkHtml(link) {
    const url = String(link.url || "");
    const where = /^https?:\/\//i.test(url)
      ? `<a href="${escapeHtml(url)}" rel="noreferrer noopener">${escapeHtml(url)}</a>` : escapeHtml(url);
    const commit = String(link.commit || "").slice(0, 12);
    const tail = [link.tag ? t("enginesPassTag", { tag: link.tag }) : "", commit ? t("enginesPassCommit", { commit }) : ""]
      .filter(Boolean).map((words) => escapeHtml(words)).join(" · ");
    return where + (tail ? ` · ${tail}` : "");
  }

  /** The way out of the caravan, in a zone of its own at the very bottom of the description (issue #298, variant А). It used to stand in
   *  the middle of the facts, above the fields a hand reaches for, where a removal read as one more of them. The card owns the place; the
   *  words and the hook of deleting a group of the catalog stay with the page that answers them (EngineCatalogPage.deleteHtml). */
  dangerHtml(row) {
    if (!this.catalog.admin()) return "";
    const acts = [];
    if (EngineGroups.engine(row) && row.added && typeof row.added === "object") {
      acts.push(new Button({ kind: "danger", text: t("enginesRemove"),
        attrs: `data-engines-act="remove" data-engines-act-id="${escapeHtml(row.id)}" data-t="engines-card-remove"` }).html());
    }
    const remove = this.catalog.deleteHtml ? this.catalog.deleteHtml(row) : "";
    if (remove) acts.push(remove);
    if (!acts.length) return "";
    return `<div class="engines-danger" data-t="engines-card-danger"><span class="engines-danger-label">${escapeHtml(t("enginesDangerZone"))}</span>`
      + `<span class="engines-danger-acts">${acts.join("")}</span></div>`;
  }

  /** The tabs of engine `row`'s card; the comments' says how many there are once its feed is read, and no figure before. */
  tabsHtml(row) {
    const count = this.comments.count(row.id);
    return new Tabs({ label: t("enginesTabsLabel"), cls: "ui-win-tabs", tabs: EngineCard.TABS.map((tab) => ({
      text: t(EngineCard.TAB_WORDS[tab]), on: this.tab === tab, count: tab === "comments" && count !== null ? count : "",
      attrs: `data-engines-tab="${tab}" data-engines-focus="tab:${tab}" data-t="engines-card-tab" data-t-id="${tab}" aria-controls="engines-card-panel"`,
    })) }).html();
  }

  panelHtml(row) {
    const body = this.tab === "params" ? this.paramsHtml(row)
      : this.tab === "about" ? this.passportHtml(row) + this.catalog.editor(row) + this.dangerHtml(row)
        : this.tab === "comments" ? `<div class="engines-comments" data-engines-comments>${this.comments.feedHtml(row.id)}</div>`
          : this.machinesHtml(row);
    return `<div class="engines-card-panel" role="tabpanel" id="engines-card-panel" data-t="engines-card-panel" data-t-id="${this.tab}"`
      + ` aria-label="${escapeHtml(t(EngineCard.TAB_WORDS[this.tab]))}">${body}</div>`;
  }

  /** «Machines and versions»: first «How it works», the guide of an update (#307), where an admin asks for it; then the comments pinned on
   *  the engine — their place stands empty while there are none, so a feed that lands fills it where it is —, then the versions of its
   *  package on every machine the caravan asked, then the copy on the NAS (in a place of its own, which its job's lines redraw alone), then
   *  the machines' boxes. A catalog group is launched by nobody and keeps no package: it is left its own words rather than a table of «no
   *  package» for every machine. The boxes of the machines the board draws belong to an engine a machine's report says (EngineStanding:
   *  llama.cpp, PrismML, the engines next to the cells); of any other engine the table of versions above is where it stands, and the tab
   *  draws no box and no sentence that it does not show it (#499: «the page does not show where this engine stands» stood under the
   *  very table that showed it, on 19 engines of 26). A card told nothing of the standing draws the boxes, as it always did. */
  machinesHtml(row) {
    const engine = EngineGroups.engine(row);
    const boxes = row.registered && this.standing(row.id)?.known !== false;
    const versions = engine ? this.versionsHtml(row) : "";
    const copy = engine ? this.copy(row) : "";
    // The guide names the window «Update…» and the panel of the llama.cpp build, and both stand in this tab: an engine the caravan does not
    // launch has neither, nor has an engine of no package (#499), and a person who cannot act cannot install a version, so the asking is an
    // admin's on a launched engine of a package only. A card given no guide has nothing to ask with: no button, and no block to ask for.
    const ask = engine && row.registered && EngineCard.packaged(row) && this.catalog.admin() && this.updateGuide
      ? new Button({ kind: "quiet", icon: "book", text: t("engineAddGuideOpen"),
          attrs: `data-engines-update-guide data-engines-focus="update-guide" data-t="engines-update-guide-toggle"`
            + ` aria-expanded="${this.updateGuide.open()}"` }).html()
        + (this.updateGuide.open() ? this.updateGuide.html() : "")
      : "";
    return ask + `<div class="engines-pinned" data-engines-pinned>${this.comments.pinnedHtml(row.id)}</div>${engine ? this.frozenHtml(row) : ""}${versions}`
      + (engine ? `<div data-engines-copy>${copy}</div>` : "")
      + (boxes ? this.machines(row.id) : engine ? "" : `<p class="machine-side-none">${escapeHtml(t("enginesMachinesGroup"))}</p>`);
  }

  /** How many bindings of parameters the engine has — the commands of the aliases its engine IDs hold (GET /api/engine-ids, `commands`;
   *  #651 step 5.4c: an alias says a flag of an engine by its command on an engine ID, and the page reads no dictionary) — and the way to
   *  its column on /params (the page that edits them). None is named as an empty state (issue #298, variant А «Пустота по центру»): the
   *  figure, why it matters and the way in, centered in a dashed frame — the same words, but a reader sees the place is empty on purpose,
   *  not that the page forgot it. While the IDs are not read there is no figure, never a 0: their own words stand in its place. */
  paramsHtml(row) {
    const n = this.ids.known === true ? this.ids.of(row.id).reduce((sum, one) => sum + (Number(one.commands) || 0), 0) : null;
    const open = new Button({ kind: n ? "plain" : "main", icon: n ? "settings" : "", text: t("enginesParamsOpen"),
                              attrs: `data-engine-parameters="${escapeHtml(row.id)}" data-engines-focus="params" data-t="engines-card-params-open"` }).html();
    if (n === null) {
      const [word, words] = this.ids.state === "failed" ? ["failed", this.ids.error || t("engineIdsUnread")] : ["reading", t("engineIdsReading")];
      return `<p class="engines-card-params" data-t="engines-card-params" data-t-state="${word}">${escapeHtml(words)}</p>`
        + `<p class="engines-card-hint">${escapeHtml(t("enginesParamsHint"))}</p>${open}`;
    }
    if (!n) return `<div class="engines-empty" data-t="engines-card-params" data-t-state="none">`
      + `<span class="engines-empty-ico" aria-hidden="true">${CaravanIcon.html("output")}</span>`
      + `<p class="engines-empty-title">${escapeHtml(t("engineGroupBindings", { n }))}</p>`
      + `<p class="engines-card-hint">${escapeHtml(t("enginesParamsHint"))}</p>${open}</div>`;
    return `<p class="engines-card-params" data-t="engines-card-params" data-t-state="bound">${escapeHtml(t("engineGroupBindings", { n }))}</p>`
      + `<p class="engines-card-hint">${escapeHtml(t("enginesParamsHint"))}</p>${open}`;
  }
}
