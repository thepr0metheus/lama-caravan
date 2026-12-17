// The parameters of the settings panel link each field to the command's actual token owners. They stand in a grid of the stage, which
// scrolls down by itself (issue #104): the carousel that scrolled them sideways under ‹ › arrows is gone, and so is its kept position.
export class LaunchParameterShelf {
  constructor(root) { this.root = root; this.owners = []; this.pointed = []; this.focused = []; }

  bind(doc) {
    this.doc = doc;
    doc.addEventListener("mouseover", (event) => this.hover(event.target));
    doc.addEventListener("mouseout", (event) => this.hover(event.relatedTarget));
    doc.addEventListener("focusin", (event) => this.focus(event.target));
    doc.addEventListener("focusout", (event) => this.focus(event.relatedTarget));
  }

  at(target) {
    const root = this.root();
    const inside = root?.contains(target);
    const field = inside ? target?.closest?.("[data-launch-field]") : null;
    const token = inside ? target?.closest?.("[data-launch-owner]") : null;
    return { field, owners: field ? field.dataset.launchField.split(" ") : token?.dataset.launchOwner ? [token.dataset.launchOwner] : [] };
  }

  hover(target) {
    const { field, owners } = this.at(target);
    this.pointed = owners;
    this.select(owners.length ? owners : this.focused, !!field);
  }

  focus(target) {
    const { field, owners } = this.at(target);
    this.focused = owners;
    this.select(owners.length ? owners : this.pointed, !!field);
  }

  select(owners, reveal) {
    if (owners.join(" ") === this.owners.join(" ")) return;
    this.owners = owners;
    this.highlight(reveal);
  }

  /** The owner of each token of the launch's line, as the rows of the panel name theirs (`data-launch-field`): the alias whose command
   *  wrote it (`aliases`, the preview's alias ID per token, #651 step 5.4c: a row is an alias), else what the preview says owns it
   *  (`owners`: a field, the operator's own words); "" for a word nobody owns. The flags are the preview's word, never read here off a
   *  table of the page's own. */
  static tokenOwners(tokens, owners, aliases = null) {
    return tokens.map((_, at) => aliases?.[at] || owners?.[at] || "");
  }

  highlight(reveal = false) {
    const root = this.root();
    for (const field of root?.querySelectorAll?.("[data-launch-field]") || []) {
      field.classList.toggle("is-highlight", field.dataset.launchField.split(" ").some((owner) => this.owners.includes(owner)));
    }
    const tokens = [...(root?.querySelectorAll?.("[data-launch-owner]") || [])];
    for (const token of tokens) token.classList.toggle("is-highlight", !!token.dataset.launchOwner && this.owners.includes(token.dataset.launchOwner));
    if (reveal) {
      const token = tokens.find((t) => this.owners.includes(t.dataset.launchOwner));
      const box = token?.closest?.(".launch-command");
      if (token && box) {
        // Bring the token into view inside the command box alone — never scroll the page (issue #13, the owner: "см поле
        // внизу вниз проваливается если выбираю"). Applying a set refreshes the command and reveals its first highlighted
        // token; scrollIntoView scrolled every ancestor, the page among them, so the top bar and the machine's head left
        // the screen and the field below was cut by the window's edge. This moves the box's own scroll only.
        const br = box.getBoundingClientRect(), tk = token.getBoundingClientRect();
        if (tk.top < br.top) box.scrollTop -= br.top - tk.top;
        else if (tk.bottom > br.bottom) box.scrollTop += tk.bottom - br.bottom;
        if (tk.left < br.left) box.scrollLeft -= br.left - tk.left;
        else if (tk.right > br.right) box.scrollLeft += tk.right - br.right;
      }
    }
  }

  /** The panel drawn again: the field and the tokens the pointer or the keyboard is on lit again. */
  restore() {
    this.highlight();
  }
}
