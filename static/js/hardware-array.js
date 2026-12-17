// An array's panel on the hardware page (issue #118, the owner's choice «3Б»): its read speed, large, with where the figure comes from; a bar
// for each of its disks — what the disk gives inside the frame of what its link passes, and for a disk behind a chipset orange dashes at the
// chipset's link to the processor, which it shares with SATA, USB and the network; a bar of the disks together, on an axis in GB/s; the
// level's rule in words; the disks as rows, each of which chooses its disk; the write speed and what «Замерить» found. Every figure is
// HardwarePaths' own — the reading is arrayRead, the one the paths go at: this panel draws, it works nothing out.
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";
import { HardwareFacts } from "./hardware-facts.js";
import { HardwarePaths } from "./hardware-paths.js";
import { HardwareSpeeds } from "./hardware-speeds.js";

export class HardwareArrayPanel {
  /** The words of each rule (HardwarePaths.ARRAY_RULES): the label of the bar of the whole array, how it reads, how it writes. */
  static RULES = {
    striped: { total: "hardwareArrayTogether", read: "hardwareArrayRuleStriped", write: "hardwareArrayWriteStriped" },
    mirrored: { total: "hardwareArrayWhole", read: "hardwareArrayRuleMirrored", write: "hardwareArrayWriteMirrored" },
    unknown: { total: "hardwareArrayWhole", read: "hardwareArrayRuleUnknown", write: "" },
  };
  /** Why the reading is not known, in words, by HardwarePaths.arrayFigure's `missing`. */
  static MISSING = { rule: "hardwareArrayRuleUnknown", unseen: "hardwareArrayMissingUnseen", member: "hardwareArrayMissingMember",
                     link: "hardwareArrayMissingLink" };
  /** The steps an axis may go by, within a power of ten, and how many it may take at most. */
  static STEPS = [1, 2, 2.5, 5];
  static TICKS_MOST = 5;

  /** `chip(source)` is the page's mark of where a figure comes from (HardwarePage.chip): one place draws it. */
  constructor(facts, node, chip) {
    this.facts = facts;
    this.node = node;
    this.chip = chip;
    this.paths = new HardwarePaths(facts);
    this.read = this.paths.arrayRead(node);
    this.write = this.paths.arrayWrite(node);
    this.links = this.paths.arrayLinks(node);
  }

  /** ①, ②, … ⑳, then the number itself. */
  static sign(at) { return at < 20 ? String.fromCodePoint(0x2460 + at) : String(at + 1); }

  /** A speed's figure, "" for none. */
  static said(gbs) { return HardwareSpeeds.said(gbs); }

  /** Where a member stands: on the processor's own lanes, behind the chipset, behind N chipsets; "" when its way up is not known. */
  static place(chipsets) {
    if (chipsets === null || chipsets === undefined) return "";
    if (chipsets === 0) return t("hardwareArrayOnProcessor");
    return chipsets === 1 ? t("hardwareArrayBehindChipset") : t("hardwareArrayBehindChipsets", { n: chipsets });
  }

  /** An axis for `largest` GB/s: the fewest round steps up from 0 that reach it, TICKS_MOST at most; null when nothing is known to scale. */
  static axis(largest) {
    if (!(largest > 0)) return null;
    const power = 10 ** Math.floor(Math.log10(largest));
    const steps = [power / 10, power].flatMap((scale) => HardwareArrayPanel.STEPS.map((step) => step * scale)).concat(10 * power);
    // A step's count is rounded against the float's noise: 0.6 is three steps of 0.2, not four.
    const count = (step) => Math.ceil(Number((largest / step).toPrecision(12)));
    const step = steps.find((each) => count(each) <= HardwareArrayPanel.TICKS_MOST);
    return { top: step * count(step), ticks: Array.from({ length: count(step) + 1 }, (_, at) => Number((step * at).toPrecision(12))) };
  }

