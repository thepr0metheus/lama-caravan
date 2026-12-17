// The block of the packages agents asked to install (issue #330, EngineTrust), over the list and the card of /engines. A request that waits is
// drawn whole, for an administrator to read before a word: who asked and for which machine, the package's source — its link, tag and pinned
// commit, or the caravan's catalog —, its licence, its SHA-256, the lines its install runs on the machine, what the machine must have, and
// the package's own text to open. «Approve» agrees to the licence as it is shown (the box is ticked first, as in the wizard), «Refuse…» asks
// for the reason the agent will read. The requests decided stand under it, folded, with who decided and why — in the controller's words.
// Every fact is the controller's, as it came: the lines of an install, the licence and the package are never edited, and a request that
// asks again because the package changed since an approval says so. A viewer reads it all and has no button. No request waiting and none
// kept draws nothing but the hidden place; a reading that failed says so in a band — an empty block would be read as «nobody asked».
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { Badge, Band, Button } from "./ui-parts.js";
import { EngineTrust } from "./engine-trust.js";
import { escapeHtml } from "./utils.js";

export class EngineTrustView {
  /** The words of a request's state, by the controller's word for it; a state nobody named is said as it came. */
  static STATE_WORDS = { approved: "engineTrustApproved", refused: "engineTrustRefused" };
  static SOURCE_WORDS = { catalog: "enginesSourceCatalog", link: "enginesSourceLink" };

  /** `trust`: the EngineTrust; `machine`: a machine's id → its name as the page says it ("" where the page does not know it);
   *  `name`: an engine's id → its name. */
  constructor(trust, { machine = () => "", name = (id) => id } = {}) {
    Object.assign(this, { trust, machine, name });
  }

  static when(at) {
    return Number(at) > 0 ? Dating.of(lang).dateTime(Number(at)) : "";
  }

  html() {
    const trust = this.trust;
    if (trust.state === "asking") return "";
    if (trust.state === "failed") {
      return new Band({ tone: "bad", title: t("engineTrustUnread", { error: trust.error }), attrs: 'data-t="engine-trust" data-t-state="failed"' }).html();
    }
    const waiting = trust.pending();
    const done = trust.decided();
    if (!waiting.length && !done.length) return "";
    const head = waiting.length
      ? `<header class="engine-trust-head"><h2>${escapeHtml(t("engineTrustTitle"))}</h2>`
        + `${new Badge({ tone: "act", text: t("engineTrustWaiting", { n: waiting.length }), attrs: 'data-t="engine-trust-count"' }).html()}</header>`
        + `<p class="engines-card-hint">${escapeHtml(t(trust.admin() ? "engineTrustNote" : "engineTrustViewer"))}</p>` : "";
    return `<section class="engine-trust" data-t="engine-trust" data-t-state="${waiting.length ? "pending" : "decided"}">${head}`
      + waiting.map((row) => this.requestHtml(row)).join("") + this.decidedHtml(done) + `</section>`;
  }

  /** What a request says of the package, as a table of facts: nothing here is the page's own but the labels. */
  factsHtml(row) {
    const link = row.link && typeof row.link === "object" ? row.link : null;
    const fact = (label, value, hook) => `<dt>${escapeHtml(t(label))}</dt><dd data-t="${hook}">${value}</dd>`;
    const code = (text) => `<code>${escapeHtml(String(text))}</code>`;
    const source = row.from === "link" && link
      ? `${escapeHtml(t(EngineTrustView.SOURCE_WORDS.link))}: ${code(link.url)}${link.tag ? ` · ${code(link.tag)}` : ""}`
      : escapeHtml(EngineTrustView.SOURCE_WORDS[row.from] ? t(EngineTrustView.SOURCE_WORDS[row.from]) : String(row.from ?? "—"));
    const licence = typeof row.license === "string" && row.license.trim() ? code(row.license) : escapeHtml(t("engineTrustNoLicense"));
    const commands = Array.isArray(row.commands) && row.commands.length
      ? `<ol class="engine-trust-commands">${row.commands.map((line) => `<li>${code(line)}</li>`).join("")}</ol>` : escapeHtml(t("engineTrustNoCommands"));
    return `<dl class="engine-trust-facts">`
      + fact("engineTrustSource", source, "engine-trust-source")
      + (link?.commit ? fact("engineTrustCommit", code(link.commit), "engine-trust-commit") : "")
      + fact("engineTrustVersion", code(row.version ?? "—"), "engine-trust-version")
      + fact("engineTrustLicense", licence, "engine-trust-license")
      + fact("engineTrustSha", code(row.packageSha256 ?? "—"), "engine-trust-sha")
      + fact("engineTrustCommands", commands, "engine-trust-commands")
      + (row.needs && typeof row.needs === "object" && Object.keys(row.needs).length ? fact("engineTrustNeeds", EngineTrustView.needsHtml(row.needs), "engine-trust-needs") : "")
      + `</dl>`;
  }

  /** What the machine must have, in the package's own words: each need under its name, a list of tools joined; none is guessed. */
  static needsHtml(needs) {
    return Object.entries(needs).map(([key, value]) => {
      const said = Array.isArray(value) ? value.join(", ") : typeof value === "object" && value !== null ? JSON.stringify(value) : String(value);
      return `<span class="engine-trust-need">${escapeHtml(key)}: <code>${escapeHtml(said)}</code></span>`;
    }).join(" ");
  }

