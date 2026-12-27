#!/usr/bin/env python3
"""The public mirror's one rule, asked of the two readers that apply it: they must answer alike.

What stays out of the mirror lives in one place — `scripts/sync-public.sh` sets LEAK_RE, LEAK_ALLOW, FLEET_RE and
FLEET_ALLOW, and scripts/check_public_leaks.py reads those lines out of the script. But the rule is *applied* twice, by
two readers: the sync filters a tree with grep, the guard filters the same tree with Python's `re`. Two readers of one
string is where #236 bit: the sync filtered its exemption with plain grep, a basic expression, where `|` is an ordinary
character, so FLEET_ALLOW let nothing past while the guard let it through — the guard was green on lines the sync refused
to mirror.

Agreeing is not enough: until #540 both readers dropped the whole line an exemption stood in, so they agreed on a line
that held an allowed id and a machine's name beside it, and both let the name out. Now each reader cuts out of the line
only the words an exemption matches and reads the rest; the table asks both about such lines too.

So this asks both readers about the same lines: the guard through its own `MirrorRules.found`, which cuts a file into lines
as it does, the sync through its own
`--scan` mode, which runs the script's real greps rather than a copy of them. Where the readers part, this is red, and
says which line parted them.

The words the copy cannot even name — the agents' names and their machine's — are rules of a private list that the copy does
not carry (`PRIVATE_LIST`, issue #658). The list holds the lines its rules must stop and pass; this asks both readers about
each, and about one of them in the sync script itself, which only those rules read. It asks too that a sync of a tree with no
such list refuses and names it. In the public copy there is no list: its lines are not asked, and the last line says so.

Keys and tokens have one reader, the guard's list of their kinds (`Keys`, issue #791), and the sync asks it before its own scans. This holds a
made-up key of every kind against that list, and asks that neither the guard nor the sync prints a part of one.

What still differs by nature, and is left alone on purpose: the sync scans the public copy by its git list of files, the
guard scans the private tree (or every file of a copy without git). Which files each reaches is not this test's question;
what one line does to each reader is.

Negative self-tests: scripts/test_guards_fail.py reads the exemption the way it was read before #236, makes either reader
free the whole line again, takes a name or a case of it out of the rule, and lets the bare name through the exemption; it lets
a sync with no private list go on, reads the private rules case by case in either reader, and keeps them from the sync's scan
or from the sync script; each must turn this test red.

Run: python3 scripts/test_public_leaks_agree.py
"""
import os
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from check_public_leaks import Keys, MirrorRules, SYNC  # noqa: E402  (the patterns live in the sync script, once)

ROOT = Path(__file__).resolve().parents[1]