  /** Each member as the bars and the rows draw it: its sign, what it gives (the paths' own figure for it), what its link passes (`frame`),
   *  the chipset's link it shares on its way to the processor (`shared`) and how many chipsets it stands behind. */
  members() {
    return this.read.worked.figures.map(({ member, gbs, source }, at) => {
      const array = member.role === "array";
      const link = array ? null : this.paths.uplink(member.id);
      const up = array ? null : this.facts.uplinkToProcessor(member.id);
      return { member, sign: HardwareArrayPanel.sign(at), gives: { gbs, source }, link, frame: array ? this.paths.arrayLinks(member).gbs : link?.gbs ?? null,
               shared: up?.shared ? up : null, chipsets: array ? null : this.facts.chipsetsAbove(member.id) };
    });
  }

  html(hints = "") {
    const members = this.members();
    // The board's line of an array — its size and where it is mounted — is no fact of it, so the panel says it once. The measurement is said
    // with the write, under the disks: not again in the list.
    const facts = (this.node.facts || []).filter((fact) => fact.source !== "measured")
      .map((fact) => `<li>${escapeHtml(fact.words)} ${this.chip(fact.source)}</li>`).join("");
    return `<div class="hw-array-head"><h3>${escapeHtml(this.node.title)}</h3>${this.readHtml()}</div>`
      + (this.node.sub ? `<p class="hw-sub-line">${escapeHtml(this.node.sub)}</p>` : "") + hints
      + (facts ? `<ul class="hw-facts">${facts}</ul>` : "")
      + this.barsHtml(members) + this.legendHtml(members)
      + `<p class="hw-array-words" data-t="hardware-array-rule" data-t-state="${escapeHtml(this.read.worked.missing || this.read.worked.rule)}">${escapeHtml(this.ruleWords())}</p>`
      + `<div class="hw-array-members" data-t="hardware-array-members"><span class="hw-array-members-head">${escapeHtml(t("hardwareArrayMembers", { n: members.length }))}</span>`
      + `${members.map((entry) => this.memberHtml(entry)).join("")}</div>`
      + `<dl class="hw-array-rows">${this.writeHtml()}${this.measuredHtml()}</dl>${this.partOfHtml()}`;
  }

  /** The reading, large: ≈ GB/s with where it comes from (measured, written by hand, the reference), or "not known". */
  readHtml() {
    const { gbs, source } = this.read;
    const figure = gbs ? `≈${t("hardwareGbs", { n: HardwareArrayPanel.said(gbs) })}` : t("hardwareNotKnown");
    return `<span class="hw-array-read${gbs ? "" : " hw-array-read-unknown"}" data-t="hardware-array-read" data-t-state="${escapeHtml(source)}"><span>${escapeHtml(t("hardwareArrayReads"))}</span>`
      + `<b>${escapeHtml(figure)}</b>${gbs ? this.chip(source) : ""}</span>`;
  }

  /** A bar for each member, one for the array, and the axis they stand on, scaled to the largest figure among them. */
  barsHtml(members) {
    // Only what is known has a size to scale to; a figure not known is drawn as not known on its own bar.
    const known = [...members.flatMap((entry) => [entry.gives.gbs, entry.frame, entry.shared?.gbs]), this.read.worked.gbs, this.links.gbs]
      .filter((gbs) => gbs > 0);
    const axis = HardwareArrayPanel.axis(Math.max(0, ...known));
    const rows = members.map((entry) => this.barHtml(axis, { total: false, id: entry.member.id,
      label: `${entry.sign} ${HardwareArrayPanel.place(entry.chipsets) || entry.member.title}`, gives: entry.gives, frame: entry.frame, mark: entry.shared }));
    const total = this.barHtml(axis, { total: true, id: this.read.worked.rule, label: t(HardwareArrayPanel.RULES[this.read.worked.rule].total),
      gives: { gbs: this.read.worked.gbs, source: this.read.worked.source }, frame: this.links.gbs, mark: null });
    const ticks = axis ? axis.ticks.map((tick) => `<span class="hw-btick" style="left:${HardwareArrayPanel.share(tick, axis.top)}">`
      + `${escapeHtml(tick ? HardwareArrayPanel.said(tick) : "0")}</span>`).join("") : "";
    const scale = axis ? `<div class="hw-brow hw-baxis" data-t="hardware-array-axis"><span class="hw-blabel"></span><span class="hw-barea" aria-hidden="true">${ticks}</span>`
      + `<span class="hw-bvalue"><i>${escapeHtml(t("hardwareArrayAxis"))}</i></span></div>` : "";
    return `<div class="hw-bars" data-t="hardware-array-bars">${rows.join("")}${total}${scale}</div>`;
  }

