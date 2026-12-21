import { CellCall } from "./cell-call.js";
import { OnDemandMove } from "./on-demand-move.js";
import { CaravanIcon } from "./caravan-icons.js";
// #455, #467, #659. MachineRack lists each group member once, including a member holding two cards.
// The host's spare cards can form a group singly or in pairs. The controller decides admission.
// The list shares the rack's rowOf and reads the switch, holders and refusals from OnDemandGroup.
// Absences are said, never drawn as a normal value: groups not read yet, or a controller that does not answer, are a line of their own where
// the groups stand — not a machine with no group and no press to make one; a start nobody measured is said as not measured, never ≈0; a proxy
// that says nothing is a queue not counted, not a queue of nobody; an assembly the group names and the fleet does not have is said gone.
//
// #733. A drag annotates the existing sections. A target never displaces a row or owns a list key.
import { OnDemandGroup, OnDemandMembership, OnDemandWaits } from "./on-demand.js";
import { Button, Menu, Meter, RackLegend, Switch } from "./ui-parts.js";
import { errorWords, t } from "./i18n.js";
import { OnDemandMember } from "./on-demand-member.js";
import { OnDemandCeilings } from "./on-demand-ceilings.js";
import { OnDemandNameClock } from "./on-demand-name-clock.js";
export { OnDemandMember, OnDemandCeilings };
import { escapeHtml } from "./utils.js";

/** The groups of one machine in the list beside its lanes: the items the list draws after its own sections, and the members it leaves to them.
 *  Made anew for every drawing of the page (topology-nodes.js machineHeadOf, by on-demand-view.js `list`), from the reading the polling holds
 *  and what the page holds between two drawings: which panel stands open, what is typed in it, which press is on the wire, what was refused,
 *  and the assembly the rack's drag carries. */
export class OnDemandList {
  static SERIES = [4, 2];

  /**
   * @param groups the machine's groups (OnDemand.forHost), in the order the controller made them
   * @param said the reading as the polling holds it (state.js `latestOnDemand`): nothing — none came back yet; `{answer: null, error}` — the
   *   controller never answered; `{answer}` — read
   * @param node the machine's node: its id and its cards (`gpus`)
   * @param admin whether the account may change groups: a viewer reads the groups with no press drawn
   * @param panels the ids of the groups whose panel of figures stands open
   * @param typed a group's id → the figures typed in its panel and not saved yet, `{sliceMinutes, waitSeconds}` as the fields hold them
   * @param busy the keys of the presses on the wire (`groupKey`, `addKey`)
   * @param words a press's key → the words of its last refusal, until the next press
   * @param blocked the groups whose last switch was refused because an outside assembly held the card
   * @param openMenu the id of the menu the operator opened; `choice` is its choice of transfers, or null
   * @param name names an assembly as the machine page names it
   * @param refusal the last refused drop, kept across redraws until dismissal or another transfer
   * @param carry the assembly the rack's drag carries and the place under the pointer (on-demand-drop.js OnDemandCarry); null while none is
   * @param facts (cellId) → the assembly as the page holds it, with its saved `slotConfig`: the config the ceiling of a standing row is asked of
   * @param ceilings the page's OnDemandCeilings: where the ceilings of the standing rows are asked and kept; none — no row says a ceiling
   */
  constructor({ groups = [], said = null, node = null, admin = false, panels = new Set(), typed = new Map(), busy = new Set(), words = new Map(),
                blocked = new Set(), openMenu = "", choice = null, name = null, carry = null, refusal = null, facts = null, ceilings = null } = {}) {
    Object.assign(this, { groups: Array.isArray(groups) ? groups : [], said, node: node || {}, admin: !!admin, panels, typed, busy, words,
                          blocked, openMenu, choice, name, carry, refusal, facts, ceilings });
    this.membership = new OnDemandMembership(this.groups, said?.answer);
    this.reports = new Map();
    for (const group of this.groups) {
      if (group.unreadable) continue;
      for (const cell of group.cells) {
        if (cell.gone || this.membership.repeated.has(cell)) continue;
        const missing = said?.answer?.transferVersion === 1 && !cell.run;
        this.reports.set(cell.cellId, missing ? { ...cell, run: { state: "unknown", card: null } } : cell);
      }
    }
  }

