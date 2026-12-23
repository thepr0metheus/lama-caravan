// #733/#734. One decision for a drag: over a group, let go, and once more after the question.
// An ordinary add is never a fallback for a transfer.
import { OnDemand } from "./on-demand.js";
import { errorWords, t } from "./i18n.js";

export class OnDemandMove {
  constructor(list, cellId, group, way, running) {
    this.list = list;
    this.cellId = cellId;
    this.group = group;
    this.way = way;
    this.source = way === "out" && group.member(cellId) ? group : list.groups.find(g => g.member(cellId) && !g.member(cellId).gone);
    this.transfer = !!this.source && way === "in" && this.source.id !== group.id;
    this.out = way === "out";
    this.same = !this.out && this.source?.id === group.id;
    this.running = running;
  }

  get preview() {
    if (!this.transfer) return this.group.admitOf(this.cellId);
    const entries = this.group.raw.transfers;
    if (!Array.isArray(entries)) return null;
    const matches = entries.filter(p => p?.cellId === this.cellId && p.fromGroupId === this.source.id);
    return matches.length === 1 ? matches[0] : null;
  }

  static matches(group, snapshot) {
    return group.launchKey && group.on === snapshot?.on && group.cards.length <= 2 && new Set(group.cards).size === group.cards.length
      && JSON.stringify(group.cards) === JSON.stringify(snapshot.cards)
      && JSON.stringify(group.cells.map(c => c.cellId)) === JSON.stringify(snapshot.cellIds);
  }

  get validExpected() {
    const e = this.preview?.expected;
    const run = this.source.member(this.cellId)?.run;
    return e && typeof e.hostId === "string" && run?.revision === e.revision
      && OnDemand.hostKey(e.hostId) === OnDemand.hostKey(this.list.node.id)
      && OnDemandMove.matches(this.source, e.from) && OnDemandMove.matches(this.group, e.to)
      && (e.runningCard === null || (Number.isInteger(e.runningCard) && e.runningCard >= 0))
      && (e.revision === null || (typeof e.revision === "string" && e.revision.length > 0));
  }

  get decision() {
    if (this.same) return "same";
    if (this.list.membership.problem || this.list.said?.error || this.group.unreadable) return "refresh";
    if (this.out) return this.source?.id === this.group.id ? "ok" : "refresh";
    if (this.transfer && this.list.said?.extended === false) return "reading";
    if (this.transfer && this.list.said?.answer?.transferVersion !== 1) return "unsupported";
    const preview = this.preview;
    if (!preview) return "refresh";
    if (preview.may === false) return "no";
    if (preview.may !== true || (this.transfer && !this.validExpected)) return "refresh";
    return "ok";
  }

  get reason() {
    if (!this.out && !this.transfer && !this.preview) return t("onDemandListAdmitsUnknown");
    if (this.decision === "reading") return t("onDemandReading");
    if (this.decision === "unsupported") return t("buildMoveUnsupported");
    if (this.decision === "no" && (this.preview.key || this.preview.error)) return errorWords(this.preview);
    return t("onDemandTransferChanged", { cell: this.cellId });
  }

  get command() {
    const { cellId, group, source } = this;
    if (this.transfer) return ["transfer", { cellId, fromGroupId: source.id, toGroupId: group.id, expected: this.preview?.expected }];
    return [this.out ? "remove" : "add", { groupId: group.id, cellId }];
  }

  // Re-read after the question. A new poll with the same facts must not cancel the move.
  stamp(view) {
    const facts = view.facts?.(this.cellId);
    const server = this.list.node.servers?.find(s => s.cellId === this.cellId);
    const run = this.source?.member(this.cellId)?.run;
    return JSON.stringify([this.list.node.id, view.selection?.(), this.decision, this.command, this.group.launchKey, this.source?.launchKey,
      this.group.on, this.group.cards, this.group.cells.map(c => c.cellId), run?.state, run?.card, run?.revision,
      server?.phase || server?.status?.phase, !!server, facts?.group, facts?.motion, facts?.phase, this.list.node.waiting]);
  }

  get runs() {
    if (this.transfer) return this.preview.expected.runningCard !== null;
    if (this.source?.member(this.cellId)?.gone) return false;
    const run = this.source?.member(this.cellId)?.run;
    return run ? run.state !== "stopped" : this.running;
  }

  card(group) {
    if (!group) return t("buildOutside");
    const names = group.cards.map(i => this.list.node.gpus?.find(g => g.index === i)?.name).filter(Boolean);
    const state = group.on === null ? t("unknown") : t(group.on ? "onDemandListOn" : "onDemandListOff");
    return [group.cardWords, ...names, state].join(" · ");
  }

  question(view) {
    const id = this.cellId;
    const name = view.name?.(id) || this.source?.member(id)?.name || this.preview?.name || id;
    const label = name === id ? id : name + " · " + id;
    const target = this.out ? null : this.group;
    const route = t("buildMoveRoute", { from: this.card(this.source), to: this.card(target) });
    let effect = t(target?.on ? "buildMoveIdle" : "buildMoveStayIdle");
    if (this.out && this.runs) {
      const next = this.group.on && this.group.cells.some(c => !c.gone && c.cellId !== id);
      effect = t(next ? "onDemandOutAsk" : "onDemandOutAskLast", { name: label, card: this.group.cardWords });
    } else if (this.runs) effect = t(this.group.on === false ? "buildMoveStop" : "buildMoveRestart");
    if (target?.on === false) effect = t("buildMoveOff") + " " + effect;
    const title = t(this.out ? "onDemandOutAskTitle" : "onDemandListTransferIn");
    const confirmLabel = this.out ? t(this.runs ? "onDemandOutAskPress" : "onDemandListTransferOut") : t("onDemandListTransferIn");
    return view.ask([label, route, effect].join("\n"), { title, confirmLabel });
  }
}
