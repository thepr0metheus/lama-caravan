#!/usr/bin/env python3
"""Exercise parameter API and MCP against the same disposable Rust controller."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from test_rust_admin_conformance import Controller, Fixture, PASSWORD
from caravan_params_mcp import Stdio


ROOT = Path(__file__).resolve().parent.parent


class McpSession:
    """One adapter process on an agent's token, spoken to line by line as a client does: answers by their id, notifications apart."""

    def __init__(self, port, token_file):
        self.argv = [sys.executable, str(ROOT / "scripts/caravan_params_mcp.py"), "--url", f"http://127.0.0.1:{port}",
                     "--token-file", str(token_file)]
        self.notices, self.transcript, self.next = [], "", 1

    def __enter__(self):
        self.process = subprocess.Popen(self.argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        ready = self.ask("initialize", {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "stand", "version": "1"}})
        assert ready["capabilities"]["tools"] == {"listChanged": True}, ready
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
        return self

    def __exit__(self, *_):
        self.process.stdin.close()
        self.process.wait(timeout=15)

    def ask(self, method, params):
        self.next += 1
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params}) + "\n")
        self.process.stdin.flush()
        while True:
            line = self.process.stdout.readline()
            assert line, "the adapter ended"
            self.transcript += line
            said = json.loads(line)
            if "id" not in said:
                self.notices.append(said)
                continue
            assert said["id"] == self.next and "error" not in said, said
            return said["result"]

    def call(self, name, arguments):
        self.notices = []
        result = self.ask("tools/call", {"name": name, "arguments": arguments})
        # The notification of a changed list follows its call's answer.
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", "id": 0, "method": "ping", "params": {}}) + "\n")
        self.process.stdin.flush()
        while True:
            said = json.loads(self.process.stdout.readline())
            if said.get("id") == 0:
                return result
            self.notices.append(said)


