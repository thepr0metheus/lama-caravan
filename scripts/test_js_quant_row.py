#!/usr/bin/env python3
"""The files of a model as the «Quant» step of a machine's page lists them, by value (issue #749; issues #263 and #268 made the row).

quant-row.js reads the model's repositories (through the controller's /api/hf/files) and puts what they offer beside what the library holds;
quant-file.js reads a file's name. One file is one entry. Until #749 the row compared the names of the quants, and the machine's name is its
folder's («Q4_K_XL») while the hub's is written in the file («UD-Q4_K_XL»): one file stood twice, and files of one quant were added up into one.

Pinned here, each claim with what must not happen:
  * one file is one entry wherever it lies: its name without the ending and without «-00001-of-00003», in any case of letters; the folder's name
    is what it is called by; two repositories that offer it are one entry, the first one's; the parts are one file, their sizes summed;
  * two files are two entries, whatever quant they are called: of one repository, of the library and of the hub;
  * a file of the library whose first part is missing is still there, as a file of parts missing — the list of models drops it;
  * a file the library lacks while the machine starts from a copy of its own is a file of the machine: a saved build runs it, or Hugging Face says that
    the name in the machine's cache is a file of this model — a projector's name there is no quant;
  * a file is found by its own name wherever it lies now: by the repository's key once it is in the library, by its path once it is deleted there; of two
    authors' files of one name, the one that is asked for;
  * what tells two files of one quant apart: the words of their names between the common start and the common end;
  * where a file that is not whole is fetched from: its own repository, by the quant's name as the hub spells it;
  * the order is the one table's of bits, the worst first; a name it does not weigh stands by its nominal bits, one nobody reads goes last,
    equals keep their order; companions, files with no quant and the n-gram table (#272) are no entries;
  * a size nobody knows is null, never a zero; the size of a file of the hub is counted as the library counts its own;
  * a repository is asked once, a refusal is said and not hammered, each answer redraws; nothing is downloaded from here (#268).

Run: python3 scripts/test_js_quant_row.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import emit  # noqa: E402
from _node import find_node, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
PROBE = r"""
import "./_js_globals.mjs";
const { QuantFile } = await import("../static/js/quant-file.js");
const { QuantRow } = await import("../static/js/quant-row.js");
const flush = () => new Promise((done) => setImmediate(done));
const GB = 1073741824;
/** A card of the library's file as the builder makes it (machine-build.js `quants`): called by its folder. */
const card = (path, over = {}) => ({ kind: "quant", key: path, name: path.split("/")[2] || path.split("/").pop(), sizeGb: 4, ok: true, lack: null, ...over });
/** A file of the hub as /api/hf/files says it: the quant is read from the file's name. */
const file = (path, quant, size = GB, over = {}) => ({ kind: "model", path, name: path.split("/").pop(), quant, size, ...over });
const row = (cards, hf) => QuantRow.merge(cards, hf);
const names = (entries) => entries.map((one) => [one.name, one.here]);
const out = {};

out.file = Object.fromEntries(["M/acme/Q4_K_XL/M-UD-Q4_K_XL-00001-of-00003.gguf", "sub/m-ud-q4_k_xl.GGUF", "M/acme/AWQ", "M/acme/8.0bpw", "M/acme/NVFP4/m-NVFP4.basalt", ""]
  .map((path) => { const one = new QuantFile(path); return [path, [one.name, one.title, one.key, one.format, one.part, one.parts]]; }));

// ── one file, one entry ──
const LIB = "Zeta-GGUF/acme/Q4_K_M/Zeta-Q4_K_M.gguf";
out.mixed = row([card("Zeta-GGUF/acme/Q8_0/Zeta-Q8_0.gguf"), card(LIB)], { "acme/Zeta-GGUF": [
  file("Zeta-IQ2_XS.gguf", "IQ2_XS"), file("Zeta-Q6_K.gguf", "Q6_K", 2 * GB), file("zeta-q4_k_m.gguf", "Q4_K_M"),
  file("mmproj-Q8_0.gguf", "Q8_0", GB, { kind: "mmproj" }), file("Zeta.gguf", ""), file("Zeta-Engram-IQ4_NL.gguf", "IQ4_NL", GB, { kind: "engram" })] })
  .map((one) => [one.name, one.here, one.avg]);
