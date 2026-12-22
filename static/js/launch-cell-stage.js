import { MachineSize } from "./machine-size.js";
import { CaravanIcon } from "./caravan-icons.js";
// The stage of the launch block for a saved assembly (issue #104, the owner's form 2 «Путь сбоку», stage 2): what each node of its path
// shows, in the room of one height the assembly being built has (launch-stage.js). The window that stood under the block and its strip of
// tabs are gone — what they held is here, a node at a time: the Model node its model's facts and three texts, the Engine and the Quant
// nodes what it runs on and how a stopped one is changed, the Settings node its settings editor with what is not applied and its command,
// the Place node where it lies with the plan that moves it, the Power node what it does now beside its log, the Summary & talk node its short
// line of what it is and its conversation (issue #264). The panels are the assembly's own (cell-details.js CellDetails, made by the board's builder from what the cell's card has);
// nothing is decided here, and an absence is said in its own words.
import { BuildLineSources } from "./build-values.js";
import { t } from "./i18n.js";
import { escapeHtml, formatCtxTokens } from "./utils.js";
import { Button } from "./ui-parts.js";
import { CellNote } from "./cell-note.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineMark } from "./engine-mark.js";
import { EngineNote } from "./engine-note.js";
import { LaunchStage } from "./launch-stage.js";
import { LaunchWorkspace } from "./launch-workspace.js";
import { PartPlanAsk, PartRows } from "./part-places.js";
import { QuantCarousel } from "./quant-carousel.js";

export class CellStage {
  /** The node shown → the method that draws it. A node nobody named draws the Summary & talk node, the one a saved assembly opens on (issue #264). */
  static DRAW = { model: "modelHtml", engine: "engineHtml", quant: "quantHtml", params: "paramsHtml", place: "placeHtml", power: "powerHtml",
                  talk: "talkHtml" };

  /** The stage's content for `view` (MachineBuild.cellView): `shown` names the node. */
  static html(view) {
    return CellStage[CellStage.DRAW[view.shown] || CellStage.DRAW.talk](view);
  }

  /** The model it runs: its facts and its three texts, as the assembly being built shows them (launch-stage.js). */
  static modelHtml(view) {
    return LaunchStage.modelHtml(view);
  }

  /** How its parts are changed: a stopped one is released into a draft by its lock (issue #49); a working one keeps what it started with
   *  until it is stopped. The two switches the words name stand beside them as their own presses (issue #279, the owner's variant 3:
   *  «строка замка несёт кнопки Power и Lock assembly рядом со словами») — the same actions the rail's toggles carry, not a second mechanism. */
  static changeHtml(view) {
    const words = view.releasable ? t("pathLockedNote", { fix: t("launchSafetyFix") })
      : t("pathCellStopFirst", { power: t("launchSafetyPower"), fix: t("launchSafetyFix") });
    return `<div class="launch-stage-locked" data-t="machine-build-locked" data-t-state="${view.releasable ? "releasable" : "working"}">`
      + `<span>${escapeHtml(words)}</span>${CellStage.switchBtn(view.power, "power")}${CellStage.switchBtn(view.fix, "fix")}</div>`;
  }

  /** A switch's press beside the words that name it (issue #279): its label never changes (SwitchState), a press allowed carries the action
   *  the state hands in (the rail toggle's own attrs), one not allowed is shut and says why in its hover. Nothing is decided here. */
  static switchBtn(state, kind) {
    if (!state) return "";
    return `<button type="button" class="launch-stage-switch is-${kind}${state.on ? " is-on" : ""}" ${state.live ? state.attrs : "disabled"} data-machine-own`
      + ` title="${escapeHtml(state.why)}" data-t="machine-build-switch" data-t-id="${kind}" data-t-state="${escapeHtml(state.state)}">${escapeHtml(state.label)}</button>`;
  }

  /** A part it stands on, said as the path says it, with what goes with it. */
  static partHtml(kind, words, more = "") {
    return `<div class="launch-cell-part is-${kind}" data-t="machine-build-part" data-t-id="${kind}"><i class="launch-path-dot" aria-hidden="true"></i>`
      + `<strong>${escapeHtml(words)}</strong>${more}</div>`;
  }

