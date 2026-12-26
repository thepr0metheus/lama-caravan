#!/usr/bin/env python3
"""Known machines are reached only through ScoutCall (#771).

Walk the controller's address reads and fleet token users, and every HTTP transport in fleet.
An additional call in an existing exception is an additional exception too. Discovery and
initial pairing do not yet have a host. Cell requests and model cards have their own targets.
The wire tests in fleet/scout/tests.rs check what each kind of call actually sends.
"""
import re
import sys
from pathlib import Path

from _rust_source import RustSource


class ScoutTarget:
    ROOT = Path(__file__).resolve().parents[1] / "rust/crates/admin/src"
    # (reads of the address, uses of ScoutAuth, direct fleet HTTP requests)
    EXPECTED = {
        "fleet/scout.rs": (1, 1, 1),
        "fleet/scout_pairing.rs": (0, 2, 2),
        "fleet/scout_scan.rs": (0, 0, 1),
        "fleet/reports.rs": (1, 0, 0),
        "fleet/reports/record.rs": (3, 0, 0),
        "domain/host.rs": (1, 0, 0),
        "store/admin.rs": (1, 0, 0),
        "fleet/gpu_driver/machine.rs": (1, 0, 0),  # has a scout
        "fleet/machine_models.rs": (1, 0, 0),  # entry address
        "fleet/cell_doorway.rs": (1, 2, 0),
        "fleet/cell_talk.rs": (0, 0, 1),
        "fleet/llama_metrics.rs": (0, 0, 1),
        "fleet/model_card.rs": (0, 0, 1),
        "fleet/remote_cells.rs": (0, 0, 1),
    }
    ADDRESS = re.compile(r'agentUrl|\.agent_url\(')
    HTTP = re.compile(r'\.http(?![A-Za-z0-9_])')
    HEADER = "fields.push((ScoutTarget::HEADER,Percent::encode(host)));"

    def problems(self):
        remaining = dict(self.EXPECTED)
        for path in self.ROOT.rglob("*.rs"):
            relative = path.relative_to(self.ROOT)
            if "tests" in relative.parts or path.name == "tests.rs":
                continue
            name = relative.as_posix()
            code = re.sub(r"\s+", "", "".join(RustSource.code_lines(path.read_text(encoding="utf-8"))))
            seen = (len(self.ADDRESS.findall(code)), code.count("ScoutAuth::fields(") + code.count("ScoutAuth::to_machine("),
                    len(self.HTTP.findall(code)) if name.startswith("fleet/") else 0)
            expected = remaining.pop(name, (0, 0, 0))
            if seen != expected:
                yield f"{name}: address/auth/HTTP uses {seen}, expected {expected}. Use ScoutCall for a known machine."
            if name == "fleet/scout.rs":
                ask, transport, _ = code.partition("fnask(")[2].partition("self.app.http.answer(method,&url,&fields,")
                if self.HEADER not in code or "ScoutAuth::to_machine(self.app,&self.host_id)" not in ask or not transport:
                    yield f"{name}: the shared request must send the encoded host id"
        for name in remaining:
            yield f"{name}: check the missing exception"


if __name__ == "__main__":
    errors = list(ScoutTarget().problems())
    print("\n".join(errors) if errors else "scout target: ok")
    sys.exit(bool(errors))
