// #733. Measure one rectangle per section. Keep the frame and the hit test on the same edges,
// including padding, gaps between items and an empty or folded section.
export class MachineBuildTargets {
  static outside = '[data-t="machine-map-group"][data-t-id="outside"]';

  static sections(list) {
    const sections = [];
    for (const item of list.children) {
      if (item.hidden) continue;
      const head = item.querySelector(".on-demand-list-top") || item.querySelector(this.outside);
      if (head) {
        sections.push({ head, last: head, groupId: item.dataset.odListGroup });
      } else if (sections.length && (item.dataset.odListGroup || item.classList.contains("build-outside"))) {
        sections.at(-1).last = item;
      }
    }
    return sections;
  }

  static paint(panel) {
    if (!panel.querySelector("[data-od-drop],[data-od-drop-out]")) return;
    const list = panel.querySelector("[data-machine-legend]");
    for (const { head, last, groupId } of this.sections(list)) {
      const frame = groupId ? head.parentElement.querySelector("[data-od-drop]") : head.querySelector("[data-od-drop-out]");
      if (!frame) continue;
      const height = last.getBoundingClientRect().bottom - head.getBoundingClientRect().top;
      frame.style.setProperty("--target-height", height + "px");
    }
  }

  static at(list, y) {
    return this.sections(list).find(({ head, last }) =>
      y >= head.getBoundingClientRect().top - 1 && y <= last.getBoundingClientRect().bottom + 1);
  }
}
