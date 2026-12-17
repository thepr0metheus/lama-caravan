#!/usr/bin/env python3
"""Guard: the CI jobs that need tools run in images of their own with the tools already in, and every such image is the one its file
in the repository makes (issue #532).

A job that put its tools in itself downloaded them on every run and failed on servers it does not control: from 2026-11-05 to
2026-12-06, 21 jobs in 18 pipelines failed so — on static.rust-lang.org 10 times, on deb.debian.org 8, on nodejs.org 3. Now the image
of the job `<job>` is ci/<job>.Dockerfile, built on the runner's machine as `localhost/caravan-ci/<job>:<tag>` and taken from that
machine's disk: the runner pulls no image it already has (its pull_policy is if-not-present), and `localhost/` names no registry
another image of that name could come from. The tag is the first 12 hex digits of the file's sha256, so a changed file is a new tag,
and the person who builds the image checks the file with `sha256sum` before building it.

Fails on:
- no image file in ci/: every job downloads its tools again, and this guard holds nothing;
- an image file whose job .gitlab-ci.yml does not have: the image is built for nothing, and the job it was for runs without it;
- the job of an image file running in another image, or naming none: its tools come from the network again, or are not there;
- a job in an own image that is not its file's at the file's tag: the runner takes an image made of another file — the file before
  a change, or none at all — and the message says the command that builds the right one;
- an image named in a form this guard does not read — a flow mapping, an alias, a !reference: its tag would go unchecked;
- an image file whose base (FROM) is not pinned by @sha256: a tag on Docker Hub moves, and one file builds two images;
- an image on the rust base that does not put in a component or a target rust/rust-toolchain.toml asks for: rustup fetches it in
  every job whose cargo runs under that file, or the job does not find it;
- a step of any job, the default's too — before_script, script, after_script, hooks: pre_get_sources_script, as a list or on its
  key's own line — that puts a tool in from the network: apt-get, rustup's add, install and update, pip, npm, cargo install, or a
  download from the servers whose downloads failed. A shell comment is not a step.
Negative self-test: scripts/test_guards_fail.py.

Run: python3 scripts/check_ci_image.py
"""
import hashlib
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _ci_file import CiFile  # noqa: E402


class ImageFile:
    """One image of the CI: ci/<job>.Dockerfile, the image the job of that name runs in, named by its content."""

    FOLDER = "ci"
    SUFFIX = ".Dockerfile"
    #: The runner's machine: Docker fetches no image named so from Docker Hub, and finds it on the disk or nowhere.
    PREFIX = "localhost/caravan-ci/"
    #: How many hex digits of the file's sha256 the tag takes: `sha256sum ci/<job>.Dockerfile | cut -c1-12`.
    TAG_LENGTH = 12
    FROM = re.compile(r"^[ \t]*FROM[ \t]+(.+)$", re.I | re.M)
    PINNED = re.compile(r"@sha256:[0-9a-f]{64}$")
    #: What rustup puts in: `rustup component add …`, `rustup target add …`, up to the end of the shell command.
    RUSTUP_ADD = re.compile(r"\brustup\s+(component|target)\s+add\s+([^\n|&;)\\]*)")

    def __init__(self, root, rel):
        self.rel = rel
        self.job = Path(rel).name.removesuffix(self.SUFFIX)
        data = (Path(root) / rel).read_bytes()
        self.tag = hashlib.sha256(data).hexdigest()[:self.TAG_LENGTH]
        self.text = data.decode("utf-8")
        #: The file without its comments: what Docker builds.
        self.instructions = "\n".join(line for line in self.text.splitlines() if not line.lstrip().startswith("#"))

    @classmethod
    def all_in(cls, root):
        """Every image file of the tree at `root`, by name."""
        return [cls(root, f"{cls.FOLDER}/{path.name}") for path in sorted((Path(root) / cls.FOLDER).glob(f"*{cls.SUFFIX}"))]

    @property
    def image(self):
        return f"{self.PREFIX}{self.job}:{self.tag}"

    def build(self):
        """The command that builds the image on the runner's machine: from the file alone, with no context."""
        return f"docker build --tag {self.image} - < {self.rel}"

    def bases(self):
        """The image every FROM names, its flags (`--platform=…`) left out."""
        out = []
        for said in self.FROM.findall(self.instructions):
            words = [word for word in said.split() if not word.startswith("--")]
            out.append(words[0] if words else "")
        return out

    def on_rust(self):
        """Whether a base is the rust image, whose rustup reads rust/rust-toolchain.toml where cargo runs under it."""
        return any(base.split("@")[0].rsplit(":", 1)[0].rsplit("/", 1)[-1] == "rust" for base in self.bases())

    def adds(self, kind):
        """The names `rustup <kind> add` puts in, over every RUN of the file; its flags and their values left out."""
        return {word for said, words in self.RUSTUP_ADD.findall(self.instructions) if said == kind
                for word in words.split() if not word.startswith("-")}

    def problems(self):
        return [f"{self.rel}: FROM {base} без @sha256:… — тег на Docker Hub сдвигается: тот же файл соберёт другой образ, а машина "
                "раннера скачает основу заново" for base in self.bases() if not self.PINNED.search(base)]


