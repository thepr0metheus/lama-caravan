#!/usr/bin/env python3
"""The local MCP adapter of the controller (docs/params.md, docs/agent-access.md).

Two ways in. With an operator's session (`--cookie-jar`) it offers the three alias tools of the operator's routes. With an agent's token
(`--token-file`, or the CARAVAN_AGENT_TOKEN environment variable) it offers the agent's tools: every route the API document marks with
`x-caravan-agent-tool`, its input schema taken from the same document, listed when the account's grants open it (`/api/agent/me`). The
token stays in this process: it goes only to the configured controller, never into a tool's description or answer, and a redirect is
not followed. A refusal comes back in a short sentence with the next step the agent can take.
"""

import argparse
from http.cookiejar import MozillaCookieJar
import json
import os
from pathlib import Path
import ssl
import stat
import sys
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode, urlsplit
from urllib.request import HTTPCookieProcessor, HTTPRedirectHandler, HTTPSHandler, Request, build_opener


SPEC = Path(__file__).resolve().parents[1] / "rust/crates/admin/src/routes/openapi.json"


class NoRedirect(HTTPRedirectHandler):
    """Keep every request, and its credential, on the configured controller."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


class AgentToken:
    """An agent's token, read from a file only its owner can read, or from the adapter's environment."""

    ENV = "CARAVAN_AGENT_TOKEN"
    PREFIX = "caravan-agent-"

    @classmethod
    def read(cls, path):
        if path:
            mode = os.stat(path).st_mode
            if mode & (stat.S_IRWXG | stat.S_IRWXO):
                raise ValueError(f"The token file is readable by others. Run: chmod 600 {path}")
            token = Path(path).read_text(encoding="utf-8").strip()
        else:
            token = os.environ.get(cls.ENV, "").strip()
        if not token.startswith(cls.PREFIX):
            raise ValueError("No agent token: pass --token-file or set CARAVAN_AGENT_TOKEN to the token System → Security issued.")
        return token


class Controller:
    """The controller at one origin, with a session or an agent token."""

    def __init__(self, url, cookie_jar=None, token=None, ca_file=None):
        address = urlsplit(url)
        loopback = address.hostname in {"localhost", "127.0.0.1", "::1"}
        if (not address.hostname or address.username is not None or address.path not in {"", "/"}
                or address.query or address.fragment
                or (address.scheme != "https" and not (address.scheme == "http" and loopback))):
            raise ValueError("Use the controller's HTTPS origin. HTTP is available on loopback for a stand.")
        handlers = [NoRedirect, HTTPSHandler(context=ssl.create_default_context(cafile=ca_file))]
        if cookie_jar:
            cookies = MozillaCookieJar(cookie_jar)
            cookies.load(ignore_discard=True)
            handlers.append(HTTPCookieProcessor(cookies))
        self.url = url.rstrip("/")
        self.http = build_opener(*handlers)
        self.credential = {"Authorization": f"Bearer {token}"} if token else {}

    def call(self, method, path, args):
        """The answer and whether it is a refusal; a refusal keeps the controller's own fields and its status."""
        headers = {"Accept": "application/json", **self.credential}
        if method == "GET":
            path += "?" + urlencode(args) if args else ""
            data = None
        else:
            headers["Content-Type"] = "application/json"
            data = json.dumps(args, allow_nan=False).encode("utf-8")
        try:
            with self.http.open(Request(self.url + path, data, headers, method=method), timeout=30) as response:
                return json.load(response), False
        except HTTPError as response:
            with response:
                try:
                    said = json.load(response)
                except (AttributeError, UnicodeError, ValueError):
                    said = {}
            said = said if isinstance(said, dict) else {}
            return {"error": response.reason, **said, "status": response.code}, True
        except (URLError, TimeoutError, ssl.SSLError):
            return {"status": 0, "error": "The controller did not answer. Check its address, connection and TLS trust."}, True