  /** `gbs` of `top` as a CSS width or place, "0.0%" to "100.0%". */
  static share(gbs, top) { return `${Math.min(100, Math.max(0, (gbs / top) * 100)).toFixed(1)}%`; }

  /** One bar, a member's or the whole array's (`total`): the frame of what passes, what is given inside it, orange dashes where a shared link
   *  stands. A frame not known is a dashed one across the whole bar; a figure not known is no fill, and both are said in words beside it. */
  barHtml(axis, { total, id, label, gives, frame, mark }) {
    const hook = total ? 'class="hw-brow hw-btotal" data-t="hardware-array-total"' : 'class="hw-brow" data-t="hardware-array-bar"';
    const top = axis?.top;
    const framed = frame > 0 && top;
    const width = framed ? HardwareArrayPanel.share(frame, top) : "100%";
    const fill = gives.gbs > 0 && top ? `<span class="hw-bfill" data-t="hardware-array-fill" data-t-state="${escapeHtml(gives.source)}" `
      + `style="width:${HardwareArrayPanel.share(gives.gbs, framed ? frame : top)}"></span>` : "";
    const dashes = mark && mark.gbs > 0 && top ? `<span class="hw-bmark" data-t="hardware-array-mark" data-t-id="${escapeHtml(mark.id)}" `
      + `style="left:${HardwareArrayPanel.share(mark.gbs, top)}" title="${escapeHtml(t("hardwareHintSharedText", { gbs: HardwareArrayPanel.said(mark.gbs) }))}"></span>` : "";
    const value = gives.gbs > 0 ? HardwareArrayPanel.said(gives.gbs) : t("hardwareNotKnown");
    const of = frame > 0 ? ` <i>${escapeHtml(t("hardwareArrayOf", { gbs: HardwareArrayPanel.said(frame) }))}</i>` : "";
    return `<div ${hook} data-t-id="${escapeHtml(id)}" data-t-state="${escapeHtml(gives.source)}">`
      + `<span class="hw-blabel">${escapeHtml(label)}</span><span class="hw-barea" aria-hidden="true">`
      + `<span class="hw-btrack${framed ? "" : " hw-btrack-unknown"}" data-t="hardware-array-frame" data-t-state="${framed ? "known" : "unknown"}" style="width:${width}">${fill}</span>`
      + `${dashes}</span><span class="hw-bvalue">${escapeHtml(value)}${of}</span></div>`;
  }

  /** What the bars mean, and for each chipset's link the members share, which of them stand behind it and how fast it is. */
  legendHtml(members) {
    const behind = new Map();
    for (const entry of members) if (entry.shared) behind.set(entry.shared, [...(behind.get(entry.shared) || []), entry.sign]);
    const marks = [...behind].map(([link, signs]) => (link.gbs > 0 ? t("hardwareArrayLegendMark", { disks: signs.join(" "), gbs: HardwareArrayPanel.said(link.gbs) })
      : t("hardwareArrayLegendMarkUnknown", { disks: signs.join(" ") })));
    return `<p class="hw-array-words" data-t="hardware-array-legend">${escapeHtml([t("hardwareArrayLegend"), ...marks].join(" "))}</p>`;
  }

  /** How the level reads, in words: RAID 0 side by side, with the figures and the shared link that holds it back when one does; RAID 1 like
   *  one disk; what is missing when the reading is not known. */
  ruleWords() {
    const worked = this.read.worked;
    if (worked.missing) return t(HardwareArrayPanel.MISSING[worked.missing]);
    if (worked.rule !== "striped") return t(HardwareArrayPanel.RULES[worked.rule].read);
    const words = t("hardwareArrayRuleStriped", { n: worked.figures.length, each: HardwareArrayPanel.said(worked.pace), gbs: HardwareArrayPanel.said(worked.gbs) });
    return worked.held ? `${words} ${t("hardwareArrayRuleHeld", { n: worked.held.members.length, gbs: HardwareArrayPanel.said(worked.held.link.gbs) })}` : words;
  }

