import { CaravanIcon } from "./caravan-icons.js";
import { Icon } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";
import { t } from "./i18n.js";
import { EngineGroups } from "./engine-groups.js";

/** The engine's small inspector, anchored to its own shelf card. Availability still belongs to the builder. */
export class LaunchEngineCard {
  constructor(builder) { this.builder = builder; }

  status(card) {
    if (card.registered === false) return { cls: "", mark: CaravanIcon.html("unregistered"), title: t("engineGroupOnly"), detail: t("engineGroupNoLaunch") };
    if (card.unwanted) return { cls: "is-blocked", mark: CaravanIcon.html("blocked"), title: t("machineBuildUnwanted"), detail: t("launchEngineBlockedHint") };
    if (this.builder.warnings === null) return { cls: "", mark: CaravanIcon.html("info"), title: card.why, detail: "" };
    return card.compatible ? { cls: "is-ready", mark: CaravanIcon.html("done"), title: t("launchEngineFits"), detail: "" }
      : { cls: "", mark: CaravanIcon.html("info"), title: t("launchEngineUnavailable"), detail: card.why };
  }

  html(card, { admin, pending, saved = false }) {
    const status = this.status(card), b = this.builder;
    return `<header><span class="launch-engine-emblem">${b.constructor.cardIcon(card)}</span><div class="launch-engine-title"><small>${escapeHtml(t("machineBuildEngine"))}</small><h3>${escapeHtml(card.name)}</h3></div>`
      + `<button type="button" class="launch-engine-close" data-launch-close aria-label="${escapeHtml(t("close"))}">${Icon.svg("close")}</button></header>`
      + `<div class="launch-engine-status ${status.cls}" role="status"><span aria-hidden="true">${status.mark}</span>${escapeHtml(status.title)}</div>`
      + `${status.detail ? `<p class="launch-engine-reason">${escapeHtml(status.detail)}</p>` : ""}`
      + `${b.warnings === null && b.read === "failed" ? `<button type="button" data-launch-retry>${escapeHtml(t("cloudTryAgain"))}</button>` : ""}`
      + `${card.ok && !saved ? `<div class="launch-engine-groups" aria-label="${escapeHtml(t("launchEngineGroup"))}">${["main", "other", "auto"].map(group => `<button type="button" data-launch-group="${group}"${b.starting() || pending ? " disabled" : ""}>${escapeHtml(t({ main: "launchGroupMain", other: "launchGroupOther", auto: "launchGroupAuto" }[group]))}</button>`).join("")}</div>` : ""}`
      + `<p><a href="${escapeHtml(EngineGroups.href("parameters", card.key))}" data-launch-catalog>${escapeHtml(t("engineGroupParameters"))} ${CaravanIcon.html("external")}</a></p>`
      + `${admin && !saved && b.warnings !== null && card.registered !== false ? `<footer>${card.ok ? `<button type="button" class="launch-engine-pick" data-launch-pick${b.starting() || pending ? " disabled" : ""}><span aria-hidden="true">${CaravanIcon.html("done")}</span>${escapeHtml(t(card.compatible ? "launchEnginePick" : "launchEngineTry"))}</button>` : ""}`
        + `<button type="button" class="launch-engine-block" data-launch-warning="${escapeHtml(card.key)}" aria-pressed="${card.unwanted}"${pending || b.starting() ? " disabled" : ""}><span aria-hidden="true">${card.unwanted ? CaravanIcon.html("restore") : CaravanIcon.html("blocked")}</span>${escapeHtml(t(card.unwanted ? "launchEngineUnblock" : "machineBuildBlockEngine"))}</button></footer>` : ""}`;
  }

  /** Width is set before measuring height: long translations and a short viewport must not push the popover off screen. */
  place(root, doc, key) {
    const button = [...(doc.querySelectorAll?.('[data-launch-kind="engine"][data-launch-more]') || [])].find((node) => node.dataset.launchMore === key);
    const anchor = button?.closest?.(".launch-card-wrap")?.getBoundingClientRect() || doc.querySelector('[data-t="machine-build"]')?.getBoundingClientRect();
    if (!anchor) return;
    const view = doc.defaultView, width = view?.innerWidth || 800, height = view?.innerHeight || 800;
    const cardWidth = Math.min(370, width - 16);
    root.style.width = `${cardWidth}px`;
    root.style.maxHeight = `${height - 24}px`;
    const cardHeight = root.getBoundingClientRect().height;
    const below = anchor.bottom + 8;
    const top = Math.max(12, Math.min(below + cardHeight <= height - 12 ? below : anchor.top - cardHeight - 8, height - cardHeight - 12));
    root.style.left = `${Math.max(8, Math.min(anchor.left, width - cardWidth - 8))}px`;
    root.style.top = `${top}px`;
  }
}