class Toolchain:
    """rust/rust-toolchain.toml: the components and targets rustup puts in, from the network, wherever cargo runs under this file
    and finds one missing."""

    PATH = "rust/rust-toolchain.toml"
    KINDS = {"component": "компонент", "target": "цель"}

    def __init__(self, root):
        path = Path(root) / self.PATH
        # A tree with no such file asks for nothing: cargo takes the image's own toolchain as it is.
        said = tomllib.loads(path.read_text(encoding="utf-8")).get("toolchain", {}) if path.is_file() else {}
        #: kind → the names the file asks for.
        self.asked = {"component": list(said.get("components", [])), "target": list(said.get("targets", []))}


class ToolInstall:
    """A step that puts a tool in from the network: the work a job's own image does once, when it is built."""

    SAID = (
        re.compile(r"\bapt(?:-get)?\b[^\n]*?\b(?:install|update|upgrade)\b"),
        re.compile(r"\brustup\b[^\n]*?\b(?:add|install|update)\b"),
        re.compile(r"\bpip3?\b[^\n]*?\binstall\b"),
        re.compile(r"\bnpm\s+(?:install|ci|i|add)\b"),
        re.compile(r"\bcargo\s+install\b"),
        # The servers whose downloads failed the jobs, and rustup's installer.
        re.compile(r"\b(?:nodejs\.org|static\.rust-lang\.org|sh\.rustup\.rs|deb\.debian\.org)\b"),
    )

    @classmethod
    def line(cls, step):
        """The line of `step` that puts a tool in, a shell comment left out; None when no line does."""
        return next((line for line in step.splitlines()
                     if not line.lstrip().startswith("#") and any(said.search(line) for said in cls.SAID)), None)


