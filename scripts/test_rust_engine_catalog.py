#!/usr/bin/env python3
"""Catalog routes on a disposable controller: persistence, the order saved before, the doors that went and viewer permissions."""
import base64
import json
import os
import struct
import tempfile
from pathlib import Path
from test_rust_admin_conformance import Controller, Fixture, PASSWORD

ROOT = Path(__file__).resolve().parent.parent


class EngineCatalogApi:
    """Use the same isolated controller fixture as API conformance, with no real scout."""

    #: The doors whose buttons stood in the lower part of /engines and went with it (issue #760): a page open since before is told so.
    GONE = (("POST", "/api/engine-catalog/order"), ("POST", "/api/engine-catalog/remove"), ("POST", "/api/engines/remove"),
            ("POST", "/api/engines/uninstall"), ("GET", "/api/fleet/llama-builds"))

    def ask(self, method, path, body=None, status=200):
        answer = self.controller.ask(method, path, body)
        assert answer[0] == status, (method, path, answer[0], answer[2][:200])
        return json.loads(answer[2]), answer[1]

    def row(self, path, field, id):
        data, _ = self.ask("GET", path)
        return next(row for row in data[field] if row["id"] == id)

    def icons(self):
        icon = "🧪"
        self.ask("POST", "/api/engine-catalog/put", {"id": "vortex", "name": "Vortex", "registered": True, "icon": icon})
        assert self.row("/api/engine-catalog", "engines", "vortex")["icon"] == icon
        good = b'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><rect width="8" height="8"/><script>1</script></svg>'
        override = {"data": base64.b64encode(good).decode()}
        body = {"id": "whisper", "name": "whisper"}
        original = self.row("/api/engine-catalog", "engines", "whisper")["icon"]
        for bad in ["text", {"data": "Z2FyYmFnZQ=="}]:
            self.ask("POST", "/api/engine-catalog/put", body | {"icon": bad}, status=400)
        assert self.row("/api/engine-catalog", "engines", "whisper")["icon"] == original
        # #723: a drawing of unequal sides is taken and not refused: what is kept is the PNG of its central square.
        wide = {"data": base64.b64encode(good.replace(b"0 0 8 8", b"0 0 8 4")).decode()}
        self.ask("POST", "/api/engine-catalog/put", body | {"icon": wide})
        cut = base64.b64decode(self.row("/api/engine-catalog", "engines", "whisper")["iconImage"].split(",")[1])
        assert cut.startswith(b"\x89PNG\r\n\x1a\n") and struct.unpack(">II", cut[16:24]) == (120, 120), "the square drawn"
        self.ask("POST", "/api/engine-catalog/put", body | {"icon": override})
        image = self.row("/api/engine-catalog", "engines", "whisper")["iconImage"]
        assert image.startswith("data:image/png;base64,")
        assert base64.b64decode(image.split(",")[1]).startswith(b"\x89PNG\r\n\x1a\n")
        for path in ["/api/state", "/api/model-notes", "/api/launch-sets"]:
            assert self.row(path, "runners", "whisper")["iconImage"] == image
        return original, image

    def scenario(self):
        _, headers = self.ask("POST", "/api/auth/setup", {"username": "owner", "password": PASSWORD})
        self.controller.cookie = headers.get("set-cookie", "").split(";")[0]
        base, _ = self.ask("GET", "/api/engine-catalog")
        ids = [row["id"] for row in base["engines"]]
        assert all(row["registered"] for row in base["engines"])
        original_icon, override_image = self.icons()
        for method, path in self.GONE:
            self.ask(method, path, {"id": "vortex", "engine": "whisper"} if method == "POST" else None, status=404)
        order = ["vortex"] + list(reversed(ids))
        entry = {"id": "u-vortex", "label": "My scale", "help": "As entered", "group": "tabChat",
                 "kind": {"type": "number", "min": 0, "max": 10}, "memory": False,
                 "carriers": {"vortex": {"args": ["--scale", "{v}"]}}}
        mark = {"model": "Qwen", "runner": "llama-server", "unwanted": True}
        self.ask("POST", "/api/model-runner-warning", mark)
        cookie = self.controller.cookie
        self.controller.stop()
        # Replay an old catalog row and a binding stored outside paramEntries through the upgrade.
        # The new format stores commands for a catalog group without a runner under an engineless ID.
        admin_file = self.folder / "data/state/admin.json"
        saved = json.loads(admin_file.read_text())
        saved.pop("engineIds")
        saved.setdefault("paramEntries", {})[entry["id"]] = entry
        saved.setdefault("launchSets", {})["s-vortex"] = {"id": "s-vortex", "name": "Scale", "source": "owner", "values": {"u-vortex": 2}}
        legacy_context = {"id": "context", "group": "tabContext", "kind": {"type": "integer", "min": 0, "max": 10485760}}
        saved["paramEntries"]["context"] = {**legacy_context, "carriers": {}, "memory": True}
        saved["engineCatalog"]["order"] = order
        saved["paramBindings"] = {"context:vortex": {"meaning": "context", "runner": "vortex", "args": ["--context", "{v}"]}}
        admin_file.write_text(json.dumps(saved) + "\n")
        self.controller = Controller("catalog-reopened", [str(self.program)], self.folder, {})
        self.controller.wait()
        self.controller.cookie = cookie
        rows, _ = self.ask("GET", "/api/engine-catalog")
        assert [row["id"] for row in rows["engines"]] == order
        assert rows["engines"][0]["registered"] is False
        assert rows["engines"][0]["icon"] == "🧪"
        assert self.row("/api/engine-catalog", "engines", "whisper")["iconImage"] == override_image
        data, _ = self.ask("GET", "/api/launch-sets")
        aliases, _ = self.ask("GET", "/api/aliases")
        group = next(row["number"] for row in aliases["engineIds"] if row["engine"] is None)
        context = next(row for row in aliases["aliases"] if row["role"] == "context")
        assert context["commands"][group]["words"] == ["--context", "{v}"]
        assert data["warnings"]["Qwen"] == {"llama-server": True}
        self.ask("POST", "/api/auth/users", {"username": "reader", "password": PASSWORD, "role": "viewer"})
        _, headers = self.ask("POST", "/api/auth/login", {"username": "reader", "password": PASSWORD})
        self.controller.cookie = headers.get("set-cookie", "").split(";")[0]
        self.ask("GET", "/api/engine-catalog")
        for path, body in [("/api/engine-catalog/put", {"id": "whisper", "name": "whisper", "icon": None}),
                           ("/api/engines/add", {"engine": "whisper", "icon": "🧪"}),
                           ("/api/model-runner-warning", mark | {"unwanted": False})]:
            self.ask("POST", path, body, status=403)
        self.controller.cookie = cookie
        self.ask("POST", "/api/model-runner-warning", mark | {"unwanted": False})
        self.ask("POST", "/api/engine-catalog/put", {"id": "whisper", "name": "whisper", "icon": None})
        restored = self.row("/api/engine-catalog", "engines", "whisper")
        assert restored["icon"] == original_icon and "iconImage" not in restored and "iconOverride" not in restored
        self.ask("POST", "/api/engine-catalog/put", {"id": "vortex", "name": "Vortex", "icon": None})
        assert self.row("/api/engine-catalog", "engines", "vortex")["icon"] == ""
        rows, _ = self.ask("GET", "/api/engine-catalog")
        assert [row["id"] for row in rows["engines"]] == order, "an edit keeps the order saved before"
        data, _ = self.ask("GET", "/api/launch-sets")
        assert "Qwen" not in data["warnings"]
        assert "entries" not in data and "meanings" not in data
        assert next(row for row in data["sets"] if row["id"] == "s-vortex")["values"] == {"u-vortex": 2}
        aliases, _ = self.ask("GET", "/api/aliases")
        context = next(row for row in aliases["aliases"] if row["role"] == "context")
        assert not any(row["engine"] == "vortex" for row in aliases["engineIds"])
        assert any(row["number"] in context["commands"] for row in aliases["engineIds"] if row["engine"] == "llama-server")
        assert any(row["id"] == "u-vortex" for row in aliases["aliases"])

    def run(self):
        self.program = Path(os.environ.get("CARAVAN_RUST_ADMIN_BIN") or ROOT / "rust/target/release/caravan-admin")
        if not self.program.exists():
            if os.environ.get("CARAVAN_RUST_REQUIRED"):
                raise SystemExit(f"{self.program} is not there")
            print("rust engine catalog: skipped, controller binary is not there")
            return
        with tempfile.TemporaryDirectory(prefix="catalog-api-") as raw:
            self.folder = Path(raw)
            Fixture(self.folder / "data").write()
            self.controller = Controller("catalog", [str(self.program)], self.folder, {})
            try:
                self.controller.wait()
                self.scenario()
            finally:
                self.controller.stop()
        print("rust engine catalog: routes, restart, the order kept, the doors that went and viewer gates OK")


if __name__ == "__main__":
    EngineCatalogApi().run()