  /** The engine it runs on, the address of an engine's port when it runs in one, and the owner's note on the engine (issue #53). The engine
   *  stands as its own card — the catalog's mark and the jobs it does beside its name, with the «…» that opens its inspector (issue #279,
   *  variant 3) — and the note is written here, one line with its press. */
  static engineHtml(view) {
    const runner = view.details?.runner || "";
    const note = runner ? LaunchWorkspace.enginePanel(runner, view.engineRows, view.notes).html
      : `<p class="cw-empty" data-t="cell-engine-note" data-t-state="none">${escapeHtml(t("pathCellUnsaid"))}</p>`;
    return `${CellStage.changeHtml(view)}${LaunchStage.headHtml("bvEngineId", "pathCellEngineHint")}`
      + `${CellStage.engineCardHtml(view)}<div class="launch-stage-note launch-engine-note" data-t="machine-build-engine-note">${note}</div>`;
  }

  /** The engine as its own card (issue #279, variant 3): the catalog's mark and the jobs it does beside its name, and the «…» that opens the
   *  inspector of its engine ID — the same hooks the draft's card carries (`data-launch-more`/`data-launch-kind`, keyed by the ID's number
   *  since issue #720), so one inspector answers both; while the aliases are unread there is no ID's card to open, and no «…». The facts
   *  are the catalog row's (EngineMark, EngineGroups), read by the engine's Permanent ID; a row the catalog does not name falls back to the
   *  registry rows the page already carries. The port address it runs in (`via`) stays beside the name. No engine named: the path's own
   *  part line, as before. */
  static engineCardHtml(view) {
    const runner = String(view.details?.runner || "");
    const words = view.nodes.engine.words;
    const number = String(view.nodes.engine.number || "");
    const via = view.details?.via ? `<span class="launch-cell-part-more">${escapeHtml(view.details.via)}</span>` : "";
    if (!runner) return CellStage.partHtml("engine", words, via);
    const row = (view.builder.engineCatalog || []).find((one) => one && one.id === runner) || EngineNote.rowOf(view.engineRows, runner);
    const mark = EngineMark.from(row, { id: runner, name: words });
    const name = words || (row && EngineGroups.label(row));
    const kind = EngineGroups.jobsSaid(row);
    const id = escapeHtml(runner);
    return `<div class="launch-card-wrap is-engine is-cell-engine"><div class="machine-build-card is-engine is-on launch-cell-engine" data-t="machine-build-card" data-t-id="engine:${id}" data-t-state="on" aria-current="true">`
      + `<span class="machine-build-mark" aria-hidden="true">${mark.html()}</span>`
      + `<span class="machine-build-words"><strong>${escapeHtml(name)}</strong>${kind ? `<small>${escapeHtml(kind)}</small>` : ""}${via}</span></div>`
      + `${number ? `<button type="button" class="launch-card-more" data-launch-more="${escapeHtml(number)}" data-launch-kind="engine" data-t="machine-build-card-more" data-t-id="engine:${id}" aria-label="${escapeHtml(t("launchDetails"))}" aria-expanded="${view.builder.panel.card === number}">${CaravanIcon.html("more")}</button>` : ""}</div>`;
  }

  /** The quant it loads, as the whole line the draft's step shows (issue #263), drawn as the carousel (issue #268): every quant of the model,
   *  worst first, the assembly's own marked and centred, the axis of quality above. The line is read here, not picked — a saved assembly's
   *  quant is changed by its lock (`changeHtml`), not by a press on a card; the «download» of a missing quant is not offered here. */
  static quantHtml(view) {
    const quant = String(view.facts?.quant || "");
    return `${CellStage.changeHtml(view)}${LaunchStage.headHtml("machineBuildQuant", "pathCellQuantHint")}`
      + QuantCarousel.html(view, { pressable: false, onName: quant });
  }

  /** Its settings: the editor while they may be changed, else what they are; its launch command. They scroll in a list of their own, over the bar
   *  of what is not applied of them (issue #652): its buttons are on the screen wherever the list stands. */
  static paramsHtml(view) {
    const d = view.details;
    if (!d) return LaunchStage.wordsHtml("params", [t("pathCellUnsaid")]);
    return `<div class="launch-stage-list" data-stage-list>${LaunchStage.headHtml("machineBuildParams", "pathCellParamsHint")}${d.panel("settings")}</div>${d.footHtml()}`;
  }

