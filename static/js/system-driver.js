// The row «Card driver» of /system (#768): the NVIDIA driver of every machine with a card — which one runs, what may be put in its place, and whether a reboot is what is left.
// The page of before knew one machine, the controller's own; a shelf has no card, so it said «n/a» of a fleet whose cards all had drivers. A person presses «install» and a
// person reboots: by itself nothing is installed here until both switches of a machine are turned on.
import { BOARD_CLOCK } from "./board-clock.js";
import { DriverProgress } from "./driver-progress.js";
import { DriverWarning } from "./driver-warning.js";
import { Dating } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { SystemAges } from "./system-ages.js";
import { SystemDots } from "./system-dots.js";
import { Reading } from "./system-reading.js";
import { SystemParts, SystemRow } from "./system-row.js";
import { Button, Switch } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class SystemDriver extends SystemRow {
  /** How many lines of an install stand under the row: what apt says last is what matters. */
  static LINES = 12;

  constructor(page) {
    super(page);
    this.fleet = new Reading(() => page.call("/api/gpu-driver/machines"));
    this.looks = new Map();     // a machine's id → its driver as it was read
    this.checking = new Set();  // the machines looked at anew by a press
    this.chosen = "";           // the machine a person opened among several
    this.picks = new Map();     // a machine's id → the package chosen of its offers
    this.asked = new Map();     // a machine's id → the version this page asked for: the job itself does not say it
    this.over = new Map();      // a machine's id → the install that ended while the page looked, with its lines
    this.progress = new DriverProgress({
      ask: (host) => page.call(`/api/gpu-driver/update-status?hostId=${encodeURIComponent(host)}`),
      later: (fn, ms) => page.doc.defaultView.setTimeout(fn, ms),
      changed: () => page.paint(),
      ended: (host, job) => { this.over.set(host, job); this.asked.delete(host); void this.look(host, true); },
    });
  }

  get id() { return "driver"; }
  get name() { return t("sysRowDriver"); }
  get readings() { return [this.fleet]; }

  // ── what is asked
  /** The machines by the controller's records, and each one's driver: a person reboots a machine with the page open, and the page says what came of it. The controller keeps a look
   *  for two minutes, so the machine itself is not asked at every beat. Nothing waits for a look, and one that is on its way, or an install that is followed, is not asked over. */
  async read() {
    await this.fleet.again();
    this.page.paint();
    for (const { hostId, online } of this.machines) if (online && !this.looks.get(hostId)?.asking && !this.progress.of(hostId)) void this.look(hostId);
  }

  async look(host, anew = false) {
    if (!this.looks.has(host)) this.looks.set(host, new Reading((force) => this.page.call(`/api/gpu-driver?hostId=${encodeURIComponent(host)}${force ? "&force=1" : ""}`)));
    const look = this.looks.get(host);
    // A look asked for meanwhile takes the place of this one: what stands here is of before both, and an install it tells of may be over.
    if (!(await look.again(anew))) return;
    const { value, known } = look;
    if (known && value.job?.running) this.progress.follow(host, value.job);
    // The machine tells of another install, or of none: it started anew since, and what the page saw to its end is its last no more.
    if (known && this.over.get(host)?.startedAt !== value.job?.startedAt) this.over.delete(host);
    this.page.paint();
  }

  /** The machines a driver can be asked of: one that has a driver and names no card stands here too, for its cards were not read. */
  get machines() { return (this.fleet.value?.machines || []).filter((one) => one.cards === null || one.cards.length > 0); }

  /** What stands of a machine's driver, for the table of the dots. */
  standing(machine) {
    const host = machine.hostId, look = this.looks.get(host), run = this.progress.of(host), known = look?.known ? look.value : null, job = this.job(host);
    return {
      cards: true, silent: !run && !machine.online, asking: !run && !known && !look?.failed, refused: !run && !!look?.failed,
      installing: !!run, failed: !!job.done && job.rc !== 0, losesCards: !!SystemDriver.lost(known), reboot: !!known?.rebootForDriver, newer: (known?.offers || []).length > 0,
      broken: !!known && !known.running && !known.rebootForDriver && (known.moduleRejected || !!known.installed || !(known.offers || []).length),
    };
  }

  /** What the controller warns of the next boot, where that boot is known: a scout that does not read the loader's choice names the newest kernel, and a machine may be held on
   *  another. */
  static lost(said) { return said?.nextBoot?.loader ? said.nextBoot.warnings.map((one) => new DriverWarning(one)).find((one) => one.lost) : undefined; }

  /** The install on a machine: the one the page follows, the one it saw to its end, or what the look says of it. */
  job(host) { return this.progress.of(host)?.job || this.over.get(host) || this.looks.get(host)?.value?.job || {}; }

  verdict(machine) { return SystemDots.of("driver", this.standing(machine)); }

  /** The machine the row's line speaks of: the one that needs a person most. */
  get first() {
    const worst = (one) => SystemDots.WORST.indexOf(this.verdict(one).dot);
    return this.machines.reduce((best, one) => (best && worst(best) <= worst(one) ? best : one), null);
  }

  /** The machine the opened row shows. */
  get shown() { return this.machines.find((one) => one.hostId === this.chosen) || this.first; }

  facts() {
    const said = super.facts();
    if (said.unread) return said;
    const { first } = this;
    if (first) return { ...said, ...this.standing(first) };
    return { ...said, cards: false, settingsUnread: !(this.fleet.value.machines || []).length && !!this.page.unreadSettings.machines };
  }

  // ── the line
  /** The driver's own version, without the revision of its package: what `nvidia-smi` and a person call it. */
  static version(word) { return String(word || "").split("-")[0]; }

  /** The offer a person chose, else the one of the series the machine is on, which stands first. */
  offer(host) {
    const offers = this.looks.get(host)?.value?.offers || [];
    return offers.find((one) => one.package === this.picks.get(host)) || offers[0] || null;
  }

  line(state) {
    const machine = this.first, host = machine?.name || machine?.hostId || "";
    if (state === "settings-unread") return `<span>${escapeHtml(this.page.unreadSettings.machines)}</span>`;
    if (state === "no-cards") return `<span>${escapeHtml(t("sysDriverNoCards"))}</span>`;
    return `<span>${this.words(state, machine, host)}</span>`;
  }

  words(state, machine, host) {
    const look = this.looks.get(machine.hostId), said = look?.known ? look.value : null, offer = this.offer(machine.hostId);
    const version = SystemDriver.version(said?.running || said?.installed?.version), warned = (key, tone) => `<b class="is-${tone}">${escapeHtml(t(key))}</b>`;
    return {
      silent: () => IsolatedWords.html(machine.waiting ? "sysDriverWaiting" : "sysDriverSilent", { host }),
      asking: () => IsolatedWords.html("sysDriverAsking", { host }),
      // A refusal of the driver names its machine itself.
      refused: () => escapeHtml(Reading.why(look.refusal)),
      installing: () => this.installing(machine.hostId, host),
      failed: () => SystemParts.filled("sysDriverFailed", { host: escapeHtml(host), what: warned("sysDriverFailedWhat", "bad") }),
      broken: () => SystemParts.filled("sysDriverFailed", { host: escapeHtml(host), what: warned(said?.moduleRejected ? "sysDriverRejected" : "sysDriverBroken", "bad") }),
      "loses-cards": () => SystemParts.filled("sysDriverFailed", { host: escapeHtml(host), what: warned("sysDriverLosesWhat", "todo") }),
      reboot: () => SystemParts.filled("sysDriverReboot", { host: escapeHtml(host), version: escapeHtml(SystemDriver.version(said.installed?.version)), what: warned("sysDriverRebootWhat", "todo") }),
      newer: () => IsolatedWords.html(version ? "sysDriverNewer" : "sysDriverNone", { host, version, offer: SystemDriver.version(offer?.version) }),
      current: () => IsolatedWords.html("sysDriverCurrent", { host, version }),
    }[state]();
  }

  installing(id, host) {
    const what = this.asked.get(id) || "";
    return what ? IsolatedWords.html("sysDriverInstalling", { host, version: what }) : IsolatedWords.html("sysDriverInstallingSome", { host });
  }

  action(state, open) {
    if (open || state !== "newer" || !this.page.admin()) return "";
    return new Button({ text: t(this.looks.get(this.first.hostId).value.installed ? "sysDriverUpdate" : "sysDriverInstallSome"), attrs: `data-sys-act="install" data-sys-id="${escapeHtml(this.first.hostId)}" data-t="system-driver-install"` }).html();
  }

  // ── what the row opens
  body(state) {
    if (state === "settings-unread") return `<p>${escapeHtml(this.page.unreadSettings.main)}</p>`;
    if (state === "no-cards") return `<p>${escapeHtml(t("sysDriverNoCardsWhy"))}</p>`;
    const { shown } = this, chips = this.machines.length > 1 ? `<div class="sys-chips" role="group" aria-label="${escapeHtml(t("sysDriverMachine"))}">${this.machines.map((one) => this.chip(one, one === shown)).join("")}</div>` : "";
    return `${chips}<div data-t="system-driver" data-t-id="${escapeHtml(shown.hostId)}" data-t-state="${this.verdict(shown).state}">${this.machine(shown, this.verdict(shown).state)}</div>`;
  }

  chip(machine, on) {
    const host = escapeHtml(machine.hostId);
    return `<button type="button" class="ui-pill" aria-pressed="${on}" data-sys-act="host" data-sys-id="${host}" data-t="system-driver-host" data-t-id="${host}">${SystemParts.dot(this.verdict(machine).dot)}<bdi>${escapeHtml(machine.name || machine.hostId)}</bdi></button>`;
  }

  machine(machine, state) {
    const host = machine.name || machine.hostId, look = this.looks.get(machine.hostId);
    if (state === "silent") return `<p>${IsolatedWords.html("sysDriverSilentWhy", { host })}</p>${this.switches(machine)}`;
    if (!look?.known) return `<p>${state === "refused" ? escapeHtml(Reading.why(look.refusal)) : escapeHtml(t("sysReading"))}</p>${this.buttons(machine, state)}${this.switches(machine)}`;
    const said = look.value, busy = state === "installing";
    return SystemParts.facts([
      [t("sysDriverMachine"), this.cards(machine, said), "machine"],
      [t("sysDriverRunning"), this.running(said), "running"],
      [t("sysDriverInstalled"), said.rebootForDriver ? `<b class="is-todo">${IsolatedWords.html("sysDriverAfterReboot", { host, version: SystemDriver.version(said.installed?.version) })}</b>` : "", "installed"],
      [t("sysDriverOffers"), busy ? "" : this.offers(machine.hostId, said), "offers"],
      [t("sysDriverNextBoot"), busy ? "" : this.nextBoot(said), "next-boot"],
      [t("sysDriverInstall"), this.course(machine.hostId, host, state), "install"],
      [t("sysDriverSystemReboot"), this.systemReboot(said), "system-reboot"],
      [t("sysDriverChecked"), said.checkedAt ? escapeHtml(Dating.of(lang).short(said.checkedAt)) : "", "checked"],
    ]) + this.log(machine.hostId, state) + this.buttons(machine, state) + this.switches(machine);
  }

  cards(machine, said) {
    const cards = said.cards || machine.cards, name = `<bdi>${escapeHtml(machine.name || machine.hostId)}</bdi>`;
    return cards?.length ? `${name} · ${cards.map((one) => `<bdi>${escapeHtml(one)}</bdi>`).join(", ")}` : `${name} · ${escapeHtml(t("sysDriverCardsUnread"))}`;
  }

  running(said) {
    // The package beside the version is the installed one: it is said only while it is the one that runs.
    const own = said.installed && SystemDriver.version(said.installed.version) === SystemDriver.version(said.running);
    if (said.running) return `<bdi>${escapeHtml(SystemDriver.version(said.running))}</bdi>${own ? ` · ${SystemParts.code(said.installed.package)}` : ""}`;
    const why = said.runningError ? `<p class="sys-soft">${escapeHtml(said.runningError)}</p>` : "";
    return `${escapeHtml(t(said.installed ? "sysDriverNotRunning" : "sysDriverNotInstalled"))}${why}`;
  }

  offers(host, said) {
    const offers = said.offers || [];
    if (!offers.length) return said.rebootForDriver ? "" : escapeHtml(t("sysDriverNothingNewer"));
    const chosen = this.offer(host), kinds = { same: "sysDriverSame", new: "sysDriverNew" };
    return `<span class="sys-picks" role="radiogroup" aria-label="${escapeHtml(t("sysDriverOffers"))}">${offers.map((one) => `<label><input type="radio" name="sys-driver-offer" value="${escapeHtml(one.package)}" data-sys-change="pick" data-sys-id="${escapeHtml(host)}" data-sys-checked="${one === chosen}"`
      + ` data-t="system-driver-offer" data-t-id="${escapeHtml(one.package)}"${this.page.admin() ? "" : " disabled"}><span><b><bdi>${escapeHtml(SystemDriver.version(one.version))}</bdi></b> <span class="sys-soft">${escapeHtml(t(kinds[one.kind] || "sysDriverNew"))} · ${SystemParts.code(one.package)}</span></span></label>`).join("")}</span>`;
  }

  /** What a reboot does to the cards. Nothing is said where the loader's choice is not read (`lost`), and nothing is promised that was not. */
  nextBoot(said) {
    const { loader, kernel, module, secureBoot } = said.nextBoot || {}, lost = SystemDriver.lost(said);
    if (!loader) return "";
    if (!kernel) return escapeHtml(t("sysDriverBootUnread"));
    if (lost) return `<b class="is-todo">${escapeHtml(lost.words)}</b>`;
    if (module?.signer) return IsolatedWords.html("sysDriverBootSigned", { kernel, signer: module.signer });
    return IsolatedWords.html(module && secureBoot === false ? "sysDriverBootPlain" : "sysDriverBootUnsure", { kernel });
  }

  /** How the install goes, or how the last one ended where it did not go through. */
  course(id, host, state) {
    const job = this.job(id), missed = this.progress.of(id)?.missed || 0;
    if (state === "installing") {
      const span = SystemAges.span(BOARD_CLOCK.since(job.startedAt));
      return (span ? IsolatedWords.html("sysDriverGoes", { span }) : escapeHtml(t("sysDriverGoesNow"))) + (missed ? `<p class="is-todo" data-t="system-driver-missed">${IsolatedWords.html("sysDriverMissed", { host })}</p>` : "");
    }
    if (state !== "failed") return "";
    const at = job.startedAt ? Dating.of(lang).short(job.startedAt) : "";
    return `<b class="is-bad">${at ? IsolatedWords.html("sysDriverFailedAt", { at }) : escapeHtml(t("sysDriverFailedWhat"))}</b><p>${escapeHtml(job.error || t("sysDriverFailedCode", { code: String(job.rc ?? "—") }))}</p>`;
  }

  log(id, state) {
    const lines = this.job(id).lines || [];
    if (!lines.length || !(state === "installing" || state === "failed")) return "";
    return `<pre class="sys-log" dir="ltr" tabindex="0" aria-label="${escapeHtml(t("sysDriverLog"))}" data-t="system-driver-log">${escapeHtml(lines.slice(-SystemDriver.LINES).join("\n"))}</pre>`;
  }

  /** The system's own wish for a reboot, which is not the driver's: another update asked for it. */
  systemReboot(said) {
    if (!said.rebootPending) return "";
    const names = said.rebootPendingPackages || [];
    return names.length ? IsolatedWords.html("sysDriverSystemAsksFor", { names }) : escapeHtml(t("sysDriverSystemAsks"));
  }

  buttons(machine, state) {
    const host = escapeHtml(machine.hostId), look = this.looks.get(machine.hostId), offer = look?.known ? this.offer(machine.hostId) : null, waits = this.checking.has(machine.hostId);
    const install = offer && state !== "installing" && this.page.admin()
      ? new Button({ kind: "main", text: t(look.value.installed ? "sysDriverUpdateTo" : "sysDriverInstallOne", { version: SystemDriver.version(offer.version) }), attrs: `data-sys-act="install" data-sys-id="${host}" data-t="system-driver-install"` }).html() : "";
    const check = state === "installing" ? "" : new Button({ text: t(waits ? "sysDriverChecking" : "sysDriverCheck"), disabled: waits, attrs: `data-sys-act="check" data-sys-id="${host}" data-t="system-driver-check"` }).html();
    return install || check ? `<div class="sys-buttons">${install}${check}</div>` : "";
  }

  switches(machine) {
    const auto = machine.auto || {}, host = escapeHtml(machine.hostId), admin = this.page.admin();
    const line = (id, on, words) => `<div class="sys-turn">${new Switch({ on, label: words, disabled: !admin, attrs: `data-sys-act="auto-${id}" data-sys-id="${host}" data-t="system-driver-auto" data-t-id="${id}"` }).html()}<span>${escapeHtml(words)}</span></div>`;
    const last = auto.lastInstall ? SystemParts.filled("sysDriverAutoLast", { at: escapeHtml(Dating.of(lang).short(auto.lastInstall.at)), version: escapeHtml(SystemDriver.version(auto.lastInstall.version)) }) : "";
    // What the second switch does while nobody looks is said beside it: the starts of a machine stop until its reboot.
    return `<div class="sys-turns">${line("check", !!auto.check, t("sysDriverAutoCheck"))}${line("install", !!auto.install, t("sysDriverAutoInstall"))}<p class="sys-soft">${escapeHtml(t("sysDriverAutoSo"))}</p>`
      + `${last ? `<p class="sys-soft" data-t="system-driver-auto-last">${last}</p>` : ""}${admin ? "" : SystemParts.soft(t("sysDriverAdmin"))}</div>`;
  }

  // ── what a person does
  pressed(act, host) {
    const machine = this.machines.find((one) => one.hostId === host);
    if (act === "host") { this.chosen = host; this.page.paint(); } else if (!machine) return;
    else if (act === "install") void this.install(machine);
    else if (act === "check") void this.check(host);
    else if (act === "auto-check") void this.turn(machine, { check: !machine.auto?.check, install: false });
    else if (act === "auto-install") void this.turn(machine, { check: machine.auto?.install ? !!machine.auto.check : true, install: !machine.auto?.install });
  }

  changed(act, host, control) { if (act === "pick") { this.picks.set(host, control.value); this.page.paint(); } }

  async check(host) {
    this.checking.add(host);
    this.page.paint();
    await this.look(host, true);
    this.checking.delete(host);
    this.page.paint();
  }

  /** The switches as the controller saves them: `install` turns `check` on, and without `check` nothing is installed. The machines are read anew after it: a list asked for before
   *  the press says the switches of before. */
  async turn(machine, wanted) {
    try { await this.page.call("/api/gpu-driver/auto", { method: "POST", body: { hostId: machine.hostId, ...wanted } }); } catch (error) { this.refuse(error); return; }
    await this.fleet.again();
    this.page.paint();
  }

  /** How many assemblies run on the machine now; null while the board's picture is not known. */
  runningOn(host) {
    const { topology } = this.page;
    return topology.known ? ((topology.value.nodes || []).find((one) => one.id === host)?.servers || []).filter((one) => one.phase === "running").length : null;
  }

  async install(machine) {
    const id = machine.hostId, host = machine.name || id, offer = this.offer(id), n = this.runningOn(id);
    if (!offer) return;
    const version = SystemDriver.version(offer.version);
    const lines = [n === null ? "" : n ? t("sysDriverAskRunning", { n }) : t("sysDriverAskNobody"), t("sysDriverAskStarts"), IsolatedWords.text("sysDriverAskReboot", { host })].filter(Boolean);
    if (!(await this.page.ask(lines.join("\n"), { title: IsolatedWords.text("sysDriverAskTitle", { version, host }), confirmLabel: t("sysDriverAskDo"), danger: false }))) return;
    this.over.delete(id);
    try {
      const job = await this.page.call("/api/gpu-driver/update", { method: "POST", body: { hostId: id, package: offer.package, version: offer.version } });
      this.asked.set(id, version);
      this.progress.follow(id, job);
      this.page.paint();
    } catch (error) {
      this.refuse(error);
      // What was offered has moved on, or an install is under way already: the machine is looked at anew, and what it says is drawn.
      await this.look(id, true);
    }
  }
}
