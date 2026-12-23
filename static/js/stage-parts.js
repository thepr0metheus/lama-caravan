// The parts the steps of the launch block are drawn of (issue #747, the owner's choice of 2026-12-22, «2 · Одна карточка»): a row of facts over
// what a step holds, and one card whose parts stand one under another with a thin line between them — never beside one another (the owner, the
// same day: «мне нравится как оно друг над другом было. не надо вариантов где с боку есть новые колонки»). The Model step draws its facts and
// its texts with them (launch-stage.js, launch-workspace.js); the engine's step (#748) and the quant's (#749) take the same ones, and the one
// line a name keeps at the left (launch-path-line.js). The Power step of a saved build has its figures in the row and its conversation and its
// log in the card, under tabs (launch-cell-stage.js, issue #676). stage-parts.css lays them.
import { InPlace } from "./in-place.js";
import { Tabs } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class StageParts {
  /** The row: each fact — `{ id, word, text, tip, state }` — its caption and its value under it; then what stands beside them (`more`), and at
   *  the row's end its links and presses (`end`). A fact with no words is not there, its caption neither. */
  static factsHtml(facts, { attrs = "", more = "", end = "" } = {}) {
    return `<div class="stage-facts" ${attrs}><dl>${facts.filter((fact) => fact?.text || fact?.live).map(StageParts.factHtml).join("")}</dl>${more}${end}</div>`;
  }

  /** One fact. A value nobody knows (`state` other than `known`) is quiet, so it is not read as one that is known; a long one is cut by «…» and
   *  whole in the hover. The caption and the value are laid out by themselves (`bdi`): on the Arabic page, which runs left to right, a number in
   *  them would else stand on its wrong side. It may be drawn in markup of its own (`html`: a mark beside a name), be good, bad or a warning
   *  (`tone`), and be one of those that give up their room first on a narrow stage, so that the row stays one line (`cut`: a version, a type).
   *  `said`: the words that explain the value — the first line of its hover, said after it to a reader of the screen, for whom a hover is not
   *  there. `live`: its value moves while the row stands (`write`); with nothing to say yet it keeps its place, hidden. */
  static factHtml({ id, word, text, html = "", said = "", tip = "", state, tone = "", cut = false }) {
    const cls = [tone && `is-${tone}`, cut && "is-cut"].filter(Boolean).join(" ");
    return `<div${cls ? ` class="${cls}"` : ""} data-t="machine-build-fact" data-t-id="${id}" data-t-state="${state}" title="${escapeHtml([said, tip].filter(Boolean).join("\n") || text)}"`
      + `${text ? "" : " hidden"}><dt><bdi>${escapeHtml(word)}</bdi></dt><dd>${html || `<bdi>${escapeHtml(text)}</bdi>`}${said ? `<span class="sr-only">, ${escapeHtml(said)}</span>` : ""}</dd></div>`;
  }

  /** The facts that moved, said anew in a row drawn earlier in `root`, each where it stands. One the row does not have is not put there: which
   *  facts there are is the drawing's word. */
  static write(root, facts) {
    for (const fact of facts) {
      const el = root?.querySelector(`[data-t="machine-build-fact"][data-t-id="${fact.id}"]`);
      if (el) InPlace.write(el, StageParts.factHtml(fact));
    }
  }

  /** The card: `parts`, each its mark and its name with what is said or pressed beside them in the same line (`beside`), and its `body` under
   *  them. A part with no body is that one line; one with no name is what it says or holds, alone (issue #748: a hint, a grid); a name may stand
   *  with no mark (issue #749: a quant's). The one where nothing is written (`quiet`) has its name muted — not one that is still being read, or was not read: nobody knows yet what is there. */
  static cardHtml(parts, attrs = "") {
    const head = (mark, word) => (word ? `${mark ? `<span class="stage-part-mark" aria-hidden="true">${mark}</span>` : ""}<b>${escapeHtml(word)}</b>` : "");
    const one = ({ mark, word, beside = "", body = "", quiet = false, attrs: own = "" }) => `<section class="stage-part${body ? "" : " is-line"}${quiet ? " is-quiet" : ""}" ${own}>`
      + `${word || beside ? `<div class="stage-part-head">${head(mark, word)}${beside}</div>` : ""}${body ? `<div class="stage-part-body">${body}</div>` : ""}</section>`;
    return `<div class="stage-card" ${attrs}>${parts.map(one).join("")}</div>`;
  }

  /** The card whose parts take turns: `tabs` — each its `{ id, word }` —, the one that is `open`, and what it holds. `label` names the tabs to a
   *  reader. The other parts are not in the page: what nobody looks at is not read from a machine (cell-log.js). */
  static tabsHtml(tabs, open, body, label) {
    const row = new Tabs({ label, tabs: tabs.map(({ id, word }) => ({ text: word, on: id === open,
      attrs: `data-build-tab="${id}" data-machine-own data-t="machine-build-tab" data-t-id="${id}" aria-controls="machine-build-tab-panel"` })) });
    return `<div class="stage-card is-tabs">${row.html()}<div class="stage-tab-panel" role="tabpanel" id="machine-build-tab-panel" data-t="machine-build-tab-panel" data-t-id="${open}"`
      + ` aria-label="${escapeHtml(tabs.find(({ id }) => id === open).word)}">${body}</div></div>`;
  }
}