  /** Where it lies, as one dense card (issue #281, the owner's variant B «Плотная карточка»): the assembly carried onto another lane of the
   *  rack (MachineDrag, by its own id), its parts, the presses that move it (a RAM move of its own and the plan's Start or Restart and Cancel,
   *  MachineMap.choiceHtml), the volume it holds — which cards, the machine's RAM whole and free, and whether it runs — and a service line
   *  with the lock's note, its id, the model's kind and file size and the card's own ⋯. The room is the card's with the table of its parts under it
   *  (issue #504, raised for the table on 2026-12-06: launch-path.css), not the Model node's. What it takes where a plan lays it stands under the
   *  card while a plan or a stop asks (PlaceEstimate). A plan that moves a part of the model says, under its line, what it changes in the
   *  start line (`placeLineHtml`). */
  static placeHtml(view) {
    const key = escapeHtml(view.key);
    const parts = [view.nodes.engine.words, view.nodes.quant.words, view.nodes.params.words].filter(Boolean).map((words) => `<span>${escapeHtml(words)}</span>`)
      .join('<span aria-hidden="true"> · </span>');
    const cargo = `<button type="button" class="launch-cargo is-fixed${view.on ? " is-on" : ""}" data-machine-pick="${key}" aria-pressed="${!!view.on}"`
      + ` title="${escapeHtml(t("pathCellCargoHint"))}" data-t="machine-build-cargo" data-t-id="${key}"><span class="launch-cargo-grip" aria-hidden="true">${CaravanIcon.html("grip")}</span>`
      + `<span class="launch-cargo-words"><strong>${escapeHtml(view.title)}</strong></span></button>`;
    const estimate = view.estimate;
    return `<div class="launch-place is-cell is-dense" data-t="machine-build-place"><div class="launch-place-card">`
      + `${cargo}<span class="launch-place-parts" data-t="machine-build-place-parts">${parts}</span>`
      + `<div class="launch-place-acts">${CellStage.placeMoveBtn(view)}${view.choice}</div>${CellStage.placeLineHtml(view)}`
      + `${CellStage.placeVolumeHtml(view)}${CellStage.placeServiceHtml(view)}</div>${CellStage.placePartsHtml(view)}`
      + (estimate.state === "none" ? "" : `<p class="launch-estimate" data-t="machine-build-estimate" data-t-state="${estimate.state}"><b>${escapeHtml(t("pathEstimate"))}</b>`
        + ` <span>${escapeHtml(estimate.words())}</span></p>`)
      + `</div>`;
  }

  /** The words of each file field of an engine: what the part is. A field with no words here is named by its field, as the config names it. */
  static PART_WORDS = { MODEL_FILE: "partModel", MMPROJ_FILE: "partProjector", SPEC_DRAFT_MODEL_FILE: "partDraft",
                        STRATA_ENGRAM_FILE: "partEngram", STRATA_META_FILE: "partMeta" };

  /** What a part is, in words: its number among a split GGUF's parts, its section of a pack, or what its field holds. */
  static partWords(part) {
    if (part.kind === "split") return t("partSplit", { i: part.index, n: part.count });
    if (part.kind === "section") return t("partSection", { name: part.section });
    const key = CellStage.PART_WORDS[part.field];
    return key ? t(key) : part.field;
  }

  /** Where a part's file lies on the machine, in words: the shelves that hold a copy, the library alone, outside it, or not known. */
  static partWhere(where) {
    if (where.state === "shelves") return where.shelves.map((shelf) => t(shelf === "cache" ? "machineShelfCache" : "machineShelfWork")).join(" + ");
    return t({ library: "partWhereLibrary", outside: "partWhereOutside" }[where.state] || "partWhereUnknown");
  }