  requestHtml(row) {
    const trust = this.trust;
    const id = escapeHtml(String(row.id));
    const agent = row.agent && typeof row.agent === "object" ? row.agent : {};
    const host = String(row.hostId || "");
    const who = String(agent.name || agent.agentId || "—");
    const machine = this.machine(host) || host || "—";
    const when = EngineTrustView.when(row.at);
    const again = row.askedAgain ? `<p class="engines-card-hint is-refused" data-t="engine-trust-again">${escapeHtml(t("engineTrustAgain"))}</p>` : "";
    const text = typeof row.package === "string" && row.package
      ? `<details class="engine-trust-text" data-t="engine-trust-text"><summary>${escapeHtml(t("engineTrustText"))}</summary><pre>${escapeHtml(row.package)}</pre></details>` : "";
    const refusal = trust.refusal(row.id);
    const said = refusal ? `<p class="engine-add-error" role="alert" data-t="engine-trust-refusal" data-t-id="${id}">${escapeHtml(refusal)}</p>` : "";
    return `<article class="engine-trust-request" data-t="engine-trust-request" data-t-id="${id}" data-t-state="${escapeHtml(String(row.state))}"${trust.busy === row.id ? ' aria-busy="true"' : ""}>`
      + `<h3 data-t="engine-trust-name">${escapeHtml(this.name(String(row.engine || "")))} <code>${escapeHtml(String(row.version ?? ""))}</code></h3>`
      + `<p class="engines-card-hint" data-t="engine-trust-asked" title="${escapeHtml(String(agent.agentId || ""))}">`
      + `${escapeHtml(t("engineTrustAsked", { agent: who, machine }) + (when ? ` · ${when}` : ""))}</p>`
      + again + this.factsHtml(row) + text + said + this.actionsHtml(row) + `</article>`;
  }

  /** The licence's box, «Approve» and «Refuse…» of a request that waits; for a viewer, nothing. «Refuse…» opens the field for the reason. */
  actionsHtml(row) {
    const trust = this.trust;
    if (!trust.admin()) return "";
    const id = escapeHtml(String(row.id));
    const act = (name) => `data-engine-trust-act="${name}" data-engine-trust-id="${id}" data-engines-focus="trust-${name}:${id}" data-t="engine-trust-${name}" data-t-id="${id}"`;
    const licence = EngineTrust.licence(row);
    const agree = licence
      ? `<label class="engine-add-check"><input type="checkbox" data-engine-trust-agree="${id}" data-t="engine-trust-agree" data-t-id="${id}"${trust.agreed.has(row.id) ? " checked" : ""}`
        + `${trust.busy ? " disabled" : ""}> ${escapeHtml(t("engineAddAgree", { license: licence.spdx, version: licence.version ?? "—" }))}</label>` : "";
    const refusing = trust.refusing === row.id
      ? `<label class="engine-trust-why">${escapeHtml(t("engineTrustWhy"))}<textarea rows="2" data-engine-trust-why="${id}" data-t="engine-trust-why" data-t-id="${id}">${escapeHtml(trust.why)}</textarea></label>`
        + `<div class="engine-trust-acts">${new Button({ kind: "danger", text: t("engineTrustRefuseSend"), attrs: act("refuse-send"), disabled: !trust.can(row.id, "refuse") }).html()}`
        + `${new Button({ text: t("cancel"), attrs: act("refuse-cancel") }).html()}</div>`
      : `<div class="engine-trust-acts">${new Button({ kind: "main", text: t("engineTrustApprove"), attrs: act("approve"), disabled: !trust.can(row.id, "approve") }).html()}`
        + `${new Button({ text: t("engineTrustRefuse"), attrs: act("refuse"), disabled: !!trust.busy }).html()}</div>`;
    return `${agree}${refusing}`;
  }

  /** The requests decided, folded: the package, the word, who decided and when, and the reason in the controller's words. `decided.by` null is
   *  the controller closing a request itself (an administrator added the package on /engines), and its words say that. */
  decidedHtml(done) {
    if (!done.length) return "";
    const rows = done.map((row) => {
      const decided = row.decided && typeof row.decided === "object" ? row.decided : {};
      const word = EngineTrustView.STATE_WORDS[row.state] ? t(EngineTrustView.STATE_WORDS[row.state]) : String(row.state ?? "—");
      const agent = row.agent && typeof row.agent === "object" ? String(row.agent.name || row.agent.agentId || "") : "";
      const by = decided.by ? String(decided.by) : "";
      const when = EngineTrustView.when(decided.at);
      return `<li data-t="engine-trust-done" data-t-id="${escapeHtml(String(row.id))}" data-t-state="${escapeHtml(String(row.state))}">`
        + `<strong>${escapeHtml(this.name(String(row.engine || "")))} <code>${escapeHtml(String(row.version ?? ""))}</code></strong> — ${escapeHtml(word)}`
        + `${by ? ` · ${escapeHtml(by)}` : ""}${when ? ` · ${escapeHtml(when)}` : ""}${agent ? ` · ${escapeHtml(t("engineTrustAskedBy", { agent }))}` : ""}`
        + `${decided.why ? `<span class="engines-card-hint">${escapeHtml(String(decided.why))}</span>` : ""}</li>`;
    }).join("");
    return `<details class="engine-trust-decided" data-t="engine-trust-decided"><summary>${escapeHtml(t("engineTrustDecided", { n: done.length }))}</summary><ul>${rows}</ul></details>`;
  }
}