# The names the scans stop on, in halves: this file is one of the files the mirror carries, so it must not carry them
# itself — the same reason scripts/test_guards_fail.py writes them apart.
MACHINE = "at" + "las"
MACHINE_2 = "fore" + "man"
GPU_MACHINE = "sky" + "net"  # the GPU machine's name; in small letters, the controller's old id in stored data as well
GPU_MACHINE_RU = "скай" + "нет"  # the name as Russian writes it
GMAIL = "@" + "gmail.com"
NET = "192." + "168.30.20"
DOMAIN = "caravan.lan." + "home.arpa"
#: The first line of a private key in PEM, in halves: this file goes to the mirror, and the line whole here would stop it.
KEY_BEGIN = "-----BEGIN " + "PRIVATE KEY-----"
RSA_KEY_BEGIN = "-----BEGIN RSA " + "PRIVATE KEY-----"
#: What the made-up keys are made of, and one of every form the list of kinds knows, its beginning apart from the rest for the same reason.
WORD, HEX = "Zq7Rt2Lm9Xw4Vb6Nc1Kd8Pf3Hs5Jg0Tb" * 3, "0f1e2d3c4b5a6978" * 4
KEYS = [
    ("PRIVATE KEY", KEY_BEGIN), ("PRIVATE KEY", RSA_KEY_BEGIN), ("PRIVATE KEY", "-----BEGIN PGP " + "PRIVATE KEY BLOCK-----"),
    ("GitHub", "ghp_" + WORD[:36]), ("GitHub", "github_pat_" + WORD[:82]),
    ("GitLab", "glpat-" + WORD[:20]), ("GitLab", "glrt-" + WORD[:20]), ("GitLab", "GR1348941" + WORD[:20]),
    ("Anthropic", "sk-ant-" + "api03-" + WORD), ("OpenAI", "sk-proj-" + WORD),
    ("sk-…", "sk-" + WORD[:48]), ("sk-…", "sk-" + HEX[:32]), ("sk-…", "sk-or-v1-" + HEX),
    ("Hugging Face", "hf_" + WORD[:34]), ("Hugging Face", "api_org_" + WORD[:34]),
    ("Google", "AIza" + WORD[:35]), ("Google", "GOCSPX-" + WORD[:28]), ("Google", "ya29." + WORD), ("Google", "AQ." + WORD[:50]),
    ("Groq", "gsk_" + WORD[:52]), ("xAI", "xai-" + WORD[:80]), ("Perplexity", "pplx-" + WORD[:48]), ("Replicate", "r8_" + WORD[:37]),
    ("NVIDIA", "nvapi-" + WORD[:64]), ("AWS", "AKIA" + "Q7RT2LM6XW4VB5NC"), ("Slack", "xoxb-" + "123456789012-" + WORD[:24]),
    ("npm", "npm_" + WORD[:36]), ("PyPI", "pypi-" + "AgEIcHlwaS5vcmc" + WORD), ("Docker", "dckr_pat_" + WORD[:27]),
    ("Telegram", "1234567890" + ":AA" + WORD[:33]), ("Ollama or GLM", HEX[:32] + "." + WORD[:24]),
    ("JWT", ".".join(("eyJ" + WORD[:20], "eyJ" + WORD[:40], WORD[:43]))),
    ("a client of the caravan", "lcv1_" + HEX[:48]), ("an agent of the caravan", "caravan-agent-" + WORD[:43]),
    ("a machine of the caravan", "caravan-" + WORD[:32]), ("a judge of the caravan", "judge-" + WORD[:43]),
]
#: Words that only look like a key: the way a page writes one, a name that ends in `sk`, words joined by hyphens, the number of a commit.
NO_KEYS = ["sk-x", "sk-…", "glpat-YOUR-TOKEN", "hf_xet_high_performance", "task-" + HEX[:32], "disk-" + WORD,
           "sk-" + "loading-panel-of-the-machine-page-in-a-low-window", HEX[:40], "caravan-agent-access",
           "caravan-" + "scout-conformance-and-its-record", "judge-" + "panel-of-the-nominations-page-in-a-low-window"]

