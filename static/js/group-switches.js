// «Switch on» of an on-demand group on Routing (issue #754): the press of the list of groups on a machine's page (on-demand-view.js), with its refusal
// and the same two ways out of it, where the tile of the group's card stands. A group is switched off, filled and set on the machine's page alone.
//
// One view of the groups for each machine, made when its group is first drawn or pressed: what a press left behind — that it is on the wire, that it
// was refused, that the refusal has ways out — is kept in it between two drawings of the page.
import { t } from "./i18n.js";
import { OnDemand, OnDemandWaits } from "./on-demand.js";
import { OnDemandList } from "./on-demand-list.js";
import { OnDemandView } from "./on-demand-view.js";
import { escapeHtml } from "./utils.js";

export class GroupSwitches {
  /**
   * @param doc the page
   * @param read () → the reading of the groups as the polling holds it
   * @param admin () → whether the account may switch a group: nobody else is offered a press
   * @param write (path, body) → the controller's answer
   * @param refresh, reread the groups, and the machines, read again after a press
   * @param redraw the page writes what changed
   */
  constructor(page) {
    Object.assign(this, page);
    this.views = new Map();
  }

  viewOf(hostId) {
    const key = OnDemand.hostKey(hostId), { doc, read, admin, write, refresh, reread, redraw } = this;
    if (!this.views.has(key)) this.views.set(key, new OnDemandView({ doc, read, admin, write, refresh, reread, redraw, node: () => ({ id: hostId }) }));
    return this.views.get(key);
  }

  /** «Switch on» of a group that is off. "" — the account may not, or the refusal offers its ways out in the button's place. `hook` — the button's own
   *  name for the tests, where the page has two of them for one group. */
  buttonHtml(group, { hook = "on-demand-list-switch", text = t("pbTileOn") } = {}) {
    if (!this.admin() || this.waysHtml(group)) return "";
    const id = escapeHtml(group.id), busy = this.viewOf(group.hostId).listBusy.has(OnDemandList.groupKey(group.id));
    return `<button type="button" class="pb-tile-on" data-od-list-press="switch" data-od-list-group="${id}" data-od-list-on="true" data-t="${hook}" data-t-id="${id}"`
      + ` aria-label="${escapeHtml(`${t("pathEnableGroup")} · ${group.cardWords}`)}"${busy ? " disabled" : ""}>${escapeHtml(text)}</button>`;
  }

  /** Why the last «Switch on» of `group` was refused, in the words of the machine's page; "" — it was not, what held the card has left, or the group
   *  came on since, by whoever's press: then the refusal is over for good, with its ways out, as the view ends its words (#737). */
  refusal(group) {
    const view = this.viewOf(group.hostId), words = view.switchRefusal(group.id);
    if (group.on) view.listBlocked.delete(group.id);
    if (group.on !== false) return "";
    if (!view.listBlocked.has(group.id)) return words;
    return group.heldBy.length ? t("onDemandListHeld", { held: OnDemandWaits.heldWords(group.heldBy) }) : "";
  }

  /** The two ways out of a refusal for the one assembly outside the group that holds its card: take it into the group, or stop it; then the group is
   *  switched on. "" — nothing was refused so, several hold the card, or the account may not. */
  waysHtml(group) {
    const view = this.viewOf(group.hostId), holder = group.onlyHolder;
    if (!this.admin() || group.on !== false || !holder || !view.listBlocked.has(group.id)) return "";
    return view.list({ id: group.hostId }).recover(group, holder, view.listBusy.has(OnDemandList.groupKey(group.id)));
  }

  /** A press of «Switch on» or of a way out, wherever on the page it stands. */
  async press(button) {
    const { odListPress, odListGroup } = button.dataset;
    const group = OnDemand.of(this.read()?.answer).groups.find((one) => one.id === odListGroup);
    if (!group || !this.admin() || button.disabled) return false;
    const took = await OnDemandView.LIST_PRESSES[odListPress](this.viewOf(group.hostId), button.dataset);
    this.land(group.id);
    return took;
  }

  /** The pressed button is gone with what it did, and the keyboard with it: it goes on to what the group's tile offers now, else to the tile. */
  land(groupId) {
    const { doc } = this;
    if (doc.activeElement && doc.activeElement !== doc.body) return;
    const own = (mark) => [...doc.querySelectorAll(`[data-${mark}]`)].find((el) => el.getAttribute(`data-${mark}`) === groupId && !el.disabled);
    (own("od-list-group") || own("pb-tile-group"))?.focus({ preventScroll: true });
  }
}
