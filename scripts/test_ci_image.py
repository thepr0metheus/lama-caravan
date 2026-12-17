#!/usr/bin/env python3
"""The CI jobs' own images, scripts/check_ci_image.py, on small trees of a CI file and image files (issue #532).

What is pinned is what the person who builds an image and the runner rely on: an image's tag is the start of its file's sha256, as
`sha256sum ci/<job>.Dockerfile | cut -c1-12` says it; the job named by a file runs in the image of that file at that tag, and any
other job may share it at the same tag; a changed file under the old tag is red and says the command that builds the new one; an own
image whose file is gone is red, and so is an image named in a form the guard does not read; a base taken by a tag alone is red; an
image on the rust base that lacks a component or a target rust/rust-toolchain.toml asks for is red; and a step that puts a tool in
from the network is red in any job and in any form a step is written in, while steps that only use the tools pass. The tags below
were computed with `shasum -a 256`, not with the guard.
"""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_ci_image import CiImageGuard, ImageFile  # noqa: E402

PINNED = "debian:bookworm-slim@sha256:" + "a" * 64
#: The image file of the job `build`, and the tag `shasum -a 256` gives it.
BUILD = f"FROM {PINNED}\nRUN echo tools\n"
BUILD_TAG = "34734a517bb4"
#: The same file with one step more: another image, under a tag of its own.
CHANGED = BUILD + "RUN echo more\n"
CHANGED_TAG = "c5e52fb8360f"
#: A base named by its tag alone.
UNPINNED = "FROM debian:bookworm-slim\nRUN echo tools\n"
UNPINNED_TAG = "eaaecb561931"
#: An image file of a job the CI file does not have.
LINT = "FROM debian:bookworm-slim@sha256:" + "b" * 64 + "\n"
#: An image on the rust base with what TOOLCHAIN asks for, and its tag.
RUST = ("FROM rust:1.99.1-slim-bookworm@sha256:" + "c" * 64 + "\n"
        "RUN rustup component add clippy rustfmt && rustup target add x86_64-unknown-linux-musl\n")
RUST_TAG = "a34345f997fc"
#: rust/rust-toolchain.toml as the repository writes it: what rustup fetches wherever cargo runs under it and finds it missing.
TOOLCHAIN = '[toolchain]\nchannel = "1.99.1"\nprofile = "minimal"\ncomponents = ["clippy", "rustfmt"]\n'

CI = """default:
  before_script:
    - echo start

build:
  image: localhost/caravan-ci/build:{tag}
  script:
    - make

report:
  image: python:3.12
  script:
    - python3 report.py
"""


class Tree:
    """A folder with a CI file and image files, as the guard reads the repository."""

    def __init__(self, root):
        self.root = Path(root)

    def write(self, rel, text):
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def problems(self):
        return CiImageGuard(self.root).problems()


class CiImageTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.tree = Tree(folder.name)
        self.tree.write("ci/build.Dockerfile", BUILD)
        self.tree.write(".gitlab-ci.yml", CI.format(tag=BUILD_TAG))
        # Every tree has the toolchain file, as the repository has: an image on another base is not held to it.
        self.tree.write("rust/rust-toolchain.toml", TOOLCHAIN)

    def with_ci(self, old, new):
        """The CI file of the setup with `old` written as `new`."""
        text = CI.format(tag=BUILD_TAG)
        self.assertIn(old, text)
        self.tree.write(".gitlab-ci.yml", text.replace(old, new, 1))

    def assert_one(self, where, *words):
        """One problem: it begins with `where`, the file the fix goes into, and names each of `words` — the thing to change, or
        what to change it to."""
        problems = self.tree.problems()
        self.assertEqual(len(problems), 1, problems)
        self.assertTrue(problems[0].startswith(f"{where}:"), problems[0])
        for word in words:
            self.assertIn(word, problems[0])

    # Breaks when: the tag is made another way than the check the person who builds the image runs, `sha256sum` of the file.
    def test_the_tag_is_the_start_of_the_files_sha256(self):
        self.assertEqual(ImageFile(self.tree.root, "ci/build.Dockerfile").tag, BUILD_TAG)
        self.assertEqual(ImageFile(self.tree.root, "ci/build.Dockerfile").image, f"localhost/caravan-ci/build:{BUILD_TAG}")

    # Breaks when: the guard is red on the tree it was written for, and so is read past.
    def test_a_job_in_the_image_its_file_makes_passes(self):
        self.assertEqual(self.tree.problems(), [])

    # Breaks when: a file changed under the old tag passes — the runner would take the image of the file before the change.
    def test_a_changed_file_under_the_old_tag_fails_and_says_how_to_build_the_new_one(self):
        self.tree.write("ci/build.Dockerfile", CHANGED)
        self.assert_one(".gitlab-ci.yml", f"docker build --tag localhost/caravan-ci/build:{CHANGED_TAG} - < ci/build.Dockerfile")

    # Breaks when: the job goes back to a public image and downloads its tools again, and the guard says nothing.
    def test_the_job_back_on_a_public_image_fails_and_names_its_own(self):
        self.with_ci(f"localhost/caravan-ci/build:{BUILD_TAG}", "debian:bookworm-slim")
        self.assert_one(".gitlab-ci.yml", "debian:bookworm-slim", f"localhost/caravan-ci/build:{BUILD_TAG}")

    # Breaks when: an image file stays after its job is renamed or gone, and is built for nothing.
    def test_an_image_file_with_no_job_of_its_name_fails(self):
        self.tree.write("ci/lint.Dockerfile", LINT)
        self.assert_one("ci/lint.Dockerfile", "lint")

    # Breaks when: a job runs in an own image nobody can build again, its file gone.
    def test_an_own_image_with_no_file_fails(self):
        self.with_ci("  image: python:3.12\n", "  image: localhost/caravan-ci/report:0123456789ab\n")
        self.assert_one(".gitlab-ci.yml", "ci/report.Dockerfile")

    # Breaks when: the guard holds an image to one job, and a second job that needs the same tools cannot take it.
    def test_another_job_may_run_in_an_own_image_at_its_tag(self):
        self.with_ci("  image: python:3.12\n", f"  image: localhost/caravan-ci/build:{BUILD_TAG}\n")
        self.assertEqual(self.tree.problems(), [])

    # Breaks when: the image of a job is read from its own block alone, and a job that takes it from a template or from `default`
    # reads as one with no image.
    def test_the_image_may_come_from_the_job_it_extends_or_from_default(self):
        own = f"  image: localhost/caravan-ci/build:{BUILD_TAG}\n"
        for name, text in (
            ("extends", CI.format(tag=BUILD_TAG).replace("build:\n" + own, f".tools:\n{own}\nbuild:\n  extends: .tools\n")),
            ("default", CI.format(tag=BUILD_TAG).replace("build:\n" + own, "build:\n").replace("default:\n", "default:\n" + own)),
        ):
            with self.subTest(name):
                self.assertNotEqual(text, CI.format(tag=BUILD_TAG))
                self.tree.write(".gitlab-ci.yml", text)
                self.assertEqual(self.tree.problems(), [])

    # Breaks when: a job of an image file that names no image anywhere passes, and runs in whatever image the runner defaults to.
    def test_a_job_with_no_image_at_all_fails(self):
        self.with_ci(f"  image: localhost/caravan-ci/build:{BUILD_TAG}\n", "")
        self.assert_one(".gitlab-ci.yml", f"localhost/caravan-ci/build:{BUILD_TAG}")

    # Breaks when: a base taken by its tag alone passes — the tag moves on Docker Hub, and one file builds two images.
    def test_a_base_by_its_tag_alone_fails(self):
        self.tree.write("ci/build.Dockerfile", UNPINNED)
        self.with_ci(BUILD_TAG, UNPINNED_TAG)
        self.assert_one("ci/build.Dockerfile", "FROM debian:bookworm-slim")

    # Breaks when: a pinned base written with a flag or a stage name reads as unpinned.
    def test_a_pinned_base_passes_in_every_form_of_from(self):
        for line in (f"FROM {PINNED}", f"FROM --platform=linux/amd64 {PINNED}", f"FROM {PINNED} AS tools", f"from {PINNED} as tools"):
            with self.subTest(line):
                self.tree.write("ci/build.Dockerfile", f"# the base\n{line}\nRUN echo tools\n")
                self.assertEqual(ImageFile(self.tree.root, "ci/build.Dockerfile").problems(), [])

    # Breaks when: `image:` written as a block with `name:`, or quoted, reads as no image or as another one — and the tag in it goes
    # unchecked.
    def test_the_image_may_be_written_as_a_block_or_quoted_and_its_tag_is_held(self):
        own = f"  image: localhost/caravan-ci/build:{BUILD_TAG}\n"
        for name, new, count in (
            ("block", f"  image:\n    name: localhost/caravan-ci/build:{BUILD_TAG}\n", 0),
            ("quoted", f'  image: "localhost/caravan-ci/build:{BUILD_TAG}"\n', 0),
            ("block, another tag", "  image:\n    name: localhost/caravan-ci/build:000000000000\n", 1),
        ):
            with self.subTest(name):
                self.with_ci(own, new)
                self.assertEqual(len(self.tree.problems()), count, self.tree.problems())

    # Breaks when: an image written as a flow mapping or an alias passes unread — its tag is never compared with the file.
    def test_an_image_in_a_form_the_guard_does_not_read_fails(self):
        for job, old, image in (
            ("report", "  image: python:3.12\n", "{name: localhost/caravan-ci/build:0123456789ab}"),
            ("report", "  image: python:3.12\n", "*tools"),
            # The job of an image file: said once, as a form not read, and not again as another image.
            ("build", f"  image: localhost/caravan-ci/build:{BUILD_TAG}\n", f"{{name: localhost/caravan-ci/build:{BUILD_TAG}}}"),
        ):
            with self.subTest(job=job, image=image):
                self.with_ci(old, f"  image: {image}\n")
                self.assert_one(".gitlab-ci.yml", image)

    # Breaks when: an image on the rust base that holds what the toolchain file asks for is red.
    def test_an_image_on_rust_with_what_the_toolchain_asks_for_passes(self):
        self.tree.write("ci/build.Dockerfile", RUST)
        self.with_ci(BUILD_TAG, RUST_TAG)
        self.assertEqual(self.tree.problems(), [])

    # Breaks when: the toolchain file asks for a component or a target the image lacks and nothing says so — rustup fetches it in
    # every job, from the server whose downloads failed 10 jobs, or the job does not find it.
    def test_a_component_or_target_the_toolchain_asks_for_and_the_image_lacks_fails(self):
        self.tree.write("ci/build.Dockerfile", RUST)
        self.with_ci(BUILD_TAG, RUST_TAG)
        for name, toolchain in (
            ("llvm-tools", TOOLCHAIN.replace('"rustfmt"]', '"rustfmt", "llvm-tools"]')),
            ("aarch64-unknown-linux-musl", TOOLCHAIN + 'targets = ["aarch64-unknown-linux-musl"]\n'),
        ):
            with self.subTest(name):
                self.assertNotEqual(toolchain, TOOLCHAIN)
                self.tree.write("rust/rust-toolchain.toml", toolchain)
                self.assert_one("ci/build.Dockerfile", name)

    # Breaks when: a name in a comment of the image file counts as put in, or a flag is read as a name.
    def test_what_rustup_puts_in_is_read_from_the_instructions_alone(self):
        self.tree.write("ci/build.Dockerfile", f"# rustup component add clippy\nFROM rust:1.99.1-slim-bookworm@sha256:{'c' * 64}\n"
                        "RUN rustup component add --toolchain 1.99.1 rustfmt \\\n && rustup target add x86_64-unknown-linux-musl\n")
        image = ImageFile(self.tree.root, "ci/build.Dockerfile")
        self.assertTrue(image.on_rust())
        self.assertEqual(image.adds("component") - {"1.99.1"}, {"rustfmt"})
        self.assertEqual(image.adds("target"), {"x86_64-unknown-linux-musl"})
        self.assertFalse(ImageFile(self.tree.root, "ci/build.Dockerfile").adds("component") >= {"--toolchain"})

    # Breaks when: a job puts a tool in from the network again and passes — a download that fails then fails the pipeline, as it
    # did 21 times from 2026-11-05 to 2026-12-06.
    def test_a_step_that_puts_a_tool_in_fails_in_any_job(self):
        for step in (
            "apt-get update -qq && apt-get install -y -qq --no-install-recommends musl-tools python3 python3-venv git",
            "apt-get update",
            "apt install -y git",
            "rustup component add clippy rustfmt || RUSTUP_USE_CURL=1 rustup component add clippy rustfmt",
            "rustup target add x86_64-unknown-linux-musl",
            "rustup toolchain install 1.99.1",
            "pip install pyyaml",
            "python3 -m pip install --user pyyaml",
            "cargo install cargo-deny",
            "npm ci",
            "npm install",
            "npm i -g pnpm",
            'curl -fsSL "https://nodejs.org/dist/v24.21.0/node-v24.21.0-linux-x64.tar.gz" -o /tmp/node.tgz',
            "curl --proto '=https' -sSf https://sh.rustup.rs | sh",
            "curl -fsSLO https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init",
            "echo 'deb http://deb.debian.org/debian bookworm-backports main' > /etc/apt/sources.list.d/backports.list",
        ):
            for where, old, new in (
                ("script", "    - python3 report.py\n", f"    - python3 report.py\n    - {step}\n"),
                ("before_script of default", "    - echo start\n", f"    - echo start\n    - {step}\n"),
                ("after_script", "    - make\n", f"    - make\n  after_script:\n    - {step}\n"),
                ("the second line of a block", "    - python3 report.py\n", f"    - |\n      set -e\n      {step}\n"),
                ("on its key's own line", "  script:\n    - python3 report.py\n", f"  script: {step}\n"),
                ("hooks", "    - python3 report.py\n",
                 f"    - python3 report.py\n  hooks:\n    pre_get_sources_script:\n      - {step}\n"),
            ):
                with self.subTest(step=step, where=where):
                    self.with_ci(old, new)
                    self.assert_one(".gitlab-ci.yml", f"«{step[:40]}")

    # Breaks when: a step that only uses a tool, or reads the network for the job's own work, is taken for an install.
    def test_steps_that_only_use_the_tools_pass(self):
        for step in (
            "python3 --version",
            "node --version",
            "rustup target list --installed",
            "cargo clippy --locked --workspace --all-targets -- -D warnings",
            "cargo fetch --locked",
            "python3 scripts/ci_rust_cache.py prepare",
            "git diff --name-only --no-renames --diff-filter=AM main HEAD -- changelog.d/",
            'curl -fsS --header "JOB-TOKEN: $CI_JOB_TOKEN" --output notes.json "$CI_API_V4_URL/projects/1/notes?page=1"',
            "python3 scripts/adapt.py --update",
            # A block is read line by line: a tool named on one line and a word of installing on another are two commands.
            "|\n      rustup show\n      git add --all\n      pip --version\n      make install-docs",
            # A shell comment is not a command.
            "|\n      # no apt-get install here: the image has its tools\n      make",
        ):
            with self.subTest(step):
                self.with_ci("    - python3 report.py\n", f"    - python3 report.py\n    - {step}\n")
                self.assertEqual(self.tree.problems(), [])

    # Breaks when: a tree with no image files at all passes — every job downloads its tools again, and the guard holds nothing.
    def test_no_image_file_at_all_fails(self):
        (self.tree.root / "ci/build.Dockerfile").unlink()
        self.with_ci(f"localhost/caravan-ci/build:{BUILD_TAG}", "debian:bookworm-slim")
        self.assert_one("ci/")


if __name__ == "__main__":
    unittest.main()