#: (a file the mirror would carry, one line of it, whether that line may go out, why)
CASES = [
    ("docs/clean.md", "Nothing private here, and no machine is named.", True, "an ordinary line"),
    # The two words FLEET_ALLOW lets past the older names: a Turkish one, and a public benchmark's own name.
    ("docs/prose.md", f"Bunu {MACHINE}\u0131n ard\u0131ndan yapt\u0131k.", True, "a Turkish word, «to skip», not the machine"),
    ("docs/bench.md", f"Its own dataset name in the table is swe-{MACHINE}.", True, "a public benchmark's name"),
    # The names themselves: both readers stop.
    ("docs/fleet.md", f"The scout runs on {MACHINE}.", False, "a machine's name"),
    ("docs/fleet.md", f"The build host was named {MACHINE_2} once.", False, "another machine's name"),
    # LEAK_ALLOW is one line of one file, and nothing like it anywhere else.
    ("THIRD-PARTY-NOTICES.md", f"Copyright (c) 2020 An Author <an.one{GMAIL}>",
     True, "a crate author's copyright line, the one way past the address rule"),
    ("THIRD-PARTY-NOTICES.md", f"Questions: owner{GMAIL}", False, "another address in that same file"),
    ("LICENSE", f"Copyright (c) 2020 An Author <an.one{GMAIL}>", False, "that same line, outside that one file"),
    # Addresses and names of the home network: no exemption reaches them.
    ("docs/deploy.md", f"The controller answers at {NET}.", False, "an address of the home network"),
    ("docs/deploy.md", f"The board is at {DOMAIN}.", False, "the home network's domain"),
    ("docs/notes.md", f"On the {GPU_MACHINE.capitalize()} box the scout runs as a user unit.", False,
     "the GPU machine's name in prose, with a capital"),
    # Issue #540: the GPU machine's name in small letters came into prose and comments after 2.1.0, and the rule did not have
    # it: both readers let it out. The Mac mini's name is a word of the private list since #658: its lines are asked below.
    ("docs/frontend.md", f"The second part of {GPU_MACHINE}'s Qwen4 is such a table.", False,
     "the GPU machine's name in prose, in small letters"),
    ("rust/crates/scout/src/models/space.rs", f"//! the SSD cache of {GPU_MACHINE} and its model cache share one RAID 0.", False,
     "that name in a comment of the code"),
    ("docs/frontend.md", f"`forHost(hostId)` joins groups to a machine, with `{GPU_MACHINE}` and `controller` one machine.", False,
     "the controller's old id in backticks is prose: a page writes it as the string the code compares"),
    # What the code still reads under that name, and so the one way past the rule for it (FLEET_ALLOW): ids an older
    # controller wrote into saved configs and stores.
    ("static/js/card-fold.js", f'const input = "{GPU_MACHINE}:proxy:23001";', True,
     "the proxy id namespace saved configs hold (scripts/check_proxy_id_namespace.py)"),
    ("rust/crates/admin/src/proxies/output_placeholder_retired.rs", f'"target": "{GPU_MACHINE}:llama-server:8080",', True,
     "the old server id an older controller wrote"),
    ("rust/crates/admin/src/paths.rs", f'pub const LEGACY: [&\'static str; 1] = ["{GPU_MACHINE}"];', True,
     "the controller's old id, a string the code compares"),
    ("rust/crates/admin/src/paths.rs", f'assert_eq!(HostIds::canonical(" {GPU_MACHINE} "), CONTROLLER_HOST_ID);', True,
     "that id between spaces, the trim a test asks about"),
    ("scripts/test_js_topology_nodes.py", f'f"m.hostSilenceHtml({{{{ id: \\"{GPU_MACHINE}\\", role: \\"controller\\" }}}}), "', True,
     "that id inside a Python string of JavaScript"),
    ("rust/crates/admin/src/domain/client.rs",
     f'assert!(FleetClient::validate_id(Some(&json!(" {GPU_MACHINE.upper()} "))).is_err());', True,
     "that id in capitals between spaces, the test that the code refuses it in any case"),
    # Where the rule stops seeing, on purpose: the id in quotes passes in prose too. The code compares that string in many
    # places, and a quote cannot tell a sentence from code; a page that names the id writes it so (docs/why.md).
    ("docs/notes.md", f'The old id "{GPU_MACHINE}" and "controller" are one machine.', True,
     "the id in quotes, in prose too: the rule's boundary"),
    # An exemption frees the words it matches, not the line they stand in: a name beside an id still stops (#540).
    ("static/js/topology.js", f'{{ id: "{GPU_MACHINE}:proxy:23001", label: "{MACHINE} hermes" }}', False,
     "an allowed id beside another machine's name"),
    ("docs/frontend.md", f"The input `{GPU_MACHINE}:proxy:23001` is the one {GPU_MACHINE} kept.", False,
     "an allowed id beside the machine's name in prose"),
    # The name in any case and inside a word is the same name: a constant, a variable, a hostname with a suffix, Russian.
    ("rust/crates/rules/src/scope_ceiling.rs", f"const {GPU_MACHINE.upper()}_TOTAL: u64 = 96;", False,
     "the GPU machine's name in capitals, a constant's name"),
    ("rust/crates/scout/src/models/space.rs", f"let {GPU_MACHINE}_cache = Cache::new();", False,
     "that name before an underscore, inside a variable's name"),
    ("CHANGELOG.md", f"- На {GPU_MACHINE_RU}е кэш выключен.", False, "the GPU machine's name in Russian, declined"),
    # Where a line ends (issue #657): grep cuts a file at "\n" alone, so a form feed or a carriage return stays in the line it
    # prints, and LEAK_ALLOW, anchored to the line's end, no longer matches it. The guard cut the file with str.splitlines(),
    # which cuts at those too, and read it with universal newlines: it passed the line the sync stops.
    ("THIRD-PARTY-NOTICES.md", f"Copyright (c) 2020 An Author <an.one{GMAIL}>\x0c", False,
     "the copyright line with a form feed at its end"),
    ("THIRD-PARTY-NOTICES.md", f"Copyright (c) 2020 An Author <an.one{GMAIL}>\r", False,
     "the copyright line ended by \\r\\n"),
    # A private key (issue #657): a ready key of a TLS test lay in the copy's files from 2026-11-15 until !1101, and both
    # readers passed it. Its first line stops the sync, in any of PEM's kinds; a certificate and a public key go out.
    ("rust/crates/net/src/tls.rs", f'const LOCALHOST_KEY: &str = "{KEY_BEGIN}\\nMIIEv…";', False, "a private key in a test"),
    ("tests/fixtures/server.key", RSA_KEY_BEGIN, False, "a private key of the RSA kind"),
    ("tests/fixtures/server.pem", "-----BEGIN " + "CERTIFICATE-----", True, "a certificate"),
    ("tests/fixtures/server.pub", "-----BEGIN " + "PUBLIC KEY-----", True, "a public key"),
    ("docs/setup.md", f"The token is glpat-{WORD[:20]}.", False, "a token"),
    # Negative pins: an allowed word does not carry a line that also breaks another rule.
    ("docs/mixed.md", f"swe-{MACHINE} runs at {NET}.", False, "the allowed word beside a real address"),
    ("docs/mixed.md", f"The input {GPU_MACHINE}:proxy:23001 listens at {NET}.", False, "the allowed id beside a real address"),
]