class CiImageGuard:
    """Every item of the module's docstring."""

    #: Where a job's commands are: a list of steps, or one written on its key's own line (`script: make`, a flow list).
    STEPS = (("before_script",), ("script",), ("after_script",), ("hooks", "pre_get_sources_script"))
    #: How `image:` begins in a form this guard does not read: a flow mapping, an alias, a !reference.
    UNREAD = ("{", "*", "!")

    def __init__(self, root=ROOT):
        self.ci = CiFile(root)
        self.files = ImageFile.all_in(root)
        self.toolchain = Toolchain(root)

    def own_image(self, name):
        """The image the block `name` names itself, as written; None when it names none."""
        outline = self.ci.outline(name)
        image = outline.scalars.get(("image",), outline.scalars.get(("image", "name")))
        return image.strip("\"'") if image else None

    def image_of(self, name):
        """The image the job `name` runs in: its own, that of the job it extends, or the default's; None when none of them names one."""
        seen = set()
        while name in self.ci.jobs and name not in seen:
            seen.add(name)
            image = self.own_image(name)
            if image is not None:
                return image
            name = self.ci.jobs[name].extends
        return self.own_image("default") if "default" in self.ci.jobs else None

    def problems(self):
        out = [] if self.files else [f"{ImageFile.FOLDER}/: нет ни одного файла образа (*{ImageFile.SUFFIX}) — задания снова ставят "
                                     "инструменты из сети в каждом запуске, и гварду нечего держать"]
        for file in self.files:
            out += file.problems() + self.job_problems(file) + self.toolchain_problems(file)
        files = {file.job: file for file in self.files}
        for name in self.ci.jobs:
            image = self.own_image(name)
            if image is not None and image.startswith(self.UNREAD):
                out.append(f"{CiFile.PATH}: задание {name}: image записан в виде, который гвард не читает («{image[:80]}»: словарь в "
                           "строку, ссылка на якорь, !reference) — тег такого образа никто не сверит; запишите имя образа строкой")
            elif image is not None and image.startswith(ImageFile.PREFIX):
                out += self.tag_problems(name, image, files)
            out += self.step_problems(name)
        return out

    def job_problems(self, file):
        """The job an image file is named by: there, and running in that image."""
        if file.job not in self.ci.jobs:
            return [f"{file.rel}: задания {file.job} в {CiFile.PATH} нет — файл образа называют по заданию, которое в нём идёт, и этот "
                    "образ соберут ни для кого"]
        image = self.image_of(file.job)
        if image is None:
            return [f"{CiFile.PATH}: задание {file.job} не называет образа, а для него есть {file.rel} — задание пойдёт в образе, "
                    f"который раннер берёт по умолчанию; поставьте image: {file.image}"]
        if image.startswith(self.UNREAD):
            # Named where it is written: the problems of every block's own image.
            return []
        if not image.startswith(f"{ImageFile.PREFIX}{file.job}:"):
            return [f"{CiFile.PATH}: задание {file.job} идёт в образе {image}, а его образ — {file.image} из {file.rel}: без своего "
                    "образа задание снова ставит инструменты из сети или не находит их"]
        return []

    def toolchain_problems(self, file):
        """An image on the rust base puts in every component and target the toolchain file asks for."""
        if not file.on_rust():
            return []
        return [f"{file.rel}: {Toolchain.PATH} просит {Toolchain.KINDS[kind]} {name}, а в образе нет rustup {kind} add {name} — "
                f"rustup скачает {name} в каждом задании, где cargo идёт под этим файлом, или задание не найдёт {name}"
                for kind, names in self.toolchain.asked.items() for name in names if name not in file.adds(kind)]

    @staticmethod
    def tag_problems(name, image, files):
        """An own image a block names: a file of the tree makes it, at the tag the block says."""
        job, _, tag = image.removeprefix(ImageFile.PREFIX).partition(":")
        file = files.get(job)
        if file is None:
            return [f"{CiFile.PATH}: задание {name} идёт в образе {image}, а файла {ImageFile.FOLDER}/{job}{ImageFile.SUFFIX} нет — "
                    "образ не из репозитория: собрать его заново нельзя, и что в нём, нигде не сказано"]
        if tag != file.tag:
            return [f"{CiFile.PATH}: задание {name} идёт в образе {image}, а {file.rel} сейчас даёт тег {file.tag}: образ с другим "
                    f"тегом собран из другого файла. Соберите образ на машине раннера: {file.build()} — и поставьте тег {file.tag} "
                    f"в {CiFile.PATH}"]
        return []

    def step_problems(self, name):
        outline = self.ci.outline(name)
        out = []
        for key in self.STEPS:
            steps = outline.items.get(key, []) + ([outline.scalars[key]] if key in outline.scalars else [])
            for step in steps:
                line = ToolInstall.line(step)
                if line is not None:
                    out.append(f"{CiFile.PATH}: задание {name}, {'.'.join(key)}: «{line[:80]}» ставит инструмент из сети — загрузка в "
                               "задании роняет пайплайн без вины кода (с 2026-11-05 по 2026-12-06 так упало 21 задание в 18 "
                               f"пайплайнах); положите инструмент в файл образа в {ImageFile.FOLDER}/")
        return out


def main():
    guard = CiImageGuard()
    problems = guard.problems()
    if problems:
        print("ci image: FAILED", file=sys.stderr)
        for problem in problems:
            print(f"  - {problem}", file=sys.stderr)
        return 1
    images = ", ".join(f"{file.job} в {file.image}" for file in guard.files)
    print(f"ci image OK: {images}; тег — начало sha256 файла образа, основы закреплены по sha256, образ на rust ставит всё, что "
          f"просит {Toolchain.PATH}, задания ничего не ставят из сети; сборка: docker build --tag <образ> - < "
          f"{ImageFile.FOLDER}/<задание>{ImageFile.SUFFIX}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
