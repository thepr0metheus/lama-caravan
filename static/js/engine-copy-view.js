// The copy of an engine's version on the NAS (issue #225), drawn in its card's tab «Machines and versions» as one line and, under it, what
// the line speaks of (issue #298, variant В «Таблица и полоса NAS»): the version its package pins, whether a copy of it is kept — its size,
// its pieces and the last check of their hashes, or what is missing —, and for an admin «Save a copy on the NAS», «Check the copy» and
// «Delete the copy…» (the page asks first). Under the line: the machine the copy comes from — named in words, and chosen by an admin only
// where more than one machine can make it —, the fill of the copies' quota and its figures, which are read together. Why no copy can be
// kept is said in words: the licence, no source, the store.
//
// Nothing is drawn as known that is not: copies not read are said so, a broken copy is not «whole», an inventory that does not read is
// said with its file and never drawn as «no copy», and a hash check is the last one, with its moment and how it was made. The copies of
// the engine's other versions — an install takes only the one its package pins — are listed with their size, and an admin deletes them
// from here: nowhere else on the page would they show, and they take their room under the limit.
import { MachineSize } from "./machine-size.js";
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class EngineCopyView {
  /** The words of a refusal of the licence or the source, by its `why` (rules::CopyLicence, the controller's `savable`). */
  static REFUSED = { own: "enginesCopyRefusedOwn", unknown: "enginesCopyRefusedUnknown", unread: "enginesCopyRefusedUnread",
                     source: "enginesCopyRefusedSource" };
  /** The words of a store that takes no copy, by its `why` (StoreRefusal). */
  static STORE = { missing: "enginesCopyStoreMissing", inside: "enginesCopyStoreInside", unwritable: "enginesCopyStoreUnwritable" };

  /** `copies`: EngineCopies; `machines`: the machines as GET /api/engines/installed says them; `need`: the scout a copy takes, as the
   *  controller says it; `admin`: whether the person may write. */
  constructor({ copies, machines = () => [], need = () => null, admin = () => false } = {}) {
    if (!copies) throw new Error("EngineCopyView: needs the copies");
    Object.assign(this, { copies, machines, need, admin });
    this.chosen = {};
  }

  /** The machines whose scout makes a copy's pieces now: on line, of a kind that runs assemblies, of the scout it takes. */
  makers() { return (this.machines() || []).filter((machine) => machine.copies && machine.online); }

  /** Whether engine `id`'s `version` stands whole on `machine`: its venv's wheels can go into the copy. */
  static stands(machine, id, version) {
    return (machine.installed || []).some((row) => row.engine === id && row.version === version && row.state === "installed");
  }

  /** The machines that make a copy's pieces where engine `id`'s `version` stands whole: an archive's wheels come from one of them. */
  wheelers(id, version) { return this.makers().filter((machine) => EngineCopyView.stands(machine, id, version)); }

  /** The machine chosen for engine `id`'s copy of `version`: the one chosen, else one where that version stands whole (its wheels go into
   *  the copy), else the first that can; none when none can. */
  maker(id, version) {
    const makers = this.makers();
    const chosen = makers.find((machine) => machine.hostId === this.chosen[id]);
    return (chosen || makers.find((machine) => EngineCopyView.stands(machine, id, version)) || makers[0] || null)?.hostId || null;
  }

  /** Engine `id`'s copy to be made on machine `host`; `""` — an archive's copy with no wheels. */
  choose(id, host) { this.chosen[id] = host; }

  /** The machine a save of engine `id`'s `version` names. A copy that takes a scout (a repository, pip): the one chosen. An archive the
   *  controller fetches alone: a machine only for the wheels of the version as it stands there — the one chosen of those where it stands,
   *  none when it stands nowhere or the person chose none, so a save never holds a machine to a scout it does not need. */
  hostFor(id, version) {
    if (this.copies.savable(id)?.machine) return this.maker(id, version);
    if (this.chosen[id] === "") return null;
    const wheelers = this.wheelers(id, version);
    return (wheelers.find((machine) => machine.hostId === this.chosen[id]) || wheelers[0] || null)?.hostId || null;
  }

  /** Whether a copy of the version engine `row`'s package pins is kept on the NAS whole (or whole but for some wheels): what the list
   *  says beside the engine's jobs (#227). false for none, or a broken one; null while the copies are not read, or for an engine whose copy
   *  the controller does not speak of — the list says nothing then, not «no copy». */
  kept(row) {
    if (this.copies.state !== "read") return null;
    const savable = this.copies.savable(row.id);
    if (!savable?.version) return null;
    const copy = this.copies.copyOf(row.id, savable.version);
    return !!copy && EngineCopyView.standing(copy) !== "broken";
  }

  /** The block for engine `row`; nothing for a group or an engine whose copy the controller does not speak of. */
  html(row) {
    if (this.copies.state === "failed") return this.section("unknown", `<p class="engines-card-hint">${escapeHtml(t("enginesCopiesUnread", { error: this.copies.error }))}</p>`);
    const savable = this.copies.savable(row.id);
    if (!savable) return "";
    if (!savable.version) return this.section("refused", this.refusedHtml(savable.refused));
    const copy = this.copies.copyOf(row.id, savable.version);
    const unread = this.copies.unreadableOf(row.id).find((one) => one.version === savable.version) || null;
    const store = this.copies.store();
    const mark = this.markWords(copy, unread);
    const parts = [this.stripHtml(row, savable, copy, mark, store)];
    if (mark.pieces) parts.push(mark.pieces);
    const job = this.jobHtml(`${row.id}@${savable.version}`);
    if (job) parts.push(job);
    if (this.copies.failure) parts.push(`<p class="engines-card-hint bad" data-t="engines-copy-failure">${escapeHtml(this.copies.failure)}</p>`);
    if (store && !store.usable) parts.push(this.storeRefusedHtml(store));
    else if (!savable.savable) parts.push(this.refusedHtml(savable.refused));
    parts.push(this.othersHtml(row, savable.version));
    const foot = this.footHtml(row, savable, store);
    if (foot) parts.push(foot);
    // A frozen package's version may leave its author's feed one day: the copy is what keeps it (#227).
    if (row.versions?.from === "frozen") parts.push(`<p class="engines-card-hint" data-t="engines-copy-frozen">${escapeHtml(t("enginesCopyFrozenHint"))}</p>`);
    return this.section(this.stateOf(row, savable, copy, unread), parts.join(""), false);
  }

  /** The block's one line (issue #298, variant В «Таблица и полоса NAS»): what it is, the version it is of, how the copy stands, and the
   *  acts at its end — so a reader sees «Копия на NAS · v1.1.84 · копии нет · [Сохранить]» without unfolding a form first. The words of
   *  the state are `markWords`' — the same sentence the detail lines carry, said once here. */
  stripHtml(row, savable, copy, mark, store) {
    return `<div class="engines-copy-strip" data-t="engines-copy-strip" data-t-state="${mark.state}">`
      + `<span class="engines-copy-label">${escapeHtml(t("enginesCopyTitle"))}</span>`
      + `<code class="engines-copy-version" data-t="engines-copy-version" aria-label="${escapeHtml(t("enginesCopyVersion", { version: savable.version }))}">${escapeHtml(savable.version)}</code>`
      + `<span class="engines-copy-state${mark.bad ? " bad" : ""}" data-t="engines-copy-mark" data-t-state="${mark.state}">${escapeHtml(mark.words)}</span>`
      + `<span class="engines-card-copy-acts">${this.canAct(savable, store) ? this.actsHtml(row, savable, copy) : ""}</span></div>`;
  }

  /** Whether an admin may act on this copy at all: the engine's package must be one a copy can be kept of, and the store one that takes it.
   *  Why not is said in words under the line; a button the controller would refuse is not drawn. */
  canAct(savable, store) { return this.admin() && savable.savable && !(store && !store.usable); }

  /** Which machine the copy comes from, named in the foot line: the one whose scout makes the snapshot (a copy that takes one), or the
   *  one whose installed version gives an archive its wheels. An admin who has more than one machine to choose from gets the choice
   *  where the name stands — the variant draws a name, and a name drawn over a decision that exists takes the decision away; a viewer,
   *  and an admin with the single machine that can make the copy, get the name. And where a copy takes a scout but no machine can make
   *  one, the foot says why, with the scout's version the machines lack (issue #298). */
  footHtml(row, savable, store) {
    const parts = [];
    if (savable.machine) {
      const makers = this.makers();
      if (makers.length) parts.push(this.hostHtml(row, "enginesCopyMachine", makers, this.maker(row.id, savable.version),
        (machine) => EngineCopyView.stands(machine, row.id, savable.version) ? t("enginesCopyMachineInstalled", { name: machine.name || machine.hostId }) : machine.name || machine.hostId));
      else parts.push(`<p class="engines-card-hint" data-t="engines-copy-no-machine">${escapeHtml(t("enginesCopyNoMachine", { version: this.need("copies") || "" }))}</p>`);
    } else {
      const wheelers = this.wheelers(row.id, savable.version);
      if (wheelers.length) {
        parts.push(this.hostHtml(row, "enginesCopyWheelsFrom", wheelers, this.hostFor(row.id, savable.version),
          (machine) => machine.name || machine.hostId, true));
      }
    }
    if (store?.usable) parts.push(this.meterHtml(store), this.usageHtml(store));
    if (!parts.length) return "";
    return `<div class="engines-copy-foot" data-t="engines-copy-foot">${parts.join("")}</div>`;
  }

  /** `machines` are the ones this copy may come from, `chosen` the one the rule of `maker`/`hostFor` picked. A choice is drawn wherever the
   *  person really has one: several machines, or an archive, which may also go without wheels. One machine that must make the copy is named
   *  in words — a box of one choice is not a choice, and the variant of the owner names such a machine. */
  hostHtml(row, key, machines, chosen, words, wheels = false) {
    const label = `<span class="engines-copy-foot-label">${escapeHtml(t(key))}</span>`;
    if (!this.admin() || (!wheels && machines.length < 2)) {
      // Named in words, in the short form of the variant: the reason a machine was chosen is a thing to compare, and here there is none.
      const name = chosen ? (machines.find((machine) => machine.hostId === chosen)?.name || chosen) : t("enginesCopyNoWheels");
      return `<span class="engines-copy-foot-item" data-t="engines-copy-machine">${label}${escapeHtml(name)}</span>`;
    }
    const options = (wheels ? [`<option value=""${chosen ? "" : " selected"}>${escapeHtml(t("enginesCopyNoWheels"))}</option>`] : [])
      .concat(machines.map((machine) => `<option value="${escapeHtml(machine.hostId)}"${machine.hostId === chosen ? " selected" : ""}>${escapeHtml(words(machine))}</option>`));
    return `<label class="engines-copy-foot-item">${label}<select data-engine-copy-host="${escapeHtml(row.id)}" data-t="engines-copy-host">${options.join("")}</select></label>`;
  }

  /** The fill of the copies' quota, in percent of the limit the controller said; 0 when no limit is said — a bar of an unknown limit
   *  would be a figure made of nothing. Decoration: the figures themselves stand in the words beside it. */
  static share(store) {
    const limit = Number(store.limitBytes) || 0;
    if (limit <= 0) return 0;
    return Math.min(100, Math.round((Number(store.usedBytes) || 0) / limit * 1000) / 10);
  }

  meterHtml(store) {
    return `<span class="engines-copy-meter" aria-hidden="true"><i style="width:${EngineCopyView.share(store)}%"></i></span>`;
  }

  section(state, body, label = true) {
    return `<div class="engines-card-copy" data-t="engines-copy" data-t-state="${state}">`
      // The strip says what the block is; only the blocks without a strip — a copy the controller does not speak of, an inventory that
      // does not read — need the heading to say it.
      + (label ? `<h3 class="engines-group-title">${escapeHtml(t("enginesCopyTitle"))}</h3>` : "") + `${body}</div>`;
  }

  /** The block's state, one word for a test: running, broken, whole, partial, none, refused, store. A copy whose inventory does not read
   *  is broken; one that holds its pieces and not all of its version's wheels is partial (#323). */
  stateOf(row, savable, copy, unread) {
    if (this.copies.running(`${row.id}@${savable.version}`)) return "running";
    if (copy) return EngineCopyView.standing(copy);
    if (unread) return "broken";
    const store = this.copies.store();
    if (store && !store.usable) return "store";
    return savable.savable ? "none" : "refused";
  }

  /** How a copy stands, one word: `whole`, `partial` — its pieces whole, and not all of its version's wheels, the controller's `gap`
   *  saying why (#323) —, or `broken`: a piece missing, found broken at its last check, or a state this page does not know. */
  static standing(copy) {
    if (!copy.checked?.ok) return "broken";
    return copy.state === "whole" || copy.state === "partial" ? copy.state : "broken";
  }

  /** How the copy of the pinned version stands, in the block's one line: kept, its size and the last check, and what of its version's
   *  wheels it does not hold; what is missing; an inventory `unread` — kept, and not readable —; or that none is kept. `pieces` are the
   *  block's detail, kept with the line because they are the same fact taken apart: what of the copy is on the disk. */
  markWords(copy, unread = null) {
    if (!copy && unread) {
      return { state: "unreadable", bad: true, pieces: "", words: t("enginesCopyUnreadable", { file: unread.unreadable, why: unread.why }) };
    }
    if (!copy) return { state: "none", bad: false, pieces: "", words: t("enginesCopyNone") };
    const day = Number.isFinite(copy.checked?.at) ? Dating.of(lang).dateTime(copy.checked.at) : "";
    let words;
    let state;
    let bad = false;
    if (copy.state !== "whole" && copy.state !== "partial") {
      words = t("enginesCopyMissing", { pieces: (copy.missing || []).join(", ") }); state = "missing"; bad = true;
    } else if (!copy.checked?.ok) {
      words = t("enginesCopyBroken", { why: copy.checked?.broken || "", day }); state = "broken"; bad = true;
    } else {
      const how = t(copy.checked.how === "checked" ? "enginesCopyHowChecked" : "enginesCopyHowSaved");
      const size = MachineSize.pageMiB(copy.bytes / 2 ** 20);
      if (copy.state === "partial") {
        words = t("enginesCopyPartial", { size, how, day, gap: copy.gap || "" }); state = "partial"; bad = true;
      } else {
        words = t("enginesCopyWhole", { size, how, day }); state = "whole";
      }
    }
    const pieces = (copy.pieces || []).length
      ? `<ul class="engines-card-copy-pieces">${(copy.pieces || []).map((piece) => `<li data-t="engines-copy-piece" data-t-id="${escapeHtml(piece.kind)}">`
          + `${escapeHtml(this.pieceWords(piece))} · <code>${escapeHtml(piece.name)}</code> · ${escapeHtml(MachineSize.pageMiB(piece.bytes / 2 ** 20))}`
          + ` · <code title="${escapeHtml(piece.sha256)}">${escapeHtml(String(piece.sha256).slice(0, 12))}</code></li>`).join("")}</ul>`
      : "";
    return { state, bad, pieces, words };
  }

  /** What a piece is, in words. */
  pieceWords(piece) {
    if (piece.kind === "git") return t("enginesCopyPieceGit", { commit: String(piece.commit || "").slice(0, 12) });
    if (piece.kind === "wheels") {
      return piece.python ? t("enginesCopyPieceWheels", { count: piece.count ?? "?", python: piece.python })
        : t("enginesCopyPieceWheelsUnsaid", { count: piece.count ?? "?" });
    }
    return t(piece.kind === "archive" ? "enginesCopyPieceArchive" : "enginesCopyPieceFetch");
  }

  /** The job of this copy, while it runs or when it failed: its kind and its last lines; another copy's job, when one runs. */
  jobHtml(tag) {
    const job = this.copies.job();
    if (!job) return "";
    if (job.running && job.tag !== tag) {
      return `<p class="engines-card-hint" data-t="engines-copy-job" data-t-state="other">${escapeHtml(t("enginesCopyOtherJob", { tag: job.tag }))}</p>`;
    }
    if (job.tag !== tag) return "";
    if (job.running) {
      const line = this.copies.lines[this.copies.lines.length - 1] || "";
      const key = job.kind === "check" ? "enginesCopyChecking" : "enginesCopySaving";
      return `<p class="engines-card-hint" data-t="engines-copy-job" data-t-state="running">${escapeHtml(t(key, { line }))}</p>`;
    }
    if (job.done && !job.ok) {
      return `<p class="engines-card-hint bad" data-t="engines-copy-job" data-t-state="failed">${escapeHtml(t("enginesCopyFailed", { error: job.error || "" }))}</p>`;
    }
    return "";
  }

  /** The copies of the engine's versions other than the pinned `version`, each with its size and whether it is whole, and an admin's
   *  deletion; an inventory of another version that does not read is said with its file — the controller refuses to delete what it cannot
   *  read, so no button is offered for it. */
  othersHtml(row, version) {
    const others = this.copies.othersOf(row.id, version);
    const unread = this.copies.unreadableOf(row.id).filter((one) => one.version !== version);
    if (!others.length && !unread.length) return "";
    const busy = !!this.copies.job()?.running || !!this.copies.acting;
    const lines = others.map((copy) => {
      const standing = EngineCopyView.standing(copy);
      const said = { whole: "", partial: "enginesCopyOtherPartial", broken: "enginesCopyOtherBroken" }[standing];
      const broken = said ? ` · ${escapeHtml(t(said))}` : "";
      const named = `data-engine-copy-id="${escapeHtml(row.id)}" data-engine-copy-version="${escapeHtml(copy.version)}"`;
      const remove = this.admin()
        ? ` ${new Button({ kind: "danger", text: t("enginesCopyDelete"), disabled: busy, attrs: `data-engine-copy-act="delete" data-t="engines-copy-delete" ${named}` }).html()}`
        : "";
      return `<li data-t="engines-copy-other" data-t-id="${escapeHtml(copy.version)}" data-t-state="${standing}">`
        + `<code>${escapeHtml(copy.version)}</code> · ${escapeHtml(MachineSize.pageMiB(copy.bytes / 2 ** 20))}${broken}${remove}</li>`;
    });
    for (const one of unread) {
      lines.push(`<li class="bad" data-t="engines-copy-other" data-t-id="${escapeHtml(one.version)}" data-t-state="unreadable">`
        + `${escapeHtml(t("enginesCopyUnreadable", { file: one.unreadable, why: one.why }))}</li>`);
    }
    return `<p class="engines-card-hint">${escapeHtml(t("enginesCopyOthers"))}</p><ul class="engines-card-copy-others">${lines.join("")}</ul>`;
  }

  refusedHtml(refused) {
    const key = EngineCopyView.REFUSED[refused?.why];
    const words = key ? t(key, { id: refused.id || "" }) : String(refused?.words || "");
    return `<p class="engines-card-hint" data-t="engines-copy-refused" data-t-state="${escapeHtml(refused?.why || "")}">${escapeHtml(words)}</p>`;
  }

  storeRefusedHtml(store) {
    const key = EngineCopyView.STORE[store.refused?.why];
    const words = key ? t(key, { root: store.root }) : String(store.refused?.words || "");
    return `<p class="engines-card-hint bad" data-t="engines-copy-store" data-t-state="${escapeHtml(store.refused?.why || "")}">${escapeHtml(words)}</p>`;
  }

  usageHtml(store) {
    const used = t("enginesCopyStoreUsage", { used: MachineSize.pageSpace(store.usedBytes || 0), limit: MachineSize.pageSpace(store.limitBytes || 0) });
    const free = Number.isFinite(store.freeBytes) ? ` · ${t("enginesCopyStoreFree", { free: MachineSize.pageSpace(store.freeBytes) })}` : "";
    return `<p class="engines-card-hint" data-t="engines-copy-usage">${escapeHtml(used + free)}</p>`;
  }

  /** An admin's acts, at the end of the block's line: save the copy — or save it again — and, of a copy that is kept, check it and delete
   *  it. Which machine the copy comes from is not asked here: it is named in the foot line, and only there, so the same choice is not
   *  made twice on one screen. */
  actsHtml(row, savable, copy) {
    const busy = !!this.copies.job()?.running || !!this.copies.acting;
    const named = `data-engine-copy-id="${escapeHtml(row.id)}" data-engine-copy-version="${escapeHtml(savable.version)}"`;
    const button = (kind, key, attrs) => new Button({ kind, text: t(key), disabled: busy, attrs: `${attrs} ${named}` }).html();
    const keep = copy
      ? button("plain", "enginesCopyCheck", 'data-engine-copy-act="check" data-t="engines-copy-check"')
        + button("danger", "enginesCopyDelete", 'data-engine-copy-act="delete" data-t="engines-copy-delete"')
      : "";
    return (savable.machine && !this.makers().length ? ""
      : button("main", copy ? "enginesCopySaveAgain" : "enginesCopySave", 'data-engine-copy-act="save" data-t="engines-copy-save"')) + keep;
  }
}