  /** Whether the list takes an assembly into its groups and out of them (issue #456): an administrator's, its groups read, one of them
   *  readable. One rule for the drag that carries an assembly here (on-demand-drop.js OnDemandDrop.carries) and for the grip its rows wear
   *  (machine-head.js MachineRack). */
  get carriable() {
    return this.admin && !this.membership.problem && this.groups.length > 0;
  }

  /** Whether the row of the assembly `cellId` is the one being carried: it stays where it stood, faint, until the drop. */
  carried(cellId) {
    return !!this.carry && this.carry.cellId === String(cellId ?? "");
  }

  /** The lock for a group's writes, and the feedback key for its figures, delete and drag. */
  static groupKey(groupId) {
    return `group:${groupId}`;
  }

  static switchKey(groupId) { return `switch:${groupId}`; }

  static menuKey(groupId) { return `menu:${groupId}`; }

  /** The key of the press that makes a group on card `card` of machine `hostId`: a refusal stands on the page of the machine it was asked for. */
  static addKey(hostId, card) {
    return `add:${hostId}|${card}`;
  }

  /** How far the reading came: `read`, `reading` (nothing back yet) or `silent` (the controller never answered; an answer once had is kept). */
  get reading() {
    if (!this.said) return "reading";
    return this.said.answer ? "read" : "silent";
  }

  /** The assemblies the groups take out of the list's own sections: every one a group of this machine names and the fleet still has. */
  members() {
    return this.membership.ids;
  }

  /** The machine's cards no group holds, in the order the machine reported them: one press each makes a group there. */
  freeCards() {
    const held = new Set(this.groups.flatMap((group) => group.cards.map(String)));
    return (this.node.gpus || []).map((gpu) => gpu?.index).filter((index) => index !== undefined && index !== null && !held.has(String(index)))
      .map(String);
  }

  /** The colour follows the group's place in the machine's list, including groups switched off. */
  series(group) {
    return OnDemandList.SERIES[this.groups.indexOf(group) % OnDemandList.SERIES.length];
  }

  /** The card's group colour while it is on, and the name of its first resident with the count of residents. */
  cardGroup(index) {
    const card = Number(index);
    const group = this.groups.find((one) => one.cards.includes(card));
    if (!group) return null;
    const labelSeries = group.on === true ? this.series(group) : null;
    const holders = group.lanes.find((lane) => lane.card === card)?.holders;
    if (!holders?.length) return { labelSeries };
    const count = t("machineHolders", { count: holders.length });
    const first = group.name(holders[0].cellId);
    return { labelSeries, caption: first ? `${count} · ${first}` : count };
  }

  /** The assemblies of a group in the order they stand in the list (OnDemandMember.ORDER), and in the controller's order within one state. */
  ordered(group) {
    return group.cells.filter(cell => !this.membership.repeated.has(cell))
      .map(cell => new OnDemandMember(group, cell.gone ? cell : this.reports.get(cell.cellId))).sort((a, b) => a.rank - b.rank);
  }

  /** The groups at the top of the drawer (RackLegend rows): per group its head, its assemblies and its foot, then the presses that make a
   *  group. `rowOf(cellId)` — the list's own row of an assembly, null where the machine lists none; `cardOf(index)` — a card as the lanes name it.
   *  A machine that reported no card says nothing here while nothing is read: no group can share what it does not have. */
  items({ rowOf = () => null, cardOf = (index) => `GPU ${index}` } = {}) {
    const reading = this.reading;
    if (reading !== "read") return (this.node.gpus || []).length ? [this.noteItem(reading)] : [];
    const groups = this.groups.flatMap((group) => this.groupItems(group, rowOf, cardOf));
    if (!this.admin || this.membership.problem) return groups;
    const free = this.freeCards();
    const pairs = free.flatMap((card, i) => free.slice(i + 1).map((second) => `${card},${second}`));
    return [...groups, ...[...free, ...pairs].map((card) => this.addItem(card, cardOf))];
  }

