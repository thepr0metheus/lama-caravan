// The words of the bar's pages while the bar holds them on one line, only their icons when it does not (issue #76, the owner's variant В of
// 2026-11-14: «когда шапке тесно, страницы показываются только значками, подпись — в подсказке; шапка остаётся одной строкой и не шире
// окна»). Until this the words went below a width fixed once, 1900 px (issue #10, measured when the bar had five pages); four pages joined
// the bar since, and from 1900 to ~2181 px it stood one line wider than the window: the page scrolled sideways, «Tour» and the language
// stood off the screen, and a press on «Machines» landed on the brook. A width measured once is out of date with the next page or the next
// language; the bar's own width is not.
//
// How: the bar is laid out with the words and read — its grid's tracks against the room inside it (`fits`) — and given the icons when they
// do not fit, in the same turn, so the words never flash. It is read again when the window, the language or the bar's content changes: the
// account's name, the version and the brook's button come after the page is drawn. Each of those already comes once a frame or batched (a
// resize, a mutation record), so the reading follows it at once; not at the next animation frame, which a tab in the background never
// draws — its bar stayed with the words it had outgrown. Until it has been read, or with no script, the bar shows the icons (cards.css):
// on a grid we measure the icons too, since a viewer's suffix and the brook's settings can push the language off the end (#693).
// A flex bar (a narrow window, cards.css and topology-board.css) is no grid, and keeps its icons: it folded because
// one line did not hold them. Its display says so, not its columns: an element that is no grid container still answers the columns it was
// given, base.css's "1fr auto 1fr" (CSS Grid: only a grid container box answers its tracks laid out; seen so in Chrome 157), and until
// 2026-11-15 they were read as two tracks of 1 px that fit any room — the folded bar kept its words, and a machine's page 1101 px wide stood
// 1447 px wide, the whole page scrolling sideways.
//
// The page's own name in the middle gives way last (issue #120): a machine's page is named after its machine, and with a name of 31 letters
// the bar stood 52 px wider than a 1280-px window — the middle column took the whole name, and nothing in the bar could give. With the icons
// the name now ends in an ellipsis where the bar leaves it no room (cards.css), and each reading writes its whole words into its hover and
// its name for a reader; its text is never cut here. With the words it stays whole, so `fits` still reads the words against a whole name.
//
// Each page's own script starts it, as it starts the bar's list of machines (scripts/test_js_header_fit.py holds every page to it).

export class HeaderFit {
  /** Page labels, icons on one line, or icons with the actions on a second line. */
  static ATTR = "data-pages";
  static WORDS = "words";
  static ICONS = "icons";
  static FOLDED = "folded";
  /** A grid's tracks may sum to its room give or take a rounding: as much is no overflow. */
  static SLACK = 0.5;
  /** The displays that make the bar a grid, the one layout that answers its groups' widths as tracks. */
  static GRIDS = new Set(["grid", "inline-grid"]);
  /** A length laid out: what a grid with a box answers for each of its tracks and for its gap. */
  static PX = /^\d*\.?\d+px$/;
  /** The page's own name, in the middle of the bar, and where it says itself whole: its hover and its name for a reader. */
  static TITLE = ".page-title";
  static SAID = ["title", "aria-label"];

  constructor({ doc = globalThis.document, win = globalThis.window } = {}) {
    this.doc = doc;
    this.win = win;
    this.bar = null;
  }

  /** A computed value as px; null when it is no length laid out ("1fr", "auto", "none", "normal", a percentage, nothing). */
  static px(value) {
    const text = String(value ?? "").trim();
    return HeaderFit.PX.test(text) ? parseFloat(text) : null;
  }

  /** Whether the bar holds its three groups on one line, as `style` (its computed style) lays them out in `room` px (its width inside its
   *  padding). Only a grid can say: its tracks are the groups' widths and their gaps, and they overflow the room when the groups do not fit.
   *  So its display decides first: a bar that is no grid folded because one line did not hold it, and fits nothing, whatever its columns
   *  read — an element that is no grid container answers the columns it was given ("1fr auto 1fr"), not tracks. A grid with no box (a page
   *  not drawn) answers them as written too: each track and the gap is read as px laid out or not at all, and what is no length says
   *  nothing — never a guess. A gap of "normal" is 0 px in a grid. */
  static fits(style, room) {
    if (!HeaderFit.GRIDS.has(style?.display)) return false;
    const tracks = String(style.gridTemplateColumns ?? "").trim().split(/\s+/).map((track) => HeaderFit.px(track));
    const gap = style.columnGap === "normal" ? 0 : HeaderFit.px(style.columnGap);
    if (tracks.includes(null) || gap === null) return false;
    return tracks.reduce((sum, px) => sum + px, 0) + gap * (tracks.length - 1) <= room + HeaderFit.SLACK;
  }

  /** The room inside the bar: its width less its padding and its borders. */
  static room(bar, style) {
    const side = (name) => parseFloat(style[name]) || 0;
    return bar.getBoundingClientRect().width - side("paddingLeft") - side("paddingRight") - side("borderLeftWidth") - side("borderRightWidth");
  }

  /** The hover and the reader's name of the page's name: its whole words, whatever the bar leaves of them (issue #120); none for a name
   *  with no words — neither an empty one nor the one it had. Both are written, as `TitleWords.apply` writes an icon's: a hover alone is
   *  a description too, and Chrome gave the heading two different texts to read, its name in capitals as the bar shows it and the hover
   *  as it is written (measured on the stand). Its text is left as it is: the ellipsis is the stylesheet's. Says the words. */
  static sayWhole(title) {
    if (!title) return "";
    const words = String(title.textContent ?? "").replace(/\s+/g, " ").trim();
    for (const name of HeaderFit.SAID) {
      if (words) title.setAttribute(name, words);
      else title.removeAttribute(name);
    }
    return words;
  }

  /** Always measure the single-row grid afresh. A second row would otherwise make an overflowing bar
   *  look as though it fits on the next update. Narrow flex bars already wrap their own groups. */
  fit() {
    const bar = this.bar;
    if (!bar) return "";
    bar.setAttribute(HeaderFit.ATTR, HeaderFit.WORDS);
    const style = this.win.getComputedStyle(bar);
    const room = HeaderFit.room(bar, style);
    let state = HeaderFit.WORDS;
    if (!HeaderFit.fits(style, room)) {
      state = HeaderFit.ICONS;
      bar.setAttribute(HeaderFit.ATTR, state);
      const compact = this.win.getComputedStyle(bar);
      if (HeaderFit.GRIDS.has(compact.display) && !HeaderFit.fits(compact, room)) {
        state = HeaderFit.FOLDED;
        bar.setAttribute(HeaderFit.ATTR, state);
      }
    }
    HeaderFit.sayWhole(bar.querySelector?.(HeaderFit.TITLE));
    return state;
  }

  /** Binds once, to the page's one bar; false on a page with none (a test's bare page). Reads now, and again when the window is resized,
   *  the language changes, the fonts come, or anything in the bar comes, goes, shows or changes its words — the page's name among them;
   *  its own state and what it writes of the name excepted, or each reading would ask for the next. */
  start() {
    if (this.bar) return true;
    this.bar = this.doc?.querySelector?.("header.topbar") || null;
    if (!this.bar) return false;
    this.fit();
    const again = () => this.fit();
    this.win.addEventListener("resize", again);
    this.win.addEventListener("caravan:langchange", again);
    this.doc.fonts?.ready?.then(again);
    const Observer = this.win.MutationObserver;
    if (Observer) new Observer(again).observe(this.bar, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ["hidden"] });
    return true;
  }
}