class Schemas:
    """Input schemas of the API document's operations, their references resolved."""

    def __init__(self, spec):
        self.spec = spec

    def resolve(self, value):
        if isinstance(value, list):
            return [self.resolve(item) for item in value]
        if isinstance(value, dict):
            fields = {key: self.resolve(item) for key, item in value.items() if key != "$ref"}
            if "$ref" in value:
                name = value["$ref"].removeprefix("#/components/schemas/")
                return self.resolve(self.spec["components"]["schemas"][name]) | fields
            return fields
        return value

    def tool(self, name, method, path, read_only):
        op = self.spec["paths"][path][method.lower()]
        if method == "GET":
            properties = {p["name"]: p["schema"] | {"description": p.get("description", "")} for p in op.get("parameters", [])}
            required = [p["name"] for p in op.get("parameters", []) if p.get("required")]
            schema = {"type": "object", "properties": properties, "required": required, "additionalProperties": False}
        else:
            schema = op["requestBody"]["content"]["application/json"]["schema"]
        schema = self.resolve(schema)
        if method == "POST" and "oneOf" in schema:
            # Promote fields for the MCP argument dispatcher as well as validating each variant.
            objects = [choice for choice in schema["oneOf"] if choice.get("type") == "object"]
            schema = {"type": "object", "oneOf": objects, "properties": {
                key: value for choice in objects for key, value in choice.get("properties", {}).items()
            }, "additionalProperties": False}
        schema.setdefault("properties", {})
        return {"name": name, "title": op["summary"], "description": op["description"], "inputSchema": schema,
                "annotations": {"readOnlyHint": read_only}}


class Refusals:
    """A refusal in one sentence, and the next step an agent can take. Each code the controller answers an agent with has its step;
    scripts/test_caravan_mcp.py holds the table to the codes the API document names."""

    NEXT = {
        401: "The token is missing, expired, replaced or revoked: ask the administrator for a new one and restart the adapter.",
        "insufficient_scope": "The target is outside your grants: call agent_info to see them, or ask the administrator for this exact target.",
        "revision_conflict": "It changed since your preview: preview it again and save with the new revision.",
        "revision_changed": "The draft is at another revision: call assembly_preview, save it, and start the revision you get.",
        "plan_unavailable": "The plan cannot run now (see reasons): call catalog_find and choose a placement marked available.",
        "already_running": "It runs or is starting: call operation_status, or assembly_stop / assembly_restart if you hold that right.",
        "busy": "Another operation on it is under way: call operation_status and retry when it is done.",
        "key_reused": "This key named another request: use a new key for a new request, and repeat a key only to retry the same one.",
        "not_found": "No such engine, set or record: call catalog_find or aliases_find for the IDs you may use.",
        "invalid_parameter": "Fix the arguments as the error says; the tool's input schema lists its fields.",
        "unverified": "The machine's help does not confirm the flag yet: wait for its next report, then preview again.",
        "conflict": "The target changed or is in use: read it again and retry.",
        "operation_failed": "The controller could not finish it: read the error, retry later, or tell the operator.",
        "store_not_writable": "Downloads land only in store local, the controller's models folder: call model_download with storeId local.",
        "copy_differs": "A file of another size or content lies there, and an agent never writes over it: tell the operator, who replaces it on /models or /hf.",
        "cannot_check": "The engine package's weights table gives this file no size, checksum or dated source, so the caravan cannot check it and fetches nothing of the set: tell the operator.",
        "engine_not_added": "Nobody added this engine to the caravan, and its weights wait for that: tell the operator, who adds it on /engines and agrees to the licence of its weights there; then import again.",
        "no_space": "The store has too little room (see needBytes, freeBytes, pendingBytes, reserveBytes): choose a smaller file, or ask the operator to free room.",
        "space_unknown": "The store's disk did not say its room: retry later, or tell the operator; the controller does not count unknown room as free.",
        "hub_unavailable": "The hub did not answer: retry later; the error carries the hub's reason, such as a gated repository.",
        "job_lost": "The controller restarted and lost the job; its partial stays (see partials): call model_download with the same files to go on from it.",
        "already_finished": "The download already ended: call model_download_status for how it ended, or model_files for the copy.",
        "package_refused": "The package does not read: fix it at its place (at, why, detail) and call engine_check until check.ok is true.",
        "trust_refused": "An administrator refused this exact package (see request.decided.why): change what was refused and ask again, or tell the operator.",
        "requests_full": "64 packages wait for an administrator already: tell the operator, and ask again once some are decided.",
        "machine_refused": "The machine or its scout refused the install, in its words: tell the operator what it lacks, or call engine_status and retry once the install running there ended.",
        "scout_unavailable": "The machine's scout did not answer: retry later, or ask the operator whether the machine is on.",
    }
    OTHER = "Read the error; call agent_info to see your grants."

    @classmethod
    def say(cls, answer):
        status, code = answer.get("status"), answer.get("code")
        step = cls.NEXT.get(code) or cls.NEXT.get(status) or cls.OTHER
        return f"Refused ({code or status}): {answer.get('error', 'no reason given')}. Next: {step}"