class ParamAgentApi:
    def __init__(self, controller, folder):
        self.controller, self.folder = controller, folder

    def ask(self, method, path, body=None, status=200, headers=None):
        code, fields, raw = self.controller.ask(method, path, body, headers)
        assert code == status, (method, path, code, raw[:350])
        return json.loads(raw), fields

    def setup(self):
        _, fields = self.ask("POST", "/api/auth/setup", {"username": "owner", "password": PASSWORD})
        self.controller.cookie = fields["set-cookie"].split(";", 1)[0]
        self.admin = self.controller.cookie
        self.ask("POST", "/api/auth/users", {"username": "reader", "password": PASSWORD, "role": "viewer"})
        _, fields = self.ask("POST", "/api/auth/login", {"username": "reader", "password": PASSWORD})
        self.viewer = fields["set-cookie"].split(";", 1)[0]
        self.token = self.controller.fleet_token()
        self.report("vllm-a")

    def report(self, build):
        """The stand machine's report: vLLM and llama.cpp installed whole at the versions their packages pin, each help read from that
        version and marked so (`package`). Only the help of the version in use is a start's (#424): a help of a build of before is not."""
        catalog, _ = self.ask("GET", "/api/engine-catalog")
        pins = {row["id"]: row.get("version") for row in catalog["engines"]}
        flags = {
            "vllm": {"state": "read", "version": "0.30.0", "build": build,
                     "flags": ["--agent-scale", "--agent-scale-other", "--delegated-scale", "--delegated-alt", "--port"]},
            "llama-server": {"state": "read", "build": "llama-a", "flags": ["--agent-scale", "--agent-scale-other", "--delegated-scale"]},
        }
        installed = []
        for engine, help_ in flags.items():
            version = pins[engine]
            mark = {"version": version, "path": f"/fixture/{engine}/{version}", "commit": "c" * 40, "finishedAt": 10}
            installed.append({"engine": engine, "state": "installed", **mark})
            help_["package"] = mark
        self.ask("POST", "/api/topology/client-heartbeat", {
            "host": {"id": "agent-stand", "name": "Agent stand", "ip": "127.0.0.1"},
            "platform": "linux", "scoutVersion": "2.60.0",
            "installedEngines": installed,
            "buildFlags": flags,
        }, headers={"X-Caravan-Token": self.token})

    def agent_token(self, name, grants):
        endpoint = "/api/auth/agents"
        created, _ = self.ask("POST", endpoint, {"action": "create", "name": name})
        account = created["account"]
        changed, _ = self.ask("POST", endpoint, {
            "action": "set-grants", "id": account["id"], "revision": account["revision"], "grants": grants,
        })
        issued, _ = self.ask("POST", endpoint, {
            "action": "issue", "id": account["id"], "revision": changed["account"]["revision"],
            "expiresAt": 4_000_000_000,
        })
        return issued["token"], issued["account"]

    def delegated(self):
        read = {"action": "params.read", "target": {"groupId": "tabChat"}}
        write = {"action": "aliases.write", "target": {"groupId": "tabChat"}}
        sets = {"action": "sets.write", "target": {"engineId": "vllm"}}
        token, account = self.agent_token("Parameter writer", [read, write, sets])
        reader, _ = self.agent_token("Alias reader", [read])

        def ask(method, path, body=None, status=200, bearer=token):
            return self.ask(method, "/api/agent" + path, body, status,
                            headers={"Cookie": "", "Authorization": "Bearer " + bearer})[0]

        def change(path, body, **kwargs):
            return ask("POST", path, body, **kwargs)

        alias = {"name": "Delegated scale", "comment": "Test scale", "group": "tabChat",
                 "template": {"type": "number", "integer": True, "min": 1, "max": 10}}
        engines = {row["engine"]: row["number"] for row in ask("GET", "/engine-ids")["engineIds"] if row["engine"]}
        alias["commands"] = {engines[engine]: {"words": ["--delegated-scale", "{v}"]}
                             for engine in ("vllm", "llama-server")}
        change("/aliases/save", alias, status=403, bearer=reader)
        change("/aliases/save", alias | {"id": "u-absent"}, status=404)
        change("/aliases/save", alias | {"comment": ""}, status=400)
        change("/aliases/save", {"aliases": [alias] * 51}, status=400)
        forbidden = {"name": "Human only", "comment": "Run trusted code", "group": "tabChat",
                     "template": {"type": "boolean"}, "commands": {
                         engines["vllm"]: {"on": ["--trust-remote-code"], "off": []}}}
        change("/aliases/preview", forbidden, status=403)
        change("/aliases/save", {"aliases": [alias, forbidden]}, status=403)
        assert not ask("GET", "/aliases/find?q=Delegated")["aliases"]
        protected, _ = self.ask("POST", "/api/aliases/put", forbidden)
        change("/aliases/save", forbidden | {"id": protected["id"], "commands": {}}, status=403)
        preview = change("/aliases/preview", {"aliases": [alias]})
        assert preview["results"][0]["examples"][engines["vllm"]]["words"][0] == "--delegated-scale", preview
        saved = change("/aliases/save", {"aliases": [alias]})
        saved_alias = saved["results"][0]["alias"]
        assert saved_alias["id"].startswith("u-") and "authors" not in saved_alias
        assert change("/aliases/save", alias)["alias"] == saved_alias
        found = ask("GET", "/aliases/find?group=tabChat&q=--delegated-scale")["aliases"]
        assert found == [saved_alias], found
        journal, _ = self.ask("GET", "/api/auth/agent-audit?operationId=" + saved["operationId"])
        assert journal["events"][0]["action"] == "aliases.write", journal

        scope = "/launch-sets"
        schema = ask("GET", scope + "/schema?engine=vllm")
        parameters = {entry["id"]: entry for entry in schema["parameters"]}
        assert parameters[saved_alias["id"]]["kind"] == {"type": "integer", "min": 1, "max": 10}
        assert {entry["group"] for entry in schema["parameters"]} <= {"tabChat", "tabMemory", "tabAccess"}
        assert protected["id"] not in parameters
        ask("GET", scope + "/schema?engine=llama-server", status=403)
        draft = {"id": "s-agent-scoped", "engine": "vllm", "name": "Scoped scale",
                 "values": {saved_alias["id"]: 5}}
        change(scope + "/preview", draft | {"values": {saved_alias["id"]: 99}}, status=400)
        change(scope + "/preview", draft | {"values": {"context": 4096}}, status=403)
        change(scope + "/preview", draft | {"values": {protected["id"]: True}}, status=403)
        ready = change(scope + "/preview", draft)
        outdated = draft | {"name": "Outdated", "values": {saved_alias["id"]: 6}}
        outdated["revision"] = change(scope + "/preview", outdated)["revision"]
        reordered = dict(reversed(list(draft["values"].items())))
        saved = change(scope + "/save", draft | {"values": reordered, "revision": ready["revision"]})
        assert saved["set"]["engine"] == "vllm" and saved["set"]["values"] == draft["values"]
        change(scope + "/save", outdated, status=409)
        dictionary, _ = self.ask("GET", "/api/launch-sets")
        assert saved["set"] in dictionary["sets"]
        assert "entries" not in dictionary and "meanings" not in dictionary
        catalog, _ = self.ask("GET", "/api/aliases")
        shown = next(entry for entry in catalog["aliases"] if entry["id"] == saved_alias["id"])
        assert set(shown["commands"]) == {engines["vllm"], engines["llama-server"]}, shown
        visible = ask("GET", "/aliases/find?q=" + saved_alias["id"])["aliases"]
        assert visible[0]["id"] == saved_alias["id"]
        status, headers, page = self.controller.ask("GET", "/params")
        assert status == 200 and "text/html" in headers["content-type"]
        assert b"paramsRoot" in page

        raw, _ = self.ask("GET", "/api/auth/agent-audit?operationId=" + saved["operationId"])
        event = raw["events"][0]
        assert event["agentId"] == account["id"] and event["action"] == "sets.write"
        assert event["result"] == "ok" and event["target"] == {"engineId": "vllm", "setId": draft["id"]}
        assert token not in json.dumps(raw)


    def jar(self, cookie, name):
        key, value = cookie.split("=", 1)
        path = self.folder / name
        path.touch(mode=0o600)
        path.write_text(f"# Netscape HTTP Cookie File\n127.0.0.1\tFALSE\t/\tFALSE\t\t{key}\t{value}\n")
        return path

    def mcp(self, jar, method, params):
        request = lambda method, params, id: {"jsonrpc": "2.0", "method": method, "params": params, "id": id}
        frames = [request("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
                   "clientInfo": {"name": "stand", "version": "1"}}, 1),
                  {"jsonrpc": "2.0", "method": "notifications/initialized"}, request(method, params, 2)]
        ran = subprocess.run([
            sys.executable, str(ROOT / "scripts/caravan_params_mcp.py"), "--url", f"http://127.0.0.1:{self.controller.port}",
            "--cookie-jar", str(jar),
        ], input="".join(json.dumps(frame) + "\n" for frame in frames), text=True, capture_output=True, timeout=25, check=True)
        ready, result = map(json.loads, ran.stdout.splitlines())
        assert ready["result"]["protocolVersion"] == "2025-11-25"
        assert result["id"] == 2 and "error" not in result, result
        return result["result"]

    def tools(self):
        owner = self.jar(self.admin, "owner.cookies")
        reader = self.jar(self.viewer, "reader.cookies")
        tools = self.mcp(owner, "tools/list", {})["tools"]
        assert [tool["name"] for tool in tools] == ["aliases_find", "aliases_preview", "aliases_save",
                                                      "aliases_role", "engine_ids_list"]
        body = {"name": "Session alias", "comment": "Test session preview", "group": "tabChat",
                "template": {"type": "boolean"}}
        preview = self.mcp(reader, "tools/call", {"name": "aliases_preview", "arguments": body})
        assert preview["isError"], preview
        denied = self.mcp(reader, "tools/call", {"name": "aliases_save", "arguments": body})
        assert denied["isError"], denied
        saved = self.mcp(owner, "tools/call", {"name": "aliases_save", "arguments": body})
        assert saved["structuredContent"]["id"].startswith("u-"), saved
        found = self.mcp(owner, "tools/call", {"name": "aliases_find", "arguments": {}})
        assert saved["structuredContent"]["alias"] in found["structuredContent"]["aliases"], found

    def token_file(self, name, token):
        path = self.folder / name
        path.touch(mode=0o600)
        path.write_text(token)
        return path

    def agent_mcp(self):
        """Issue #290: two agent accounts, each through its own adapter process on its token, from an alias to a start and its state;
        a grant withdrawn and a token revoked while the adapter runs."""
        model = "Qwen/author/Q4/qwen-Q4.gguf"
        cpu = {"hostId": "agent-stand", "engineId": "llama-server", "modelId": model, "gpuUuids": []}
        grants = [{"action": "params.read", "target": {"groupId": "tabChat"}},
                  {"action": "aliases.write", "target": {"groupId": "tabChat"}},
                  {"action": "catalog.read", "target": {"hostId": "agent-stand"}},
                  {"action": "drafts.prepare", "target": cpu}, {"action": "assemblies.start", "target": cpu}]
        codex, codex_account = self.agent_token("Codex MCP", grants)
        claude, claude_account = self.agent_token("Claude Code MCP", grants)
        with McpSession(self.controller.port, self.token_file("codex.token", codex)) as session:
            names = {tool["name"] for tool in session.ask("tools/list", {})["tools"]}
            assert {"aliases_find", "aliases_save", "aliases_preview", "aliases_role", "engine_ids_list", "catalog_find", "assembly_preview", "assembly_draft_save", "assembly_start",
                    "operation_status"} <= names, names
            assert not names & {"assembly_stop", "assembly_restart", "launch_sets_save"}, "a tool no grant opens is not listed"
            alias = {"name": "Agent MCP", "comment": "This is a test alias", "group": "tabChat",
                     "template": {"type": "number", "integer": True, "min": 0, "max": 10}}
            preview = session.call("aliases_preview", {"aliases": [alias]})
            assert preview["structuredContent"]["ok"], preview
            saved = session.call("aliases_save", alias)
            new_id = saved["structuredContent"]["id"]
            assert new_id.startswith("u-"), saved
            assert session.call("engine_ids_list", {})["structuredContent"]["engineIds"]
            # The same MCP role tool previews or executes, with the controller's common checks.
            role = {"role": "context", "to": new_id}
            checked = session.call("aliases_role", role | {"preview": True})["structuredContent"]
            assert checked["to"]["id"] == new_id, checked
            applied = session.call("aliases_role", role)["structuredContent"]
            assert applied["to"] == new_id, applied
            found_role = session.call("aliases_find", {"role": "context"})["structuredContent"]
            assert found_role["aliases"][0]["id"] == new_id, found_role
            found = session.call("catalog_find", {})["structuredContent"]
            assert found["hosts"][0]["placements"][0]["modelId"] == model, found
            plan = session.call("assembly_preview", cpu)["structuredContent"]
            assert plan["config"]["N_GPU_LAYERS"] == "0" and plan["memory"]["vram"]["fit"] == "processor", plan
            draft = session.call("assembly_draft_save", cpu)["structuredContent"]["draft"]
            started = session.call("assembly_start", {"draftId": draft["id"], "revision": draft["revision"], "key": "mcp-1"})
            op = started["structuredContent"]["operation"]
            # The stand's machine reported no scout address: the start goes as far as the scout and fails there, in words.
            assert op["state"] == "failed" and started["content"][0]["text"].startswith(f"Operation {op['id']} failed"), started
            state = session.call("operation_status", {"id": op["id"]})["structuredContent"]
            assert state["operation"]["id"] == op["id"] and state["ready"] is False, state

            self.ask("POST", "/api/auth/agents", {"action": "set-grants", "id": codex_account["id"],
                     "revision": self.account(codex_account["id"])["revision"], "grants": grants[:-1]})
            session.call("agent_info", {})
            assert session.notices == [Stdio.CHANGED], session.notices
            names = {tool["name"] for tool in session.ask("tools/list", {})["tools"]}
            assert "assembly_start" not in names and "assembly_draft_save" in names, names
            refused = session.call("assembly_start", {"draftId": draft["id"], "revision": draft["revision"], "key": "mcp-2"})
            assert refused["isError"] and refused["content"][0]["text"].startswith("Refused (insufficient_scope)"), refused

            self.ask("POST", "/api/auth/agents", {"action": "revoke", "id": codex_account["id"],
                     "revision": self.account(codex_account["id"])["revision"]})
            revoked = session.call("agent_info", {})
            assert revoked["isError"] and revoked["structuredContent"]["status"] == 401, revoked
            assert "new one" in revoked["content"][0]["text"], revoked
            assert codex not in session.transcript, "the token is in no tool's description or answer"
        with McpSession(self.controller.port, self.token_file("claude.token", claude)) as session:
            found = session.call("catalog_find", {"q": "qwen"})["structuredContent"]
            assert found["hosts"][0]["placements"], found
            session.call("assembly_draft_save", cpu)
        audit, _ = self.ask("GET", "/api/auth/agent-audit")
        actors = {event["agentId"] for event in audit["events"] if event.get("actorKind") == "agent"}
        assert {codex_account["id"], claude_account["id"]} <= actors, "the journal names each account apart"

    def account(self, id):
        accounts, _ = self.ask("GET", "/api/auth/agents")
        return next(row for row in accounts["accounts"] if row["id"] == id)

    @classmethod
    def run(cls):
        binary = Path(os.environ.get("CARAVAN_RUST_ADMIN_BIN") or ROOT / "rust/target/release/caravan-admin")
        if not binary.is_file():
            if os.environ.get("CARAVAN_RUST_REQUIRED"):
                raise SystemExit(f"{binary} is not there")
            print("parameter agents: skipped, controller binary is not there")
            return
        with tempfile.TemporaryDirectory(prefix="params-api-") as path:
            folder = Path(path)
            Fixture(folder / "data").write()
            controller = Controller("params-agents", [str(binary.resolve())], folder, {})
            try:
                controller.wait()
                stand = cls(controller, folder)
                stand.setup()
                stand.tools()
                stand.delegated()
                stand.agent_mcp()
            finally:
                controller.stop()
        print("parameter agents: session and token API, MCP of the session and of two agent tokens, scoped sets, audit, runner arguments OK")


if __name__ == "__main__":
    ParamAgentApi.run()
