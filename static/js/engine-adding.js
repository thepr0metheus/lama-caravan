// An engine of the catalogue added to the caravan (#224): what a person is asked, and what is written once they agree. The licence is agreed to in so many words
// (#715) — its name and the version it is of, and the models' own licence where the package names one —, and the caravan keeps who agreed, when and to what. Two
// places ask it with these words: an opened row of the table of engine IDs and the window «＋ Engine ID» (#760).
import { EngineGroups } from "./engine-groups.js";
import { t } from "./i18n.js";

export class EngineAdding {
  /** `engine`: its row of the catalogue. */
  constructor(engine) { this.engine = engine; }

  /** The licence as it is shown and agreed to; null where the program names none: there is nothing to agree to. */
  get license() {
    const { license, version } = this.engine;
    return license ? { spdx: String(license), version: version ? String(version) : null } : null;
  }

  get question() {
    const { license, engine } = this, name = EngineGroups.label(engine);
    const asked = license ? t("enginesAddConfirm", { name, license: license.spdx, version: license.version || "—", agree: t("enginesAddAgree") }) : t("enginesAddConfirmFree", { name });
    return engine.licenseModels ? `${asked}\n\n${t("enginesAddModels", { text: String(engine.licenseModels) })}` : asked;
  }

  /** What the button says that answers it. */
  get agree() { return t(this.license ? "enginesAddAgree" : "enginesAddDo"); }

  /** The body of `POST /api/engines/add`: the licence as it was shown. */
  get body() {
    const { license, engine } = this;
    return license ? { engine: engine.id, license } : { engine: engine.id };
  }
}
