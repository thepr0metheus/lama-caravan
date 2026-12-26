import { CaravanIcon } from "./caravan-icons.js";
// The launch path of the machine page (issue #104, the owner's form 2 «Путь сбоку» of 2026-11-14): one column at the left of the block, the
// only way through it — Model → 1 Engine → 2 Quant → 3 Settings → the «Lock assembly» switch → 4 Place → the «Power» switch. The
// stage at its right shows the node pressed (launch-stage.js). At its top the state line, at its foot what is rare: expand.
//
// The path decides nothing: the node values, the next step, the switches' states and the state line are handed in decided
// (machine-build.js `MachineBuild.pathView`, launch-switch-state.js SwitchState, launch-path-state.js PathPhase); this draws them. The
// old rail of three places and its shelf of cards are gone with it: the steps are nodes here, their cards a grid in the stage.
import { CELL_CHAT } from "./cell-chat.js";
import { HeldControl } from "./held-control.js";
import { t } from "./i18n.js";
import { PathLine } from "./launch-path-line.js";
import { LaunchSafety } from "./launch-safety.js";
import { UI_MENUS, UiMenus } from "./ui-menus.js";
import { escapeHtml } from "./utils.js";

export class LaunchPath {
  /** The nodes in their order: the steps a press shows in the stage (`step`), the switches between them (`switch`). A step's word is its
   *  label, its number the order an assembly is built in; the model has no number — it is no step of a build. The power switch is a step as
   *  well, the last one (issue #676): what a start waits for, or what the saved assembly does, its conversation and its log. `line`: what
   *  stands there is a name, kept on one line (launch-path-line.js); what another step says is a reason, read whole on two. A step that says
   *  the one or the other by turns — an engine ID, or that one is to be picked — says so with its words (EngineStep.of, issue #748). */
  static NODES = [
    { step: "model", word: "pathNodeModel", line: true },
    { step: "engine", word: "bvEngineId", n: 1 },
    { step: "quant", word: "machineBuildQuant", n: 2 },
    { step: "params", word: "machineBuildParams", n: 3 },
    { switch: "fix" },
    { step: "place", word: "pathNodePlace", n: 4 },
    { switch: "power", step: "power" },
  ];

  /** The steps a press may show, in the path's order. */
  static STEPS = LaunchPath.NODES.filter((node) => node.step).map((node) => node.step);

  /** The mark at a node's end: ✓ done, → the next step to take, ✕ a place that does not hold it. The model wears no tick: it is no part one
   *  builds. */
  static mark(node, value) {
    if (value.bad) return CaravanIcon.html("error");
    if (value.done && node.n) return CaravanIcon.html("done");
    return value.next ? CaravanIcon.html("next") : "";
  }

  /** What a node says of itself to a test and to the page: bad, done, the next one, or still open. */
  static stateOf(value) {
    return value.bad ? "bad" : value.done ? "done" : value.next ? "next" : "open";
  }

  /** One step of the path: its dot of its category's colour, its number and label, what stands there, its mark. A press shows it in the
   *  stage; with no model picked nothing can stand anywhere, so every step is shut (`disabled`). A button of its own (`data-machine-own`):
   *  the block is no cell to choose or carry. Its value wraps to two lines (launch-path.css), or stays on one (`line`, #747), and is whole in
   *  the node's hover wherever the pointer rests on it — a long model name (the live page, 2026-11-15: «Qwen3.8-Flash-Next-UD-I…»). */
  static nodeHtml(node, view) {
    const value = view.nodes[node.step] || {};
    const shown = view.shown === node.step;
    const shut = !view.open;
    // A step may say what it is in words of its own: a saved assembly's engine step is its engine ID.
    const word = t(value.word || node.word);
    const cap = node.n ? `${node.n} · ${word}` : word;
    const mark = LaunchPath.mark(node, value);
    const words = !value.words ? "" : value.line ?? node.line ? PathLine.html(value.words) : `<strong>${escapeHtml(value.words)}</strong>`;   // no words, no empty line under the label (#737)
    return `<button type="button" class="launch-path-node is-${node.step}${shown ? " is-shown" : ""}${value.next ? " is-next" : ""}${value.done ? " is-done" : ""}`
      + `${value.bad ? " is-bad" : ""}${value.dim ? " is-dim" : ""}" data-build-step="${node.step}" data-machine-own aria-pressed="${shown}"${shut ? " disabled" : ""}`
      + ` data-t="machine-build-step" data-t-id="${node.step}" data-t-state="${LaunchPath.stateOf(value)}" title="${escapeHtml([cap, value.words].filter(Boolean).join(" · "))}">`
      + `<i class="launch-path-dot" aria-hidden="true"></i><span class="launch-path-words"><small>${escapeHtml(cap)}</small>${words}</span>`
      + `<b class="launch-path-mark" aria-hidden="true">${mark}</b></button>`;
  }