const FOLDER = "Zeta-GGUF/acme/Q4_K_XL/Zeta-UD-Q4_K_XL.gguf";
out.folder = row([card(FOLDER)], { "acme/Zeta-GGUF": [file("Zeta-UD-Q4_K_XL.gguf", "UD-Q4_K_XL")] }).map((one) => [one.name, one.here, one.repo, one.pick]);
const PARTED = "Zeta-GGUF/acme/Q6_K/Zeta-Q6_K-00001-of-00002.gguf";
out.partsHere = names(row([card(PARTED)], { "acme/Zeta-GGUF": [file("Q6_K/Zeta-Q6_K-00001-of-00002.gguf", "Q6_K"), file("Q6_K/Zeta-Q6_K-00002-of-00002.gguf", "Q6_K")] }));
out.partsAbsent = row([], { "acme/Zeta-GGUF": [file("Zeta-Q6_K-00002-of-00002.gguf", "Q6_K", GB / 2), file("Zeta-Q6_K-00001-of-00002.gguf", "Q6_K")] })
  .map((one) => [one.name, one.sizeGb, one.file.title, one.repo, one.pick]);
// One file kept in two folders of a repository is not twice the file.
out.keptTwice = row([], { "acme/Zeta-GGUF": [file("Zeta-Q6_K.gguf", "Q6_K"), file("old/Zeta-Q6_K.gguf", "Q6_K")] }).map((one) => [one.name, one.sizeGb]);
out.twoRepos = row([], { "acme/Zeta-GGUF": [file("Zeta-Q6_K.gguf", "Q6_K", 2 * GB)], "beta/Zeta-GGUF": [file("Zeta-Q6_K.gguf", "Q6_K", 3 * GB), file("Zeta-IQ2_XS.gguf", "IQ2_XS")] })
  .map((one) => [one.name, one.repo, one.sizeGb]);
out.twoReposHere = names(row([card(LIB)], { "acme/Zeta-GGUF": [file("Zeta-Q4_K_M.gguf", "Q4_K_M")], "beta/Zeta-GGUF": [file("Zeta-Q4_K_M.gguf", "Q4_K_M")] }));
// A model that is a folder has no file: it is called by its quant's folder, and a file of the hub is another thing.
out.folderModel = row([card("Zeta/acme/AWQ")], { "acme/Zeta": [file("Zeta-Q4_K_M.gguf", "Q4_K_M")] }).map((one) => [one.name, one.here, one.file.title, one.file.format]);

// ── the same file, wherever it lies by now ──
const DOTTED = "Zeta-GGUF/acme/Q4/zeta-2.5.Q4.gguf", SECOND = "Zeta-GGUF/beta/Q4_K_M/Zeta-Q4_K_M.gguf", TOLD = { "acme/Zeta-GGUF": [file("Zeta-UD-Q4_K_XL.gguf", "UD-Q4_K_XL"), file("Zeta-Q8_0.gguf", "Q8_0"), file("zeta-2.5.Q4.gguf", "Q4")] };
const found = (entries, key) => QuantRow.find(entries, key)?.key ?? null;
out.found = {
  came: found(row([card(FOLDER)], {}), "hf:acme/Zeta-GGUF:zeta-ud-q4_k_xl"), cameInParts: found(row([card(PARTED)], {}), "hf:acme/Zeta-GGUF:zeta-q6_k"), cameDotted: found(row([card(DOTTED)], {}), "hf:acme/Zeta-GGUF:zeta-2.5.q4"),
  neither: found(row([card(LIB), card(SECOND)], {}), "hf:gamma/Zeta-GGUF:zeta-q4_k_m"),
  twoAuthors: found(row([card(LIB), card(SECOND)], {}), "hf:beta/Zeta-GGUF:zeta-q4_k_m"),
  fromAnother: found(row([card(SECOND)], {}), "hf:acme/Zeta-GGUF:zeta-q4_k_m"), went: found(row([], TOLD), FOLDER), wentDotted: found(row([], TOLD), DOTTED),
  itself: [LIB, SECOND].map((path) => found(row([card(LIB), card(SECOND)], {}), path)), still: found(row([], TOLD), "hf:acme/Zeta-GGUF:zeta-q8_0"),
  none: ["", null, "hf:acme/Zeta-GGUF:zeta-q2_k", "Zeta-GGUF/acme/Q2_K/Zeta-Q2_K.gguf"].map((key) => found(row([card(LIB)], TOLD), key)),
};