class Progress:
    """The next step after an operation's answer: an operation under way is read again, a handed start until it is ready."""

    UNDER_WAY = {"accepted", "handing", "reconciling"}

    DOWNLOAD = {
        "downloading": "Downloading: call model_download_status with the jobId of each file's copy until ready is true.",
        "checking": "Checking the copy against the hub's sha256: call model_files until its copy is present.",
        "unverified": "No check can prove this copy (see each file's copy.reason): tell the operator before you use it.",
    }

    ENGINE = {
        "awaiting_approval": ("The caravan does not trust this exact package yet: an administrator approves or refuses request {request}. Call "
                              "engine_status until trust.state is trusted, then call engine_install again with the same package."),
        "installing": "Installing on the machine: call engine_status until install.state is installed or failed, then read trial.state.",
        "installed": "The machine holds this version whole and nothing ran: call engine_status for its trial, bindings and gaps.",
    }

    @classmethod
    def say(cls, answer):
        if isinstance(answer, dict) and answer.get("status") in cls.DOWNLOAD and "files" in answer:
            return cls.DOWNLOAD[answer["status"]]
        if isinstance(answer, dict) and answer.get("status") in cls.ENGINE and "engine" in answer:
            return cls.ENGINE[answer["status"]].format(request=(answer.get("request") or {}).get("id"))
        op = answer.get("operation") if isinstance(answer, dict) else None
        if not isinstance(op, dict):
            return None
        if op.get("state") in cls.UNDER_WAY:
            return f"Operation {op.get('id')} is {op.get('state')}: call operation_status with id {op.get('id')}."
        if op.get("state") == "handed" and op.get("kind") != "stop" and not answer.get("ready"):
            return f"Started, not ready yet: call operation_status with id {op.get('id')} until ready is true."
        if op.get("state") in {"failed", "refused"}:
            reason = op.get("reason") or {}
            return f"Operation {op.get('id')} {op.get('state')}: {reason.get('message', reason.get('code', ''))}."
        return None


class Unknowns:
    """What a plan does not know and runs without (`unknowns`, the API document's `AgentPlanUnknown`, #348), said first: a plan that runs
    is not a plan that knows everything, and an agent reading only the first sentence does not miss it. Each code has its step;
    scripts/test_caravan_mcp.py holds the table to the codes the API document names."""

    NEXT = {
        "engine_help_unread": ("the scout found this engine on the machine but could not read its help; the plan's command comes from the "
                               "parameter dictionary, not from the help, and nobody has checked that this build takes its flags or answers "
                               "at all. You may start it: call operation_status until ready is true, and a failed operation gives the "
                               "engine's own words. A flag of yours for this engine stays unverified until the scout reads its help."),
    }
    OTHER = "a code this adapter does not know: read the API document's AgentPlanUnknown."

    @staticmethod
    def found(answer):
        """Each unknown with the engine and machine it is of: the preview's own, and the catalog's placements'."""
        if not isinstance(answer, dict):
            return []
        engine = answer.get("engine") if isinstance(answer.get("engine"), dict) else {}
        rows = [(row, engine.get("id"), (answer.get("host") or {}).get("id")) for row in answer.get("unknowns") or []]
        for host in answer.get("hosts") or []:
            for placement in host.get("placements") or []:
                rows += [(row, placement.get("engineId"), host.get("id")) for row in placement.get("unknowns") or []]
        return rows

    @classmethod
    def say(cls, answer):
        said = []
        for row, engine, host in cls.found(answer):
            words = f" ({row['message']})" if row.get("message") else ""
            line = f"Planned without knowing: {row.get('code')} of {engine} on {host}{words}: {cls.NEXT.get(row.get('code'), cls.OTHER)}"
            if line not in said:
                said.append(line)
        return " ".join(said) or None