  /** A switch in the path (LaunchSafety.html): the lock between the settings and the place, the power after the place. The power is a step too
   *  (`node.step`): its words, its line of now and its ▸ are one press that shows it, as any step's words are (issue #676) — its toggle stands
   *  outside of it and is all that turns the power. The switch the state line asks the operator to turn says so (`data-build-waits`, PathPhase
   *  `waits`, issue #133): the path brings it into sight in its room. */
  static switchHtml(node, view) {
    const state = view[node.switch];
    const shown = !!node.step && view.shown === node.step;
    const show = (words) => `<button type="button" class="launch-path-show" data-build-step="${node.step}" data-machine-own aria-pressed="${shown}"${view.open ? "" : " disabled"}`
      + ` data-t="machine-build-show-power" title="${escapeHtml(`${state.label} · ${state.words}`)}">${words}<span class="launch-path-go" aria-hidden="true">${CaravanIcon.html("right")}</span></button>`;
    const waits = view.phase?.waits === node.switch ? ` data-build-waits="${node.switch}"` : "";
    return `<div class="launch-path-switch is-${node.switch}${shown ? " is-shown" : ""}"${waits}>${LaunchSafety.html(state, view.key, node.step ? show : undefined)}</div>`;
  }

  /** The state line: the lamp, the phase's word, and an optional explanation. */
  static phaseHtml(phase) {
    const detail = phase.says ? `<span class="launch-path-says" title="${escapeHtml(phase.says)}">${escapeHtml(phase.says)}</span>` : "";
    return `<div class="launch-path-phase is-${escapeHtml(phase.state)}" data-t="machine-build-phase" data-t-state="${escapeHtml(phase.state)}" role="status">`
      + `<span class="launch-path-lamp${phase.lamp ? ` is-${escapeHtml(phase.lamp)}` : ""}" aria-hidden="true"></span><b>${escapeHtml(phase.word)}</b>`
      + detail + "</div>";
  }

  /** The foot of the path: the assembly's number while it has one — the record's own, none before Power saves it (issue #110) — with what it
   *  is in its hover, and the tools of a saved assembly (its ⋯). The name of the assembly shown stands here for a screen reader and for a
   *  question asked about it elsewhere (cell-details.js `titleIn`). The ⤢ that stood last here is gone (issue #497): since #492 the block
   *  stands at the window's bottom, and its press made it no taller. */
  static footHtml(view) {
    const number = view.number ? `<span class="launch-path-number" data-t="machine-build-number"${view.numberTip ? ` title="${escapeHtml(view.numberTip)}"` : ""}>`
      + `${escapeHtml(view.number)}</span>${view.title ? `<span class="cell-details-name">${escapeHtml(view.title)}</span>` : ""}` : "<span></span>";
    return `<div class="launch-path-foot">${number}<span class="launch-path-tools">${view.tools || ""}</span></div>`;
  }

  /** The path: the state line, the nodes on their rail, the foot. `view`: {open — a model is picked; shown — the step the stage shows;
   *  nodes — each step's {words, done, next, bad, dim}; fix, power — the two SwitchStates; phase — the PathPhase, with the switch it asks
   *  for (`waits`); key — the key the switches
   *  are drawn under (MachineBuild.KEY or a cell's id); number, tools — the foot}. The rail is where a card carried from the stage is
   *  let go (`data-build-rail`, machine-build.js `carryTo`). The block is low (the owner, 2026-11-15: «давай там блок … сделаем со скролом,
   *  чтобы меньше занимало по высоте весь блок»): the nodes scroll in a room of their own (`data-build-nodes`) between the state line, which
   *  stays at the top so the state is always seen, and the foot, which stays at the bottom. */
  static html(view) {
    const nodes = LaunchPath.NODES.map((node) => (node.switch ? LaunchPath.switchHtml(node, view) : LaunchPath.nodeHtml(node, view))).join("");
    return `<nav class="launch-path" aria-label="${escapeHtml(t("pathLabel"))}" data-t="machine-build-path" data-t-state="${escapeHtml(view.phase.state)}">`
      + `${LaunchPath.phaseHtml(view.phase)}<div class="launch-path-nodes" data-build-nodes><div class="launch-path-rail" data-build-rail>${nodes}</div></div>`
      + `${LaunchPath.footHtml(view)}</nav>`;
  }
}

/** The keyboard in the launch block, across a drawing that writes the block again (machine-head.js MachinePanes, machine-models.js
 *  `patchBuild`): on a node of the path it stays by the node's step; on the press that trusts a model's code (launch-stage.js `trustHtml`,
 *  issue #703) it stays while the press is offered; on a press or a link of the facts and the card (stage-parts.js, issue #747), or on what the keys scroll there (#749), it stays by its hook —
 *  on a file's bar also by the file, whose key is another once it is fetched — and goes to the first press of its part when the drawing has it no more or shut; on a control of a saved
 *  assembly's settings it stays by that control (held-control.js, issue #750). Where nothing of that is left — the trust is given, the build is being stopped (issue #748) — it goes to the
 *  node the stage shows, never to the top of the page. In the conversation it stays where it was, the caret with it (cell-chat-page.js, issue #746). */