  /** The header anchors a frame around the entire section, even when its rows are folded away. */
  groupItems(group, rowOf, cardOf) {
    const members = group.unreadable ? [] : this.ordered(group);
    const drag = this.carry?.list ? this.carry.at(this.carry.over, this) : this.carry;
    const verdict = this.carriable && !group.unreadable ? drag?.verdict(group) : null;
    const target = verdict && verdict !== "same" ? this.dropItem(group, members.length, verdict, drag) : null;
    const head = this.headItem(group, cardOf, target);
    return [head, ...members.map(member => this.memberItem(member, rowOf)), this.endItem(group, head.warning)];
  }

  /** An item of the group's section: its look a class of the list's own (`top`, `in`, `end`: machine.css draws the section's frame by them), and
   *  the group named on it, so the section can be read as one. */
  static itemOf(group, kind, item) {
    const mark = `data-od-list-group="${escapeHtml(group.id)}"`;
    return { ...item, itemCls: `on-demand-list-item on-demand-list-item--${kind}`, itemAttrs: [item.itemAttrs, mark].filter(Boolean).join(" ") };
  }

  /** The head of a group and its controls. The key includes the markup so the live patch sees a switch made on another page. */
  headItem(group, cardOf, target) {
    const id = escapeHtml(group.id);
    const card = group.cards.map((index) => cardOf(index)).join(", ");
    const color = Meter.classes("ui-lane-c", { series: this.series(group) }, "On-demand group");
    const cap = `<span class="on-demand-list-cap" title="${escapeHtml(card)}">`
      + `${card ? `<b class="${color}">${escapeHtml(card)}</b>` : ""}</span>`;
    const broken = group.unreadable ? `<p class="on-demand-list-words">${escapeHtml(t("onDemandBroken", { why: group.unreadable }))}</p>` : "";
    const refused = this.words.get(OnDemandList.groupKey(group.id));
    const words = refused ? `<p class="on-demand-list-words" role="alert" data-t="on-demand-list-refused" data-t-id="${id}">${escapeHtml(refused)}</p>` : "";
    const press = this.admin && !group.unreadable;
    const state = group.on === null ? "unknown" : group.on ? "on" : "off";
    const busy = this.busy.has(OnDemandList.groupKey(group.id));
    const status = group.unreadable ? null : this.status(group, card, state, press, busy);
    const menu = press ? this.menu(group, card, busy) : null;
    const notice = press && !this.carry && this.refusal ? this.refusal.html(group, card) : "";
    const fold = `<button type="button" class="build-fold" data-build-fold="${id}" aria-expanded="true">`
      + CaravanIcon.html("down") + CaravanIcon.html("gpu") + cap + `<span data-build-count>${group.cells.length}</span></button>`;
    const top = fold + (status?.switch || "");
    const line = status?.line || "";
    const heading = `<div class="on-demand-list-line">${top}${menu?.html() || ""}</div>`;
    const html = `<div class="on-demand-list-top" data-t="on-demand-list-group" data-t-id="${id}">`
      + `${heading}${press && this.panels.has(group.id) ? this.panel(group) : ""}${broken}${words}${notice}${target?.html || ""}</div>`;
    const key = `od:${group.id}:${group.sliceMinutes}:${group.waitSeconds}:${RackLegend.sum(top + line + (menu?.contentHtml() || "") + broken + words + notice)}`;
    return OnDemandList.itemOf(group, "top", { key, html, target, warning: line });
  }

