// What a row of the table «Engine IDs» on /engines holds opened (issue #760): the note on its engine whole, the servers of an engine that stands beside the cells,
// the row's own launch, the versions on the machines, and one line of the rest — what the engine does, its licence, where it comes from, the way to its commands.
// A part with nothing to say is not there. The parts are EngineRowPart's, each drawn by the one who knows it. An engine that is not added to the caravan is added
// from here (EngineAdding). A person who may not write sees the same with no button.
import { EngineGroups } from "./engine-groups.js";
import { EngineMovesWords } from "./engine-moves-words.js";
import { EngineNote } from "./engine-note.js";
import { EngineRowPart } from "./engine-row-part.js";
import { EngineSource } from "./engine-source.js";
import { lang, t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class EngineIdDetail {
  /** `ids`: EngineIds; `engine`: an engine's id → its row of the catalogue; `servers`: MachineEngines; `launch`: EngineIdLaunchView; `versions`: EngineIdVersions;
   *  `installed`: EngineInstalled, which knows where a version came from. */
  constructor({ ids, engine, servers, launch, versions, installed }) { Object.assign(this, { ids, engine, servers, launch, versions, installed }); }

  html(row) {
    const engine = row.engine ? this.engine(row.engine) : null, versions = engine ? this.versions.html(row) : "";
    const broken = engine?.unreadable ? `<p class="engine-row-broken" dir="auto" data-t="engine-row-broken">${IsolatedWords.html("enginesBandUnreadable", { error: engine.unreadable })}</p>` : "";
    return broken + (engine ? this.noteHtml(row, engine) + this.servers.html(engine.id) : "") + this.launch.html(row) + versions + this.footHtml(row, engine, versions ? 0 : this.versions.bytes(row));
  }

  /** The owner's note, else what the engine says of itself: there the button writes the first one. */
  noteHtml(row, engine) {
    const lines = EngineNote.lines(EngineNote.of(engine, t, lang)), number = escapeHtml(row.number), words = t(EngineNote.isNote(engine.note) ? "engineRowEdit" : "engineRowWrite");
    const edit = this.ids.admin() ? new Button({ text: words, label: `${words} ${EngineGroups.label(engine)}`,
      attrs: `dir="auto" data-engine-ids-act="edit" data-engine-ids-id="${number}" data-engines-focus="engine-ids-edit:${number}" data-t="engine-row-edit" data-t-id="${number}"` }).html() : "";
    return EngineRowPart.html({ id: "note", title: escapeHtml(t("engineNoteTitle")), act: edit,
      body: lines.length ? `<div class="engine-row-note">${lines.map((line) => `<p dir="auto">${escapeHtml(line)}</p>`).join("")}</div>` : `<p class="engine-ids-none" dir="auto">${escapeHtml(t("engineRowNoNote"))}</p>` });
  }

  /** `bytes`: what the version of the row takes, where no part of the versions says it. */
  footHtml(row, engine, bytes) {
    const said = [], number = escapeHtml(row.number), jobs = engine ? EngineGroups.jobsSaid(engine) : "", source = engine && this.source(row, engine), out = engine?.added === false;
    if (out) said.push(escapeHtml(t("enginesBandNotAdded")));
    if (jobs) said.push(IsolatedWords.html("engineRowJobs", { jobs }));
    if (engine?.license) said.push(IsolatedWords.html("engineRowLicense", { license: engine.license }));
    if (bytes) said.push(IsolatedWords.html("engineRowTakes", { size: EngineMovesWords.size(bytes) }));
    if (source) said.push(`<a href="${escapeHtml(source.url)}" rel="noreferrer" dir="ltr" data-t="engine-row-source" data-t-id="${number}">${escapeHtml(source.words)}</a>`);
    if (row.resolvedVersion || row.commands) said.push(`<a href="${escapeHtml(EngineGroups.href("params", row.engine))}" data-t="engine-row-commands" data-t-id="${number}">${escapeHtml(t("engineRowCommands", { n: Number(row.commands) || 0 }))}</a>`);
    const add = out && this.ids.admin() ? new Button({ text: t("enginesAddToCaravan"), label: `${t("enginesAddToCaravan")} ${EngineGroups.label(engine)}`, attrs: `dir="auto" data-engine-ids-act="add" data-engine-ids-id="${number}" data-engines-focus="engine-ids-add:${number}" data-t="engine-row-add" data-t-id="${number}"` }).html() : "";
    return said.length || add ? `<p class="engine-row-foot" data-t="engine-row-foot">${said.map((one) => `<span dir="auto">${one}</span>`).join("")}${add}</p>` : "";
  }

  /** Where the engine comes from: by the version of the row, else by another one of it on a machine, else by the address its package was added by. */
  source(row, engine) {
    const held = this.installed.folders(engine.id).filter((one) => one.source);
    return EngineSource.of((held.find((one) => one.version === row.resolvedVersion) || held[0])?.source) || EngineSource.at(engine.added?.link?.url);
  }
}