  /** A member's row, which chooses its disk: its sign, name and address, its slot (a disk that sits in one), where it stands, its link and
   *  speed, its passport. */
  memberHtml({ member, sign, link, chipsets }) {
    const parts = [];
    if (member.editable?.some((field) => field.field === "slot")) {
      const slot = this.facts.note(member.id).slot;
      parts.push(slot ? `${escapeHtml(slot)} ${this.chip("hand")}` : escapeHtml(t("hardwareArraySlotNone")));
    }
    const place = HardwareArrayPanel.place(chipsets);
    if (place) parts.push(escapeHtml(place));
    if (member.role === "array") parts.push(escapeHtml(t("hardwareArrayMemberArray")));
    else {
      parts.push(`<span class="hw-array-link">${escapeHtml(link?.gbs > 0 ? `${link.words} — ${t("hardwareGbs", { n: HardwareArrayPanel.said(link.gbs) })}`
        : t("hardwareArrayLinkUnknown"))}</span>`);
      const passport = member.passport;
      parts.push(passport ? `${escapeHtml(t("hardwarePassport", { read: HardwareArrayPanel.said(passport.read) || "?", write: HardwareArrayPanel.said(passport.write) || "?" }))} `
        + this.chip(passport.source) : escapeHtml(t("hardwareArrayPassportUnknown")));
    }
    const where = [String(member.address || "").replace(/^0000:/, ""), member.disk].filter(Boolean).join(" · ");
    return `<button type="button" class="hw-array-member" data-node="${escapeHtml(member.id)}" data-t="hardware-array-member" data-t-id="${escapeHtml(member.id)}">`
      + `<span class="hw-array-sign">${escapeHtml(sign)}</span><span class="hw-array-member-head"><b>${escapeHtml(member.title)}</b><span>${escapeHtml(where)}</span></span>`
      + `<span class="hw-array-member-line">${parts.join(" · ")}</span></button>`;
  }

  /** The write: RAID 0 the members side by side, RAID 1 like the slowest, each from the members' rated writing; or not known, and why. */
  writeHtml() {
    const write = this.write;
    const said = HardwareArrayPanel.said;
    const words = !(write.gbs > 0) ? t(write.missing === "member" ? "hardwareArrayWriteMissing" : "hardwareNotKnown")
      : write.held ? t("hardwareArrayWriteHeld", { gbs: said(write.gbs), n: write.held.members.length, link: said(write.held.link.gbs) })
        : t(HardwareArrayPanel.RULES[write.rule].write, { gbs: said(write.gbs), n: write.figures.length, each: said(write.pace) });
    return `<dt>${escapeHtml(t("hardwareArrayWrite"))}</dt><dd data-t="hardware-array-write" data-t-state="${escapeHtml(write.source)}">`
      + `${escapeHtml(words)}${write.gbs > 0 ? ` ${this.chip(write.source)}` : ""}</dd>`;
  }

  /** What «Замерить» kept of the array, with when; or that it has not read it yet, and how it would. */
  measuredHtml() {
    const kept = this.node.measured;
    const value = kept ? `${escapeHtml(`${t("hardwareGbs", { n: HardwareArrayPanel.said(kept.gbs) })} · ${HardwareFacts.when(kept.at)}`)} ${this.chip("measured")}`
      : `${escapeHtml(t("hardwareArrayMeasuredNone"))} ${this.chip("unknown")}`;
    return `<dt>${escapeHtml(t("hardwareLinkMeasured"))}</dt><dd data-t="hardware-array-measured" data-t-state="${kept ? "measured" : "none"}">${value}</dd>`;
  }

  /** The arrays this one is a member of (LVM over a RAID), each a row that chooses it. */
  partOfHtml() {
    const holders = this.facts.edges.filter((edge) => edge.to === this.node.id && edge.kind === "array").map((edge) => this.facts.node(edge.from)).filter(Boolean);
    return holders.map((holder) => `<button type="button" class="hw-link-row" data-node="${escapeHtml(holder.id)}" data-t="hardware-array-part-of" data-t-id="${escapeHtml(holder.id)}">`
      + `<span class="hw-link-head"><b>${escapeHtml(t("hardwareArrayPartOf", { array: holder.title }))}</b></span></button>`).join("");
  }
}