  /** The state and what a switch would do, with the refusal and recovery choices beside the switch. */
  status(group, card, state, press, busy) {
    const id = escapeHtml(group.id);
    const name = t("onDemandListGroup", { card });
    const stateWord = state === "unknown" ? "" : t(group.on ? "onDemandListOn" : "onDemandListOff");
    const summary = state === "unknown" ? t("onDemandListSwitchUnknown")
      : t(group.on ? "onDemandListOnState" : "onDemandListOffState", { card: group.cardWords });
    const toggle = press && state !== "unknown" ? new Switch({
      on: group.on, busy, disabled: busy, label: name, title: summary,
      attrs: `data-od-list-press="switch" data-od-list-group="${id}" data-od-list-on="${!group.on}" data-t="on-demand-list-switch" data-t-id="${id}"`,
    }).html() : "";
    const mark = stateWord ? `<span class="on-demand-list-switch" data-od-list-state="${state}">${toggle}<span>${escapeHtml(stateWord)}</span></span>` : "";
    const holders = group.heldBy.filter(holder => {
      const cell = this.reports.get(holder.cellId);
      return cell?.run?.state !== "unknown" || Number(cell.queue?.running) > 0;
    });
    const held = holders.length ? t("onDemandListHeld", { held: OnDemandWaits.heldWords(holders) }) : "";
    const refused = this.words.get(OnDemandList.switchKey(group.id));
    const line = refused || held || (state === "unknown" ? summary : "");
    const holder = press && group.on === false && this.blocked.has(group.id) ? group.onlyHolder : null;
    return { switch: mark,
      line: (line ? `<p class="${refused || held ? "on-demand-list-words" : "on-demand-list-empty"}" data-t="on-demand-list-status"`
        + ` data-t-id="${id}" data-t-state="${state}"${refused ? ' role="alert"' : ""}>${escapeHtml(line)}</p>` : "")
        + (holder ? this.recover(group, holder, busy) : "") };
  }

  recover(group, holder, busy) {
    const id = escapeHtml(group.id);
    const cell = escapeHtml(holder.cellId);
    const press = (action, text, disabled = false, detail = "") => new Button({ text, disabled: busy || disabled, title: detail,
      attrs: `data-od-list-press="${action}" data-od-list-group="${id}" data-od-list-cell="${cell}"` }).html();
    const admit = group.admitOf(holder.cellId);
    const take = admit ? press("take-and-switch", t("onDemandListTakeOn"), admit.may !== true, admit.may === true ? "" : errorWords(admit)) : "";
    return `<div class="on-demand-list-recovery">${take}${press("stop-and-switch", t("onDemandListStopOn"))}</div>`;
  }

  /** The menu keeps the current choice under its own group. Candidate refusals are already in the group reading. */
  menu(group, card, busy) {
    const id = escapeHtml(group.id);
    const label = t("onDemandListGroup", { card });
    const open = this.openMenu === group.id;
    const way = this.carriable && open && this.choice?.groupId === group.id ? this.choice.way : null;
    const error = this.words.get(OnDemandList.menuKey(group.id));
    const attrs = `data-t="on-demand-list-menu" data-t-id="${id}"`;
    if (way) {
      const action = t(way === "in" ? "onDemandListTransferIn" : "onDemandListTransferOut");
      return new Menu({ label: `${action} · ${label}`, attrs, open, error, ...this.choices(group, way, label, busy) });
    }
    const figures = t("onDemandListFiguresTitle", { slice: t("onDemandMinutes", { n: group.sliceMinutes }),
                                                    wait: t("pbQueueSec", { n: String(group.waitSeconds) }) });
    return new Menu({ label, attrs, open, items: [
      { text: t("onDemandListFigures"), title: figures, disabled: busy,
        attrs: `data-od-list-press="figures" data-od-list-group="${id}" data-t="on-demand-list-figures" data-t-id="${id}"` },
      this.transferItem(group, t("onDemandListTransferIn"), label, "choose-in", { disabled: busy || !this.carriable }),
      this.transferItem(group, t("onDemandListTransferOut"), label, "choose-out", { disabled: busy || !this.carriable }),
      "-",
      { text: t("onDemandListDelete"), title: t("onDemandListDeleteTitle"), danger: true, disabled: busy,
        attrs: `data-od-list-press="delete" data-od-list-group="${id}" data-t="on-demand-list-delete" data-t-id="${id}"` },
    ] });
  }

  incoming(group) {
    const candidates = new Map((group.admits || []).map(row => [String(row.cellId), row]));
    for (const source of this.groups) {
      if (source.id === group.id) continue;
      for (const cell of source.cells) {
        if (cell.gone) continue;
        const move = new OnDemandMove(this, cell.cellId, group, "in");
        candidates.set(cell.cellId, { cellId: cell.cellId, name: cell.name, may: move.decision === "ok", error: move.reason });
      }
    }
    return candidates.size ? [...candidates.values()] : group.admits;
  }

