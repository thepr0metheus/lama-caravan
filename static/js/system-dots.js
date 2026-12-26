// The dot of each row of /system (#768): what it says at a glance of the thing the row stands for. One table holds every rule, here and in docs/frontend.md («The page
// /system», «The dots»), and scripts/test_js_system_dots.py holds the two to one another: a case the table has not is a case the document has not.
//
// A dot is a verdict, and the row's words are chosen by the same one (`state`), so the two cannot part: a red dot beside «running» was how the page of before read.
// «Not known» is a verdict of its own — the grey dot — and never the green one: a controller that did not answer, a machine that is silent, an account that may not look.

/** What the page says of a row: `dot`, the colour, and `state`, which case of the table it is. */
export class SystemDots {
  /** The dots a row can wear: all is well, there is something to do, it does not work, and nothing can be said. */
  static KINDS = ["good", "todo", "bad", "none"];

  /** The dots from the one that calls a person the loudest: by it a row of several machines chooses the one it speaks of. What is not known goes before what is well. */
  static WORST = ["bad", "todo", "none", "good"];

  /** The free room of the models' disk under which there is no room for one more model, GB: the figure the page has always turned at. */
  static LOW_GB = 50;

  /** The rules, a row's in their order: the first that holds is its verdict. [row, state, dot, when(facts)] */
  static RULES = [
    ["caravan", "unread", "none", (it) => it.unread],
    ["caravan", "proxy-down", "bad", (it) => it.proxyDown],
    ["caravan", "data-shut", "bad", (it) => it.dataShut],
    ["caravan", "settings-unread", "bad", (it) => it.settingsUnread],
    ["caravan", "works", "good", () => true],

    ["scouts", "unread", "none", (it) => it.unread],
    ["scouts", "settings-unread", "none", (it) => it.settingsUnread],
    ["scouts", "no-machines", "none", (it) => !it.machines],
    ["scouts", "silent", "bad", (it) => it.silent > 0],
    ["scouts", "old", "todo", (it) => it.old > 0],
    ["scouts", "waiting", "none", (it) => it.waiting > 0],
    ["scouts", "connected", "good", () => true],

    ["disk", "unread", "none", (it) => it.unread],
    ["disk", "unmeasured", "none", (it) => !it.measured],
    ["disk", "low", "bad", (it) => it.freeGb < SystemDots.LOW_GB],
    ["disk", "room", "good", () => true],

    ["driver", "unread", "none", (it) => it.unread],
    ["driver", "settings-unread", "none", (it) => it.settingsUnread],
    ["driver", "no-cards", "none", (it) => !it.cards],
    ["driver", "silent", "none", (it) => it.silent],
    ["driver", "installing", "good", (it) => it.installing],
    ["driver", "refused", "none", (it) => it.refused],
    ["driver", "asking", "none", (it) => it.asking],
    ["driver", "failed", "bad", (it) => it.failed],
    ["driver", "broken", "bad", (it) => it.broken],
    ["driver", "loses-cards", "todo", (it) => it.losesCards],
    ["driver", "reboot", "todo", (it) => it.reboot],
    ["driver", "newer", "todo", (it) => it.newer],
    ["driver", "current", "good", () => true],

    ["people", "unread", "none", (it) => it.unread],
    ["people", "no-accounts", "none", (it) => !it.accounts],
    ["people", "known", "good", () => true],

    ["agents", "viewer", "none", (it) => it.viewer],
    ["agents", "unread", "none", (it) => it.unread],
    ["agents", "nobody", "none", (it) => !it.agents],
    ["agents", "expired", "todo", (it) => it.expired],
    ["agents", "known", "good", () => true],

    ["settings", "settings-unread", "bad", (it) => it.settingsUnread],
    ["settings", "ready", "good", () => true],
  ];

  /** The verdict on a row by its facts. A row no rule holds for has no words either: that is a mistake of the code, and it says so. */
  static of(row, facts) {
    const rule = SystemDots.RULES.find(([of, , , when]) => of === row && when(facts));
    if (!rule) throw new Error(`SystemDots: no rule for the row "${row}"`);
    const [, state, dot] = rule;
    return { state, dot };
  }
}
