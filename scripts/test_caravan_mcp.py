#!/usr/bin/env python3
"""The local MCP adapter without a controller (issue #290): its tools are the API document's, its refusals say a next step for every
code the controller answers an agent with, and its token stays its own.

Run: python3 scripts/test_caravan_mcp.py
"""
import json
import os
from pathlib import Path
import re
import sys
import tempfile

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import caravan_params_mcp as mcp  # noqa: E402

SPEC = json.loads(mcp.SPEC.read_text(encoding="utf-8"))
TOKEN = "caravan-agent-" + "x" * 43


class FakeController:
    """A controller that answers from a table and remembers what it was asked."""

    def __init__(self, granted):
        self.granted = set(granted)
        self.asked = []

    def call(self, method, path, args):
        self.asked.append((method, path, args))
        if path == "/api/agent/me":
            tools = [{"name": op["x-caravan-agent-tool"], "granted": op["x-caravan-agent-tool"] in self.granted}
                     for ops in SPEC["paths"].values() for op in ops.values() if "x-caravan-agent-tool" in op]
            return {"ok": True, "tools": tools}, False
        if path == "/api/agent/cells/start":
            return {"status": 409, "error": "the draft is at revision 2", "code": "revision_changed"}, True
        return {"ok": True, "operation": {"id": "op1", "kind": "start", "state": "reconciling"}}, False