class Answers:
    """A tool's answer as MCP carries it: the controller's JSON whole, and a sentence first where one helps."""

    @staticmethod
    def of(answer, refused):
        said = Refusals.say(answer) if refused else " ".join(filter(None, (Progress.say(answer), Unknowns.say(answer))))
        text = json.dumps(answer, ensure_ascii=False)
        content = [{"type": "text", "text": said}] if said else []
        content.append({"type": "text", "text": text})
        return {"content": content, "structuredContent": answer, "isError": refused}


class ParameterTools:
    """An operator's alias tools, by a session. Tool names describe the workflow; the API document supplies the input schemas."""

    NAME = "caravan-params"
    ROUTES = {
        "aliases_find": ("GET", "/api/aliases"),
        "aliases_preview": ("POST", "/api/aliases/preview"),
        "aliases_save": ("POST", "/api/aliases/put"),
        "aliases_role": ("POST", "/api/aliases/role"),
        "engine_ids_list": ("GET", "/api/engine-ids"),
    }
    list_changes = False

    def __init__(self, controller, spec):
        self.controller = controller
        schemas = Schemas(spec)
        self.tools = {name: schemas.tool(name, method, path, name not in ("aliases_save", "aliases_role"))
                      for name, (method, path) in self.ROUTES.items()}

    def list(self, _params):
        return {"tools": list(self.tools.values())}

    def call(self, params):
        name = params.get("name")
        if not isinstance(name, str) or name not in self.tools:
            raise ValueError("Unknown parameter tool")
        args = Arguments.of(params, self.tools[name])
        method, path = self.ROUTES[name]
        return Answers.of(*self.controller.call(method, path, args))

    @staticmethod
    def changed():
        return False


class Arguments:
    """A call's arguments: an object of the tool's declared fields."""

    @staticmethod
    def of(params, tool):
        args = params.get("arguments", {})
        if not isinstance(args, dict) or args.keys() - tool["inputSchema"]["properties"].keys():
            raise ValueError("Arguments must be an object with the tool's declared fields")
        return args


class AgentTools:
    """An agent's tools, by its token: the routes the API document marks with `x-caravan-agent-tool`, listed when the account's current
    grants open them. A change of the grants is told to the client (`notifications/tools/list_changed`) after the call that saw it."""

    NAME = "caravan-agent"
    TOOL = "x-caravan-agent-tool"
    READ_ONLY = ("GET",)
    list_changes = True

    def __init__(self, controller, spec):
        self.controller = controller
        schemas = Schemas(spec)
        self.routes, self.tools, self.previews = {}, {}, {}
        for path, operations in spec["paths"].items():
            for method, op in operations.items():
                preview_for = op.get("x-caravan-agent-preview-for")
                if preview_for:
                    self.previews[preview_for] = (method.upper(), path)
                name = op.get(self.TOOL)
                if name:
                    verb = method.upper()
                    read_only = verb in self.READ_ONLY or path.endswith(("/preview", "/access-check"))
                    self.routes[name] = (verb, path)
                    self.tools[name] = schemas.tool(name, verb, path, read_only)
        for name in self.previews:
            self.tools[name]["inputSchema"]["properties"]["preview"] = {
                "type": "boolean", "description": "Preview the role transfer without writing it."
            }
        self.listed = None

    def granted(self):
        """The tools the account's grants open now; only `agent_info` where the controller does not say, so it can tell why."""
        answer, refused = self.controller.call("GET", "/api/agent/me", {})
        if refused or not isinstance(answer.get("tools"), list):
            return ["agent_info"]
        return [row["name"] for row in answer["tools"] if row.get("granted") and row.get("name") in self.tools]

    def list(self, _params):
        self.listed = self.granted()
        return {"tools": [self.tools[name] for name in self.listed]}

    def call(self, params):
        name = params.get("name")
        if not isinstance(name, str) or name not in self.tools:
            raise ValueError("Unknown agent tool")
        args = Arguments.of(params, self.tools[name])
        method, path = self.routes[name]
        if name in self.previews:
            args = dict(args)
            preview = args.pop("preview", False)
            if not isinstance(preview, bool):
                raise ValueError("preview must be a boolean")
            if preview:
                method, path = self.previews[name]
        return Answers.of(*self.controller.call(method, path, args))

    def changed(self):
        """Whether the tools the grants open differ from the ones listed last."""
        if self.listed is None:
            return False
        return self.granted() != self.listed


