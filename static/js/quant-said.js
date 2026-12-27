// What a person is told of one file of the quant step (issue #749): the words its bar, its hover, the row of facts and the card's first line are
// made of, so that the four never say one file two ways. The numbers are HfQuant's and QuantName's, the reading /quants prints; the verdict on a
// file that is not whole is LibraryLack's. A number nobody knows is "" here, and what is made of it leaves it out.
import { HfQuant } from "./hf-repo-view.js";
import { Counting } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { LibraryLack } from "./library-lack.js";
import { MachineSize } from "./machine-size.js";
import { QuantName } from "./quant-name.js";
import { QuantScale } from "./quant-scale.js";

export class QuantSaid {
  /** The verdicts on a file of the library that its bar shows. */
  static LACKS = ["parts", "broken", "failed"];

  /** @param entry an entry of the row (quant-row.js `merge`). `foreign`: why the engine picked reads no file of its format; `barred`: that the
   *  engine is blocked for the model, or that nobody read which are (machine-build.js `quantRowView`). */
  constructor(entry) {
    this.entry = entry;
    this.lack = entry.card?.lack || null;
    /** What the machine has of it: "here"; "failed", here and its last load failed; "parts", "broken", not to be started; "absent". */
    this.state = !entry.here ? "absent" : QuantSaid.LACKS.includes(this.lack?.state) ? this.lack.state : "here";
    const band = QuantName.band(entry.name);
    this.tone = QuantName.tone(band);
    this.quality = band && t(band);
    /** The grade in the few words a bar has room for; "" for a name the table does not weigh. */
    this.grade = band && t(QuantName.bandWord(band));
  }

  /** The machine holds a copy the library has no file of (issue #170): its start reads that copy. */
  get held() { return this.lack?.state === "cached"; }
  /** A whole file on the machine: one a launch may be put on. */
  get whole() { return this.state === "here" || this.state === "failed"; }
  /** It cannot be pressed, not even to be looked at: the engine picked would not read it, or is not to be picked. */
  get shut() { return !!(this.entry.foreign || this.entry.barred); }

  /** The vendor's prefix of the quant's name («UD»), "" for none, and the name after it. */
  get prefix() { return this.entry.name.slice(0, -this.base.length).replace(/-$/, ""); }
  get base() { return this.entry.name.slice(-HfQuant.base(this.entry.name).length); }
  /** The quant's name, with what tells this file from another of that name. */
  get name() { return [this.entry.name, this.entry.twin].filter(Boolean).join(" · "); }

  get size() { return this.entry.sizeGb ? QuantScale.words(this.entry.sizeGb) : ""; }
  get figure() { return this.entry.sizeGb ? MachineSize.figure(this.entry.sizeGb) : ""; }
  /** The bits a weight takes: the table's average, else the nominal ones its name says. */
  get bits() { return this.entry.avg ?? this.entry.bits ? Counting.of(lang).figure(this.entry.avg ?? this.entry.bits) : ""; }
  /** Its share of the F16 file of the model; only of a name the table weighs. */
  get share() { return this.entry.avg == null ? "" : `≈${Counting.of(lang).percent(QuantName.sizePct(this.entry.avg) / 100)}`; }

  /** What its name means, as /quants reads it: the words of its letters, and its grade; "" for a name the table does not weigh. */
  get meaning() {
    const words = QuantName.parts(this.entry.name)?.filter((part) => !part.digit).map((part) => t(part.word)).join(", ");
    return this.quality && t("quantMeaning", { words, grade: this.quality[0].toLocaleUpperCase(lang) + this.quality.slice(1) });
  }

  /** Whether the file is on the machine, or what is wrong with it. */
  get where() { return LibraryLack.words(this.lack) || t(this.entry.here ? "quantRowHere" : "quantRowNotHere"); }

  /** What fetching it is called: the rest of it, the whole anew, or the file. */
  get fetch() { return t({ parts: "quantFetchRest", broken: "quantFetchAgain" }[this.state] || "quantFetch"); }
  /** Where it is fetched: /hf with the file's repository open and the file ticked (issue #268: nothing downloads by itself), by its quant and by its own
   *  name: a repository may hold two models of one quant (#772). The one place this address is written; /hf reads the same words (hf-page.js `start`).
   *  "" for a file of no repository. */
  get href() {
    const { repo, pick, file } = this.entry;
    return repo ? `/hf?repo=${encodeURIComponent(repo)}&file=${encodeURIComponent(file.name)}&pick=${encodeURIComponent(pick)}` : "";
  }

  /** All of it in one line: the hover of the bar and what a screen reader calls it. */
  get line() {
    return [this.name, this.size, this.bits && t("quantCardBits", { avg: this.entry.avg ?? this.entry.bits }), this.grade || t("quantNoGrade"), this.where, this.entry.foreign, this.entry.file.name].filter(Boolean).join(" · ");
  }
}