class Agreement:
    """The same line, asked of the sync's greps and of the guard's `re`."""

    def __init__(self):
        self.rules = MirrorRules(SYNC.read_text(encoding="utf-8"))
        self.words = self.rules.words

    def cases(self):
        """CASES, and the lines of the private list (issue #658): each line it must stop, in a document and in the sync script
        itself, which both readers scan with the private rules alone; each line it must pass. None of them where the list is
        not: the public copy has no such file."""
        stops = [("docs/notes.md", line, False, "a line the private list must stop") for line in self.words.stops]
        stops += [("scripts/sync-public.sh", line, False, "that line in the sync script, read by the private rules")
                  for line in self.words.stops[:1]]
        passes = [("docs/notes.md", line, True, "a line like a private word that is not one") for line in self.words.passes]
        return CASES + stops + passes

    @staticmethod
    def scanned(rel: str, line: str):
        """The sync asked about a file holding this one line: the script's own `--scan`, in a folder of its own."""
        with tempfile.TemporaryDirectory(prefix="caravan-mirror-scan-") as tmp:
            path = Path(tmp) / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes((line + "\n").encode("utf-8"))
            return subprocess.run(["bash", str(ROOT / "scripts" / "sync-public.sh"), "--scan", tmp], capture_output=True, text=True)

    def problems(self):
        """Where the two readers answer apart, and where both answer wrong."""
        bad = self.refusal() + self.keys()
        if self.words.rule and not self.words.stops:
            bad.append(f"{self.rules.private_list} holds rules and no line they must stop: nothing asks the readers of them")
        for rel, line, carried, why in self.cases():
            guard = bool(self.rules.found(rel, line + "\n"))
            sync = self.scanned(rel, line).returncode != 0
            if guard != sync:
                bad.append(f"{rel}: «{why}» — the guard {'stops' if guard else 'passes'} it, the sync "
                           f"{'stops' if sync else 'passes'} it: {line}")
            if guard != (not carried):
                bad.append(f"{rel}: «{why}» must {'pass' if carried else 'stop'}, and both readers "
                           f"{'stop' if guard else 'pass'} it: {line}")
        return bad

    def keys(self):
        """What is wrong with the list of key kinds, and with who asks it: every kind has its made-up key here, no word like a key is one, and the
        sync asks before it scans, for a scan prints the line it stops."""
        said = [(kind, Keys.kind(f'"token": "{key}",')) for kind, key in KEYS]
        bad = [f"a made-up key of the kind «{kind}» is taken for {found or 'no key'}" for kind, found in said if found != kind]
        bad += [f"no made-up key here is of the kind «{kind}»: nothing asks the list of it" for kind in Keys.KINDS.keys() - {kind for kind, _ in KEYS}]
        bad += [f"«{word}» is taken for a key: {Keys.kind(word)}" for word in NO_KEYS if Keys.kind(word)]
        line = f"The board is at {NET}, the token is glpat-{WORD[:20]}."
        scan = self.scanned("docs/setup.md", line)
        bad += [f"{who} prints a part of the key it stops" for who, text in (("the guard", self.rules.shown(line)), ("the sync", scan.stdout + scan.stderr))
                if WORD[:4] in text]
        steps = [step for step in SYNC.read_text(encoding="utf-8").splitlines() if step.startswith(('keys "$PUB"', 'scan "$PUB"'))]
        return bad if steps and steps[0].startswith("keys") else [*bad, "a release scans the copy before it asks for keys: a scan prints the whole line"]

    @staticmethod
    def refusal():
        """Whether a sync of a tree with no private list refuses, before it reads the public copy, and says why (issue #658).
        Asked of a tree of nothing but a `.git` folder: the sync stops there, before any step that writes or fetches."""
        with tempfile.TemporaryDirectory(prefix="caravan-mirror-private-") as tmp:
            tree = Path(tmp) / "tree"
            (tree / ".git").mkdir(parents=True)
            env = {**os.environ, "CARAVAN_PRIVATE": str(tree), "CARAVAN_PUBLIC": str(Path(tmp) / "no-copy")}
            said = subprocess.run(["bash", str(SYNC), "--dry-run"], capture_output=True, text=True, env=env)
        words = MirrorRules(SYNC.read_text(encoding="utf-8")).private_list
        # Its refusal names the list: another refusal further on, or a tool's complaint about the missing file, is not it.
        if said.returncode == 0 or not any(line.startswith("ОТКАЗ:") and words in line for line in said.stderr.splitlines()):
            return [f"a sync of a tree with no {words} must refuse and name it; it said (exit {said.returncode}): "
                    f"{(said.stdout + said.stderr).strip()[-300:]}"]
        return []


def main():
    agreement = Agreement()
    bad = agreement.problems()
    if bad:
        print("public leaks agree: FAILED", file=sys.stderr)
        for line in bad:
            print(f"  - {line}", file=sys.stderr)
        print("  one rule, two readers: scripts/sync-public.sh LEAK_RE / LEAK_ALLOW / FLEET_RE / FLEET_ALLOW and the rules of "
              f"its private list {agreement.rules.private_list}, read by its greps and by scripts/check_public_leaks.py",
              file=sys.stderr)
        return 1
    unchecked = f"; private words: SKIPPED — {agreement.words.absent}" if agreement.words.absent else ""
    print(f"public leaks agree OK: {len(agreement.cases())} lines, the sync's greps and the guard answer each of them alike; "
          f"a sync with no private list refuses{unchecked}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
