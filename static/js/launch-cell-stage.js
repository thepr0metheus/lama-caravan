import { CaravanIcon } from "./caravan-icons.js";
// The stage of the launch block for a saved assembly (issue #104, the owner's form 2 «Путь сбоку», stage 2): what each node of its path
// shows, in the room of one height the assembly being built has (launch-stage.js). The window that stood under the block and its strip of
// tabs are gone — what they held is here, a node at a time: the Model node its model's facts and three texts, the Engine and the Quant
// nodes what it runs on and how a stopped one is changed, the Settings node its settings editor with what is not applied and its command,
// the Place node where it lies with the plan that moves it, the Power node what it does now over its conversation and its log (issue #676). The
// panels are the assembly's own (cell-details.js CellDetails, made by the board's builder from what the cell's card has); nothing is decided here,
// and an absence is said in its own words.
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";
import { Button } from "./ui-parts.js";
import { CellNote } from "./cell-note.js";
import { EngineStage } from "./launch-engine-stage.js";
import { PlaceStage } from "./launch-place-stage.js";
import { QuantStage } from "./launch-quant-stage.js";
import { LaunchStage } from "./launch-stage.js";
import { StageParts } from "./stage-parts.js";

export class CellStage {
  /** The node shown → the method that draws it. A node nobody named draws the Power node, the one a saved assembly opens on (issue #676). */
  static DRAW = { model: "modelHtml", engine: "engineHtml", quant: "quantHtml", params: "paramsHtml", place: "placeHtml", power: "powerHtml" };

  /** The stage's content for `view` (MachineBuild.cellView): `shown` names the node. */
  static html(view) {
    return CellStage[CellStage.DRAW[view.shown] || CellStage.DRAW.power](view);
  }

  /** The model it runs: its facts and its three texts, as the assembly being built shows them (launch-stage.js). */
  static modelHtml(view) {
    return LaunchStage.modelHtml(view);
  }

  /** The engine it runs on (launch-engine-stage.js, issue #748). */
  static engineHtml(view) {
    return EngineStage.savedHtml(view);
  }

  /** The quant it loads (launch-quant-stage.js, issue #749). */
  static quantHtml(view) {
    return QuantStage.savedHtml(view);
  }

  /** Its settings as one table over its launch command (cell-settings-step.js), and under them the bar of what is not applied (issue #652): outside what
   *  scrolls, so its buttons are on the screen wherever the table stands. */
  static paramsHtml(view) {
    const d = view.details;
    return d ? `${d.settings()}${d.footHtml()}` : LaunchStage.wordsHtml("params", [t("pathCellUnsaid")]);
  }

  /** Where it lies and what each place of the machine does to it (launch-place-stage.js, issue #753). */
  static placeHtml(view) {
    return PlaceStage.savedHtml(view);
  }

  /** The Power node's tabs, by the word of each; the first is open until the person presses the other (MachineBuild.tabOf). */
  static TABS = { talk: "cwTabTalk", log: "cwTabLog" };

  /** What it does now, how one talks to it and what it wrote (issue #676, the owner's choice of 2026-12-22: «Слить, вкладки «Разговор» и «Журнал»»):
   *  its row of facts, which stays over what scrolls; then what is to be known of it whichever tab is open (`saysHtml`), and one card whose two parts
   *  take turns — the conversation first. Nothing stands beside anything: the owner wants no columns here. */
  static powerHtml(view) {
    const { details, tab } = view;
    const facts = StageParts.factsHtml([CellStage.stateFact(view), ...(details?.overview.facts || [])]);
    const rest = !details ? LaunchStage.wordsHtml("power", [t("pathCellUnsaid")])
      : CellStage.saysHtml(view) + StageParts.tabsHtml(Object.entries(CellStage.TABS).map(([id, word]) => ({ id, word: t(word) })), tab,
        tab === "log" ? details.panel("log") : CellStage.conversationHtml(view), t("cwTabsLabel", { power: t("launchSafetyPower") }));
    return `${facts}<div class="launch-stage-list" data-stage-list>${rest}</div>`;
  }

  /** What it does now, in a word, in the colour of its lamp in the path; the path's own sentence of it is in the hover. */
  static stateFact({ power, phase }) {
    const text = power.short;
    return { id: "state", word: t("cwFactState"), text, tip: phase.says, state: power.state === "unknown" ? "unknown" : "known",
             html: power.state === "running" ? `${CaravanIcon.html("done")} ${escapeHtml(text)}` : "",
             tone: { on: "good", moving: "warn", trouble: "bad" }[power.lamp] || "" };
  }

  /** What is to be known of it before one talks to it or reads its log: what went wrong, what is said of its start (on-demand-cell.js), its note, its
   *  warnings, who has its slots, the requests it answers. What is not there takes no room. */
  static saysHtml(view) {
    const { notice, alerts, slots, empty } = view.details.overview;
    return [notice, view.startHtml, CellNote.lineHtml(view.key, view.title),
            alerts && `<div class="cw-chips" role="group" aria-label="${escapeHtml(t("cwAlerts"))}">${alerts}</div>`,
            slots, view.facts.requests, empty && `<p class="cw-empty">${escapeHtml(empty)}</p>`].filter(Boolean).join("");
  }

  /** Its conversation (issue #264), or why there is none. While it runs the live chat, as it was: the owners test a running assembly here. While it
   *  stands, what it takes to talk to it and its start — where it does not fit, the reason in numbers and the start withheld. The start is the
   *  path's own power press (`view.power`'s attrs — the cell's launch, or a plan's start), read and not copied, and only where that press starts
   *  it: the same switch stops one that is on its way.
   *
   *  An assembly of a switched-on on-demand group has no start here (issue #746): the caravan puts it on its card itself when somebody writes to
   *  it (`view.writes`), and what becomes of a message, a model no card takes among it, stands over the field (on-demand-talk.js). By hand it is
   *  started by the path's power switch. */
  static conversationHtml(view) {
    const { details, power } = view;
    if (!details?.talkable) {
      return `<p class="launch-stage-empty-words" data-t="machine-build-talk" data-t-state="none">${escapeHtml(t("pathTalkNoneSay"))}</p>`;
    }
    const talk = (state, above = "") => `<div class="launch-cell-talk" data-t="machine-build-talk" data-t-state="${state}">${above}${details.panel("talk")}</div>`;
    if (view.running) return talk("now");
    if (view.writes) return talk("write");
    const says = (key) => `<p class="launch-stage-note">${escapeHtml(t(key))}</p>`;
    if (power.on || power.lamp === "moving") return talk("comes", says("pathTalkComes"));
    if (view.member) return talk("later", says("pathTalkLater"));
    const nofit = view.estimate?.state === "known" && view.estimate.place?.verdict === "none";
    const fit = nofit ? `<p class="launch-stage-note" data-t="machine-build-talk-fit">${escapeHtml(view.estimate.words())}</p>` : "";
    const press = power.starts && !nofit ? power.attrs : "";
    const start = new Button({ kind: "main", text: t("start"), disabled: !press,
      attrs: `${press} data-machine-own data-t="machine-build-talk-start" data-t-id="${escapeHtml(view.key)}"` }).html();
    return talk("later", says("pathTalkLater") + fit + start);
  }
}