// ── two files, two entries ──
out.sameQuant = row([card("Zeta-GGUF/acme/F16/Zeta-tts-F16.gguf")], { "acme/Zeta-GGUF": [file("Zeta-F16.gguf", "F16", 8 * GB), file("Zeta-tts-F16.gguf", "F16"), file("Zeta-asr-F16.gguf", "F16", 2 * GB)] })
  .map((one) => [one.name, one.here, one.twin, one.sizeGb]);
out.quantless = row([], { "acme/Zeta-GGUF": [file("Zeta-F16/Zeta.gguf", "")] });

// ── a file whose first part is missing ──
const rows = [{ kind: "model", path: "Zeta-GGUF/acme/Q6_K/Zeta-Q6_K-00002-of-00003.gguf", format: "gguf", sizeGb: 9 }, { kind: "model", path: "Zeta-GGUF/acme/Q6_K/Zeta-Q6_K-00003-of-00003.gguf", format: "gguf", sizeGb: 9 },
  { kind: "model", path: "Zeta-GGUF/acme/Q8_0/Zeta-Q8_0-00001-of-00002.gguf", format: "gguf", sizeGb: 9 }, { kind: "model", path: "Zeta-GGUF/acme/Q8_0/Zeta-Q8_0-00002-of-00002.gguf", format: "gguf", sizeGb: 9 },
  { kind: "model", path: "Other-GGUF/acme/Q6_K/Other-Q6_K-00002-of-00002.gguf", format: "gguf", sizeGb: 9 }, { kind: "mmproj", path: "Zeta-GGUF/acme/Q6_K/mmproj-00002-of-00002.gguf" }, null];
out.headless = QuantRow.headless(rows, "Zeta-GGUF").map((one) => [one.file, one.format, one.gb, one.lack]);
out.headlessNone = [QuantRow.headless(null, "Zeta-GGUF"), QuantRow.headless(rows, "")];

// ── a file the library lacks, while the machine starts from a copy of its own ──
{
  const at = (quant, name = `Zeta-${quant}.gguf`, model = "Zeta-GGUF") => `${model}/acme/${quant}/${name}`;
  // One of its saved builds runs such a copy, one a file of the library.
  const line = { name: "Zeta-GGUF", files: [LIB], builds: [{ file: LIB }], sources: [], launches: [{ cellId: "c1", runs: at("Q3_K_L") }, { cellId: "c2", runs: LIB }] };
  const cells = new Map([["c1", { lack: { state: "cached" } }], ["c2", { lack: null }]]);
  const copies = [at("Q8_0"), at("Q8_0", "mmproj-Q8_0.gguf"), LIB, at("Q6_K", "Zeta-Q6_K-00001-of-00002.gguf"), at("Q6_K", "Zeta-Q6_K-00002-of-00002.gguf"), at("Q2_K", "Zeta-imatrix.gguf"), at("Q8_0", "Zeta-Q8_0.gguf", "Other-GGUF")];
  const hub = [file("Zeta-Q8_0.gguf", "Q8_0", 8 * GB), file("mmproj-Q8_0.gguf", "Q8_0", GB, { kind: "mmproj" }), file("Zeta-Q4_K_M.gguf", "Q4_K_M"), file("Zeta-Q6_K-00001-of-00002.gguf", "Q6_K", 3 * GB), file("Zeta-Q6_K-00002-of-00002.gguf", "Q6_K", 3 * GB)];
  const said = async (files, over = {}, drawn = {}) => {
    const row = new QuantRow({ ask: async () => { if (!files) throw new Error("no answer"); return { ok: true, files }; } });
    row.ensure(["acme/Zeta-GGUF"]);
    await flush();
    const builds = row.copied({ ...line, ...over }, { cells, copies, ...drawn }, (server) => server.runs);
    if (!out.formats) out.formats = builds.map((build) => ["gguf", "safetensors"].map((format) =>
      QuantRow.card(build, { ownLine: true, weightFormats: [format] }, false).ok));
    return builds.map((one) => [one.file, one.gb, one.lack.state]);
  };
  out.copied = { answered: await said(hub), refused: await said(null), noBuilds: await said(hub, { launches: [] }), noCopies: await said(hub, { launches: [] }, { copies: [] }), untold: await said(hub, { launches: [] }, { copies: undefined }),
                 noModel: new QuantRow().copied(null, { cells: new Map(), copies }, () => "") };
}