  rowActions(cellId) {
    if (!this.carriable) return [];
    return this.groups.filter(group => !group.unreadable).map(group => {
      const inside = !!group.member(cellId);
      const move = new OnDemandMove(this, cellId, group, inside ? "out" : "in");
      const label = t(inside ? "onDemandListTransferOut" : "onDemandListTransferIn");
      const text = inside ? label : label + " · " + move.card(group);
      const detail = move.decision === "ok" ? "" : move.reason;
      return { text, detail, disabled: this.busy.has(OnDemandList.groupKey(group.id)),
        attrs: `data-od-list-press="row-${move.way}" data-od-list-group="${escapeHtml(group.id)}" data-od-list-cell="${escapeHtml(cellId)}"` };
    });
  }

  choices(group, way, label, busy) {
    const inside = way === "out";
    const rows = inside ? group.cells : this.incoming(group);
    const items = [this.transferItem(group, t("onDemandListMenuBack"), label, "choose-back", { disabled: busy })];
    if (!rows?.length) return { items, note: t(rows === null ? "onDemandListAdmitsUnknown" : "onDemandListNoChoices") };
    for (const row of rows) {
      const cell = String(row.cellId);
      const name = this.name?.(cell) || row.name || cell;
      const text = name === cell ? cell : name + " · " + cell;
      const detail = inside ? String(row.gone || "") : row.may === true ? "" : errorWords(row);
      items.push(this.transferItem(group, text, label, inside ? "move-out" : "move-in",
        { cell, detail, disabled: busy || (!inside && row.may !== true) }));
    }
    return { items };
  }

  transferItem(group, text, label, action, { cell = "", detail = "", disabled = false } = {}) {
    return { text, label: `${text} · ${label}`, detail, disabled,
      attrs: `data-od-list-press="${action}" data-od-list-group="${escapeHtml(group.id)}" data-ui-menu-keep-open`
        + (cell ? ` data-od-list-cell="${escapeHtml(cell)}"` : "") };
  }

  /** The panel of a group's two figures (what the window's «Изменить» held): the figures typed and not saved yet where there are some, else the
   *  group's own; the ranges the controller holds them to (OnDemandGroup.FIGURES). The form is sent by its Save or by Enter (on-demand-view.js). */
  panel(group) {
    const id = escapeHtml(group.id);
    const typed = this.typed.get(group.id) || {};
    const busy = this.busy.has(OnDemandList.groupKey(group.id));
    const field = (name, value, label, note, suffix) => {
      const range = OnDemandGroup.FIGURES[name];
      return `<div class="dlg-field"><span class="dlg-field-label">${escapeHtml(label)}</span><div class="dlg-field-box">`
        + `<input name="${name}" type="number" value="${escapeHtml(String(typed[name] ?? value))}" min="${range.min}" max="${range.max}" required data-od-list-figure="${id}">`
        + `<span class="dlg-field-suffix">${escapeHtml(suffix)}</span></div><p class="dlg-field-note">${escapeHtml(note)}</p></div>`;
    };
    const cancel = new Button({ kind: "quiet", text: t("cancel"), attrs: `data-od-list-press="cancel" data-od-list-group="${id}" data-t="on-demand-list-cancel" data-t-id="${id}"` });
    const save = new Button({ kind: "main", text: t("save"), submit: true, disabled: busy, attrs: `data-t="on-demand-list-save" data-t-id="${id}"` });
    return `<form class="on-demand-list-panel" data-od-list-form="${id}" data-t="on-demand-list-panel" data-t-id="${id}">`
      + field("sliceMinutes", group.sliceMinutes, t("onDemandWinSlice"), t("onDemandWinSliceNote"), t("onDemandMinuteShort"))
      + field("waitSeconds", group.waitSeconds, t("onDemandWinWait"), t("onDemandWinWaitNote"), t("onDemandSecondShort"))
      + `<div class="on-demand-list-panel-foot">${cancel.html()}${save.html()}</div></form>`;
  }

