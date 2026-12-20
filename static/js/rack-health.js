// A volume's minimum is unknown until every member reports wear. Raw temperatures are kelvin, totals are bytes.
import { Counting } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { escapeHtml as esc } from "./utils.js";

export class RackHealth {
  constructor(drives) {
    this.drives = Array.isArray(drives) ? drives : [];
    this.numbers = Counting.of(lang);
  }

  static remaining(drive) {
    const wear = drive?.percent_used;
    return Number.isInteger(wear) && wear >= 0 && wear <= 255 ? Math.max(0, 100 - wear) : null;
  }

  html() {
    const levels = this.drives.map(RackHealth.remaining);
    const known = levels.length && levels.every(n => n !== null);
    const value = known ? this.numbers.percent(Math.min(...levels) / 100) : "—";
    const details = this.drives.map(drive => this.readings(drive)).join("");
    return `<span class="rack-health" aria-label="${esc(t("driveHealth"))} ${esc(value)}">${esc(value)}</span>`
      + (details ? `<div class="rack-smart" role="tooltip" popover="manual">${details}</div>` : "");
  }

  readings(drive) {
    const n = this.numbers;
    const percent = value => n.percent(value / 100);
    const celsius = value => value > 0 ? n.tenth(value - 273.15) + " °C" : "—";
    const tb = value => n.tenth(value / 1e12) + " " + t("driveTB");
    const rows = [
      ["driveModel", drive?.model], ["driveSerial", drive?.serial],
      ["driveHealth", RackHealth.remaining(drive), percent], ["driveWear", drive?.percent_used, percent],
      ["driveSpare", drive?.avail_spare, percent], ["driveThreshold", drive?.spare_thresh, percent],
      ["driveTemperature", drive?.temperature, celsius], ["driveWarm", drive?.wctemp, celsius],
      ["driveHot", drive?.cctemp, celsius], ["driveHours", drive?.hours],
      ["driveErrors", drive?.media_errors], ["driveLog", drive?.num_err_log_entries],
      ["driveShutdowns", drive?.unsafe_shutdowns], ["driveWritten", drive?.total_data_written, tb],
      ["driveRead", drive?.total_data_read, tb], ["driveWarnings", drive?.warnings], ["driveBad", drive?.badSectors],
    ];
    const list = rows.map(([key, value, format]) => {
      const text = key === "driveModel" || key === "driveSerial" ? value || "—"
        : Number.isFinite(value) && value >= 0 ? (format ? format(value) : n.figure(value)) : "—";
      return `<dt>${esc(t(key))}</dt><dd><bdi>${esc(text)}</bdi></dd>`;
    }).join("");
    return `<section><strong><bdi>${esc(drive?.name || "—")}</bdi></strong><dl>${list}</dl></section>`;
  }
}