  /** The assembly's parts (issue #504): a row a part — what it is, its size, where its file lies — and their sum (part-places.js PartRows). Once
   *  the controller said where the parts lie (`partPlan` «said», POST /api/cell-ram-plan), each row says where it lies in memory and what the
   *  caravan advises, and a part some lane takes has its grip: it is carried onto a lane of the rack by the rack's drag (machine-plan.js
   *  MachineDrag, the mock-up's variant Б). Until then — asked, failed, or a viewer, who does not ask — the rows are the files, and a line says
   *  which. Parts nobody can name are said in words, never an empty table. */
  static placePartsHtml(view) {
    const rows = view.partRows !== undefined ? view.partRows : PartRows.of(view.facts?.parts ?? null, null);
    const head = `<b class="launch-place-parts-title">${escapeHtml(t("partsTitle"))}</b>`;
    if (!rows) {
      return `<div class="launch-place-partlist" data-t="machine-build-place-partlist" data-t-state="unknown">${head}`
        + `<p class="launch-stage-note">${escapeHtml(t("partsNotKnown"))}</p></div>`;
    }
    if (!rows.length) {
      return `<div class="launch-place-partlist" data-t="machine-build-place-partlist" data-t-state="none">${head}`
        + `<p class="launch-stage-note">${escapeHtml(t("partsNone"))}</p></div>`;
    }
    const plan = view.partPlan || PartPlanAsk.UNASKED;
    // The columns of where a part lies and what the caravan advises stand once the controller named a part: an answer that names none would
    // fill every row with «not said» and «with the assembly», and says it once under the files instead.
    const said = plan.state === "said" && !!plan.parts?.length;
    const th = (key) => `<th>${escapeHtml(t(key))}</th>`;
    const heads = `${said ? '<th class="launch-part-grip" aria-hidden="true"></th>' : ""}${th("partsHeadPart")}${th("partsHeadSize")}${th("partsHeadWhere")}`
      + (said ? `${th("partsHeadMemory")}${th("partsHeadAdvice")}` : "");
    const total = PartRows.total(rows);
    const sum = total === null ? t("partsTotalUnknown") : t("partsTotal", { size: MachineSize.bytes(total) });
    const note = said ? "partsMemoryByRule" : { said: "partsNothingApart", asking: "partsPlanAsking", failed: "partsPlanFailed" }[plan.state] || "partsMemoryUnknown";
    return `<div class="launch-place-partlist" data-t="machine-build-place-partlist" data-t-state="known">${head}`
      + `<table class="launch-place-parts-table${said ? " is-placed" : ""}"><thead><tr>${heads}</tr></thead>`
      + `<tbody>${rows.map((row) => CellStage.partRowHtml(row, view, said)).join("")}</tbody></table>`
      + `<p class="launch-stage-note"><span data-t="machine-build-place-parts-total">${escapeHtml(sum)}</span> · ${escapeHtml(t(note))}</p></div>`;
  }

  /** A row of the table: what it is and where among the files, its size, where its file lies; with the controller's word (`said`), its grip
   *  or lock first and where it lies in memory and the advice last. A part the plan moves (`view.partMove`) is marked, its place struck through. */
  static partRowHtml(row, view, said) {
    const size = row.bytes === null ? `<span class="is-unknown" title="${escapeHtml(t("partSizeUnknown"))}">${CaravanIcon.html("unknown")}</span>` : escapeHtml(MachineSize.bytes(row.bytes));
    const file = row.kind === "file" ? row.file : null;
    const words = file ? CellStage.partWords(file) : row.words;
    const small = file ? (file.kind === "section" ? "" : PartRows.name(file.file)) : row.small;
    const planned = said && !!row.part && view.partMove?.kind === row.part.kind;
    const cells = `${said ? CellStage.partGripHtml(row, view) : ""}`
      + `<td${row.path ? ` title="${escapeHtml(row.path)}"` : ""}>${escapeHtml(words)}${small ? ` <small dir="ltr">${escapeHtml(small)}</small>` : ""}</td>`
      + `<td class="is-size">${size}</td><td${row.where.state === "unknown" ? ' class="is-unknown"' : ""}>${escapeHtml(CellStage.partWhere(row.where))}</td>`
      + (said ? `${CellStage.partNowHtml(row, view, planned)}${CellStage.partAdviceHtml(row, view, planned)}` : "");
    return `<tr data-t="machine-build-place-part" data-t-id="${escapeHtml(row.key)}" data-t-state="${escapeHtml(row.where.state)}"${planned ? ' class="is-planned"' : ""}>${cells}</tr>`;
  }

