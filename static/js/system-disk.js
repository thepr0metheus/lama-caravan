// The row «Models' disk» of /system (#768): how much room the disk of the models' folder has, what the rest of it holds, and the window that frees some. The page of before said
// the disk's figures under «Controller», beside the version and the proxy, and what of it could go was behind a button among them.
import { DiskShare } from "./disk-share.js";
import { FreeSpace } from "./free-space.js";
import { FreeSpaceWindow } from "./free-space-window.js";
import { t } from "./i18n.js";
import { SystemParts, SystemRow } from "./system-row.js";
import { SystemSizes } from "./system-sizes.js";
import { Button } from "./ui-parts.js";
import { UnreadSettings } from "./unread-settings.js";
import { escapeHtml } from "./utils.js";

export class SystemDisk extends SystemRow {
  constructor(page) {
    super(page);
    this.freeing = new FreeSpaceWindow(this);
    this.counted = { of: null, space: null };   // the files as models, made once for one answer: the window draws them at every letter typed
  }

  get id() { return "disk"; }
  get name() { return t("sysRowDisk"); }

  /** The room is the controller's own measure. What lies on the disk is read apart: while that is not known the row still says how much is free. */
  get readings() { return [this.page.controller]; }

  get disk() { return this.page.controller.value.disk || {}; }

  facts() {
    const said = super.facts();
    if (said.unread) return said;
    return { ...said, measured: !this.disk.error && Number(this.disk.totalGb) > 0, freeGb: Number(this.disk.freeGb) || 0 };
  }

  /** Why nobody can say which files the assemblies need; "" where the controller said it. The one place this page asks it: a list whose owners are not known names no file as
   *  one that may go. */
  get unknown() { const { files } = this.page; return files.known ? SystemDisk.unsaid(files.value) : files.words; }

  /** The same of an answer the controller gave. */
  static unsaid(said) { return said.ok === false ? t("sysDiskNoFolder") : UnreadSettings.mainOf(said); }

  /** The files as models in their groups; null while it is not known whose they are. */
  get space() { return this.unknown ? null : this.listed; }

  /** The same by the last answer, whatever was refused since: a person who picks files in the window keeps the list, what is ticked and what is typed. */
  get listed() {
    const said = this.page.files.value;
    if (!said || SystemDisk.unsaid(said)) return null;
    if (this.counted.of !== said) this.counted = { of: said, space: new FreeSpace(said.files || []) };
    return this.counted.space;
  }

  /** The disk with these files on it. */
  shareOf(space) { return new DiskShare(this.disk, space); }
  get share() { return this.shareOf(this.space); }

  line(state) {
    if (state === "unmeasured") return `<span>${escapeHtml(t("sysDiskUnmeasured"))}</span>`;
    const { free, total } = this.share;
    const words = state === "low"
      ? SystemParts.filled("sysDiskOf", { room: `<b class="is-bad">${escapeHtml(t("sysDiskLow", { free: SystemSizes.figure(free) }))}</b>`, total: escapeHtml(SystemSizes.gb(total)) })
      : escapeHtml(t("sysDiskRoom", { free: SystemSizes.figure(free), total: SystemSizes.figure(total) }));
    return `${this.share.bar()}<span>${words}</span>`;
  }

  /** The window stands open over the page, so its button stays with the row open: what it does is not in the row. */
  action(state) {
    if (state === "unmeasured" || !this.page.admin() || !this.space) return "";
    return new Button({ text: t("sysFreeOpen"), attrs: 'data-sys-act="free-space" data-t="system-free-space-open"' }).html();
  }

  body(state) {
    const folder = `<p class="sys-soft">${SystemParts.filled("sysDiskFolder", { path: SystemParts.code(this.disk.path || "—") })}</p>`;
    if (state === "unmeasured") return `<p>${escapeHtml(t("sysDiskUnmeasuredWhy"))}</p>${folder}`;
    const why = this.unknown;
    return this.share.legend() + (why ? `<p data-t="system-disk-unknown">${escapeHtml(t("sysDiskUnknown"))} ${escapeHtml(why)}</p>` : "") + folder
      + (this.page.admin() ? "" : SystemParts.soft(t("sysFreeAdmin")));
  }

  pressed(act) { if (act === "free-space") this.freeing.open(); }

  painted() { this.freeing.paint(); }

  /** The files and the room read again: what a deletion left. */
  async refresh() {
    await Promise.all([this.page.files.again(), this.page.controller.again()]);
    this.page.paint();
  }
}
