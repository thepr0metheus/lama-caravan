// A measured figure and its unit in the words of the page's language (issue #794: the code of the pages wrote "4.2 GB" and "8 t/s" in every language, while the
// dictionaries said «ГБ» beside it). The words are rows of the dictionaries, one for a unit. check_i18n_calls.py lets no page write a unit by itself.
import * as Dictionaries from "./i18n-data.js";

export class Units {
  /** A unit as the code names it, and its row of the dictionary. */
  static ROWS = {
    B: "unitB", KB: "unitKB", MB: "unitMB", GB: "unitGB", TB: "unitTB", MiB: "unitMiB", GiB: "unitGiB", W: "unitWatt", ms: "unitMs", s: "unitSec",
    "t/s": "unitTokensPerSec", tok: "unitTokens", req: "unitRequests",
  };
  static #code = "en";
  static #words = (key, vars) => Dictionaries.translate("en", key, vars);

  /** The language of the page from now on. The module that takes a language says it (i18n.js): this one is read by utils.js, which stands under it.
   *  `words` is for a page with a table of its own (/hf): it does not load the shared dictionary of its language. */
  static speak(code, words = (key, vars) => Dictionaries.translate(code, key, vars)) {
    Units.#code = code;
    Units.#words = words;
  }

  /** "4.2 GB", «4.2 ГБ»: the figure as it is given, a space that does not break, the unit. */
  static say(figure, unit) {
    return Units.#words(Units.ROWS[unit], { n: figure });
  }

  /** The unit alone, for a figure written apart from it. */
  static word(unit) {
    return Units.say("", unit).trim();
  }

  /** So many of a unit in a second: "3.1 MB/s", «3.1 МБ/с». `word` is a unit in the page's words already. */
  static rate(figure, word) {
    return Units.#words("unitRate", { n: figure, unit: word });
  }

  /** A length of time in the shortest words the language has: "45s", «45 с». The figure stands as it is given ("1.2", 1234), as in `say`; `unit` is Intl's word:
   *  "millisecond", "second", "minute", "hour", "day". */
  static age(figure, unit) {
    return Dictionaries.Counting.of(Units.#code).span(0, unit).replace(" ", "\u00a0").replace("0", () => String(figure));
  }
}