export class LaunchKeys {
  /** Preserve the path through a full drawing, a patch or a restored focus. A phone strip scrolls sideways. */
  static keepRoom(root) {
    const nodes = root?.querySelector?.("[data-build-nodes]");
    const scrollTop = nodes?.scrollTop || 0, scrollLeft = nodes?.scrollLeft || 0;
    return (part) => {
      const next = part?.querySelector?.("[data-build-nodes]");
      if (next && next.scrollTop !== scrollTop) next.scrollTop = scrollTop;
      if (next && next.scrollLeft !== scrollLeft) next.scrollLeft = scrollLeft;
    };
  }

  static TRUST = "[data-build-trust]";
  static NODE = "[data-build-nodes] [data-build-step]";
  static TOGGLE = ".launch-safety-toggle";
  static PART = ".stage-part";
  /** Where the presses known by their hooks stand: the facts of a step, its card, the row of a new build's sets (settings-set-tiles.js, issue #752). */
  static PLACES = ":is(.stage-facts, .stage-card, .set-tiles)";
  static PRESS = `${LaunchKeys.PLACES} :is(button, a, select, textarea, [tabindex="0"])`;
  static MENU = `${LaunchKeys.PLACES} [data-ui-menu-toggle][aria-expanded="true"]`;

  /** What of the block holds the keyboard now: `{trust}` — the press —, `{step}` — a node —, `{toggle}` — a switch of the path, by its key and kind: the
   *  one that turned a model off turns it on (issue #676) —, `{hook, id, part, file}` — a press of the facts or of the
   *  card, `file` where it is a file's bar —, `{setting}` — a control of the settings, beside its hook where it is a press of a card —, `{chat}` — a
   *  part of the conversation —, or null: nothing of it. The box of a text is not named here: it keeps its caret as well (launch-workspace.js
   *  `typedIn`). With them, whatever has the keyboard, the «⋯» of the stage whose list stands open (`menu`, issue #748): it is drawn shut, and is
   *  open again after. */
  static held(doc) {
    const menu = doc?.querySelector?.(LaunchKeys.MENU), setting = HeldControl.in(doc), at = LaunchKeys.keyboard(doc);
    return menu || setting ? { ...at, ...(setting && { setting }), ...(menu && { menu: { hook: menu.dataset.t, id: menu.dataset.tId } }) } : at;
  }

  static keyboard(doc) {
    const el = doc?.activeElement;
    if (el?.matches?.(LaunchKeys.TRUST)) return { trust: true };
    if (el?.matches?.(LaunchKeys.NODE)) return { step: el.dataset.buildStep };
    if (el?.matches?.(LaunchKeys.TOGGLE)) return { toggle: el.dataset.tId };
    const chat = CELL_CHAT.page.held(doc);
    if (chat) return { chat };
    if (!el?.matches?.(LaunchKeys.PRESS) || el.matches("textarea")) return null;
    const { t: hook, tId: id, quantFile: file } = el.dataset;
    return { hook, id, part: el.closest(LaunchKeys.PART)?.dataset.tId, ...(file && { file }) };
  }

  static pressOf(root, { hook, id, part, file }) {
    const open = [...root.querySelectorAll(LaunchKeys.PRESS)].filter((el) => !el.disabled && !el.closest("[hidden]"));
    return open.find((el) => el.dataset.t === hook && el.dataset.tId === id) || (file && open.find((el) => el.dataset.quantFile === file))
      || (part && open.find((el) => el.closest(LaunchKeys.PART)?.dataset.tId === part));
  }

  static resume(root, held) {
    const menu = held?.menu && LaunchKeys.pressOf(root, held.menu);
    if (menu) UI_MENUS.show(menu.closest(".ui-menu").querySelector(UiMenus.LIST), menu);
    if (held?.chat) {
      CELL_CHAT.page.resume(root, held.chat);
      return;
    }
    if (held?.setting?.back(root.ownerDocument ?? root)) return;
    if (!held?.trust && !held?.hook && !held?.step && !held?.toggle) return;
    const node = (which) => root.querySelector(`${LaunchKeys.NODE}[${which}]`);
    const toggle = held.toggle && [...root.querySelectorAll(LaunchKeys.TOGGLE)].find((el) => el.dataset.tId === held.toggle && !el.disabled);
    const el = toggle || (held.trust ? root.querySelector(LaunchKeys.TRUST) : held.hook ? LaunchKeys.pressOf(root, held) : node(`data-build-step="${held.step}"`)) || node('aria-pressed="true"');
    // A node that takes the keyboard is brought into sight in the path's room (room-scroll.js `bring`): right for a key, not for a drawing.
    const room = el?.closest?.("[data-build-nodes]"), top = room?.scrollTop, left = room?.scrollLeft;
    el?.focus({ preventScroll: true });
    if (room) Object.assign(room, { scrollTop: top, scrollLeft: left });
  }
}