// ── what tells two files apart ──
out.apart = [["Zeta-26B-A4B-it-NVFP4", "Zeta-31B-it-NVFP4"], ["Zeta-Preview-Q4_K_M", "Zeta-Preview-AD-Q4_K_M"], ["zeta-B8", "Zeta-DVQ-B8"], ["Zeta-Q4", "Zeta-Q4"], ["Zeta-a-Q4", "Zeta-b-Q4", "Zeta-c-d-Q4"], ["Zeta-Q4"]]
  .map((titles) => QuantFile.apart(titles));
out.sameFolder = row([card(LIB), card("Zeta-GGUF/beta/Q4_K_M/Zeta-UD-Q4_K_M.gguf")], {}).map((one) => [one.name, one.twin]);
out.prefixed = row([card("Zeta-GGUF/acme/Q4_K_M/Zeta-26B-A4B-UD-Q4_K_M.gguf")],
  { "acme/Zeta-GGUF": [file("Zeta-31B-UD-Q4_K_M.gguf", "UD-Q4_K_M")] }).map((one) => [one.name, one.twin]);
out.twins = row([card("Zeta-GGUF/acme/NVFP4/Zeta-26B-A4B-NVFP4.basalt"), card("Zeta-GGUF/acme/NVFP4/Zeta-31B-NVFP4.basalt"), card(LIB)], {}).map((one) => [one.name, one.twin]);
// Two authors' files of one name are told apart by the authors: nothing else differs.
out.twinAuthors = row([card(LIB), card("Zeta-GGUF/beta/Q4_K_M/Zeta-Q4_K_M.gguf")], {}).map((one) => [one.name, one.twin]);

// ── where a file is fetched from ──
out.fetch = {
  paired: row([card(FOLDER, { ok: false, lack: { state: "parts", found: 1, parts: 2 } })], { "beta/Zeta-GGUF": [file("Zeta-UD-Q4_K_XL.gguf", "XQ4")], "acme/Zeta-GGUF": [file("Zeta-UD-Q4_K_XL.gguf", "UD-Q4_K_XL")] }).map((one) => [one.repo, one.pick]),
  unanswered: row([card(FOLDER)], {}).map((one) => [one.repo, one.pick]),
  rootFile: row([card("Zeta-Q4_K_M.gguf", { name: "Zeta-Q4_K_M.gguf" })], {}).map((one) => [one.repo, one.pick]),
  unread: row([card("Zeta/acme/default/Zeta.gguf")], {}).map((one) => [one.repo, one.pick]),
};