  /** The grip a part is carried by (machine-plan.js MachineDrag `PART`), where some lane takes it; a lock with its reason where none does —
   *  its engine lays it by its own rule, or no field moves it apart from the assembly. */
  static partGripHtml(row, view) {
    if (row.movable) {
      return `<td class="launch-part-grip" data-machine-part="${escapeHtml(view.key)}" data-machine-part-kind="${escapeHtml(row.part.kind)}"`
        + ` data-t="machine-build-place-part-grip" data-t-id="${escapeHtml(row.key)}" title="${escapeHtml(t("partGripHint"))}"><span aria-hidden="true">${CaravanIcon.html("grip")}</span></td>`;
    }
    const still = row.part ? row.part.stillWords() : t("partMovesWithAssembly");
    return `<td class="launch-part-grip is-locked" data-t="machine-build-place-part-lock" data-t-id="${escapeHtml(row.key)}" title="${escapeHtml(still)}">`
      + `<span aria-hidden="true">${CaravanIcon.html("locked")}</span></td>`;
  }

  /** Where it lies in memory now, by the start's rule and the field the rule read; «not said» where nobody said it. A part the plan moves:
   *  that place struck through, and where it goes. */
  static partNowHtml(row, view, planned) {
    const now = row.nowWords(view.config || {});
    const attrs = `data-t="machine-build-place-part-now" data-t-id="${escapeHtml(row.key)}"`;
    if (planned) {
      const move = view.partMove;
      return `<td class="launch-part-now" ${attrs} data-t-state="planned">${now ? `<s>${escapeHtml(now.place)}</s> ` : ""}`
        + `<b>→ ${escapeHtml([move.to, move.where].filter(Boolean).join(" · "))}</b></td>`;
    }
    if (!now) return `<td class="launch-part-now is-unknown" ${attrs} data-t-state="unsaid">${escapeHtml(t("partNowUnsaid"))}</td>`;
    return `<td class="launch-part-now" ${attrs} data-t-state="said">${escapeHtml(now.place)}${now.by ? ` <small>${escapeHtml(now.by)}</small>` : ""}</td>`;
  }

  /** The caravan's advice: ★ the place and why in one word, with the press that lays it there (machine-plan.js MachineDrag.layTo) where it
   *  does not lie there already; «with the assembly» for a part no field moves apart; «not said» where the controller advises nothing. */
  static partAdviceHtml(row, view, planned) {
    const advice = row.advice();
    const attrs = `data-t="machine-build-place-part-advice" data-t-id="${escapeHtml(row.key)}"`;
    if (!advice) {
      return row.movable ? `<td class="launch-part-advice is-unknown" ${attrs} data-t-state="unsaid">${escapeHtml(t("partNowUnsaid"))}</td>`
        : `<td class="launch-part-advice is-quiet" ${attrs} data-t-state="with">${escapeHtml(t("partMovesWithAssemblyShort"))}</td>`;
    }
    const press = advice.press && !planned
      ? `<button type="button" class="launch-part-lay" data-part-lay="${escapeHtml(view.key)}" data-part-kind="${escapeHtml(row.part.kind)}" data-part-place="${escapeHtml(advice.press)}"`
        + ` data-machine-own data-t="machine-build-place-part-lay" data-t-id="${escapeHtml(row.key)}" title="${escapeHtml(t("partLayHint"))}">${escapeHtml(t("partLay"))}</button>` : "";
    return `<td class="launch-part-advice" ${attrs} data-t-state="said"${advice.title ? ` title="${escapeHtml(advice.title)}"` : ""}>`
      + `<span class="launch-part-star" aria-hidden="true">${CaravanIcon.html("recommend")}</span> <b>${escapeHtml(advice.place)}</b> <span class="launch-part-why">${escapeHtml(advice.why)}</span>${press}</td>`;
  }

