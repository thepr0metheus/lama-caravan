// Opt-in for unit probes whose tiny fake DOM reads buttons and badges as text. Keep each name distinct,
// including glyphs that used to share a character. The real SVG is still built and checked here.
// test_interface_icons, the byte-for-byte board recording and browser checks use the real renderer directly.
import { CaravanIcon } from "../static/js/caravan-icons.js";

export class IconSnapshot {
  static text(markup) {
    return String(markup).replace(/<svg class="caravan-icon(?: ([a-z-]+))?" data-icon="([a-z-]+)"[^>]*><path d="[^"]+"\/><\/svg>/g,
      (svg, css, name) => svg === CaravanIcon.html(name, 0, css) ? `⟦${name}⟧` : svg);
  }

  static useNames() {
    const draw = CaravanIcon.html;
    CaravanIcon.html = (name, size, className) => {
      const svg = draw(name, size, className);
      if (size || className || name === "language") return svg;
      if (!svg.startsWith(`<svg class="caravan-icon" data-icon="${name}" `) ||
          !svg.endsWith(`<path d="${CaravanIcon.PATHS[name]}"/></svg>`)) throw new Error(`Wrong icon: ${name}`);
      return `⟦${name}⟧`;
    };
  }
}