class Stdio:
    """The JSON-RPC lifecycle and tool methods for the local transport."""

    PROTOCOLS = ("2025-11-25", "2025-06-18")
    CHANGED = {"jsonrpc": "2.0", "method": "notifications/tools/list_changed"}

    def __init__(self, tools):
        self.tools = tools
        self.methods = {"initialize": self.initialize, "ping": self.ping,
                        "tools/list": tools.list, "tools/call": tools.call}

    def initialize(self, params):
        version = params.get("protocolVersion")
        return {"protocolVersion": version if version in self.PROTOCOLS else self.PROTOCOLS[0],
                "capabilities": {"tools": {"listChanged": self.tools.list_changes}},
                "serverInfo": {"name": self.tools.NAME, "version": "1.1.0"}}

    @staticmethod
    def ping(_params):
        return {}

    @staticmethod
    def error(request_id, code, message):
        return {"jsonrpc": "2.0", "id": request_id, "error": {"code": code, "message": message}}

    def reply(self, line):
        try:
            request = json.loads(line)
        except ValueError:
            return self.error(None, -32700, "Parse error")
        return self.answer(request)

    def answer(self, request):
        if not isinstance(request, dict) or request.get("jsonrpc") != "2.0" or not isinstance(request.get("method"), str):
            return self.error(None, -32600, "Invalid request")
        if "id" not in request:
            return None
        request_id = request["id"]
        method = self.methods.get(request["method"])
        if method is None:
            return self.error(request_id, -32601, "Method not found")
        params = request.get("params", {})
        if not isinstance(params, dict):
            return self.error(request_id, -32602, "Params must be an object")
        try:
            result = method(params)
        except ValueError as error:
            return self.error(request_id, -32602, str(error))
        return {"jsonrpc": "2.0", "id": request_id, "result": result}

    def serve(self):
        for line in sys.stdin:
            if not line.strip():
                continue
            answer = self.reply(line)
            if answer is None:
                continue
            print(json.dumps(answer, ensure_ascii=False), flush=True)
            # A call may have met grants changed since the list: the client is told to list again.
            if "result" in answer and self.called(line) and self.tools.changed():
                print(json.dumps(self.CHANGED), flush=True)

    @staticmethod
    def called(line):
        try:
            return json.loads(line).get("method") == "tools/call"
        except (AttributeError, ValueError):
            return False


class Adapter:
    """The executable: its arguments, the way in they choose, and the transport."""

    @staticmethod
    def main():
        cli = argparse.ArgumentParser(description=__doc__.splitlines()[0])
        cli.add_argument("--url", required=True, help="Controller origin")
        way = cli.add_mutually_exclusive_group()
        way.add_argument("--cookie-jar", help="An operator's session cookie file from curl --cookie-jar")
        way.add_argument("--token-file", help="A file holding an agent token, readable by its owner only")
        cli.add_argument("--ca-file", help="The root certificate the controller's HTTPS is signed by, where the system does not hold it")
        args = cli.parse_args()
        try:
            spec = json.loads(SPEC.read_text(encoding="utf-8"))
            if args.cookie_jar:
                tools = ParameterTools(Controller(args.url, cookie_jar=args.cookie_jar, ca_file=args.ca_file), spec)
            else:
                token = AgentToken.read(args.token_file)
                tools = AgentTools(Controller(args.url, token=token, ca_file=args.ca_file), spec)
        except (OSError, ValueError) as error:
            cli.error(str(error))
        sys.stdin.reconfigure(encoding="utf-8")
        sys.stdout.reconfigure(encoding="utf-8")
        Stdio(tools).serve()


if __name__ == "__main__":
    Adapter.main()