  /** What a plan that moves a part changes in the start line (the mock-up's 3Б·2: «в строке запуска: --lazy-mode off → --lazy-mode on»): the
   *  words the plan changes in the line before and after (part-places.js PartLine), «asking» until both came, the refusal's words where the
   *  build or the controller refuses the line — in the reader's language, drawn now (build-values.js BuildLineSources.refusalWords); "" where
   *  no part is moved. */
  static placeLineHtml(view) {
    const move = view.partMove;
    const line = view.partLine;
    if (!move || !line) return "";
    const words = (tokens, struck) => (tokens.length
      ? `<code dir="ltr">${struck ? `<s>${escapeHtml(tokens.join(" "))}</s>` : escapeHtml(tokens.join(" "))}</code>`
      : `<span class="is-unknown">${escapeHtml(t("partLineNone"))}</span>`);
    const said = line.state === "said"
      ? `${escapeHtml(t("partLineHead"))} ${words(line.before, true)} → ${words(line.after, false)}`
      : line.state === "refused" ? escapeHtml(BuildLineSources.refusalWords(line.refusal))
      : escapeHtml(t(line.state === "failed" ? "partLineFailed" : "partLineAsking"));
    return `<p class="launch-place-line" data-t="machine-build-place-line" data-t-state="${escapeHtml(line.state)}">${said}</p>`;
  }

  /** The press that lays a RAM move (issue #281): the plan the drag lays, by the drag's own mechanism (MachineDrag.layTo), not a second one.
   *  A working or locked assembly cannot be moved until it is released, so the press is shut and its hover says which switch releases it;
   *  a released one presses it and the plan's line takes the move (its Start or Restart and Cancel). */
  static placeMoveBtn(view) {
    const key = escapeHtml(view.key);
    const shut = !view.releasable;
    const why = shut
      ? (view.running ? t("pathCellStopFirst", { power: t("launchSafetyPower"), fix: t("launchSafetyFix") }) : t("pathLockedNote", { fix: t("launchSafetyFix") }))
      : t("pathCellMoveRam");
    return `<button type="button" class="launch-place-move" data-place-move="${key}" data-place-target="ram" data-machine-own${shut ? " disabled" : ""}`
      + ` title="${escapeHtml(why)}" data-t="machine-build-place-move" data-t-id="${key}" data-t-state="${shut ? "shut" : "open"}">`
      + `<span aria-hidden="true">${CaravanIcon.html("start")}</span>${escapeHtml(t("pathCellMoveRam"))}</button>`;
  }

  /** The volume it holds (issue #281): the map's own line — what it holds on the cards and in RAM, and whether it runs — kept current by the
   *  live patch (`facts.bench`), beside the cards that hold it (`facts.where`) and the machine's RAM whole and free (`facts.ramRoom`). A figure
   *  nobody said is named as not said, never a nought. */
  static placeVolumeHtml(view) {
    const f = view.facts;
    const where = f.where ? `<span class="launch-place-where">${escapeHtml(f.where)}</span>` : "";
    const room = f.ramRoom || {};
    const ram = room.total == null
      ? `<span class="launch-place-ramroom is-unknown">${escapeHtml(t("pathCellRamUnknown"))}</span>`
      : `<span class="launch-place-ramroom">${escapeHtml(t("pathCellRamRoom", { total: room.total, free: room.free == null ? t("pathCellRamFreeUnknown") : room.free }))}</span>`;
    return `<div class="launch-place-volume" data-t="machine-build-place-volume">${f.bench}${where}${ram}</div>`;
  }

  /** The service line (issue #281): where start and stop live (the machine header, not this step), the assembly's own id, the model's kind and
   *  file size as the neighbouring steps say them, and the card's own ⋯ menu. A kind or size the library does not name is left out, not invented. */
  static placeServiceHtml(view) {
    const f = view.facts;
    const lock = `<span class="launch-place-lock"><span aria-hidden="true">${CaravanIcon.html("locked")}</span>${escapeHtml(t("pathCellHeaderPower"))}</span>`;
    const id = `<span>${escapeHtml(t("machineCellIdShort", { id: view.key }))}</span>`;
    const kind = f.kind ? `<span class="launch-place-kind">${escapeHtml(f.kind)}</span>` : "";
    const file = f.fileSize ? `<span>${escapeHtml(t("pathCellFile", { size: f.fileSize }))}</span>` : "";
    const more = view.tools ? `<div class="launch-place-more">${view.tools}<span>${escapeHtml(t("pathCellModelCard"))}</span></div>` : "";
    return `<div class="launch-place-service" data-t="machine-build-place-service">${lock}${id}${kind}${file}${more}</div>`;
  }