  /** An assembly of the group: the list's own row of it (`rowOf`) with what it does now in its name — or, for one the machine does not
   *  list (the fleet no longer has it, or its machine has not reported it), a row of its name that picks nothing. Its key says whether the row is a
   *  running one or one that stands: the two are drawn differently, and the list's live patch writes an item anew only when its key changes. */
  memberItem(member, rowOf) {
    const gone = member.state === "gone";
    const row = gone ? null : rowOf(member.id);
    const look = row ? (row.idle ? "stand" : "run") : gone ? "gone" : "unlisted";
    const base = row || this.plainRow(member, look);
    // The last scout report may still describe the old process. Only the proxy speaks for its own queue.
    if (member.cell.run?.state === "unknown") {
      const queue = member.group.queue(member.cell);
      const active = new CellCall({ requests: queue?.running, waiting: queue?.waiting });
      base.call = active.calling ? { on: true, words: active.words() } : null;
    }
    if (base.waiting) {
      base.call = null;
      member = new OnDemandMember(member.group, { ...member.cell, run: { state: "unknown" } });
    }
    const callInName = look === "run" && base.call ? member : null;
    const words = gone ? { under: this.goneHtml(member) }
      : { nameHtml: OnDemandList.nameHtml(member, base.name, callInName ? base.call : null, callInName ? base.callAttrs : ""),
          ...(look === "stand" ? { under: this.ceilingHtml(member) } : {}) };
    return OnDemandList.itemOf(member.group, "in", { ...base, callInName, member,
      key: `od:${member.group.id}:${member.id}:${look}`, ...words });
  }

  /** The row of an assembly the machine does not list: its name, or its id where the group names none, and no press on it. */
  plainRow(member, look) {
    const id = escapeHtml(member.id);
    return { name: String(member.cell.name || member.id), figure: "", idle: true, t: "on-demand-list-row", tId: member.id,
             attrs: `data-t="on-demand-list-row" data-t-id="${id}" data-t-state="${look}"` };
  }

  static wordsAttrs(member) {
    const title = member.title;
    return `data-od-list-why="${escapeHtml(member.lineId)}" data-t="on-demand-list-why"`
      + ` data-t-id="${escapeHtml(member.id)}" data-t-state="${member.state}"${title ? ` title="${escapeHtml(title)}"` : ""}`;
  }

  static callTitle(call) {
    return call?.on ? [call.words, call.hint].filter(Boolean).join(" · ") : "";
  }

  static nameHtml(member, name, call, callAttrs) {
    const mode = member.nameMode(call?.on);
    const phase = mode === "cycle" ? OnDemandNameClock.of(document).initial(member.lineId, member.timeMs) : mode;
    const calling = call?.on ? ' data-od-list-calling=""' : "";
    const title = OnDemandList.callTitle(call);
    return `<span class="on-demand-list-name" ${OnDemandList.wordsAttrs(member)} data-od-list-mode="${mode}" data-od-list-phase="${phase}"${calling}>`
      + `<span class="on-demand-list-model">${escapeHtml(name || "")}</span>`
      + `<span class="${OnDemandList.wordsClass(member)}"${callAttrs ? ` ${callAttrs}` : ""}`
      + `${title ? ` title="${escapeHtml(title)}"` : ""} data-od-list-words>${escapeHtml(call?.on ? call.words : member.words)}</span></span>`;
  }

  /** The line below a standing assembly's name that says the memory ceiling its machine will hold it to once it starts (issue #479): what the
   *  machine will LET it hold, not what it holds now — a standing assembly holds nothing, and a line of «from nought to the ceiling» beside
   *  the lanes was read as taken room (#478). The words are the Settings step's own (`RamPlanAsk.ceilingLine`, `RamPlan.ceilingWords`), asked
   *  once through the page's OnDemandCeilings; whether it fits stays the controller's verdict, said in the line's hover. Nothing where the
   *  page cannot ask: a viewer (the question is an administrator's, `POST /api/cell-ram-plan`), no saved config held for the assembly, or no
   *  asking given — never a line that would say «the machine did not answer» of a question nobody sent. */
  ceilingHtml(member) {
    const config = this.facts?.(member.id)?.slotConfig;
    if (!this.admin || !this.ceilings || !config) return "";
    const line = this.ceilings.line(String(this.node.id ?? ""), member.id, config);
    const id = OnDemandCeilings.idOf(String(this.node.id ?? ""), member.id);
    return `<div class="on-demand-list-why" data-od-ceiling="${escapeHtml(id)}" data-t="on-demand-list-ceiling" data-t-id="${escapeHtml(member.id)}"`
      + `${OnDemandList.ceilingMarks(line)}><span data-od-ceiling-words>${escapeHtml(OnDemandList.ceilingText(line))}</span></div>`;
  }

