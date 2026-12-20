import { CaravanIcon } from "./caravan-icons.js";
import { Icon } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";
import { t } from "./i18n.js";
import { EngineGroups } from "./engine-groups.js";

/** The engine ID's small inspector, anchored to its own card of the grid (issue #720). What may be picked still belongs to the builder:
 *  the card says it — its mark, why it is refused —, and the owner's block of an engine for a model is set here, by the card's engine. */
export class LaunchEngineCard {
  constructor(builder) { this.builder = builder; }

  /** What the card's state line says: an engine the registry lacks and no line of its ID starts (`registered`), the owner's block, the
   *  choices not read, a refusal of the line or of the machine's trial gate; else the model's mark of the ID — seen working, said — or
   *  that nobody marked it and it may be tried. An engine the registry has no row of is never blocked (`blockable`): no block is offered. */
  status(card) {
    if (card.registered === false) return { cls: "", mark: CaravanIcon.html("unregistered"), title: t("engineGroupOnly"), detail: t("engineGroupNoLaunch") };
    if (card.unwanted) return { cls: "is-blocked", mark: CaravanIcon.html("blocked"), title: t("machineBuildUnwanted"), detail: t("launchEngineBlockedHint") };
    if (this.builder.warnings === null) return { cls: "", mark: CaravanIcon.html("info"), title: card.why, detail: "" };
    if (!card.ok) return { cls: "", mark: CaravanIcon.html("info"), title: t("launchEngineUnavailable"), detail: card.why };
    return card.fit ? { cls: "is-ready", mark: CaravanIcon.html("done"), title: t(card.fit.source === "auto" ? "fitReasonAuto" : "fitReasonManual"), detail: "" }
      : { cls: "", mark: CaravanIcon.html("info"), title: t("fitReasonNone"), detail: "" };
  }

  html(card, { admin, pending, saved = false }) {
    const status = this.status(card), b = this.builder;
    return `<header><span class="launch-engine-emblem">${b.constructor.cardIcon(card)}</span><div class="launch-engine-title"><small>${escapeHtml(t("machineBuildEngine"))}</small><h3>${escapeHtml(`${card.name} · ${card.named?.label || card.key}`)}</h3></div>`
      + `<button type="button" class="launch-engine-close" data-launch-close aria-label="${escapeHtml(t("close"))}">${Icon.svg("close")}</button></header>`
      + `<div class="launch-engine-status ${status.cls}" role="status"><span aria-hidden="true">${status.mark}</span>${escapeHtml(status.title)}</div>`
      + `${status.detail ? `<p class="launch-engine-reason">${escapeHtml(status.detail)}</p>` : ""}`
      + `${b.warnings === null && b.read === "failed" ? `<button type="button" data-launch-retry>${escapeHtml(t("cloudTryAgain"))}</button>` : ""}`
      + `<p><a href="${escapeHtml(EngineGroups.href("parameters", card.runner || card.key))}" data-launch-catalog>${escapeHtml(t("engineGroupParameters"))} ${CaravanIcon.html("external")}</a></p>`
      + `${admin && !saved && b.warnings !== null && card.registered !== false ? `<footer>${card.ok ? `<button type="button" class="launch-engine-pick" data-launch-pick${b.starting() || pending ? " disabled" : ""}><span aria-hidden="true">${CaravanIcon.html("done")}</span>${escapeHtml(t(card.fit ? "launchEnginePick" : "launchEngineTry"))}</button>` : ""}`
        + `${card.blockable === false ? "" : `<button type="button" class="launch-engine-block" data-launch-warning="${escapeHtml(card.runner || card.key)}" aria-pressed="${card.unwanted}"${pending || b.starting() ? " disabled" : ""}><span aria-hidden="true">${card.unwanted ? CaravanIcon.html("restore") : CaravanIcon.html("blocked")}</span>${escapeHtml(t(card.unwanted ? "launchEngineUnblock" : "machineBuildBlockEngine"))}</button>`}</footer>` : ""}`;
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
