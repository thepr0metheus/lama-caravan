#!/usr/bin/env python3
"""Every public report field must ride the heartbeat or have a reason to stay local."""

import re
import sys

from _rust_source import RustSource, ScoutReport


class ReportFields:
    REPORT = ScoutReport.SOURCE
    AUTOSTART = "scout/src/cells/autostart.rs"
    LOCAL_ONLY = {
        "service": "Identifies the service to callers of the scout API. The heartbeat route already identifies the sender as a scout.",
        "controllerUrl": "Configures the destination. The controller receives the request at that destination.",
        "heartbeat": "Shows the outcome of the preceding heartbeat to local callers. Echoing the previous controller response would repeat old data.",
    }

    #: The methods of the report that put fields into it, by the call `public` makes of each.
    PARTS = {"self.put_temperatures(&mut out);": "put_temperatures", "Self::put_runs(&self.cells, &mut out);": "put_runs"}

    @staticmethod
    def method(path, name):
        code = (RustSource.CRATES / path).read_text(encoding="utf-8")
        lines = RustSource.code_lines(code)
        found = re.search(rf"^    (?:pub )?fn {name}\(.*?^    }}$", "\n".join(lines), re.M | re.S)
        if not found:
            raise SystemExit(f"{path}: cannot read {name}; heartbeat fields are unguarded")
        return found.group()

    @classmethod
    def public(cls):
        public = ScoutReport.resolved(cls.method(cls.REPORT, "public"))
        parts = [cls.method(cls.REPORT, name) for name in cls.PARTS.values()]
        autostart = cls.method(cls.AUTOSTART, "facts")
        for delegate in (*cls.PARTS, "out.extend(self.autostart.facts());"):
            if delegate not in public:
                raise SystemExit(f"public report: cannot find {delegate}; update the heartbeat field guard")
            public = public.replace(delegate, "")
        inserts = r'\bout\.insert\(\s*"([^"]+)"\.to_string\(\),'
        fields = set(re.findall(inserts, "\n".join((public, *parts))))
        for code, known in (
            (public, r"let mut out = Map::new\(\);|^        out$"),
            *((part, r"\bout: &mut Map<String, Value>") for part in parts),
        ):
            other = re.sub(known, "", re.sub(inserts, "", code), flags=re.M)
            unknown = re.search(r"^.*\bout\b.*$", other, re.M)
            if unknown:
                raise SystemExit(f"public report: cannot read fields from {unknown[0].strip()}; update the heartbeat field guard")
        rows = re.findall(r"^ {12}\(\s*([^,]+),", autostart, re.M)
        for row in rows:
            key = re.fullmatch(r'"([^"]+)"\.to_string\(\)', row)
            if not key:
                raise SystemExit(f"public report: cannot read autostart field {row}; update the heartbeat field guard")
            fields.add(key[1])
        if not rows:
            raise SystemExit("public report: cannot read any autostart fields")
        return fields

    @classmethod
    def check(cls):
        public = cls.public()
        kept = set(ScoutReport.kept())
        local = cls.LOCAL_ONLY.keys()
        missing = public - kept - local
        stale = kept - public
        stale_exceptions = local - (public - kept)
        for field in sorted(missing):
            print(f"public report field {field} is missing from heartbeat: keep it or document why it stays local")
        for field in sorted(stale):
            print(f"heartbeat field {field} is absent from the public report")
        for field in sorted(stale_exceptions):
            print(f"heartbeat exception {field} no longer describes a public-only field")
        if missing or stale or stale_exceptions:
            return 1
        print(f"heartbeat fields OK: {len(kept)} sent, {len(cls.LOCAL_ONLY)} local-only")
        return 0


if __name__ == "__main__":
    sys.exit(ReportFields.check())