  /** What the line says: the sentence of whose the ceiling is and what the machine lets the assembly hold (`ceilingWords().sized`), or the
   *  state's own word where there is no ceiling. The short «memory ceiling 8.3 GB» would read as a figure of the lane. */
  static ceilingText(line) {
    return OnDemandCeilings.ceilingText(line);
  }

  /** The marks a ceiling line wears and rewrites with its answer: the state, whose the figure is (`data-t-whose`: named, need, promise or
   *  share — the operator's own, the machine's sum of weighed parts, a promise with room above it, the machine's share) and the whole of its
   *  words in the hover. */
  static ceilingMarks(line) {
    const whose = line.words?.whose;
    return ` data-t-state="${escapeHtml(line.state)}"${whose ? ` data-t-whose="${escapeHtml(whose)}"` : ""}${line.title ? ` title="${escapeHtml(line.title)}"` : ""}`;
  }

  /** One the fleet no longer has keeps a line below its name: there is no assembly page with a press to take it out (issue #335). */
  goneHtml(member) {
    const id = escapeHtml(member.id);
    const leave = this.admin ? new Button({ kind: "quiet", text: t("onDemandRowLeave"),
      attrs: `data-od-leave="${id}" data-od-group="${escapeHtml(member.group.id)}" data-t="on-demand-list-leave" data-t-id="${id}"` }).html() : "";
    return `<div class="on-demand-list-why ${OnDemandList.wordsClass(member)}" ${OnDemandList.wordsAttrs(member)}>`
      + `<span data-od-list-words>${escapeHtml(member.words)}</span>${leave}</div>`;
  }

  static wordsClass(member) {
    return `on-demand-list-why--${member.look}`;
  }

  /** The rack supplies the call on readings of its metrics. Between those readings the group beat keeps any call already shown. */
  static paint(el, member, call) {
    const inline = el.dataset.odListMode !== undefined;
    if (inline === (member.state === "gone")) return false; // The next list patch replaces the row with or without its leave button.
    let wrote = false;
    const span = el.querySelector("[data-od-list-words]");
    const wasCalling = el.dataset.odListCalling !== undefined;
    const calling = call?.on ?? wasCalling;
    if (calling !== wasCalling) {
      if (calling) el.dataset.odListCalling = "";
      else delete el.dataset.odListCalling;
      wrote = true;
    }
    if (call) {
      const hint = OnDemandList.callTitle(call);
      if ((span.title || "") !== hint) {
        if (hint) span.title = hint;
        else span.removeAttribute("title");
        wrote = true;
      }
    }
    const words = calling ? (call?.words ?? span.textContent) : member.words;
    if (span.textContent !== words) {
      span.textContent = words;
      wrote = true;
    }
    if (el.dataset.tState !== member.state) {
      el.dataset.tState = member.state;
      wrote = true;
    }
    const title = member.title;
    if ((el.getAttribute("title") || "") !== title) {
      if (title) el.setAttribute("title", title);
      else el.removeAttribute("title");
      wrote = true;
    }
    if (!inline) return wrote;
    const cls = OnDemandList.wordsClass(member);
    if (span.className !== cls) {
      span.className = cls;
      wrote = true;
    }
    const mode = member.nameMode(calling);
    if (el.dataset.odListMode !== mode) {
      el.dataset.odListMode = mode;
      wrote = true;
    }
    return OnDemandNameClock.of(el.ownerDocument).paint(el, mode, member.timeMs) || wrote;
  }

