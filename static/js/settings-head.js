import { t } from "./i18n.js";
import { StageParts } from "./stage-parts.js";
import { Icon } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

// What stands over the card of the «Settings» step (issue #752): the row of facts the steps share (stage-parts.js), the search and the two tabs of the
// table, and what may be done with the settings as a whole; and, as the card's first part, a line about the whole step — why nothing may be changed, or
// what this build is.
export class SettingsHead {
  /** `facts`: as StageParts takes them; `table`: `{ view, total, sources, hooks }` of the table under it, null where there is none to search; `acts`: what
   *  `act` drew. The search and the acts are one part of the row: where the words of a language leave them no room beside the facts, both go under them. */
  static html({ facts, table = null, acts = [], attrs = "" }) {
    const ends = (table ? SettingsHead.toolsHtml(table) : "") + (acts.length ? `<nav class="setting-acts">${acts.join("")}</nav>` : "");
    return StageParts.factsHtml(facts, { attrs, end: ends && `<div class="setting-ends">${ends}</div>` });
  }

  static toolsHtml({ view, total, sources, hooks }) {
    const tab = (id, words, tip, count = "") => `<button type="button" data-setting-tab="${id}" ${hooks.tab(id)} aria-pressed="${view.all === (id === "all")}" title="${escapeHtml(t(tip))}">${escapeHtml(t(words))}${count === "" ? "" : ` <i>${count}</i>`}</button>`;
    return `<div class="setting-tools"><label class="setting-find">${Icon.svg("search", 14)}<input type="search" ${hooks.find()} data-setting-find value="${escapeHtml(view.query)}" placeholder="${escapeHtml(t("bvFind"))}"`
      + ` aria-label="${escapeHtml(t("bvFindLabel"))}" autocomplete="off" spellcheck="false"></label>`
      + `<div class="setting-tabs" role="group" aria-label="${escapeHtml(t("bvTabs"))}">${tab("set", sources ? "bvTabLaunch" : "bvTabSet", sources ? "bvTabLaunchTip" : "bvTabSetTip")}${tab("all", "bvTabAll", "bvTabAllTip", total)}</div></div>`;
  }

  /** One thing to do: an icon and its words. On a narrow stage the icon stays alone and the tip says the words. */
  static act({ icon, word, tip = word, attrs = "", href = "", shut = false }) {
    const body = `${Icon.svg(icon, 14)}<span>${escapeHtml(word)}</span>`, said = `title="${escapeHtml(tip)}" aria-label="${escapeHtml(word)}" ${attrs}`;
    return href ? `<a class="setting-act" href="${escapeHtml(href)}" ${said}>${body}</a>` : `<button type="button" class="setting-act" ${said}${shut ? " disabled" : ""}>${body}</button>`;
  }

  /** «Save as set», the same press of both builds: a set is a pile of values, and its mark is a pile. */
  static saveSet({ attrs = "", shut = false } = {}) { return SettingsHead.act({ icon: "all-models", word: t("bvSaveSet"), attrs, shut }); }

  /** A line about the whole step: `tone` "warn", "good" or none; `act`: a press beside the words; `more`: lines under them. */
  static sayHtml({ tone = "", icon = "", words, act = "", more = "", attrs = "", tip = "" }) {
    return `<div class="setting-say${tone ? ` is-${tone}` : ""}" role="${tone === "warn" ? "alert" : "status"}" ${attrs}${tip ? ` title="${escapeHtml(tip)}"` : ""}><div>${icon ? Icon.svg(icon, 15) : ""}<span>${escapeHtml(words)}</span>${act}</div>${more}</div>`;
  }

  /** What the step says of a model that loads with its own Python code (issue #154), by `code`, a ModelCode: it needs the person's trust, it has it, or nobody
   *  read whether it needs any — never left unsaid as if it needed none. «» where there is nothing to say. `engine`: the one that runs the code; `press`:
   *  the attributes of the press that trusts it, "" where nobody can. The page never turns the trust on by itself. */
  static codeHtml(code, engine, { press = "", attrs = "" } = {}) {
    if (!code?.state) return "";
    const [tone, icon, key] = { needs: ["warn", "warn", "bvCodeNeeds"], trusted: ["good", "done", "bvCodeTrusted"], unknown: ["", "info", "launchCodeUnknown"] }[code.state];
    return SettingsHead.sayHtml({ tone, icon, words: t(key, { engine }), tip: code.state === "needs" ? t("bvCodeTip") : "", attrs: `${attrs} data-t-state="${code.state}"`,
      act: press && code.state !== "trusted" ? SettingsHead.pressHtml(press, t("pmTrustModelCode"), t("bvCodeTip")) : "" });
  }

  /** The press beside such a line. */
  static pressHtml(attrs, words, tip = "") { return `<button type="button" class="ui-btn setting-say-press" ${attrs}${tip ? ` title="${escapeHtml(tip)}"` : ""}>${escapeHtml(words)}</button>`; }

  /** The fact «Set»: how many of the settings have a value. */
  static setFact(n, total) {
    return { id: "set", word: t("bvFactSet"), text: total ? t("bvFactSetOf", { n, total }) : t("bvFactSetNone"), state: total ? "known" : "none" };
  }

  /** The fact «Model's advice»: how much of it, and how much is not taken; nothing for a model that advises nothing. */
  static adviceFact(rows) {
    const advised = rows.filter((row) => row.advice !== undefined), left = advised.filter((row) => row.advised).length;
    return advised.length ? { id: "advice", word: t("bvFactAdvice"), text: left ? t("bvFactAdviceLeft", { n: advised.length, left }) : t("bvFactAdviceTaken", { n: advised.length }), state: "known" } : null;
  }
}