// ── the order ──
const lib = (quant) => card(`Zeta-GGUF/acme/${quant}/Zeta-${quant}.gguf`), hub = (...quants) => ({ "acme/Zeta-GGUF": quants.map((quant) => file(`Zeta-${quant}.gguf`, quant)) });
out.unknownLast = row([lib("Q8_0"), lib("WEIRD")], hub("ZZZ", "Q4_K_M")).map((one) => [one.name, one.here, one.avg]);
out.among = row([lib("Q4_K_M")], hub("IQ2_XS", "UD-Q2_0")).map((one) => [one.name, one.avg, one.bits]);
out.equals = row([lib("IQ4_XS"), lib("Q3_K_XL")], hub("UD-IQ4_XS")).map((one) => one.name);
out.empty = [row([], {}), row(null, null)];

// ── a size ──
out.sizes = row([card(LIB, { sizeGb: 0 }), card("Zeta-GGUF/acme/Q8_0/Zeta-Q8_0.gguf", { sizeGb: 7.25 })],
  { "acme/Zeta-GGUF": [file("Zeta-Q5_K_M.gguf", "Q5_K_M", 0), file("Zeta-Q6_K-00001-of-00002.gguf", "Q6_K", GB), file("Zeta-Q6_K-00002-of-00002.gguf", "Q6_K", null), file("Zeta-BF16.gguf", "BF16", 1.256 * GB)] })
  .map((one) => [one.name, one.sizeGb]);