  /** The empty-state words leave room for a drop hint even when there are no assembly rows. */
  endItem(group, warning) {
    const id = escapeHtml(group.id);
    const empty = group.completeMembers && !group.cells.length;
    const words = empty ? `<p class="on-demand-list-empty">${escapeHtml(t("onDemandListEmpty"))}</p>` : "";
    const html = `<div class="on-demand-list-foot" data-t="on-demand-list-end" data-t-id="${id}" data-t-state="${empty ? "empty" : "kept"}">${words}${warning}</div>`;
    return OnDemandList.itemOf(group, "end", { key: `od-end:${group.id}:${empty ? "empty" : "kept"}`, html });
  }

  /** The hint overlays the group's rows. The title gives the full text if the list is too narrow to show it all. */
  dropItem(group, count, state, drag = this.carry) {
    const id = escapeHtml(group.id);
    const over = drag.overs(group, "in");
    const prompt = t(count === 0 && group.on === false ? "onDemandDropEmpty" : "onDemandDropHere");
    const words = over ? drag.inWords(group) : prompt;
    const title = (over && drag.inTitle(group)) || words;
    const message = over
      ? `<span class="on-demand-drop-notice" role="status">${escapeHtml(words)}</span>` : `<span class="build-target-prompt">${escapeHtml(words)}</span>`;
    const html = `<div class="on-demand-list-drop" data-od-drop="${id}" data-t="on-demand-list-drop" data-t-id="${id}" data-t-state="${state}"`
      + `${over ? " data-od-over" : ""} title="${escapeHtml(title)}">${over ? "" : `<b aria-hidden="true">${CaravanIcon.html("add")}</b> `}${message}</div>`;
    return { key: `od-drop:${group.id}:${state}`, html };
  }

  /** Only a current member can leave. The outside section holds no destination group of its own. */
  outsideTarget() {
    const group = this.carriable && this.carry?.from(this.groups);
    if (!group) return null;
    const id = escapeHtml(group.id);
    const over = this.carry.overs(group, "out");
    const words = escapeHtml(this.carry.outWords(group));
    const text = over ? `<span class="on-demand-drop-notice" role="status">${words}</span>` : `<span class="build-target-prompt">${words}</span>`;
    const html = `<div class="on-demand-list-out" data-od-drop-out="${id}" data-t="on-demand-list-out" data-t-id="${id}" data-t-state="${over ? "over" : "away"}"`
      + `${over ? " data-od-over" : ""}>${text}</div>`;
    return { key: `od-out:${group.id}`, html };
  }

  /** The press that makes a group on card `card`, named as the lanes name it, with the words of its last refusal under it. */
  addItem(card, cardOf) {
    const host = String(this.node.id ?? "");
    const key = OnDemandList.addKey(host, card);
    const name = String(card).split(",").map((one) => cardOf(one)).join(" + ");
    const button = new Button({ kind: "quiet", icon: "plus", text: t("onDemandListGroup", { card: name }), title: t("onDemandListAddTitle", { card: name }),
      disabled: this.busy.has(key),
      attrs: `data-od-list-press="add" data-od-list-host="${escapeHtml(host)}" data-od-list-card="${escapeHtml(card)}" data-t="on-demand-list-add" data-t-id="${escapeHtml(card)}"` });
    const refused = this.words.get(key);
    const words = refused ? `<p class="on-demand-list-words" role="alert" data-t="on-demand-list-add-refused" data-t-id="${escapeHtml(card)}">${escapeHtml(refused)}</p>` : "";
    return { key: `od-add:${card}`, html: `<div class="on-demand-list-add">${button.html()}${words}</div>`, itemCls: "on-demand-list-item on-demand-list-item--add" };
  }

  /** Where the groups stand while they are not read: that they are being read, or that the controller does not answer — never the look of a
   *  machine with no group. */
  noteItem(reading) {
    const words = reading === "reading" ? t("onDemandReading") : t("onDemandNoAnswer", { error: String(this.said?.error || "") });
    return { key: `od-note:${reading}`, html: `<p class="ui-legend-empty on-demand-list-note" data-t="on-demand-list-note" data-t-state="${reading}">${escapeHtml(words)}</p>` };
  }
}
