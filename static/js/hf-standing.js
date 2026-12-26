// How our copy of a repository's file stands against Hugging Face's: the words, the colour and the mark of the "on disk" column (hf-repo-view.js).
// A file's own standing is compareLocalFile's (model-freshness.js), or what a verify found; a row of parts takes its parts' together, here.
import { DIFFERS, freshMark } from "./model-freshness.js";
import { escapeHtml } from "./utils.js";
import { HfFormat } from "./hf-format.js";
import { hfT } from "./hf-text.js";

export class HfStanding {
  //: How bad a copy's standing is: a row of parts shows its worst part.
  static ORDER = { size: 3, date: 3, unknown: 2, same: 1 };
  //: The standing of a row that has some of its parts and not all: not another build, and not the file either.
  static PARTS = "parts";

  /** The standing of a row (hf-rows.js) of whose parts `here` are the ones we have, each with its own: the worst of them, null for none. A row that lacks
   *  parts is not the file (issue #772): whatever its parts match, it says how many of them there are, and holds our size against the whole one's. */
  static of(row, here) {
    const bad = (fresh) => HfStanding.ORDER[fresh.state] || 0;
    const worst = here.reduce((worst, fresh) => (!worst || bad(fresh) > bad(worst) ? fresh : worst), null);
    if (!worst || here.length === row.files.length || DIFFERS.includes(worst.state)) return worst;
    const localSize = here.reduce((sum, fresh) => sum + (Number(fresh.detail?.localSize) || 0), 0);
    return { state: HfStanding.PARTS, found: here.length, parts: row.files.length, detail: { ...worst.detail, localSize, remoteSize: row.size } };
  }

  /** The whole of it, a hover: what it means, our copy, the one on Hugging Face. */
  static title(fresh) {
    const d = fresh.detail || {};
    const side = (word, size, date) => `${hfT(word)}: ${size ? HfFormat.bytes(size) : "?"}${date ? ` · ${date}` : ""}`;
    let head;
    if (fresh.namesake) {
      head = hfT("freshNamesake");
    } else if (fresh.verified) {
      head = { same: hfT("verifiedSame"), differs: hfT("verifiedDiffers"), unknown: hfT("verifiedUnknown"), unreadable: hfT("verifiedUnreadable") }[fresh.verified] || hfT("verifiedUnknown");
    } else if (fresh.state === HfStanding.PARTS) {
      head = HfStanding.word(fresh);
    } else {
      head = { size: hfT("freshSize"), date: hfT("freshDate"), unknown: hfT("freshUnknown"), same: hfT("freshSame") }[fresh.state] || "";
    }
    return [head, side("freshOurs", d.localSize, d.localDate), side("freshTheirs", d.remoteSize, d.remoteDate)].join("\n");
  }

  /** Its few words. Parts missing are said by the machine page's words: one lack must not read two ways. */
  static word(fresh) {
    if (DIFFERS.includes(fresh.state)) return hfT("freshWordDiffers");
    if (fresh.state === HfStanding.PARTS) return hfT("machineBuildParts", { found: fresh.found, parts: fresh.parts });
    if (fresh.state === "unknown") return hfT("freshWordUnknown");
    return hfT("freshWordSame");
  }

  /** The colour class: another build is amber, whatever made it so, and so is a file with parts missing. */
  static tone(fresh) {
    return DIFFERS.includes(fresh.state) || fresh.state === HfStanding.PARTS ? "is-differs" : `is-${fresh.state}`;
  }

  /** The mark and the words, or the mark alone (`short`). Parts missing have no mark: ✓ and ⇪ both speak of a whole file, so their words always stand. */
  static html(fresh, short = false) {
    if (fresh.state === HfStanding.PARTS) return escapeHtml(HfStanding.word(fresh));
    return `${freshMark(fresh)}${short ? "" : ` ${escapeHtml(HfStanding.word(fresh))}`}`;
  }
}