// ── the reading ──
{
  const answers = { "/api/hf/files?repo=acme%2FZeta": { ok: true, files: [file("Zeta-Q6_K.gguf", "Q6_K", 10)] } };
  const asked = [];
  let redraws = 0;
  const reading = new QuantRow({ ask: async (path) => { asked.push(path); if (path in answers) return answers[path]; throw new Error("no hub"); }, redraw: () => { redraws += 1; } });
  const states = [reading.stateOf([])];
  reading.ensure(["acme/Zeta"]);
  states.push(reading.stateOf(["acme/Zeta"]));
  await flush();
  states.push(reading.stateOf(["acme/Zeta"]));
  reading.ensure(["acme/Zeta", " ", null]);
  reading.ensure(["bad/repo"]);
  await flush();
  reading.ensure(["bad/repo"]);
  await flush();
  states.push(reading.stateOf(["acme/Zeta", "bad/repo"]));
  out.reading = { states, asked, redraws, files: reading.readFiles(["acme/Zeta", "bad/repo"]), none: reading.readFiles([]), page: ["download", "poll", "fetch"].map((name) => typeof reading[name]) };
}
""" + emit("out")


class Row:
    """What the row answered, by the claims of the head of this file."""

    def __init__(self, got):
        self.got = got

    def named(self):
        """A file by its name: the ending and the part's number are no part of it, and a model's folder has neither."""
        title = {path: (one[0], one[1], one[2]) for path, one in self.got["file"].items()}
        assert title == {
            "M/acme/Q4_K_XL/M-UD-Q4_K_XL-00001-of-00003.gguf": ("M-UD-Q4_K_XL-00001-of-00003.gguf", "M-UD-Q4_K_XL", "m-ud-q4_k_xl"), "sub/m-ud-q4_k_xl.GGUF": ("m-ud-q4_k_xl.GGUF", "m-ud-q4_k_xl", "m-ud-q4_k_xl"),
            "M/acme/AWQ": ("AWQ", "AWQ", "awq"), "M/acme/8.0bpw": ("8.0bpw", "8.0bpw", "8.0bpw"), "M/acme/NVFP4/m-NVFP4.basalt": ("m-NVFP4.basalt", "m-NVFP4", "m-nvfp4"), "": ("", "", "")}, title
        rest = {path: one[3:] for path, one in self.got["file"].items()}
        assert rest["M/acme/Q4_K_XL/M-UD-Q4_K_XL-00001-of-00003.gguf"] == ["gguf", 1, 3] and rest["sub/m-ud-q4_k_xl.GGUF"] == ["gguf", 1, 1] and rest["M/acme/AWQ"] == ["", 1, 1] and rest["M/acme/NVFP4/m-NVFP4.basalt"][0] == "basalt", rest

    def once(self):
        """One file, one entry — by the file's name, not by the quant's."""
        got = self.got
        assert got["mixed"] == [["IQ2_XS", False, 1.2], ["Q4_K_M", True, 4.5], ["Q6_K", False, 6], ["Q8_0", True, 8]], got["mixed"]
        assert got["folder"] == [["Q4_K_XL", True, "acme/Zeta-GGUF", "UD-Q4_K_XL"]], f"the folder and the file are named differently, the file is one: {got['folder']}"
        assert got["partsHere"] == [["Q6_K", True]], got["partsHere"]
        assert got["partsAbsent"] == [["Q6_K", 1.5, "Zeta-Q6_K", "acme/Zeta-GGUF", "Q6_K"]], got["partsAbsent"]
        assert got["keptTwice"] == [["Q6_K", 1]], got["keptTwice"]
        assert got["twoRepos"] == [["IQ2_XS", "beta/Zeta-GGUF", 1], ["Q6_K", "acme/Zeta-GGUF", 2]], got["twoRepos"]
        assert got["twoReposHere"] == [["Q4_K_M", True]], got["twoReposHere"]
        assert got["folderModel"] == [["Q4_K_M", False, "Zeta-Q4_K_M", "gguf"], ["AWQ", True, "AWQ", ""]], got["folderModel"]

    def found(self):
        lib = "Zeta-GGUF/{}/Zeta-Q4_K_M.gguf".format
        assert self.got["found"] == {"came": "Zeta-GGUF/acme/Q4_K_XL/Zeta-UD-Q4_K_XL.gguf", "cameInParts": "Zeta-GGUF/acme/Q6_K/Zeta-Q6_K-00001-of-00002.gguf", "cameDotted": "Zeta-GGUF/acme/Q4/zeta-2.5.Q4.gguf",
                                     "neither": None, "twoAuthors": lib("beta/Q4_K_M"), "fromAnother": lib("beta/Q4_K_M"), "went": "hf:acme/Zeta-GGUF:zeta-ud-q4_k_xl", "wentDotted": "hf:acme/Zeta-GGUF:zeta-2.5.q4",
                                     "itself": [lib("acme/Q4_K_M"), lib("beta/Q4_K_M")], "still": "hf:acme/Zeta-GGUF:zeta-q8_0", "none": [None] * 4}, self.got["found"]

    def apart(self):
        """Two files are two entries: their sizes are not added up, and none is lost."""
        got = self.got
        assert sorted(got["sameQuant"]) == [["F16", False, "", 8], ["F16", False, "asr", 2], ["F16", True, "tts", 4]], got["sameQuant"]
        assert got["quantless"] == [], "a file of the hub with no quant in its name was no card and is no bar"

    def headless(self):
        """The first part is missing: the file is there, with how many of its parts lie in the library, and no size."""
        assert self.got["headless"] == [["Zeta-GGUF/acme/Q6_K/Zeta-Q6_K-00002-of-00003.gguf", "gguf", None, {"state": "parts", "found": 2, "parts": 3}]], self.got["headless"]
        assert self.got["headlessNone"] == [[], []], self.got["headlessNone"]

    def copied(self):
        """A copy of the machine's own stands beside the library's files, once a file whatever its parts; what is not known to be a file of the model is not
        said to be one. Its size is the hub's, for the library has none."""
        run, copy, parted = "Zeta-GGUF/acme/Q3_K_L/Zeta-Q3_K_L.gguf", "Zeta-GGUF/acme/Q8_0/Zeta-Q8_0.gguf", "Zeta-GGUF/acme/Q6_K/Zeta-Q6_K-00001-of-00002.gguf"
        assert self.got["formats"] == [[True, False]] * 3, self.got["formats"]
        assert self.got["copied"] == {"answered": [[run, None, "cached"], [copy, 8, "cached"], [parted, 6, "cached"]], "refused": [[run, None, "cached"]],
                                      "noBuilds": [[copy, 8, "cached"], [parted, 6, "cached"]], "noCopies": [], "untold": [], "noModel": []}, self.got["copied"]

    def words(self):
        """What tells the files of one quant apart; a file whose name is the shared words alone has nothing over it."""
        assert self.got["apart"] == [["26B-A4B", "31B"], ["", "AD"], ["", "DVQ"], ["", ""], ["a", "b", "c-d"], [""]], self.got["apart"]
        assert self.got["sameFolder"] == [["Q4_K_M", ""], ["Q4_K_M", "UD"]], self.got["sameFolder"]
        assert self.got["prefixed"] == [["Q4_K_M", "26B-A4B"], ["UD-Q4_K_M", "31B"]], self.got["prefixed"]
        assert self.got["twins"] == [["NVFP4", "26B-A4B"], ["NVFP4", "31B"], ["Q4_K_M", ""]], self.got["twins"]
        assert self.got["twinAuthors"] == [["Q4_K_M", "acme"], ["Q4_K_M", "beta"]], self.got["twinAuthors"]

    def fetched(self):
        """Where the rest of a file, or a whole one anew, is fetched: the file's own repository, by the hub's word for the quant."""
        got = self.got["fetch"]
        assert got["paired"] == [["acme/Zeta-GGUF", "UD-Q4_K_XL"]] and got["unanswered"] == [["acme/Zeta-GGUF", "UD-Q4_K_XL"]], got
        assert got["rootFile"] == [["", "Q4_K_M"]] and got["unread"] == [["acme/Zeta", "default"]], got

    def order(self):
        got = self.got
        assert got["unknownLast"] == [["Q4_K_M", False, 4.5], ["Q8_0", True, 8], ["WEIRD", True, None], ["ZZZ", False, None]], got["unknownLast"]
        assert got["among"] == [["IQ2_XS", 1.2, 2], ["UD-Q2_0", None, 2], ["Q4_K_M", 4.5, 4]], got["among"]
        assert got["equals"] == ["IQ4_XS", "Q3_K_XL", "UD-IQ4_XS"], got["equals"]
        assert got["empty"] == [[], []], got["empty"]

    def sizes(self):
        """A size nobody knows is an absence: a file of parts one of which says none has no size either."""
        assert self.got["sizes"] == [["Q4_K_M", None], ["Q5_K_M", None], ["Q6_K", None], ["Q8_0", 7.25], ["BF16", 1.26]], self.got["sizes"]

    def reading(self):
        got = self.got["reading"]
        assert got["states"] == ["none", "asking", "read", "failed"], got["states"]
        assert got["asked"] == ["/api/hf/files?repo=acme%2FZeta", "/api/hf/files?repo=bad%2Frepo"], f"each repository is asked once, one that failed too: {got['asked']}"
        assert list(got["files"]) == ["acme/Zeta"] and got["none"] == {} and got["redraws"] == 2, got
        assert got["page"] == ["undefined"] * 3, f"nothing is downloaded from here: {got['page']}"


def answers():
    node = find_node()
    if node is None:
        return None
    path = ROOT / "scripts" / ".probe_quant_row.tmp.mjs"
    path.write_text(PROBE, encoding="utf-8")
    try:
        done = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", path), capture_output=True, text=True, cwd=ROOT, timeout=90,
                              env={**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "", "TZ": "UTC"})
    finally:
        path.unlink(missing_ok=True)
    if done.returncode:
        raise SystemExit(done.stdout[-2000:] + done.stderr[-4000:])
    return json.loads(done.stdout)


def main():
    got = answers()
    if got is None:
        print("quant row: SKIPPED — no node")
        return 0
    failed, row = [], Row(got)
    for check in (row.named, row.once, row.found, row.apart, row.headless, row.copied, row.words, row.fetched, row.order, row.sizes, row.reading):
        try:
            check()
            print(f"  ok   {check.__name__}")
        except (AssertionError, IndexError, KeyError) as error:
            failed.append(check.__name__)
            print(f"  FAIL {check.__name__}: {error!r}"[:1200])
    print(f"quant row: {'FAILED ' + ', '.join(failed) if failed else 'OK — one file is one entry, in the order of the one table of bits'}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