  /** What it does now beside its log: the overview — its note, its notice, its figures, its alerts, the requests it answers — at the left, what
   *  it reported going wrong and its server's own log at the right. */
  static powerHtml(view) {
    const d = view.details;
    if (!d) return LaunchStage.wordsHtml("power", [t("pathCellUnsaid")]);
    return `<div class="launch-cell-power"><section class="launch-cell-column is-overview" data-t="machine-build-overview" aria-label="${escapeHtml(t("cwTabOverview"))}">`
      + `<b class="launch-stage-title">${escapeHtml(t("cwTabOverview"))}</b>${CellNote.lineHtml(view.key, view.title)}${d.panel("overview")}${view.facts.requests || ""}</section>`
      + `<section class="launch-cell-column is-log" data-t="machine-build-log" aria-label="${escapeHtml(t("cwTabLog"))}">`
      + `<b class="launch-stage-title">${escapeHtml(t("cwTabLog"))}</b>${d.panel("log")}</section></div>`;
  }

  /** Its summary and its conversation (issue #264, the owner: «саммари и талк»): the short line of what this assembly is — model, engine, quant,
   *  window — stands always, with the group's row under it (issue #335: where the assembly stands in its machine's on-demand group, and the press that changes
   *  it), and the talk area below varies by state. While it runs, the live chat as it was (the owners test a running
   *  assembly here, nothing of it lost); while it does not, the start prompt with a start button and, where it does not fit, the reason in numbers
   *  and the start withheld; an assembly with no way to talk says so, its summary still shown. The start button is the assembly's own power press
   *  (`view.power`'s attrs — the cell's launch, or a plan's start), the one mechanism the path's power switch already uses: no second start is
   *  written here, and a place that does not hold it withholds the press as the switch's own «room» does. */
  static talkHtml(view) {
    const d = view.details;
    const head = LaunchStage.headHtml("pathNodeTalk", "pathCellTalkHint") + CellStage.summaryHtml(view) + (view.groupHtml || "");
    if (!d?.talkable) {
      return `${head}<p class="launch-stage-empty-words" data-t="machine-build-talk" data-t-state="none">${escapeHtml(t("pathTalkNoneSay"))}</p>`;
    }
    if (view.running) {
      return `${head}<div class="launch-cell-talk" data-t="machine-build-talk" data-t-state="now">${d.panel("talk")}</div>`;
    }
    const nofit = view.estimate?.state === "known" && view.estimate.place?.verdict === "none";
    const fit = nofit ? `<p class="launch-stage-note" data-t="machine-build-talk-fit">${escapeHtml(view.estimate.words())}</p>` : "";
    // The press the power switch offers, read not copied: a start while it may be pressed, nothing while it may not (no launch, or no room).
    const press = view.power?.live && !nofit ? view.power.attrs : "";
    const start = new Button({ kind: "main", text: t("start"), disabled: !press,
      attrs: `${press} data-machine-own data-t="machine-build-talk-start" data-t-id="${escapeHtml(view.key)}"` }).html();
    return `${head}<div class="launch-cell-talk" data-t="machine-build-talk" data-t-state="later">`
      + `<p class="launch-stage-note">${escapeHtml(t("pathTalkLater"))}</p>${fit}${start}${d.panel("talk")}</div>`;
  }

  /** The short line of what this assembly is (issue #264): model · engine · quant · window, always visible over the talk area. The model, the
   *  engine and the quant are the path's own words for them (one fact, read not copied); the window is the cell's ctx as the card and the tile
   *  say it (topology-nodes.js ctxFacts), formatted by the one formatCtxTokens. A part nobody named is said, not drawn as a value; a window that
   *  is no token count — a speech cell's, or none set — is a dash, an absence named, not a nought. */
  static summaryHtml(view) {
    const unsaid = t("pathCellUnsaid");
    const quant = String(view.facts?.quant || "") || unsaid;
    const parts = [view.nodes.model.words || unsaid, view.nodes.engine.words || unsaid, quant].map(escapeHtml);
    parts.push(Number(view.ctx?.set) > 0 ? `${CaravanIcon.html("context-window")} ${escapeHtml(formatCtxTokens(view.ctx.set))}` : "—");
    return `<div class="launch-cell-summary" data-t="machine-build-summary">`
      + parts.map((part) => `<span>${part}</span>`).join('<span class="launch-cell-summary-sep" aria-hidden="true"> · </span>')
      + `</div>`;
  }
}