class AdapterCases:
    """Each rule of the adapter, with the case that would break it."""

    def refusal_codes(self):
        codes = set(SPEC["components"]["schemas"]["AgentRunRefusal"]["properties"]["code"]["enum"])
        codes |= set(SPEC["components"]["schemas"]["AgentModelRefusal"]["properties"]["code"]["enum"])
        call = (ROOT / "rust/crates/admin/src/store/agent_access/call.rs").read_text(encoding="utf-8")
        codes |= set(re.findall(r'\("(?:denied|conflict|refused|failed)", "([a-z_]+)"\)', call))
        assert {"insufficient_scope", "revision_conflict", "not_found", "unverified"} <= codes, codes
        missing = codes - set(mcp.Refusals.NEXT)
        assert not missing, f"a refusal with no next step: {sorted(missing)}"
        assert 401 in mcp.Refusals.NEXT
        said = mcp.Refusals.say({"status": 403, "error": "agent access is not granted for this target", "code": "insufficient_scope"})
        assert said.startswith("Refused (insufficient_scope)") and "Next: " in said, said
        for status in SPEC["components"]["schemas"]["AgentModelDownloadAnswer"]["properties"]["status"]["enum"]:
            step = mcp.Progress.say({"status": status, "files": []})
            assert (step is None) == (status == "present"), (status, step)
        # An import of an engine's weights (#352): the job it names is read like any download's, until ready.
        for status in SPEC["components"]["schemas"]["AgentEngineWeightsAnswer"]["properties"]["status"]["enum"]:
            step = mcp.Progress.say({"status": status, "files": [], "set": {"engine": "moonshine", "language": "en"}})
            assert step and "model_download_status" in step, (status, step)

    def unknown_codes(self):
        codes = set(SPEC["components"]["schemas"]["AgentPlanUnknown"]["properties"]["code"]["enum"])
        reasons = set(SPEC["components"]["schemas"]["AgentPlanReason"]["properties"]["code"]["enum"])
        assert "engine_help_unread" in codes and not codes & reasons, "a code is either a refusal or an unknown"
        assert set(mcp.Unknowns.NEXT) == codes, f"an unknown with no step, or a step of no unknown: {sorted(codes ^ set(mcp.Unknowns.NEXT))}"
        preview = {"ok": True, "status": "ready", "reasons": [], "host": {"id": "box"}, "engine": {"id": "vllm"},
                   "unknowns": [{"code": "engine_help_unread", "message": "vllm did not answer in time"}]}
        said = mcp.Answers.of(preview, False)
        first = said["content"][0]["text"]
        assert first.startswith("Planned without knowing: engine_help_unread of vllm on box (vllm did not answer in time)"), first
        assert "operation_status" in first and said["structuredContent"] == preview
        catalog = {"ok": True, "hosts": [{"id": "box", "placements": [
            {"engineId": "vllm", "available": True, "unknowns": [{"code": "engine_help_unread"}]},
            {"engineId": "vllm", "available": True, "unknowns": [{"code": "engine_help_unread"}]}]}]}
        first = mcp.Answers.of(catalog, False)["content"][0]["text"]
        assert first.count("Planned without knowing") == 1, "one engine on one machine is said once"
        assert mcp.Answers.of({"ok": True, "status": "ready", "reasons": [], "unknowns": []}, False)["content"][0]["text"].startswith("{"), \
            "negative: a plan that knows all it reads gets no sentence"

    def token_file(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "token"
            path.write_text(TOKEN + "\n")
            path.chmod(0o644)
            try:
                mcp.AgentToken.read(str(path))
                raise AssertionError("negative: a token others can read is refused")
            except ValueError as refused:
                assert "chmod 600" in str(refused)
            path.chmod(0o600)
            assert mcp.AgentToken.read(str(path)) == TOKEN
            path.write_text("not-a-token")
            try:
                mcp.AgentToken.read(str(path))
                raise AssertionError("negative: a word that is no agent token is refused")
            except ValueError:
                pass
        os.environ[mcp.AgentToken.ENV] = TOKEN
        assert mcp.AgentToken.read(None) == TOKEN
        del os.environ[mcp.AgentToken.ENV]

    def origin(self):
        for url in ("http://caravan.example", "https://caravan.example/api", "https://user@caravan.example"):
            try:
                mcp.Controller(url, token=TOKEN)
                raise AssertionError(f"negative: {url}")
            except ValueError:
                pass
        controller = mcp.Controller("http://127.0.0.1:9", token=TOKEN)
        assert controller.credential == {"Authorization": "Bearer " + TOKEN}

    def tools(self):
        controller = FakeController({"agent_info", "catalog_find", "assembly_start", "operation_status"})
        tools = mcp.AgentTools(controller, SPEC)
        documented = {op["x-caravan-agent-tool"] for ops in SPEC["paths"].values() for op in ops.values() if "x-caravan-agent-tool" in op}
        assert set(tools.tools) == documented and len(documented) >= 15
        listed = tools.list({})["tools"]
        assert {tool["name"] for tool in listed} == {"catalog_find", "assembly_start", "agent_info", "operation_status"}
        start = next(tool for tool in listed if tool["name"] == "assembly_start")
        assert {"draftId", "revision", "cellId", "key"} <= start["inputSchema"]["properties"].keys()
        assert start["annotations"]["readOnlyHint"] is False
        catalog = next(tool for tool in listed if tool["name"] == "catalog_find")
        assert catalog["annotations"]["readOnlyHint"] is True and "q" in catalog["inputSchema"]["properties"]
        assert TOKEN not in json.dumps(listed), "the token is in no tool's description"

        refused = tools.call({"name": "assembly_start", "arguments": {"draftId": "d1", "revision": 1, "key": "k"}})
        assert refused["isError"] is True and refused["content"][0]["text"].startswith("Refused (revision_changed)")
        assert controller.asked[-1] == ("POST", "/api/agent/cells/start", {"draftId": "d1", "revision": 1, "key": "k"})
        status = tools.call({"name": "operation_status", "arguments": {"id": "op1"}})
        assert status["isError"] is False and "call operation_status" in status["content"][0]["text"]
        assert TOKEN not in json.dumps([refused, status]), "the token is in no answer"
        handed = {"operation": {"id": "op1", "kind": "start", "state": "handed"}, "ready": False}
        for state, error in (("starting", "engine ID E7: waiting for its health address to answer"),
                             ("starting", "engine ID E7 fell: out of memory; its machine starts it again by itself"),
                             ("failed", "engine ID E7 did not answer at its health address in 45 min"),
                             ("stopped", "engine ID E7 does not run: a person or its on-demand group stopped it after this start")):
            first = mcp.Answers.of({**handed, "assembly": {"state": state, "error": error}}, False)["content"][0]["text"]
            assert error in first, first
            assert ("call operation_status" in first) == (state == "starting"), first
            # Nothing brings a stopped assembly up by itself: an agent that waits for it waits for ever (#793).
            assert ("Do not wait for it" in first) == (state == "stopped"), first
        for assembly in ({"state": "stopped", "error": None}, {"state": "stopped"}):
            first = mcp.Answers.of({**handed, "assembly": assembly}, False)["content"][0]["text"]
            assert first.startswith("Assembly stopped: it does not run any more. Do not wait for it"), first
        for assembly in ({"state": "awaitingReport", "error": None}, {"state": "unknown"}, {}, None):
            first = mcp.Answers.of({**handed, "assembly": assembly}, False)["content"][0]["text"]
            assert first.startswith("Started, not ready yet: call operation_status"), f"negative: nothing heard is no stop: {first}"
        try:
            tools.call({"name": "assembly_start", "arguments": {"command": "rm -rf /"}})
            raise AssertionError("negative: a field the tool does not declare")
        except ValueError:
            pass

        assert tools.changed() is False, "the grants did not change"
        controller.granted.discard("assembly_start")
        assert tools.changed() is True, "a withdrawn grant changes the list"

    def stdio(self):
        controller = FakeController({"agent_info"})
        stdio = mcp.Stdio(mcp.AgentTools(controller, SPEC))
        ready = stdio.reply(json.dumps({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25"}}))
        assert ready["result"]["capabilities"]["tools"] == {"listChanged": True}
        assert ready["result"]["serverInfo"]["name"] == "caravan-agent"
        assert stdio.reply("{") ["error"]["code"] == -32700
        assert stdio.called(json.dumps({"method": "tools/call"})) and not stdio.called("[]")

    def run(self):
        for case in (self.refusal_codes, self.unknown_codes, self.token_file, self.origin, self.tools, self.stdio):
            case()
        print("caravan mcp: tools from the API document, refusals and unknowns with a next step, the token kept in the adapter: ok")


if __name__ == "__main__":
    AdapterCases().run()
