// The POST confirms membership only. A later GET owns the process state and all new admission decisions.
import { errorWords, t } from "./i18n.js";
import { isUnread } from "./utils.js";

export class OnDemandTransfer {
  constructor(view, move, body) {
    Object.assign(this, { view, move, body });
  }

  static recorded(result, id, ids, on) {
    return result?.groupId === id && result.on === on && Array.isArray(result.cellIds)
      && result.cellIds.length === ids.length && new Set(result.cellIds).size === ids.length
      && ids.every(cell => result.cellIds.includes(cell));
  }

  committed(result) {
    const { cellId, fromGroupId, toGroupId, expected } = this.body;
    return result?.ok === true && result.committed === true && result.cellId === cellId
      && typeof result.revision === "string" && !!result.revision && ["none", "pending", "stopping"].includes(result.transition)
      && OnDemandTransfer.recorded(result.from, fromGroupId, expected.from.cellIds.filter(id => id !== cellId), expected.from.on)
      && OnDemandTransfer.recorded(result.to, toGroupId, [...expected.to.cellIds, cellId], expected.to.on);
  }

  apply(result) {
    const { cellId, fromGroupId, toGroupId } = this.body;
    const member = this.move.source.member(cellId);
    const cells = new Map([...this.move.source.cells, ...this.move.group.cells].map(c => [c.cellId, c]));
    const answer = this.view.read()?.answer;
    if (!Array.isArray(answer?.groups)) return;
    const groups = answer.groups.map(group => {
      const recorded = group.id === fromGroupId ? result.from : group.id === toGroupId ? result.to : null;
      if (!recorded) return group;
      const next = recorded.cellIds.map(id => id !== cellId ? cells.get(id) : {
        cellId, name: member.name, output: member.output, run: { revision: result.revision, state: "unknown", card: null },
        transition: result.transition,
      });
      return { ...group, cells: next, on: recorded.on, transfers: [], admits: [], switch: null };
    });
    this.view.publish({ ...answer, groups });
    this.view.redraw();
  }

  static async reconcile(view, changed) {
    const fresh = await view.refresh().catch(() => false);
    if (changed) await view.reread();
    return !!fresh && !view.list(view.node()).membership.problem;
  }

  async send() {
    let result;
    let refusal = "";
    try {
      result = await this.view.write("/api/on-demand/group/transfer", this.body);
      if (result?.committed === false) refusal = errorWords(result);
    } catch (error) {
      if (error?.data?.committed === false || isUnread(error?.data) || [401, 403].includes(error?.status)) refusal = errorWords(error);
    }
    const saved = this.committed(result);
    if (saved) this.apply(result);
    const fresh = await OnDemandTransfer.reconcile(this.view, saved || !refusal);
    if (refusal) return { saved, refusal };
    if (!saved && !fresh) return { saved, refusal: t("buildMoveUnknown") };
    return { saved };
  }
}
